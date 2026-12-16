//! The sync service against the real server on SQLite and on PostgreSQL
//! (seam 4): one client syncs a folder up as a new workspace, and a fresh
//! client with the same device credentials takes its account chain from the
//! server, fetches the policy and keys, pulls the operation, checks its
//! signature and chain, decrypts it and writes the file.

use crate::sync_support;
use std::io::{Read, Write};
use std::net::TcpListener;

use app_core::sync::{DeviceCredentials, KeptHeads, SyncError, SyncService};
use sync_key_envelope::v2::{DeviceKeys, genesis_link};
use sync_protocol::codec::Encode;
use sync_protocol::messages::LimitsResponse;
use sync_protocol::records::AccountHead;
use sync_protocol::types::{Id, to_base64url};
use sync_store::Backend;
use sync_support::{Account, MemorySecrets, Server, downloaded_folder, synced_folder};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fresh_client_pulls_and_decrypts_what_another_pushed() {
    push_and_pull(Server::start().await).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fresh_client_pulls_and_decrypts_what_another_pushed_on_postgres() {
    push_and_pull(Server::start_postgres().await).await;
}

async fn push_and_pull<B: Backend>(server: Server<B>) {
    let account = Account::new(&server).await;
    let device = &account.devices[0];
    let note = b"# Field notes\n\nThe first synced note.\n";

    let mut writer = device.connect(&server.base, account.reference()).await;
    let (_written, sync) =
        synced_folder(&mut writer, "Field notes", &[("Notes/First.md", note)]).await;
    let workspace = sync.workspace();

    // A fresh client: the same device credentials, no kept heads yet.
    let fresh = tempfile::tempdir().unwrap();
    let secrets = std::sync::Arc::new(MemorySecrets::default());
    let heads = KeptHeads::open(fresh.path(), account.id, device.id(), &*secrets).unwrap();
    let mut reader = SyncService::connect(
        &server.base,
        device.credentials(account.reference()),
        heads,
        secrets,
    )
    .await
    .expect("connects");
    let remote = reader
        .open_workspace(workspace)
        .await
        .expect("the policy and keys verify");
    assert_eq!(remote.domain, sync.domain());
    assert_eq!(remote.policy_revision(), 1);
    let (copy, mut copied) = downloaded_folder(&mut reader, workspace, "Copy").await;
    assert_eq!(copy.files()["Notes/First.md"], note);
    assert_eq!(
        copied.rid_at("Notes/First.md"),
        sync.rid_at("Notes/First.md")
    );
    let again = copied.round(&mut reader, 0).await.expect("a second round");
    assert_eq!(again.applied, 0, "nothing more to apply");
    // The reader keeps its account's head now.
    assert_eq!(
        reader.kept_heads().kept_of(&account.id),
        vec![account.head()]
    );

    // The server stored ciphertext: neither the note, its path nor the
    // workspace name appears in its database.
    for file in server.stored_files().await {
        let bytes = std::fs::read(&file).unwrap_or_default();
        for plaintext in [
            &b"The first synced note"[..],
            b"Notes/First.md",
            b"Field notes",
        ] {
            assert!(
                !bytes.windows(plaintext.len()).any(|w| w == plaintext),
                "{} holds plaintext",
                file.display()
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_client_refuses_a_server_without_protocol_2() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a connection");
        let mut request = [0u8; 4096];
        let _ = stream.read(&mut request);
        let body = LimitsResponse {
            protocol: 1,
            restore_generation: 1,
            max_body: 1_048_576,
            max_inline: 262_144,
            max_blob: 2_147_483_648,
            max_covers: 256,
            max_recipients: 512,
            presence_per_second: 2,
            retained_bytes: 1 << 30,
        }
        .to_bytes();
        let head = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/vnd.noura.sync.v2\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&body);
    });
    let keys = DeviceKeys::generate().expect("random");
    let account = Id::random().expect("random");
    let genesis = genesis_link(&keys, account);
    let device = keys.device();
    let credentials = DeviceCredentials {
        account,
        keys,
        session_token: to_base64url(&[1; 32]),
        reference_head: AccountHead {
            account,
            genesis: genesis.digest(),
            seqno: 1,
            head: genesis.digest(),
        },
    };
    let dir = tempfile::tempdir().unwrap();
    let secrets = std::sync::Arc::new(MemorySecrets::default());
    let heads = KeptHeads::open(dir.path(), account, device, &*secrets).unwrap();
    let result =
        SyncService::connect(&format!("http://{address}"), credentials, heads, secrets).await;
    assert!(
        matches!(result, Err(SyncError::ProtocolUnsupported(1))),
        "the client refuses a v1 server"
    );
}

/// A file another member's device signed is theirs, as the sync journal
/// carries it to your device.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn last_author_follows_the_signer() {
    let mut pair = sync_support::pair_of_accounts_on(sync_support::Server::start().await).await;
    let ben = pair.desktop.credentials.account.to_hex();
    let ana = pair.laptop.credentials.account.to_hex();
    pair.b.write("Notes/Ben.md", b"# Ben\n\nFrom Ben.\n");
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("Ben's write syncs");
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("Ana receives it");
    let bytes = std::fs::read(pair.a.path("Notes/Ben.md")).unwrap();
    let revision = workspace_format::revision(&bytes);
    match pair.a.engine.author_of("Notes/Ben.md", &revision) {
        local_core::AuthorRecord::Known {
            account: Some(account),
        } => assert_eq!(account, ben, "the journal names Ben's account"),
        other => panic!("no author for Ben's file: {other:?}"),
    }
    assert!(
        pair.a.engine.shared_workspace(),
        "the workspace has two members"
    );
    assert_eq!(
        pair.a.engine.member_label(&ben),
        format!("Account {}", &ben[..8])
    );
    // The file Ana wrote before sync is hers on Ben's device.
    let plan = std::fs::read(pair.b.path("Plan.md")).unwrap();
    let revision = workspace_format::revision(&plan);
    match pair.b.engine.author_of("Plan.md", &revision) {
        local_core::AuthorRecord::Known {
            account: Some(account),
        } => assert_eq!(account, ana, "the journal names Ana's account"),
        other => panic!("no author for Ana's file: {other:?}"),
    }
}

/// Your later edit, in Noura or another app, makes a member's file yours
/// again once the journal signs it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn your_edit_makes_it_yours() {
    let mut pair = sync_support::pair_of_accounts_on(sync_support::Server::start().await).await;
    let ben = pair.desktop.credentials.account.to_hex();
    let ana = pair.laptop.credentials.account.to_hex();
    pair.b.write("Notes/Ben.md", b"# Ben\n\nFrom Ben.\n");
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("Ben's write syncs");
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("Ana receives it");
    let old = std::fs::read(pair.a.path("Notes/Ben.md")).unwrap();
    let old_revision = workspace_format::revision(&old);
    assert!(matches!(
        pair.a.engine.author_of("Notes/Ben.md", &old_revision),
        local_core::AuthorRecord::Known { account: Some(account) } if account == ben
    ));

    // Ana edits the file in another app.
    let mine = b"# Ben\n\nAna changed this.\n";
    pair.a.write("Notes/Ben.md", mine);
    let new_revision = workspace_format::revision(mine);
    assert_eq!(
        pair.a.engine.author_of("Notes/Ben.md", &new_revision),
        local_core::AuthorRecord::Changed,
        "the journal only knew Ben's bytes"
    );
    pair.sync_a
        .round(&mut pair.service, 0)
        .await
        .expect("Ana's edit syncs");
    match pair.a.engine.author_of("Notes/Ben.md", &new_revision) {
        local_core::AuthorRecord::Known {
            account: Some(account),
        } => assert_eq!(account, ana, "Ana's device signed the edit"),
        other => panic!("no author after Ana's edit: {other:?}"),
    }
    pair.sync_b
        .round(&mut pair.desktop.service, 0)
        .await
        .expect("Ben receives Ana's edit");
    match pair.b.engine.author_of("Notes/Ben.md", &new_revision) {
        local_core::AuthorRecord::Known {
            account: Some(account),
        } => assert_eq!(account, ana, "Ben's device sees Ana signed it"),
        other => panic!("no author on Ben's device: {other:?}"),
    }
}
