//! `GET /v2/workspaces/{w}/leases/{lease}/relay`: an end-to-end encrypted
//! WebSocket relay for live Orb sessions (ADR 0013, Ticket 35). Only active
//! devices of the lease holder's account may join; devices from other accounts
//! in the same shared workspace receive `403 forbidden`. The server forwards
//! opaque binary ciphertext frames between peers in the same `(workspace,
//! account, lease)` room and never parses, stores, or logs frame contents.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::extract::ws::{
    CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code,
    rejection::WebSocketUpgradeRejection,
};
use axum::response::Response;
use sync_protocol::types::Id;
use sync_store::{Backend, Store};
use tokio::sync::broadcast;
use tokio::time::Instant;

use crate::http::{ApiError, AppState, Auth, Segments, id, refused};
use crate::rate::ChannelSlot;
use crate::realtime::{Channels, Open, stopped};

/// The largest opaque ciphertext frame accepted on a run relay (256 KiB).
pub const MAX_RELAY_FRAME: usize = 256 * 1024;
/// How many relayed packets stay buffered per room before lagging receivers skip.
const ROOM_CAPACITY: usize = 128;

type RoomKey = (Id, Id, Id);

#[derive(Clone)]
struct RelayPacket {
    sender: u64,
    bytes: Bytes,
}

/// Active run-relay rooms on this server instance, keyed by `(workspace,
/// account, lease)` so accounts sharing a workspace never mix traffic.
#[derive(Clone, Default)]
pub struct Relays {
    rooms: Arc<Mutex<HashMap<RoomKey, broadcast::Sender<RelayPacket>>>>,
    next_id: Arc<AtomicU64>,
}

impl Relays {
    fn join(&self, key: RoomKey) -> RoomHandle {
        let sender_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut rooms = self.rooms.lock().unwrap_or_else(PoisonError::into_inner);
        let tx = rooms
            .entry(key)
            .or_insert_with(|| broadcast::channel(ROOM_CAPACITY).0)
            .clone();
        let rx = tx.subscribe();
        RoomHandle {
            relays: self.clone(),
            key,
            sender_id,
            tx,
            rx: Some(rx),
        }
    }
}

struct RoomHandle {
    relays: Relays,
    key: RoomKey,
    sender_id: u64,
    tx: broadcast::Sender<RelayPacket>,
    rx: Option<broadcast::Receiver<RelayPacket>>,
}

impl Drop for RoomHandle {
    fn drop(&mut self) {
        drop(self.rx.take());
        let mut rooms = self
            .relays
            .rooms
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if rooms
            .get(&self.key)
            .is_some_and(|tx| tx.receiver_count() == 0)
        {
            rooms.remove(&self.key);
        }
    }
}

/// Upgrades `GET /v2/workspaces/{w}/leases/{lease}/relay` for an active device
/// belonging to the lease holder's account.
pub(crate) async fn open<B: Backend>(
    State(state): State<AppState<B>>,
    Auth(session): Auth,
    Segments((workspace, lease)): Segments<(String, String)>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Result<Response, ApiError> {
    let workspace = id(&workspace)?;
    let lease = id(&lease)?;
    let upgrade =
        upgrade.map_err(|_| refused("bad_request", "the run relay route takes a WebSocket"))?;
    let store: Arc<Store<B>> = state.store.clone();
    // Confirm the caller is an active member of the workspace first.
    let _watch = store.realtime_watch(session, workspace).await?;
    // Leases are isolated per account; return 403 uniformly when the caller's
    // account does not own this lease so shared-workspace members cannot probe
    // or eavesdrop on another account's run relay.
    match store.read_lease(session, workspace, lease).await {
        Ok(_) => {}
        Err(sync_store::Error::Refused(refusal)) if refusal.code == "not_found" => {
            return Err(refused(
                "forbidden",
                "this run relay belongs to the lease holder's account",
            ));
        }
        Err(error) => return Err(error.into()),
    }
    let slot = state.rate.open_channel(session.device, workspace)?;
    let idle = state.rate.channel_idle();
    let channels: Channels = state.channels.clone();
    let relays = state.relays.clone();
    let room_key = (workspace, session.account, lease);
    // Join before returning 101 so peers cannot miss frames sent right after
    // both upgrades complete.
    let (open, stopping) = channels.enter();
    let room = relays.join(room_key);
    Ok(upgrade
        .max_message_size(MAX_RELAY_FRAME)
        .max_frame_size(MAX_RELAY_FRAME)
        .on_upgrade(move |socket| run(socket, room, idle, stopping, slot, open)))
}

async fn run(
    mut socket: WebSocket,
    mut room: RoomHandle,
    idle: Duration,
    mut stopping: tokio::sync::watch::Receiver<bool>,
    _slot: ChannelSlot,
    _open: Open,
) {
    let mut heard = Instant::now();
    let mut rx = room.rx.take().expect("room subscription present");
    let sender_id = room.sender_id;
    let tx = room.tx.clone();
    let close_frame = loop {
        tokio::select! {
            () = stopped(&mut stopping) => {
                break Some(CloseFrame {
                    code: close_code::AWAY,
                    reason: "the server is stopping".into(),
                });
            }
            () = tokio::time::sleep_until(heard + idle) => break None,
            packet = rx.recv() => match packet {
                Ok(packet) if packet.sender != sender_id => {
                    if socket.send(Message::Binary(packet.bytes)).await.is_err() {
                        break None;
                    }
                }
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break None,
            },
            message = socket.recv() => {
                heard = Instant::now();
                match message {
                    Some(Ok(Message::Binary(bytes))) => {
                        if bytes.len() > MAX_RELAY_FRAME {
                            break Some(CloseFrame {
                                code: close_code::SIZE,
                                reason: "relay frame exceeds maximum size".into(),
                            });
                        }
                        let _ = tx.send(RelayPacket {
                            sender: sender_id,
                            bytes,
                        });
                    }
                    Some(Ok(Message::Text(_))) => {
                        break Some(CloseFrame {
                            code: close_code::UNSUPPORTED,
                            reason: "relay frames must be opaque binary".into(),
                        });
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break None,
                }
            }
        }
    };
    drop(rx);
    let _ = socket.send(Message::Close(close_frame)).await;
}
