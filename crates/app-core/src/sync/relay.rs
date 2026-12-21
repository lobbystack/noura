//! End-to-end encrypted run relay client (ADR 0013, Ticket 35).
//!
//! Opens `GET /v2/workspaces/{w}/leases/{lease}/relay` and protects every frame
//! before it hits the socket: each sender generates a fresh 32-byte session key
//! wrapped to each active device card of its account with X-Wing HPKE and
//! Ed25519 signature verification (`sync-key-envelope`), then encrypts live
//! events with XChaCha20-Poly1305 (`sync-protocol::crypto`) bound to the
//! workspace, lease, sender, key ID, and strictly increasing counter. The sync
//! server forwards only opaque binary frames and never reads plaintext.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use base64::Engine;
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use sync_key_envelope::v2::{BlobEnvelopeHeader, DeviceKeys, unwrap_blob, wrap_blob};
use sync_protocol::codec::{Decode, Encode};
use sync_protocol::crypto::{derive_key, hash, open, random_array, random_nonce, seal};
use sync_protocol::messages::ErrorBody;
use sync_protocol::records::{BlobEnvelope, BlobEnvelopeKind, Card, Signed};
use sync_protocol::types::{Digest, Id, Nonce, SecretKey};
use tokio::time::Instant;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Message, handshake::derive_accept_key};
use zeroize::Zeroizing;

use super::{SyncClient, SyncError, network, random};

/// Largest opaque binary frame allowed on the run relay (256 KiB).
pub const MAX_RELAY_FRAME: usize = 256 * 1024;
/// How often a relay client pings while idle.
pub const RELAY_PING_EVERY: Duration = Duration::from_secs(20);

const FRAME_HANDSHAKE: u8 = 0x01;
const FRAME_DATA: u8 = 0x02;
const TRAFFIC_KEY_CONTEXT: &str = "noura.run.relay.v1 traffic key";
const AAD_DOMAIN: &[u8] = b"noura.run.relay.v1";
const DATA_HEADER_LEN: usize = 1 + 16 + 8 + 8 + 24;

/// Live encrypted event exchanged between devices of the same account over a
/// run relay. Canonical workspace files remain the durable source of truth.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RelayMessage {
    TextDelta {
        run_id: String,
        message_id: String,
        delta: String,
    },
    StepUpdate {
        run_id: String,
        step: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    BrowserFrame {
        run_id: String,
        mime: String,
        data_b64: String,
    },
    TakeoverInput {
        run_id: String,
        kind: String,
        payload: String,
    },
    StopHint {
        run_id: String,
    },
}

/// Decoded result of an incoming opaque relay frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelayEvent {
    /// Accepted a fresh session key from an active device of this account.
    Handshake(Id),
    /// Decrypted a live message from an authenticated peer stream.
    Message(RelayMessage),
    /// A valid handshake envelope addressed to another sibling device.
    Ignored,
}

/// Errors produced by [`RelayCipher`] when wrapping, verifying, or opening a
/// relay frame.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RelayError {
    #[error("relay frame is empty or malformed")]
    Malformed,
    #[error("relay frame exceeds {MAX_RELAY_FRAME} bytes")]
    TooLarge,
    #[error("relay handshake came from an untrusted or inactive device")]
    UntrustedSender,
    #[error("relay handshake failed verification or decryption")]
    InvalidHandshake,
    #[error("relay handshake was replayed")]
    ReplayedHandshake,
    #[error("no session key accepted for this peer stream")]
    UnknownStream,
    #[error("relay frame counter went backwards or replayed")]
    ReplayedFrame,
    #[error("relay frame failed authenticated decryption")]
    DecryptFailed,
    #[error("relay message counter exhausted")]
    CounterExhausted,
    #[error("random source failed: {0}")]
    Random(String),
    #[error("relay envelope failed: {0}")]
    Envelope(String),
    #[error("relay payload did not encode or decode")]
    Payload,
}

struct PeerStream {
    key: SecretKey,
    last_counter: Option<u64>,
}

/// End-to-end encryption state for one `(workspace, lease)` relay session.
pub struct RelayCipher {
    workspace: Id,
    lease: Id,
    account: Id,
    keys: DeviceKeys,
    card: Card,
    account_cards: BTreeMap<Id, Card>,
    send_key: Zeroizing<[u8; 32]>,
    send_key_id: [u8; 8],
    send_counter: u64,
    peers: BTreeMap<(Id, [u8; 8]), PeerStream>,
    seen_handshakes: BTreeSet<Digest>,
}

impl RelayCipher {
    /// Creates a new cipher for `workspace` and `lease`, accepting handshakes
    /// only from active `account_cards` belonging to `account`.
    pub fn new(
        workspace: Id,
        lease: Id,
        account: Id,
        keys: DeviceKeys,
        account_cards: impl IntoIterator<Item = Card>,
    ) -> Result<Self, RelayError> {
        let send_key = Zeroizing::new(
            random_array::<32>().map_err(|error| RelayError::Random(error.to_string()))?,
        );
        let send_key_id = key_id_of(&send_key);
        let card = keys.card(account);
        let account_cards = account_cards
            .into_iter()
            .filter(|entry| entry.account == account)
            .map(|entry| (entry.device, entry))
            .collect();
        Ok(Self {
            workspace,
            lease,
            account,
            keys,
            card,
            account_cards,
            send_key,
            send_key_id,
            send_counter: 0,
            peers: BTreeMap::new(),
            seen_handshakes: BTreeSet::new(),
        })
    }

    /// Wraps this device's fresh relay send key for `recipient` (an active
    /// card in the same account) using X-Wing HPKE and Ed25519 signing.
    pub fn handshake_for(&self, recipient: &Card) -> Result<Vec<u8>, RelayError> {
        if recipient.account != self.account {
            return Err(RelayError::UntrustedSender);
        }
        let header = BlobEnvelopeHeader {
            workspace: self.workspace,
            kind: BlobEnvelopeKind::RunBlob,
            slot: self.lease,
            wrapping_device: self.card.device,
        };
        let session_key = SecretKey(*self.send_key);
        let signed = wrap_blob(&header, &session_key, recipient, &self.keys)
            .map_err(|error| RelayError::Envelope(error.to_string()))?;
        let mut frame = Vec::with_capacity(1 + 2048);
        frame.push(FRAME_HANDSHAKE);
        frame.extend_from_slice(&signed.to_bytes());
        if frame.len() > MAX_RELAY_FRAME {
            return Err(RelayError::TooLarge);
        }
        Ok(frame)
    }

    /// Encrypts `message` under this device's relay send key with a fresh
    /// 24-byte nonce and strictly increasing counter.
    pub fn encrypt(&mut self, message: &RelayMessage) -> Result<Vec<u8>, RelayError> {
        let counter = self.send_counter;
        self.send_counter = self
            .send_counter
            .checked_add(1)
            .ok_or(RelayError::CounterExhausted)?;
        let plaintext = serde_json::to_vec(message).map_err(|_| RelayError::Payload)?;
        let nonce = random_nonce().map_err(|error| RelayError::Random(error.to_string()))?;
        let traffic_key = derive_traffic_key(
            &self.send_key,
            self.workspace,
            self.lease,
            self.card.device,
            self.send_key_id,
        );
        let aad = frame_aad(
            self.workspace,
            self.lease,
            self.card.device,
            self.send_key_id,
            counter,
        );
        let ciphertext = seal(&traffic_key, &nonce, &aad, &plaintext);
        let total = DATA_HEADER_LEN + ciphertext.len();
        if total > MAX_RELAY_FRAME {
            return Err(RelayError::TooLarge);
        }
        let mut frame = Vec::with_capacity(total);
        frame.push(FRAME_DATA);
        frame.extend_from_slice(&self.card.device.0);
        frame.extend_from_slice(&self.send_key_id);
        frame.extend_from_slice(&counter.to_be_bytes());
        frame.extend_from_slice(&nonce.0);
        frame.extend_from_slice(&ciphertext);
        Ok(frame)
    }

    /// Verifies and opens an incoming opaque relay frame (handshake or data).
    pub fn open_frame(&mut self, frame: &[u8]) -> Result<RelayEvent, RelayError> {
        if frame.len() > MAX_RELAY_FRAME {
            return Err(RelayError::TooLarge);
        }
        let Some((&tag, rest)) = frame.split_first() else {
            return Err(RelayError::Malformed);
        };
        match tag {
            FRAME_HANDSHAKE => self.accept_handshake(rest),
            FRAME_DATA => self.decrypt_data(rest).map(RelayEvent::Message),
            _ => Err(RelayError::Malformed),
        }
    }

    fn accept_handshake(&mut self, bytes: &[u8]) -> Result<RelayEvent, RelayError> {
        let signed =
            Signed::<BlobEnvelope>::from_bytes(bytes).map_err(|_| RelayError::InvalidHandshake)?;
        let body = &signed.body;
        if body.workspace != self.workspace
            || body.kind != BlobEnvelopeKind::RunBlob
            || body.slot != self.lease
        {
            return Err(RelayError::InvalidHandshake);
        }
        let Some(sender_card) = self.account_cards.get(&body.wrapping_device) else {
            return Err(RelayError::UntrustedSender);
        };
        signed
            .verify(&sender_card.signing_public)
            .map_err(|_| RelayError::InvalidHandshake)?;
        if body.recipient != self.card.device {
            return Ok(RelayEvent::Ignored);
        }
        let envelope_digest = signed.digest();
        if self.seen_handshakes.contains(&envelope_digest) {
            return Err(RelayError::ReplayedHandshake);
        }
        let session_key =
            unwrap_blob(body, &self.keys, &self.card).map_err(|_| RelayError::InvalidHandshake)?;
        let key_id = key_id_of(session_key.expose());
        let traffic_key = derive_traffic_key(
            session_key.expose(),
            self.workspace,
            self.lease,
            sender_card.device,
            key_id,
        );
        self.seen_handshakes.insert(envelope_digest);
        self.peers.insert(
            (sender_card.device, key_id),
            PeerStream {
                key: traffic_key,
                last_counter: None,
            },
        );
        Ok(RelayEvent::Handshake(sender_card.device))
    }

    fn decrypt_data(&mut self, rest: &[u8]) -> Result<RelayMessage, RelayError> {
        if rest.len() < DATA_HEADER_LEN - 1 + sync_protocol::crypto::AEAD_TAG_LEN {
            return Err(RelayError::Malformed);
        }
        let sender = Id(rest[0..16].try_into().expect("16 bytes"));
        let key_id: [u8; 8] = rest[16..24].try_into().expect("8 bytes");
        let counter = u64::from_be_bytes(rest[24..32].try_into().expect("8 bytes"));
        let nonce = Nonce(rest[32..56].try_into().expect("24 bytes"));
        let ciphertext = &rest[56..];
        let Some(stream) = self.peers.get_mut(&(sender, key_id)) else {
            return Err(RelayError::UnknownStream);
        };
        if stream.last_counter.is_some_and(|last| counter <= last) {
            return Err(RelayError::ReplayedFrame);
        }
        let aad = frame_aad(self.workspace, self.lease, sender, key_id, counter);
        let plaintext =
            open(&stream.key, &nonce, &aad, ciphertext).map_err(|_| RelayError::DecryptFailed)?;
        let message: RelayMessage =
            serde_json::from_slice(&plaintext).map_err(|_| RelayError::Payload)?;
        stream.last_counter = Some(counter);
        Ok(message)
    }
}

fn key_id_of(key: &[u8; 32]) -> [u8; 8] {
    let digest = hash(key);
    digest.0[..8].try_into().expect("8 bytes")
}

fn derive_traffic_key(
    session_key: &[u8; 32],
    workspace: Id,
    lease: Id,
    sender: Id,
    key_id: [u8; 8],
) -> SecretKey {
    let mut material = Zeroizing::new([0u8; 32 + 16 + 16 + 16 + 8]);
    material[0..32].copy_from_slice(session_key);
    material[32..48].copy_from_slice(&workspace.0);
    material[48..64].copy_from_slice(&lease.0);
    material[64..80].copy_from_slice(&sender.0);
    material[80..88].copy_from_slice(&key_id);
    derive_key(TRAFFIC_KEY_CONTEXT, &*material)
}

fn frame_aad(workspace: Id, lease: Id, sender: Id, key_id: [u8; 8], counter: u64) -> Vec<u8> {
    let mut aad = Vec::with_capacity(AAD_DOMAIN.len() + 16 + 16 + 16 + 8 + 8);
    aad.extend_from_slice(AAD_DOMAIN);
    aad.extend_from_slice(&workspace.0);
    aad.extend_from_slice(&lease.0);
    aad.extend_from_slice(&sender.0);
    aad.extend_from_slice(&key_id);
    aad.extend_from_slice(&counter.to_be_bytes());
    aad
}

/// An open WebSocket client attached to `GET /v2/workspaces/{w}/leases/{lease}/relay`.
pub struct RelayClient {
    socket: WebSocketStream<reqwest::Upgraded>,
    ping: tokio::time::Interval,
}

impl std::fmt::Debug for RelayClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RelayClient")
    }
}

impl RelayClient {
    /// Opens the E2EE run relay for `lease` in `workspace`.
    pub async fn open(client: &SyncClient, workspace: Id, lease: Id) -> Result<Self, SyncError> {
        Self::open_every(client, workspace, lease, RELAY_PING_EVERY).await
    }

    /// [`RelayClient::open`] with pings every `ping`.
    pub async fn open_every(
        client: &SyncClient,
        workspace: Id,
        lease: Id,
        ping: Duration,
    ) -> Result<Self, SyncError> {
        let http = reqwest::Client::builder()
            .http1_only()
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(network)?;
        let key = base64::engine::general_purpose::STANDARD
            .encode(random(sync_protocol::crypto::random_array::<16>())?);
        let url = format!(
            "{}/v2/workspaces/{}/leases/{}/relay",
            client.base,
            workspace.to_base64url(),
            lease.to_base64url()
        );
        let response = http
            .get(url)
            .bearer_auth(&client.token)
            .header("connection", "Upgrade")
            .header("upgrade", "websocket")
            .header("sec-websocket-version", "13")
            .header("sec-websocket-key", &key)
            .send()
            .await
            .map_err(network)?;
        if response.status() != reqwest::StatusCode::SWITCHING_PROTOCOLS {
            let status = response.status().as_u16();
            let bytes = response.bytes().await.map_err(network)?;
            let error = ErrorBody::from_bytes(&bytes).map_err(network)?;
            return Err(SyncError::Refused {
                code: error.code.0,
                status,
                detail: error.detail.map(|detail| detail.0),
            });
        }
        let accepted = response
            .headers()
            .get("sec-websocket-accept")
            .and_then(|value| value.to_str().ok())
            == Some(derive_accept_key(key.as_bytes()).as_str());
        if !accepted {
            return Err(SyncError::Network(
                "the server answered the upgrade for another key".into(),
            ));
        }
        let upgraded = response.upgrade().await.map_err(network)?;
        let mut config = WebSocketConfig::default();
        config.max_message_size = Some(MAX_RELAY_FRAME);
        config.max_frame_size = Some(MAX_RELAY_FRAME);
        let socket = WebSocketStream::from_raw_socket(upgraded, Role::Client, Some(config)).await;
        let mut ping = tokio::time::interval_at(Instant::now() + ping, ping);
        ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        Ok(Self { socket, ping })
    }

    /// Sends one opaque binary ciphertext frame.
    pub async fn send_frame(&mut self, bytes: Vec<u8>) -> Result<(), SyncError> {
        if bytes.len() > MAX_RELAY_FRAME {
            return Err(SyncError::Invalid("relay frame exceeds 256 KiB".into()));
        }
        self.socket
            .send(Message::Binary(bytes.into()))
            .await
            .map_err(network)
    }

    /// Receives the next opaque binary ciphertext frame, sending pings while idle.
    pub async fn recv_frame(&mut self) -> Result<Option<Vec<u8>>, SyncError> {
        loop {
            tokio::select! {
                _ = self.ping.tick() => {
                    self.socket.send(Message::Ping(Vec::new().into())).await.map_err(network)?;
                }
                next = self.socket.next() => match next {
                    Some(Ok(Message::Binary(bytes))) => return Ok(Some(bytes.to_vec())),
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                    Some(Ok(Message::Text(_))) => {
                        return Err(SyncError::Network("relay sent unexpected text frame".into()));
                    }
                    Some(Ok(Message::Close(_))) | None => return Ok(None),
                    Some(Err(error)) => return Err(network(error)),
                }
            }
        }
    }

    /// Closes the relay socket cleanly.
    pub async fn close(&mut self) {
        let _ = self.socket.close(None).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(seed: u8) -> DeviceKeys {
        DeviceKeys::from_seeds(&SecretKey([seed; 32]), SecretKey([!seed; 32]))
    }

    #[test]
    fn handshake_and_messages_round_trip_and_reject_replays_and_tampering() {
        let workspace = Id([0x11; 16]);
        let lease = Id([0x22; 16]);
        let account = Id([0x33; 16]);
        let other_account = Id([0x44; 16]);

        let desktop_keys = device(1);
        let phone_keys = device(2);
        let sibling_keys = device(3);
        let outsider_keys = device(4);

        let cards = vec![
            desktop_keys.card(account),
            phone_keys.card(account),
            sibling_keys.card(account),
        ];
        let mut desktop = RelayCipher::new(
            workspace,
            lease,
            account,
            desktop_keys.clone(),
            cards.clone(),
        )
        .unwrap();
        let mut phone =
            RelayCipher::new(workspace, lease, account, phone_keys.clone(), cards.clone()).unwrap();
        let mut sibling = RelayCipher::new(
            workspace,
            lease,
            account,
            sibling_keys.clone(),
            cards.clone(),
        )
        .unwrap();
        let mut outsider = RelayCipher::new(
            workspace,
            lease,
            other_account,
            outsider_keys.clone(),
            vec![outsider_keys.card(other_account)],
        )
        .unwrap();

        // Handshake addressed to phone works for phone and is ignored by sibling.
        let hs = desktop.handshake_for(&phone_keys.card(account)).unwrap();
        assert_eq!(
            sibling.open_frame(&hs).unwrap(),
            RelayEvent::Ignored,
            "sibling ignores envelopes addressed to another device"
        );
        assert_eq!(
            phone.open_frame(&hs).unwrap(),
            RelayEvent::Handshake(desktop_keys.device())
        );
        assert_eq!(
            phone.open_frame(&hs).unwrap_err(),
            RelayError::ReplayedHandshake
        );
        assert_eq!(
            outsider.open_frame(&hs).unwrap_err(),
            RelayError::UntrustedSender
        );
        assert_eq!(
            desktop
                .handshake_for(&outsider_keys.card(other_account))
                .unwrap_err(),
            RelayError::UntrustedSender
        );

        let msg_delta = RelayMessage::TextDelta {
            run_id: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b".into(),
            message_id: "msg_1".into(),
            delta: "Hello from desktop".into(),
        };
        let msg_stop = RelayMessage::StopHint {
            run_id: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b".into(),
        };
        let frame0 = desktop.encrypt(&msg_delta).unwrap();
        let frame1 = desktop.encrypt(&msg_stop).unwrap();

        // Ciphertext must not leak plaintext.
        assert!(!frame0.windows(5).any(|w| w == b"Hello"));
        assert_eq!(
            phone.open_frame(&frame0).unwrap(),
            RelayEvent::Message(msg_delta)
        );
        assert_eq!(
            phone.open_frame(&frame0).unwrap_err(),
            RelayError::ReplayedFrame
        );

        let mut tampered = frame1.clone();
        *tampered.last_mut().unwrap() ^= 0xff;
        assert_eq!(
            phone.open_frame(&tampered).unwrap_err(),
            RelayError::DecryptFailed
        );
        assert_eq!(
            phone.open_frame(&frame1).unwrap(),
            RelayEvent::Message(msg_stop)
        );
    }

    #[test]
    fn rejects_handshake_from_wrong_lease_or_untrusted_device() {
        let workspace = Id([0x11; 16]);
        let lease_a = Id([0x22; 16]);
        let lease_b = Id([0x23; 16]);
        let account = Id([0x33; 16]);
        let desktop_keys = device(5);
        let phone_keys = device(6);
        let cards = vec![desktop_keys.card(account), phone_keys.card(account)];

        let desktop_a = RelayCipher::new(
            workspace,
            lease_a,
            account,
            desktop_keys.clone(),
            cards.clone(),
        )
        .unwrap();
        let mut phone_b =
            RelayCipher::new(workspace, lease_b, account, phone_keys.clone(), cards).unwrap();
        let hs = desktop_a.handshake_for(&phone_keys.card(account)).unwrap();
        assert_eq!(
            phone_b.open_frame(&hs).unwrap_err(),
            RelayError::InvalidHandshake
        );

        let mut phone_no_desktop = RelayCipher::new(
            workspace,
            lease_a,
            account,
            phone_keys.clone(),
            vec![phone_keys.card(account)],
        )
        .unwrap();
        assert_eq!(
            phone_no_desktop.open_frame(&hs).unwrap_err(),
            RelayError::UntrustedSender
        );
    }
}
