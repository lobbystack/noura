//! The E2EE run relay route `GET /v2/workspaces/{w}/leases/{lease}/relay`
//! (ADR 0013, Ticket 35): devices of the lease holder's account exchange
//! opaque binary ciphertext frames without self-echo, text frames close the
//! connection, unauthenticated callers get `401`, and active members from
//! another account in the same shared workspace get `403`.

use std::time::Duration;

use futures::{SinkExt, StreamExt};
use sync_protocol::codec::{Encode, Nested};
use sync_protocol::records::LeaseBody;
use sync_protocol::types::Id;
use sync_store::conformance::{
    World,
    leases::{first, lease_of, member},
};
use sync_store::{INITIAL_RESTORE_GENERATION, Store};
use sync_store_sqlite::{DATABASE_FILE, SqliteBackend};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{self, Message};

use crate::support::Client;

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn setup() -> (World<SqliteBackend>, String, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = dir.path().join(DATABASE_FILE);
    sync_store_sqlite::migrate(&path).await.expect("migrated");
    sync_store_sqlite::store_secret_check(&path, [1; 32], INITIAL_RESTORE_GENERATION)
        .await
        .expect("secret check");
    let store = Store::open(SqliteBackend::open(&path).await.expect("opened"))
        .await
        .expect("store");
    let world = World::new(store, 2).await;
    let address = sync_server::spawn(world.store.clone(), "127.0.0.1:0")
        .await
        .expect("serving");
    (world, format!("http://{address}"), dir)
}

async fn open_ws(base: &str, path: &str, token: Option<&str>) -> Result<Socket, u16> {
    let url = format!("{}{path}", base.replace("http://", "ws://"));
    let mut request = url.into_client_request().expect("request");
    if let Some(token) = token {
        request.headers_mut().insert(
            "authorization",
            format!("Bearer {token}").parse().expect("header"),
        );
    }
    match tokio_tungstenite::connect_async(request).await {
        Ok((socket, _)) => Ok(socket),
        Err(tungstenite::Error::Http(response)) => Err(response.status().as_u16()),
        Err(error) => panic!("unexpected websocket error: {error}"),
    }
}

async fn next_binary(socket: &mut Socket, wait: Duration) -> Option<Vec<u8>> {
    loop {
        let message = tokio::time::timeout(wait, socket.next()).await.ok()??;
        match message.expect("socket stays open") {
            Message::Binary(bytes) => return Some(bytes.to_vec()),
            Message::Ping(_) | Message::Pong(_) => {}
            other => panic!("expected binary frame, got {other:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn same_account_relays_opaque_frames_and_other_account_is_forbidden() {
    let (mut world, base, _dir) = setup().await;
    let (_, other_device) = member(&mut world).await;

    let lease = lease_of(&world, "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b");
    let w = world.workspace.to_base64url();
    let l = lease.to_base64url();
    let relay_path = format!("/v2/workspaces/{w}/leases/{l}/relay");

    // Device 0 claims the lease for the owner account.
    let holder_http = Client::new(base.clone(), Some(world.devices[0].bearer()));
    let put = holder_http
        .put(
            &format!("/v2/workspaces/{w}/leases/{l}"),
            LeaseBody {
                record: Nested(first(&world, lease, 0)),
            }
            .to_bytes(),
        )
        .await;
    assert_eq!(put.status.as_u16(), 200, "lease acquired");

    // Unauthenticated callers are rejected with 401.
    assert_eq!(open_ws(&base, &relay_path, None).await.unwrap_err(), 401);

    // Other account IS an active member of the shared workspace (realtime opens).
    let other_token = other_device.bearer();
    let _other_realtime = open_ws(
        &base,
        &format!("/v2/workspaces/{w}/realtime"),
        Some(&other_token),
    )
    .await
    .expect("other account is an active workspace member");

    // Other account MUST be refused (403) on the lease holder's run relay.
    assert_eq!(
        open_ws(&base, &relay_path, Some(&other_token))
            .await
            .unwrap_err(),
        403
    );

    // Unknown lease on caller's own account also returns 403 (no existence leak).
    let missing_lease = Id::random().expect("random").to_base64url();
    let owner_token = world.devices[0].bearer();
    let viewer_token = world.devices[1].bearer();
    assert_eq!(
        open_ws(
            &base,
            &format!("/v2/workspaces/{w}/leases/{missing_lease}/relay"),
            Some(&owner_token),
        )
        .await
        .unwrap_err(),
        403
    );

    // Lease holder and second device on the same account exchange opaque frames.
    let mut holder = open_ws(&base, &relay_path, Some(&owner_token))
        .await
        .expect("holder opens relay");
    let mut viewer = open_ws(&base, &relay_path, Some(&viewer_token))
        .await
        .expect("viewer opens relay");

    let opaque_from_holder = vec![0x02, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff];
    holder
        .send(Message::Binary(opaque_from_holder.clone().into()))
        .await
        .expect("holder sends frame");
    assert_eq!(
        next_binary(&mut viewer, Duration::from_secs(5)).await,
        Some(opaque_from_holder)
    );
    assert_eq!(
        next_binary(&mut holder, Duration::from_millis(200)).await,
        None,
        "sender must not receive its own frame"
    );

    let opaque_from_viewer = vec![0x02, 0x10, 0x20, 0x30, 0x40];
    viewer
        .send(Message::Binary(opaque_from_viewer.clone().into()))
        .await
        .expect("viewer sends frame");
    assert_eq!(
        next_binary(&mut holder, Duration::from_secs(5)).await,
        Some(opaque_from_viewer)
    );
    assert_eq!(
        next_binary(&mut viewer, Duration::from_millis(200)).await,
        None,
        "sender must not receive its own frame"
    );

    // Text frames are rejected and close the socket cleanly.
    viewer
        .send(Message::Text("plaintext".into()))
        .await
        .expect("text frame sent");
    let closed = tokio::time::timeout(Duration::from_secs(5), viewer.next())
        .await
        .expect("server replies")
        .expect("stream item")
        .expect("close frame");
    assert!(matches!(closed, Message::Close(_)), "got {closed:?}");
}
