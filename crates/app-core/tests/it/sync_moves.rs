//! Moves between domains and who reads a restricted folder, end to end
//! (seam 4, sync-v2.md §8, §9): a file that crosses a root gets a new
//! `rid`, an `origin` and a reason-2 delete in one push; a file that would
//! reach more people waits for you; restricting a folder moves what it
//! holds; `set_access` and `delete_domain` take effect on every device.

use crate::sync_support;
use std::time::Duration;

use app_core::sync::invitations::InvitationBook;
use app_core::sync::workspace::rebuild::HeldChoice;
use app_core::sync::workspace::{SkipWhy, WorkspaceSync};
use app_core::sync::{SyncError, SyncService};
use sync_protocol::codec::Decode;
use sync_protocol::matching::MARKER;
use sync_protocol::messages::{PushRequest, RecordRef};
use sync_protocol::records::{Access, Level, Role};
use sync_protocol::types::Id;
use sync_store::Backend;
use sync_store_sqlite::SqliteBackend;
use sync_support::{Desktop, Folder, Pair, Proxy, Server, first_desktop, invite_and_join, pair};

pub struct Team {
    pub owner: Desktop,
    pub sync: WorkspaceSync,
    pub folder: Folder,
    pub grantee: Desktop,
    pub grantee_sync: WorkspaceSync,
    pub grantee_folder: Folder,
    pub outsider: Desktop,
    pub outsider_sync: WorkspaceSync,
    pub outsider_folder: Folder,
}

impl Team {
    pub async fn settle(&mut self) {
        for _ in 0..3 {
            self.sync
                .round(&mut self.owner.service, 0)
                .await
                .expect("a round");
            self.grantee_sync
                .round(&mut self.grantee.service, 0)
                .await
                .expect("a round");
            self.outsider_sync
                .round(&mut self.outsider.service, 0)
                .await
                .expect("a round");
        }
    }

    /// The grantee syncs through `engine`, a window's, from now on.
    pub fn grantee_on(self, engine: std::sync::Arc<local_core::WorkspaceEngine>) -> Self {
        let Self {
            grantee,
            grantee_sync,
            grantee_folder,
            ..
        } = self;
        drop(grantee_sync);
        let mut grantee_sync = WorkspaceSync::open(
            engine,
            grantee.credentials.clone(),
            grantee.secrets(),
            &grantee_folder.registry,
        )
        .expect("the journal opens");
        grantee_sync.set_rotation_wait(Duration::ZERO);
        Self {
            grantee,
            grantee_sync,
            grantee_folder,
            ..self
        }
    }

    fn grantee_account(&self) -> Id {
        self.grantee.credentials.account
    }

    fn outsider_account(&self) -> Id {
        self.outsider.credentials.account
    }

    /// Restricts `Pay` to the owner and the grantee, at `level`.
    pub async fn restrict(&mut self, level: Level) -> Id {
        let account = self.grantee_account();
        let domain = self
            .sync
            .restrict_folder(&mut self.owner.service, "Pay", &[Access { account, level }])
            .await
            .expect("restricted");
        self.settle().await;
        domain
    }
}

pub async fn team<B: Backend>(server: &Server<B>) -> Team {
    let mut owner = first_desktop(server, "ana@example.com").await;
    let mut folder = Folder::new("Field notes");
    folder.write("Plan.md", b"# Plan\n");
    let mut sync = WorkspaceSync::turn_on(
        &mut owner.service,
        folder.engine.clone(),
        "Field notes",
        &mut folder.registry,
    )
    .await
    .expect("sync turns on");
    sync.round(&mut owner.service, 0).await.expect("a round");
    let mut book = InvitationBook::open(owner.state.path(), owner.id()).unwrap();
    let mut grantee = first_desktop(server, "ben@example.com").await;
    let (grantee_sync, grantee_folder) =
        invite_and_join(&mut owner, &mut sync, &mut book, &mut grantee, Role::Editor).await;
    let mut outsider = first_desktop(server, "cy@example.com").await;
    let (outsider_sync, outsider_folder) = invite_and_join(
        &mut owner,
        &mut sync,
        &mut book,
        &mut outsider,
        Role::Editor,
    )
    .await;
    let mut team = Team {
        owner,
        sync,
        folder,
        grantee,
        grantee_sync,
        grantee_folder,
        outsider,
        outsider_sync,
        outsider_folder,
    };
    team.grantee_sync.set_rotation_wait(Duration::ZERO);
    team.outsider_sync.set_rotation_wait(Duration::ZERO);
    team.settle().await;
    team
}

pub fn rename(folder: &Folder, from: &str, to: &str) {
    std::fs::create_dir_all(folder.path(to).parent().unwrap()).unwrap();
    std::fs::rename(folder.path(from), folder.path(to)).unwrap();
}

/// A few rounds of both devices.
async fn rounds(pair: &mut Pair<SqliteBackend>) {
    for _ in 0..3 {
        let a = pair.sync_a.round(&mut pair.service, 0).await;
        a.expect("a round");
        let b = pair.sync_b.round(&mut pair.desktop.service, 0).await;
        b.expect("a round");
    }
}

/// Two notes of one name in different folders reach the other device as two
/// files, and each keeps its own changes.
#[tokio::test]
async fn two_events_of_one_name_in_different_folders_stay_two_files() {
    let mut pair = pair().await;
    let event = |last: u8, body: &str| {
        format!(
            "---\nid: event_01j0000000000000000000000{last}\ntype: event\nstart: 2026-12-21\n---\n{body}"
        )
    };
    let (first, second) = ("Events/Planning.md", "Events/2027-01-05/Planning.md");
    pair.a.write(first, event(1, "First.\n").as_bytes());
    pair.a.write(second, event(2, "Second.\n").as_bytes());
    rounds(&mut pair).await;
    let files = pair.b.files();
    assert_eq!(files[first], event(1, "First.\n").as_bytes());
    assert_eq!(files[second], event(2, "Second.\n").as_bytes());

    // A change to each, one on each device.
    pair.a
        .write(first, event(1, "First, changed.\n").as_bytes());
    pair.b
        .write(second, event(2, "Second, changed.\n").as_bytes());
    rounds(&mut pair).await;
    for folder in [&pair.a, &pair.b] {
        let files = folder.files();
        assert_eq!(files[first], event(1, "First, changed.\n").as_bytes());
        assert_eq!(files[second], event(2, "Second, changed.\n").as_bytes());
        let named = files.keys().filter(|path| path.contains("Planning"));
        assert_eq!(named.count(), 2, "no copy: {:?}", files.keys());
    }
}

#[tokio::test]
async fn a_file_moved_into_a_restricted_folder_writes_both_records_in_one_push() {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = team(&server).await;
    let mut proxied = team.owner.connect_through(&proxy.base).await;
    let domain = team.restrict(Level::Write).await;
    let old = team.sync.rid_at("Plan.md").expect("mapped");
    team.settle().await;

    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.sync.round(&mut proxied, 0).await.expect("a round");

    let moved = team.sync.rid_at("Pay/Plan.md").expect("the new object");
    assert_ne!(moved, old, "a move across domains gets a new rid");
    assert_eq!(team.sync.object_domain(&moved), Some(domain));
    assert_eq!(team.sync.moved_in().len(), 1, "the app warns about the log");
    assert_eq!(team.sync.status().pending, 0);

    let pushes: Vec<Vec<RecordRef>> = proxy
        .requests()
        .iter()
        .filter(|r| r.method == "POST" && r.path.ends_with("/ops"))
        .map(|r| PushRequest::from_bytes(&r.body).expect("a push").records.0)
        .collect();
    let domains_in = |records: &Vec<RecordRef>| {
        records
            .iter()
            .filter_map(|r| match r {
                RecordRef::Operation(op) => Some(op.body.domain),
                _ => None,
            })
            .collect::<std::collections::BTreeSet<_>>()
    };
    let pair = pushes
        .iter()
        .find(|records| domains_in(records).len() == 2)
        .expect("one push spans the two domains");
    assert_eq!(pair.len(), 2);

    team.settle().await;
    assert_eq!(
        team.grantee_folder
            .files()
            .get("Pay/Plan.md")
            .map(Vec::as_slice),
        Some(&b"# Plan\n"[..]),
        "a reader of both keeps one file"
    );
    assert!(!team.grantee_folder.files().contains_key("Plan.md"));
    assert!(
        !team.outsider_folder.files().contains_key("Plan.md"),
        "a device that can't read the target applies the delete at once"
    );
    let granted = team.grantee_sync.rid_at("Pay/Plan.md").expect("mapped");
    assert_eq!(granted, moved);
    assert_eq!(team.grantee_sync.status().conflicts, 0);

    // The warning outlasts a restart until you dismiss it.
    drop(team.sync);
    let reopened = WorkspaceSync::open(
        team.folder.engine.clone(),
        team.owner.credentials.clone(),
        team.owner.secrets(),
        &team.folder.registry,
    )
    .expect("the journal opens");
    assert_eq!(reopened.moved_in().len(), 1);
}

/// A move into a restricted folder. With `lost`, the server took its two
/// records and its answer never arrived, and with `quit` the app then quit.
async fn move_into_pay(lost: bool, quit: bool) {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = team(&server).await;
    let mut proxied = team.owner.connect_through(&proxy.base).await;
    team.restrict(Level::Write).await;
    team.settle().await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    if lost {
        proxy.lose(Box::new(|_, path| path.ends_with("/ops")));
    }
    let round = team.sync.round(&mut proxied, 0).await;
    assert_eq!(round.is_err(), lost, "{round:?}");
    proxy.honest();
    let moved = team.sync.rid_at("Pay/Plan.md").expect("the new object");
    if quit {
        team.sync.lose_saves();
        team.sync = WorkspaceSync::open(
            team.folder.engine.clone(),
            team.owner.credentials.clone(),
            team.owner.secrets(),
            &team.folder.registry,
        )
        .expect("the journal opens");
    }

    team.settle().await;
    team.folder.write("Pay/After.md", b"after\n");
    team.folder.write("After.md", b"after\n");
    team.settle().await;

    assert_eq!(team.sync.status().pending, 0, "nothing stays behind");
    assert_eq!(team.sync.status().conflicts, 0);
    assert_eq!(team.sync.rid_at("Pay/Plan.md"), Some(moved), "one move");
    let files = team.folder.files();
    assert_eq!(files["Pay/Plan.md"], b"# Plan\n");
    assert!(!files.contains_key("Plan.md"));
    assert_eq!(team.grantee_folder.files(), files);
    assert!(!team.outsider_folder.files().contains_key("Pay/Plan.md"));
    assert!(team.outsider_folder.files().contains_key("After.md"));
}

#[tokio::test]
async fn a_move_into_a_restricted_folder_leaves_no_copy_behind() {
    move_into_pay(false, false).await;
}

#[tokio::test]
async fn a_move_the_server_took_without_an_answer_counts_once() {
    move_into_pay(true, false).await;
}

#[tokio::test]
async fn a_move_the_server_took_before_a_quit_counts_once() {
    move_into_pay(true, true).await;
}

#[tokio::test]
async fn a_file_leaving_a_restricted_folder_waits_for_review_with_the_count() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Write).await;
    team.folder.write("Pay/Salaries.md", b"secret\n");
    team.settle().await;
    let rid = team.sync.rid_at("Pay/Salaries.md").expect("mapped");
    assert_eq!(team.sync.object_domain(&rid), Some(domain));

    rename(&team.folder, "Pay/Salaries.md", "Salaries.md");
    team.settle().await;
    let reviews = team.sync.moves_for_review().to_vec();
    assert_eq!(reviews.len(), 1, "it waits");
    assert_eq!(reviews[0].people, 1, "the member outside the folder");
    assert_eq!(reviews[0].target, None);
    assert!(
        team.sync
            .status()
            .skipped
            .iter()
            .any(|s| s.path == "Salaries.md" && s.why == SkipWhy::CrossesRoot)
    );
    assert!(
        !team.outsider_folder.files().contains_key("Salaries.md"),
        "nothing reached the wider audience"
    );

    team.sync.confirm_move_as_asked(reviews[0].rid);
    team.settle().await;
    assert!(team.sync.moves_for_review().is_empty());
    assert_eq!(
        team.outsider_folder
            .files()
            .get("Salaries.md")
            .map(Vec::as_slice),
        Some(&b"secret\n"[..])
    );
    assert_eq!(
        team.grantee_folder
            .files()
            .get("Salaries.md")
            .map(Vec::as_slice),
        Some(&b"secret\n"[..]),
        "a reader of both applied the deferred delete after the create"
    );
    assert!(!team.grantee_folder.files().contains_key("Pay/Salaries.md"));
    assert_eq!(team.grantee_sync.status().conflicts, 0);
}

/// The file leaves right after sync wrote someone's edit into it, before
/// the journal recorded that. It asks all the same.
#[tokio::test]
async fn a_file_leaving_a_restricted_folder_as_sync_writes_it_waits_for_review() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Salaries.md", b"secret\n");
    team.settle().await;
    team.grantee_folder
        .write("Pay/Salaries.md", b"secret, edited\n");
    team.grantee_sync
        .round(&mut team.grantee.service, 0)
        .await
        .expect("the edit goes out");
    let (from, to) = (
        team.folder.path("Pay/Salaries.md"),
        team.folder.path("Salaries.md"),
    );
    WorkspaceSync::after_next_write(move || std::fs::rename(from, to).expect("a move"));
    let _ = team.sync.round(&mut team.owner.service, 0).await;
    assert!(team.folder.files().contains_key("Salaries.md"), "it moved");
    team.settle().await;
    assert_eq!(team.sync.moves_for_review().len(), 1, "it waits");
    let outside = team.outsider_folder.files();
    assert!(!outside.contains_key("Salaries.md"), "nothing left");
    let inside = team.grantee_folder.files();
    assert_eq!(inside["Pay/Salaries.md"], b"secret, edited\n");
}

/// The other way: the note goes into the folder at that moment. The person
/// outside keeps their own edit, which the move didn't see, and it asks.
#[tokio::test]
async fn a_file_entering_a_restricted_folder_as_sync_writes_it_belongs_there() {
    for during in [false, true] {
        let server = Server::start().await;
        let mut team = team(&server).await;
        let domain = team.restrict(Level::Write).await;
        team.outsider_folder.write("Plan.md", b"# Plan, edited\n");
        team.outsider_sync
            .round(&mut team.outsider.service, 0)
            .await
            .expect("the edit goes out");
        std::fs::create_dir_all(team.folder.path("Pay")).unwrap();
        let (from, to) = (team.folder.path("Plan.md"), team.folder.path("Pay/Plan.md"));
        let enter = move || std::fs::rename(from, to).expect("a move");
        if during {
            WorkspaceSync::after_next_write(enter);
            let _ = team.sync.round(&mut team.owner.service, 0).await;
        } else {
            let round = team.sync.round(&mut team.owner.service, 0).await;
            round.expect("a round");
            enter();
        }
        assert!(team.folder.files().contains_key("Pay/Plan.md"), "it moved");
        team.settle().await;
        let rid = team.sync.rid_at("Pay/Plan.md").expect("mapped");
        assert_eq!(team.sync.object_domain(&rid), Some(domain));
        let inside = team.grantee_folder.files();
        assert_eq!(inside["Pay/Plan.md"], b"# Plan, edited\n");
        let outside = team.outsider_folder.files();
        assert!(!outside.contains_key("Pay/Plan.md"));
        let theirs: Option<&[u8]> = during.then_some(b"# Plan, edited\n");
        assert_eq!(outside.get("Plan.md").map(Vec::as_slice), theirs);
        assert_eq!(team.sync.status().conflicts, usize::from(during));
    }
}

#[tokio::test]
async fn a_moved_attachment_gets_a_new_blob() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.restrict(Level::Write).await;
    let bytes = vec![7; 400_000];
    team.folder.write("Scan.png", &bytes);
    team.settle().await;
    let blobs = server.blob_files().len();
    assert_eq!(team.grantee_folder.files().get("Scan.png"), Some(&bytes));

    rename(&team.folder, "Scan.png", "Pay/Scan.png");
    team.settle().await;
    assert_eq!(
        team.grantee_folder.files().get("Pay/Scan.png"),
        Some(&bytes)
    );
    assert!(
        server.blob_files().len() > blobs,
        "the move uploaded a new blob"
    );
}

#[tokio::test]
async fn restricting_a_folder_moves_what_it_holds_and_each_file_stays_at_its_path() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.folder.write("Pay/One.md", b"one\n");
    team.folder.write("Pay/Two.md", b"two\n");
    team.settle().await;
    let old = team.sync.rid_at("Pay/One.md").expect("mapped");

    let account = team.grantee_account();
    let domain = team
        .sync
        .restrict_folder(
            &mut team.owner.service,
            "Pay",
            &[Access {
                account,
                level: Level::Write,
            }],
        )
        .await
        .expect("restricted");
    assert_eq!(
        team.folder.files().get("Pay/One.md").map(Vec::as_slice),
        Some(&b"one\n"[..])
    );

    // The grantee reads the new root before any move lands, and the file
    // stays at its path rather than going under ` (shared)`.
    for _ in 0..3 {
        team.grantee_sync
            .round(&mut team.grantee.service, 0)
            .await
            .expect("a round");
    }
    assert_eq!(team.grantee_sync.domain_roots().len(), 1);
    assert!(team.grantee_folder.files().contains_key("Pay/One.md"));
    assert!(
        !team
            .grantee_folder
            .files()
            .contains_key("Pay (shared)/One.md")
    );

    team.settle().await;
    let moved = team.sync.rid_at("Pay/One.md").expect("mapped");
    assert_ne!(moved, old);
    assert_eq!(team.sync.object_domain(&moved), Some(domain));
    let files = team.grantee_folder.files();
    assert!(files.contains_key("Pay/One.md") && files.contains_key("Pay/Two.md"));
    assert!(!files.keys().any(|p| p.contains("(shared)")));
    assert!(
        !team
            .outsider_folder
            .files()
            .keys()
            .any(|p| p.starts_with("Pay")),
        "outside the domain the files left"
    );
}

#[tokio::test]
async fn a_grantees_edit_waits_until_the_move_lands() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.folder.write("Pay/One.md", b"one\n");
    team.settle().await;
    let account = team.grantee_account();
    team.sync
        .restrict_folder(
            &mut team.owner.service,
            "Pay",
            &[Access {
                account,
                level: Level::Write,
            }],
        )
        .await
        .expect("restricted");
    // The grantee sees the root, and edits before the moves land.
    for _ in 0..3 {
        team.grantee_sync
            .round(&mut team.grantee.service, 0)
            .await
            .expect("a round");
    }
    assert_eq!(team.grantee_sync.domain_roots().len(), 1);
    team.grantee_folder.write("Pay/One.md", b"edited\n");
    team.grantee_sync
        .round(&mut team.grantee.service, 0)
        .await
        .expect("a round");
    assert_eq!(
        team.grantee_sync.status().pending,
        0,
        "the edit uploads nothing"
    );
    assert!(
        team.grantee_sync
            .status()
            .skipped
            .iter()
            .any(|s| s.why == SkipWhy::CrossesRoot)
    );
    team.settle().await;
    assert_eq!(
        team.folder.files().get("Pay/One.md").map(Vec::as_slice),
        Some(&b"edited\n"[..]),
        "once the move landed, the edit went to the file's domain"
    );
    assert_eq!(team.sync.status().unreadable, 0);
    assert_eq!(team.sync.status().conflicts, 0);
}

#[tokio::test]
async fn any_managers_device_finishes_moves_the_creating_device_left() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.folder.write("Pay/One.md", b"one\n");
    team.settle().await;
    // The creating device stops after the marker: the moves never leave.
    let account = team.grantee_account();
    let domain = team
        .sync
        .restrict_folder(
            &mut team.owner.service,
            "Pay",
            &[Access {
                account,
                level: Level::Manage,
            }],
        )
        .await
        .expect("restricted");
    team.grantee_sync.set_move_wait(Duration::ZERO);
    for _ in 0..3 {
        team.grantee_sync
            .round(&mut team.grantee.service, 0)
            .await
            .expect("a round");
    }
    let moved = team.grantee_sync.rid_at("Pay/One.md").expect("mapped");
    assert_eq!(team.grantee_sync.object_domain(&moved), Some(domain));
    for _ in 0..3 {
        team.outsider_sync
            .round(&mut team.outsider.service, 0)
            .await
            .expect("a round");
    }
    assert!(!team.outsider_folder.files().contains_key("Pay/One.md"));
}

#[tokio::test]
async fn taking_a_member_off_rotates_and_a_grant_sets_a_floor() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Write).await;
    team.folder.write("Pay/Early.md", b"early\n");
    team.settle().await;
    assert!(team.grantee_folder.files().contains_key("Pay/Early.md"));

    // A grant reaches the outsider's device, with what's live at its floor.
    let own = team.owner.credentials.account;
    let access = |entries: &[(Id, Level)]| -> Vec<Access> {
        entries
            .iter()
            .map(|(account, level)| Access {
                account: *account,
                level: *level,
            })
            .collect()
    };
    let (ben, cy) = (team.grantee_account(), team.outsider_account());
    team.sync
        .set_access(
            &mut team.owner.service,
            domain,
            &access(&[(own, Level::Manage), (ben, Level::Write), (cy, Level::Read)]),
        )
        .await
        .expect("the grant commits");
    team.settle().await;
    assert!(team.outsider_folder.files().contains_key("Pay/Early.md"));

    // Taking the grantee off: the folder's key rotates, so later records
    // never reach it.
    team.sync
        .set_access(
            &mut team.owner.service,
            domain,
            &access(&[(own, Level::Manage), (cy, Level::Read)]),
        )
        .await
        .expect("the removal commits");
    team.folder.write("Pay/Later.md", b"later\n");
    team.settle().await;
    assert!(team.outsider_folder.files().contains_key("Pay/Later.md"));
    let files = team.grantee_folder.files();
    assert!(
        files.contains_key("Pay/Early.md"),
        "what the member has stays with it"
    );
    assert!(!files.contains_key("Pay/Later.md"));
    assert!(team.grantee_folder.path(&format!("Pay/{MARKER}")).exists());
    assert!(
        team.grantee_sync.status().held_roots > 0,
        "its new files in the folder wait"
    );
    team.grantee_folder.write("Pay/Mine.md", b"mine\n");
    team.settle().await;
    assert!(!team.folder.files().contains_key("Pay/Mine.md"));
    assert!(!team.outsider_folder.files().contains_key("Pay/Mine.md"));
}

#[tokio::test]
async fn a_remover_who_cant_read_the_folder_leaves_the_rotation_to_a_grantee() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    // The grantee creates nothing here: the owner hands the folder over,
    // then only removes entries as a workspace owner.
    let domain = team.restrict(Level::Manage).await;
    let ben = team.grantee_account();
    let cy = team.outsider_account();
    team.sync
        .hand_off_domain(&mut team.owner.service, domain, ben)
        .await
        .expect("handed off");
    team.settle().await;
    team.grantee_sync
        .set_access(
            &mut team.grantee.service,
            domain,
            &[
                Access {
                    account: ben,
                    level: Level::Manage,
                },
                Access {
                    account: cy,
                    level: Level::Write,
                },
            ],
        )
        .await
        .expect("the grant commits");
    team.settle().await;
    // The owner doesn't read the domain any more and only removes.
    team.sync
        .set_access(
            &mut team.owner.service,
            domain,
            &[Access {
                account: ben,
                level: Level::Manage,
            }],
        )
        .await
        .expect("an owner removes an entry");
    // Until a key holder rotates, the domain takes no record.
    team.grantee_folder.write("Pay/After.md", b"after\n");
    team.settle().await;
    assert!(
        team.grantee_sync.rid_at("Pay/After.md").is_some(),
        "the grantee rotated and wrote"
    );
    assert_eq!(team.grantee_sync.status().pending, 0);
    assert!(!team.outsider_folder.files().contains_key("Pay/After.md"));
    assert!(!team.folder.files().contains_key("Pay/After.md"));
}

#[tokio::test]
async fn a_hand_off_goes_in_two_changes() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Read).await;
    let before = team.sync.policy_revision();
    let ben = team.grantee_account();
    team.sync
        .hand_off_domain(&mut team.owner.service, domain, ben)
        .await
        .expect("handed off");
    assert_eq!(team.sync.policy_revision(), before + 2);
    team.settle().await;
    team.grantee_folder.write("Pay/New.md", b"new\n");
    team.settle().await;
    assert_eq!(team.grantee_sync.status().pending, 0);
    assert!(team.grantee_sync.rid_at("Pay/New.md").is_some());
    assert!(!team.folder.files().contains_key("Pay/New.md"));
}

/// A pair that loses a half comes undone: the file stays, nothing of the
/// move reaches the server, and the next round moves it whole.
#[tokio::test]
async fn a_pair_that_loses_a_half_comes_undone_and_tries_again() {
    use sync_protocol::codec::{Bytes, Encode, Text};
    use sync_protocol::messages::{ErrorBody, PushFailureDetail};

    let (server, proxy) = Proxy::in_front().await;
    let mut team = team(&server).await;
    let mut proxied = team.owner.connect_through(&proxy.base).await;
    let domain = team.restrict(Level::Write).await;
    let old = team.sync.rid_at("Plan.md").expect("mapped");
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    let once = std::sync::atomic::AtomicBool::new(false);
    proxy.forge(Box::new(move |method, path| {
        if method != "POST" || !path.ends_with("/ops") {
            return None;
        }
        if once.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return None;
        }
        let code = "forbidden";
        let detail = PushFailureDetail {
            record_index: 1,
            code: Text(code.to_owned()),
            record_detail: None,
        };
        let body = ErrorBody {
            code: Text(code.to_owned()),
            message: Text("refused".to_owned()),
            retry_after_seconds: None,
            detail: Some(Bytes(detail.to_bytes())),
        };
        Some((403, body.to_bytes()))
    }));
    for _ in 0..3 {
        team.sync.round(&mut proxied, 0).await.expect("a round");
    }
    proxy.honest();
    assert!(team.folder.files().contains_key("Pay/Plan.md"));
    let moved = team.sync.rid_at("Pay/Plan.md").expect("the new object");
    assert_ne!(moved, old);
    assert_eq!(team.sync.object_domain(&moved), Some(domain));
    assert_eq!(team.sync.status().pending, 0);

    team.settle().await;
    assert_eq!(team.grantee_sync.rid_at("Pay/Plan.md"), Some(moved));
    assert_eq!(team.grantee_sync.status().conflicts, 0);
    assert!(!team.grantee_folder.files().contains_key("Plan.md"));
    assert!(!team.outsider_folder.files().contains_key("Plan.md"));
}

/// A pair refused on a device that didn't write the file comes undone onto
/// the state it started from, so its second try covers that state, which
/// keeps the delete a state operation every reader can apply (§9, §13).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_undone_pair_covers_the_source_when_it_goes_again() {
    let (server, proxy) = Proxy::in_front().await;
    let mut team = team(&server).await;
    let mut proxied = team.grantee.connect_through(&proxy.base).await;
    let domain = team.restrict(Level::Write).await;
    rename(&team.grantee_folder, "Plan.md", "Pay/Plan.md");
    refuse_ops(&proxy, "forbidden", 1);
    for _ in 0..3 {
        team.grantee_sync
            .round(&mut proxied, 0)
            .await
            .expect("a round");
    }
    proxy.honest();
    assert_eq!(team.grantee_sync.status().pending, 0);
    let moved = team.grantee_sync.rid_at("Pay/Plan.md").expect("mapped");
    assert_eq!(team.grantee_sync.object_domain(&moved), Some(domain));

    team.settle().await;
    assert!(!team.outsider_folder.files().contains_key("Plan.md"));
    assert!(!team.folder.files().contains_key("Plan.md"));
    assert_eq!(team.folder.files()["Pay/Plan.md"], b"# Plan\n");
    assert_eq!(team.outsider_sync.status().unreadable, 0);
    assert_eq!(team.sync.status().unreadable, 0);
}

/// Refuses the next push with `code` for the record at `index`.
fn refuse_ops(proxy: &Proxy, code: &'static str, index: u16) {
    use sync_protocol::codec::{Bytes, Encode, Text};
    use sync_protocol::messages::{ErrorBody, PushFailureDetail};

    let once = std::sync::atomic::AtomicBool::new(false);
    proxy.forge(Box::new(move |method, path| {
        if method != "POST"
            || !path.ends_with("/ops")
            || once.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            return None;
        }
        let detail = PushFailureDetail {
            record_index: index.into(),
            code: Text(code.to_owned()),
            record_detail: None,
        };
        let body = ErrorBody {
            code: Text(code.to_owned()),
            message: Text("refused".to_owned()),
            retry_after_seconds: None,
            detail: Some(Bytes(detail.to_bytes())),
        };
        Some((403, body.to_bytes()))
    }));
}

/// A moved attachment that gets `quota_exceeded` at its upload undoes the
/// whole pair: the source's delete never goes alone or blocks its outbox,
/// and the move goes out with its `origin` once space frees up (§9, §20).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_move_over_quota_comes_undone_and_goes_once_space_frees_up() {
    let retention = sync_store::Retention {
        quota_bytes: Some(1024 * 1024),
        ..sync_store::Retention::default()
    };
    let server = Server::start_with_retention(1_000_000, retention).await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Write).await;
    let photo: Vec<u8> = (0..500_000u32).map(|i| (i % 251) as u8).collect();
    let filler: Vec<u8> = (0..300_000u32).map(|i| (i % 241) as u8).collect();
    team.folder.write("Photo.bin", &photo);
    team.folder.write("Filler.bin", &filler);
    team.settle().await;
    let old = team.sync.rid_at("Photo.bin").expect("mapped");

    rename(&team.folder, "Photo.bin", "Pay/Photo.bin");
    team.folder.write("Behind.md", b"# Behind it\n");
    team.sync
        .round(&mut team.owner.service, 0)
        .await
        .expect("a refused upload doesn't fail the round");
    assert_eq!(team.sync.status().waiting_for_space, 1);
    assert_eq!(team.sync.rid_at("Pay/Photo.bin"), Some(old), "undone");
    team.outsider_sync
        .round(&mut team.outsider.service, 0)
        .await
        .expect("a round");
    assert!(
        team.outsider_folder.files().contains_key("Behind.md"),
        "the record behind the pair went out"
    );
    assert!(team.outsider_folder.files().contains_key("Photo.bin"));

    std::fs::remove_file(team.folder.path("Filler.bin")).expect("removed");
    for _ in 0..3 {
        team.settle().await;
        server.store.maintain().await.expect("a pass");
    }
    assert_eq!(team.sync.status().waiting_for_space, 0);
    let moved = team.sync.rid_at("Pay/Photo.bin").expect("mapped");
    assert_ne!(moved, old);
    assert_eq!(team.sync.object_domain(&moved), Some(domain));
    assert!(team.grantee_folder.files()["Pay/Photo.bin"] == photo);
    assert!(!team.outsider_folder.files().contains_key("Photo.bin"));
    assert_eq!(team.outsider_sync.status().conflicts, 0);
}

/// A device that can name no cover for an object the log knows signs
/// nothing: a state with no cover on a known `rid` would count as a patch
/// nobody can read, so its file waits for you (§13, §14).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_object_with_no_cover_to_name_waits_for_you() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.restrict(Level::Write).await;
    let note = |text: &str| {
        let id = "note_01hzy3v7q2w4k8m6n0p5r9s1t3";
        format!("---\nid: {id}\ntype: note\n---\n{text}\n").into_bytes()
    };
    team.folder.write("Rates.md", &note("# Rates"));
    team.settle().await;
    team.folder.write("Rates.md", &note("# Ana's rates"));
    rename(&team.folder, "Rates.md", "Pay/Rates.md");
    team.sync
        .round(&mut team.owner.service, 0)
        .await
        .expect("a round");
    // The grantee edits the file before it pulls the move, which brings
    // other bytes, so the new object takes the file with no state of its
    // own.
    let edited = note("# Ben's rates");
    team.grantee_folder.write("Rates.md", &edited);
    team.grantee_sync
        .pull(&mut team.grantee.service, 0)
        .await
        .expect("pulled");
    let moved = team.grantee_sync.rid_at("Rates.md").expect("mapped");
    team.grantee_sync.capture().expect("captured");
    team.grantee_sync.confirm_move_as_asked(moved);
    team.grantee_sync.capture().expect("captured");
    assert_eq!(team.grantee_sync.status().pending, 0, "it signed nothing");
    assert_eq!(team.grantee_sync.status().held, 1);
    assert_eq!(team.grantee_folder.files()["Rates.md"], edited);
}

/// A member taken off and granted again holds old keys and a cursor below
/// its new floor on the same device: it reads what's live at the floor,
/// its hold ends, and it writes again.
#[tokio::test]
async fn a_member_taken_off_and_granted_again_converges_on_the_same_device() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Write).await;
    team.folder.write("Pay/Early.md", b"early\n");
    team.settle().await;
    let own = team.owner.credentials.account;
    let ben = team.grantee_account();
    let list = |ben_level: Option<Level>| {
        let mut list = vec![Access {
            account: own,
            level: Level::Manage,
        }];
        list.extend(ben_level.map(|level| Access {
            account: ben,
            level,
        }));
        list
    };
    team.sync
        .set_access(&mut team.owner.service, domain, &list(None))
        .await
        .expect("taken off");
    team.folder.write("Pay/Away.md", b"away\n");
    team.settle().await;
    assert!(!team.grantee_folder.files().contains_key("Pay/Away.md"));

    team.sync
        .set_access(&mut team.owner.service, domain, &list(Some(Level::Write)))
        .await
        .expect("granted again");
    team.folder.write("Pay/Back.md", b"back\n");
    team.settle().await;
    team.settle().await;
    let files = team.grantee_folder.files();
    assert!(files.contains_key("Pay/Early.md"));
    assert!(files.contains_key("Pay/Away.md"), "live at the new floor");
    assert!(files.contains_key("Pay/Back.md"));
    assert_eq!(team.grantee_sync.status().held_roots, 0);
    assert_eq!(team.grantee_sync.status().conflicts, 0);

    team.grantee_folder.write("Pay/Reply.md", b"reply\n");
    team.settle().await;
    assert!(team.folder.files().contains_key("Pay/Reply.md"));
}

#[tokio::test]
async fn deleting_a_domain_keeps_the_files_and_holds_them_for_review() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Write).await;
    team.folder.write("Pay/Salaries.md", b"secret\n");
    team.settle().await;
    team.sync
        .delete_domain(&mut team.owner.service, domain)
        .await
        .expect("deleted");
    team.settle().await;
    for (folder, sync) in [
        (&team.folder, &team.sync),
        (&team.grantee_folder, &team.grantee_sync),
    ] {
        assert!(folder.files().contains_key("Pay/Salaries.md"));
        assert_eq!(sync.status().held_roots, 1);
        let held = sync.held_files();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].people, 1, "only the outsider would newly read it");
    }
    assert!(!team.outsider_folder.files().contains_key("Pay/Salaries.md"));

    // New files under it wait too, and nothing reaches a wider domain
    // until you confirm.
    team.folder.write("Pay/New.md", b"new\n");
    team.settle().await;
    assert!(!team.outsider_folder.files().contains_key("Pay/New.md"));

    let people = team.sync.held_files()[0].readers.clone();
    team.sync.confirm_held("Pay", &people).expect("confirmed");
    team.settle().await;
    assert!(team.outsider_folder.files().contains_key("Pay/Salaries.md"));
    assert_eq!(team.sync.status().held_roots, 0);
    assert!(!team.folder.path(&format!("Pay/{MARKER}")).exists());

    let refused = team
        .sync
        .delete_domain(&mut team.owner.service, domain)
        .await;
    assert!(matches!(refused, Err(SyncError::Check(_))));
}

/// The owner restricts `Secret` to themselves. Returns what an AI run that
/// read it took in.
async fn a_run_reads_a_secret(team: &mut Team) -> Vec<local_core::Source> {
    team.folder.write("Secret/Key.md", b"key\n");
    team.settle().await;
    team.sync
        .restrict_folder(&mut team.owner.service, "Secret", &[])
        .await
        .expect("restricted");
    team.settle().await;
    let sources = team.folder.engine.sources_of("Secret/Key.md");
    assert_eq!(sources.len(), 1);
    sources
}

/// An AI run that read `sources` writes in the owner's file at `path`.
fn a_run_writes(team: &Team, path: &str, sources: &[local_core::Source]) {
    let marked = team.folder.engine.keep_file_here(path, sources);
    marked.expect("marked");
    team.folder.write(path, b"a run read the key\n");
}

/// A folder waits for your answer, and an AI run writes what it read
/// elsewhere in one of its files. The number of people for the folder leaves
/// that text out, so your yes does too, and the file asks by itself.
#[tokio::test]
async fn a_yes_for_a_folder_leaves_out_a_file_a_run_wrote_in() {
    for deleted in [true, false] {
        let server = Server::start().await;
        let mut team = team(&server).await;
        let sources = a_run_reads_a_secret(&mut team).await;
        let domain = team.restrict(Level::Write).await;
        team.folder.write("Pay/Plain.md", b"plain\n");
        team.folder.write("Pay/Run.md", b"before\n");
        team.settle().await;
        if deleted {
            team.sync
                .delete_domain(&mut team.owner.service, domain)
                .await
                .expect("deleted");
        } else {
            // A device of the grantee deletes the marker, and the owner can
            // still write to the folder.
            let mut roots = team.sync.domain_roots().iter();
            let root = roots.find(|root| root.domain == domain).expect("a root");
            let marker = root.rid;
            team.grantee_sync.sign_delete_of(marker).expect("signed");
        }
        team.settle().await;
        assert_eq!(team.sync.status().held_roots, 1, "deleted {deleted}");
        team.folder.write("Pay/Plain.md", b"plain, edited\n");
        a_run_writes(&team, "Pay/Run.md", &sources);
        let held = team.sync.held_files();
        assert!(held.iter().all(|file| file.people == 1), "the outsider");

        let people = held[0].readers.clone();
        team.sync.confirm_held("Pay", &people).expect("confirmed");
        team.settle().await;
        let read = |team: &Team, path: &str| team.outsider_folder.files().get(path).cloned();
        let plain = read(&team, "Pay/Plain.md").expect("you said yes");
        assert_eq!(plain, b"plain, edited\n", "deleted {deleted}");
        assert_eq!(read(&team, "Pay/Run.md"), None, "deleted {deleted}");
        if deleted {
            // Sync knows it as a new file by now.
            let asks = team.sync.held();
            assert_eq!(asks.len(), 1, "it asks by itself");
            let yes = team.sync.resolve_held(asks[0].0, HeldChoice::KeepMine);
            yes.expect("yes");
        } else {
            let asks = team.sync.moves_for_review().to_vec();
            assert_eq!(asks.len(), 1, "it asks by itself");
            assert_eq!(asks[0].people, 2, "the grantee can't read the key either");
            team.sync.confirm_move_as_asked(asks[0].rid);
        }
        team.settle().await;
        let run = read(&team, "Pay/Run.md").expect("you said yes");
        assert_eq!(run, b"a run read the key\n");
    }
}

/// The version you didn't keep in a restricted folder comes back after the
/// folder got another name, so its old place is where everyone reads.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_restored_version_of_a_restricted_file_asks() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.restrict(Level::Write).await;
    let note = |text: &str| {
        let id = "note_01hzy3v7q2w4k8m6n0p5r9s1t3";
        format!("---\nid: {id}\ntype: note\n---\n{text}\n").into_bytes()
    };
    team.folder.write("Pay/Deal.md", &note("# Deal"));
    team.settle().await;
    team.folder.write("Pay/Deal.md", &note("# Ana's deal"));
    team.grantee_folder
        .write("Pay/Deal.md", &note("# Ben's deal"));
    team.sync
        .round(&mut team.owner.service, 0)
        .await
        .expect("a round");
    team.settle().await;
    assert_eq!(team.grantee_sync.status().conflicts, 1);
    drop(team.grantee_sync);
    let mut sync = WorkspaceSync::rebuild(
        &mut team.grantee.service,
        team.grantee_folder.engine.clone(),
        &mut team.grantee_folder.registry,
    )
    .await
    .expect("rebuilt");
    let kept = sync.archived().iter();
    let at = kept
        .enumerate()
        .find(|(_, kept)| kept.path == "Pay/Deal.md");
    let at = at.expect("the other version").0;
    rename(&team.grantee_folder, "Pay", "Deals");
    sync.set_rotation_wait(Duration::ZERO);
    team.grantee_sync = sync;
    team.settle().await;
    team.grantee_sync
        .resolve_archived(at, true)
        .expect("restored");
    team.settle().await;
    team.settle().await;
    let reads = |team: &Team| {
        let files = team.outsider_folder.files();
        let mut files = files.values();
        files.any(|bytes| String::from_utf8_lossy(bytes).contains("deal"))
    };
    assert!(!reads(&team), "unasked");
    let held = team.grantee_sync.held();
    let brought = held.iter().filter(|(_, path)| path.starts_with("Pay/"));
    let brought: Vec<_> = brought.collect();
    assert_eq!(brought.len(), 1, "it asks: {held:?}");
    let yes = team
        .grantee_sync
        .resolve_held(brought[0].0, HeldChoice::KeepMine);
    yes.expect("yes");
    team.settle().await;
    assert!(reads(&team), "you said yes");
}

/// You rename a restricted folder offline, and others write meanwhile. What
/// arrives before your rename goes out still names the old folder, and that
/// puts no file of yours outside it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_restricted_folder_renamed_offline_asks_nothing() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Deal.md", b"# Deal\n");
    team.settle().await;
    rename(&team.grantee_folder, "Pay", "Deals");
    team.grantee_sync.capture().expect("signed");
    team.grantee_folder
        .write("Deals/Deal.md", b"# Ben's deal\n");
    team.grantee_sync.capture().expect("signed");
    team.folder.write("Pay/Costs.md", b"# Costs of the deal\n");
    team.folder.write("Plan.md", b"# Ana's plan\n");
    for _ in 0..2 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
    for round in 0..4 {
        team.grantee_sync
            .round(&mut team.grantee.service, 0)
            .await
            .expect("a round");
        assert_eq!(team.grantee_sync.held(), [], "round {round}");
        assert_eq!(team.grantee_sync.status().held_roots, 0, "round {round}");
        assert_eq!(team.grantee_sync.domain_roots()[0].folder, "Deals");
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
    team.settle().await;
    let mine = team.folder.files().get("Deals/Deal.md").cloned();
    assert_eq!(mine.as_deref(), Some(&b"# Ben's deal\n"[..]));
    let outside = team.outsider_folder.files();
    assert!(!outside.keys().any(|path| path.ends_with("Deal.md")));
    assert!(!outside.keys().any(|path| path.ends_with("Costs.md")));
}

/// Two people rename the same restricted folder at once. Neither name wins
/// by itself, and nothing in it reaches anyone else.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_restricted_folder_two_people_rename_stays_with_its_readers() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Deal.md", b"# Deal\n");
    team.settle().await;
    rename(&team.grantee_folder, "Pay", "Deals");
    team.grantee_folder
        .write("Deals/Deal.md", b"# Ben's deal\n");
    team.grantee_sync.capture().expect("signed");
    rename(&team.folder, "Pay", "Wages");
    team.folder
        .write("Wages/Costs.md", b"# Costs of the deal\n");
    team.settle().await;
    team.settle().await;
    let outside = team.outsider_folder.files();
    let deal = |bytes: &Vec<u8>| String::from_utf8_lossy(bytes).contains("deal");
    assert!(!outside.values().any(deal), "{:?}", outside.keys());
    let ben = team.grantee_folder.files();
    assert!(ben.values().any(|bytes| bytes == b"# Ben's deal\n"));
}

/// You kept the restricted file as you had edited it since, so the version
/// that waited is listed apart. It still belongs to its folder, also after
/// the folder got another name.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_restricted_version_set_aside_asks_when_you_restore_it() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Deal.md", b"# Deal\n");
    team.settle().await;
    drop(team.grantee_sync);
    crate::sync_rebuild::lose_journal(&team.grantee_folder, team.grantee.id());
    team.grantee_folder.write("Pay/Deal.md", b"# Ben's deal\n");
    team.grantee_folder.reopen();
    let mut sync = WorkspaceSync::rebuild(
        &mut team.grantee.service,
        team.grantee_folder.engine.clone(),
        &mut team.grantee_folder.registry,
    )
    .await
    .expect("rebuilt");
    sync.round(&mut team.grantee.service, 0)
        .await
        .expect("a round");
    let held = sync.held();
    let waits = held.iter().find(|(_, path)| path == "Pay/Deal.md");
    let rid = waits.expect("the file is held").0;
    team.grantee_folder.write("Pay/Deal.md", b"# Mine\n");
    sync.resolve_held(rid, HeldChoice::KeepMine)
        .expect("you choose");
    assert_eq!(sync.archived().len(), 1);
    rename(&team.grantee_folder, "Pay", "Deals");
    sync.set_rotation_wait(Duration::ZERO);
    team.grantee_sync = sync;
    team.settle().await;
    team.grantee_sync
        .resolve_archived(0, true)
        .expect("restored");
    team.settle().await;
    team.settle().await;
    let files = team.outsider_folder.files();
    let mut files = files.values();
    let reads = files.any(|bytes| String::from_utf8_lossy(bytes).contains("Ben's deal"));
    assert!(!reads, "unasked");
    let held = team.grantee_sync.held();
    assert!(
        held.iter().any(|(_, path)| path.starts_with("Pay/")),
        "it asks: {held:?}"
    );
}

/// The workspace's folder goes away before you keep your version of a held
/// file. Nothing takes the folder's place, and the version that waited is
/// still there once it's back.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[cfg(not(windows))]
async fn a_version_that_waits_stays_while_the_workspaces_folder_is_away() {
    use crate::sync_folder_gone::{bring_back, nothing_at, take_away};
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.folder.write("Deal.md", b"# Deal\n");
    team.settle().await;
    drop(team.grantee_sync);
    crate::sync_rebuild::lose_journal(&team.grantee_folder, team.grantee.id());
    team.grantee_folder.write("Deal.md", b"# Ben's deal\n");
    team.grantee_folder.reopen();
    let mut sync = WorkspaceSync::rebuild(
        &mut team.grantee.service,
        team.grantee_folder.engine.clone(),
        &mut team.grantee_folder.registry,
    )
    .await
    .expect("rebuilt");
    sync.round(&mut team.grantee.service, 0)
        .await
        .expect("a round");
    let held = sync.held();
    let waits = held.iter().find(|(_, path)| path == "Deal.md");
    let rid = waits.expect("the file is held").0;
    team.grantee_folder.write("Deal.md", b"# Mine\n");
    take_away(&team.grantee_folder);
    sync.resolve_held(rid, HeldChoice::KeepMine)
        .expect_err("the folder is gone");
    nothing_at(team.grantee_folder.dir.path());
    bring_back(&team.grantee_folder);
    sync.resolve_held(rid, HeldChoice::KeepMine)
        .expect("you choose");
    assert_eq!(sync.archived().len(), 1);
    sync.resolve_archived(0, true).expect("restored");
    let files = team.grantee_folder.files();
    assert_eq!(files.get("Deal.md").unwrap(), b"# Mine\n");
    assert!(files.values().any(|bytes| bytes == b"# Ben's deal\n"));
}

/// You move a file out of a folder, and an AI run wrote in it what it read
/// in another one, which other people read. The question counts everyone who
/// gains, and your yes about the first folder leaves the run's text out.
#[tokio::test]
async fn a_yes_for_one_folder_leaves_out_text_of_another() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    team.folder.write("Secret/Key.md", b"key\n");
    team.settle().await;
    let outsider = Access {
        account: team.outsider_account(),
        level: Level::Read,
    };
    team.sync
        .restrict_folder(&mut team.owner.service, "Secret", &[outsider])
        .await
        .expect("restricted");
    team.settle().await;
    let sources = team.folder.engine.sources_of("Secret/Key.md");
    team.restrict(Level::Write).await;
    team.folder.write("Pay/Run.md", b"before\n");
    team.settle().await;
    rename(&team.folder, "Pay/Run.md", "Run.md");
    a_run_writes(&team, "Run.md", &sources);
    team.settle().await;
    let read = |folder: &Folder| {
        let bytes = folder.files().remove("Run.md");
        bytes.is_some_and(|bytes| bytes == b"a run read the key\n")
    };
    let asks = team.sync.moves_for_review().to_vec();
    assert_eq!(asks.len(), 1, "the move asks");
    assert_eq!(asks[0].people, 2, "the outsider, and the grantee too");
    team.sync.confirm_move_as_asked(asks[0].rid);
    team.settle().await;
    assert!(
        !read(&team.grantee_folder),
        "the grantee can't read the key"
    );
    assert!(!read(&team.outsider_folder));
    let asks = team.sync.moves_for_review().to_vec();
    assert_eq!(asks.len(), 1, "the run's text asks on its own");
    team.sync.confirm_move_as_asked(asks[0].rid);
    team.settle().await;
    assert!(read(&team.grantee_folder), "you said yes to both");
    assert!(read(&team.outsider_folder));
    assert_eq!(team.sync.moves_for_review().len(), 0);
    assert_eq!(team.sync.status().held, 0);
}

/// You restrict a folder for more people than read what an AI run wrote in
/// one of its files, so the file's move asks. After your yes, neither the
/// file nor what you write there later asks again.
#[tokio::test]
async fn a_yes_for_a_move_into_a_restricted_folder_holds() {
    let server = Server::start().await;
    let mut team = team(&server).await;
    let sources = a_run_reads_a_secret(&mut team).await;
    team.folder.write("Pay/Run.md", b"before\n");
    team.settle().await;
    a_run_writes(&team, "Pay/Run.md", &sources);
    let domain = team.restrict(Level::Write).await;
    let read = |team: &Team| team.grantee_folder.files().get("Pay/Run.md").cloned();
    assert_ne!(read(&team).as_deref(), Some(&b"a run read the key\n"[..]));
    let asks = team.sync.moves_for_review().to_vec();
    assert_eq!(asks.len(), 1, "the move asks");
    assert_eq!(asks[0].target, Some(domain));
    assert_eq!(asks[0].people, 1, "the grantee");
    team.sync.confirm_move_as_asked(asks[0].rid);
    team.settle().await;
    assert_eq!(read(&team).expect("you said yes"), b"a run read the key\n");

    team.folder.write("Pay/Run.md", b"yours\n");
    team.settle().await;
    assert_eq!(team.sync.moves_for_review().len(), 0);
    assert_eq!(team.sync.status().held, 0, "it doesn't ask again");
    assert_eq!(read(&team).expect("it syncs"), b"yours\n");
    assert!(!team.outsider_folder.files().contains_key("Pay/Run.md"));
}

/// A device approved after a domain was restricted
/// holds no anchor there. A colluding writer's checkpoint off the chain,
/// which a server serves it, passes the signer and recency checks, and the
/// device catches it when the real checkpoint arrives and doesn't name it
/// (§30). The honest run of the same steps shows that nothing else stops
/// the device.
#[tokio::test]
async fn a_checkpoint_off_the_chain_in_a_restricted_domain_is_caught() {
    assert_eq!(
        bootstrap_with_side_checkpoint(true).await,
        Some("sync_chain_gap")
    );
}

#[tokio::test]
async fn a_new_device_bootstraps_a_restricted_domain_from_the_real_checkpoint() {
    assert_eq!(bootstrap_with_side_checkpoint(false).await, None);
}

/// The steps of the off-the-chain case, with the side checkpoint served or
/// not. Returns the check the device stops on, if any.
async fn bootstrap_with_side_checkpoint(serve_it: bool) -> Option<&'static str> {
    use sync_protocol::codec::Encode;
    use sync_protocol::messages::CheckpointResponse;

    let server = Server::start_with_interval(6).await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Write).await;
    // The wait is drawn at random below this, so an hour could still let a
    // device sign before the side checkpoint, on a slow runner.
    let never = Duration::from_secs(1 << 40);
    team.sync.set_checkpoint_wait(never);
    team.grantee_sync.set_checkpoint_wait(never);
    for i in 0..8 {
        team.folder.write(&format!("Pay/n{i}.md"), b"note\n");
    }
    team.settle().await;

    // The grantee, a writer, signs a checkpoint nobody pushes.
    let side = team
        .grantee_sync
        .sign_side_checkpoint(domain)
        .expect("something to checkpoint");

    // The real checkpoint commits at the same point.
    team.sync.set_checkpoint_wait(Duration::ZERO);
    for _ in 0..3 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
    team.settle().await;
    let real = team
        .sync
        .domain_checkpoint(&domain)
        .expect("the real checkpoint");
    assert_eq!(real.body.covered_seq, side.checkpoint.0.body.covered_seq);
    assert_ne!(real.digest(), side.checkpoint.0.digest());
    let seq = team
        .owner
        .service
        .client()
        .checkpoint_by_digest(team.sync.workspace(), domain, real.digest())
        .await
        .expect("served")
        .expect("the entry")
        .seq;

    // The owner's new device, which holds no anchor in the domain.
    let new = sync_support::approve(
        &server,
        &mut team.owner,
        std::slice::from_mut(team.sync.remote_mut().expect("connected")),
    )
    .await;
    let proxy = Proxy::start(&server.base).await;
    let mut service = new.connect_through(&proxy.base).await;
    let mut folder = Folder::new("Downloaded");
    let mut sync = WorkspaceSync::download(
        &mut service,
        folder.engine.clone(),
        team.sync.workspace(),
        &mut folder.registry,
    )
    .await
    .expect("the download starts");
    let encoded = domain.to_base64url();
    if serve_it {
        proxy.tamper(Box::new(move |path, body| {
            if path.ends_with("/checkpoint") && path.contains(&encoded) {
                return CheckpointResponse {
                    seq,
                    bundle: side.clone(),
                }
                .to_bytes();
            }
            body
        }));
    }
    let mut stopped = None;
    for _ in 0..4 {
        match sync.round(&mut service, 0).await {
            Ok(_) => {}
            Err(SyncError::Check(code)) => stopped = Some(code),
            Err(error) => panic!("{error:?}"),
        }
    }
    assert_eq!(sync.domain_roots().len(), 1);
    assert!(
        folder.files().contains_key("Pay/n0.md"),
        "the device installed the checkpoint's files"
    );
    stopped
}

/// The section's rows come from real state: who reads each folder, a move
/// that waits with its count, and the warning for a returning grantee.
#[tokio::test]
async fn the_members_screen_reports_folders_and_what_waits() {
    use app_core::members::MembersScreen;

    let server = Server::start().await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Write).await;
    team.folder.write("Pay/Salaries.md", b"secret\n");
    team.settle().await;
    let own = team.owner.credentials.account;
    let cy = team.outsider_account();
    team.sync
        .set_access(
            &mut team.owner.service,
            domain,
            &[Access {
                account: own,
                level: Level::Manage,
            }],
        )
        .await
        .expect("the grantee leaves the list");
    rename(&team.folder, "Pay/Salaries.md", "Salaries.md");
    team.sync
        .round(&mut team.owner.service, 0)
        .await
        .expect("a round");

    let policy = team.sync.remote_mut().expect("connected").policy().clone();
    let screen =
        MembersScreen::of(policy.head_snapshot(), own, &[]).with_folders(&policy, own, &team.sync);
    let folder = &screen.folders[0];
    assert_eq!(folder.label, "Pay");
    let ben = folder
        .candidates
        .iter()
        .find(|c| c.account == team.grantee_account())
        .expect("a candidate");
    assert!(ben.returning.is_some(), "it warns before a second grant");
    let new = folder
        .candidates
        .iter()
        .find(|c| c.account == cy)
        .expect("a candidate");
    assert!(new.returning.is_none());
    assert_eq!(screen.moves[0].path, "Salaries.md");
    assert_eq!(screen.moves[0].people, 2);
}

/// `remove_member` drops the account from each access list, as a grantee
/// and as a manager, and the signer rotates each domain it reads; a domain
/// it doesn't read rotates from another key holder (§8, §9).
#[tokio::test]
async fn removing_a_member_drops_its_grants_and_each_domain_rotates() {
    use app_core::sync::members::MemberChange;

    let server = Server::start().await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Manage).await;
    let (ben, cy) = (team.grantee_account(), team.outsider_account());
    // A second folder the owner doesn't read, which Cy and Ben do.
    team.sync
        .change_member(
            &mut team.owner.service,
            MemberChange::SetRole {
                account: cy,
                role: Role::Admin,
            },
        )
        .await
        .expect("an admin");
    team.settle().await;
    let other = team
        .outsider_sync
        .restrict_folder(
            &mut team.outsider.service,
            "Ops",
            &[Access {
                account: ben,
                level: Level::Write,
            }],
        )
        .await
        .expect("an admin restricts a folder");
    team.outsider_folder.write("Ops/Run.md", b"run\n");
    team.settle().await;
    assert!(team.grantee_folder.files().contains_key("Ops/Run.md"));

    assert_eq!(team.sync.domain_epoch(&domain), 1);
    team.sync
        .change_member(&mut team.owner.service, MemberChange::Remove(ben))
        .await
        .expect("removed");
    assert_eq!(team.sync.domain_epoch(&domain), 2, "the signer rotated");
    let policy = team.sync.remote_mut().expect("connected").policy().clone();
    let snapshot = policy.head_snapshot();
    assert!(!snapshot.domains[&domain].access.contains_key(&ben));
    assert!(!snapshot.domains[&other].access.contains_key(&ben));

    team.sync
        .round(&mut team.owner.service, 0)
        .await
        .expect("a round");
    for _ in 0..3 {
        team.outsider_sync
            .round(&mut team.outsider.service, 0)
            .await
            .expect("a round");
    }
    assert_eq!(
        team.outsider_sync.domain_epoch(&other),
        2,
        "a key holder rotated the rest"
    );

    // An editor restricts nothing.
    let refused = team
        .grantee_sync
        .restrict_folder(&mut team.grantee.service, "Mine", &[])
        .await;
    assert!(refused.is_err());
}

/// A member removed and invited again stays out of every access list until
/// a manager grants it again (§8).
#[tokio::test]
async fn a_member_invited_again_stays_out_of_restricted_folders_until_granted() {
    use app_core::sync::members::MemberChange;

    let server = Server::start().await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Write).await;
    team.folder.write("Pay/Salaries.md", b"secret\n");
    team.settle().await;
    let ben = team.grantee_account();
    team.sync
        .change_member(&mut team.owner.service, MemberChange::Remove(ben))
        .await
        .expect("removed");
    let mut book = InvitationBook::open(team.owner.state.path(), team.owner.id()).unwrap();
    let (mut again, again_folder) = invite_and_join(
        &mut team.owner,
        &mut team.sync,
        &mut book,
        &mut team.grantee,
        Role::Editor,
    )
    .await;
    for _ in 0..3 {
        again
            .round(&mut team.grantee.service, 0)
            .await
            .expect("a round");
    }
    let policy = team.sync.remote_mut().expect("connected").policy().clone();
    assert!(
        !policy.head_snapshot().domains[&domain]
            .access
            .contains_key(&ben)
    );
    assert!(
        !again_folder.files().keys().any(|p| p.starts_with("Pay/")),
        "the folder stays out of its new copy"
    );
}

/// A move spans two domains' head rows in one transaction on PostgreSQL
/// too, and each domain's reader ends with one file (§15, §9).
#[tokio::test]
async fn a_move_commits_on_postgres() {
    let server = Server::start_postgres().await;
    let mut team = team(&server).await;
    team.restrict(Level::Write).await;
    rename(&team.folder, "Plan.md", "Pay/Plan.md");
    team.settle().await;
    assert!(team.grantee_folder.files().contains_key("Pay/Plan.md"));
    assert!(!team.grantee_folder.files().contains_key("Plan.md"));
    assert!(!team.outsider_folder.files().contains_key("Plan.md"));
    assert_eq!(team.sync.status().pending, 0);
}

/// A pull of `domain` from the start, as `service`'s device.
async fn first_page(
    service: &mut app_core::sync::SyncService,
    workspace: Id,
    domain: Id,
) -> sync_protocol::messages::PageStatus {
    let cursor = sync_protocol::messages::PullCursor { domain, after: 0 };
    service
        .client()
        .pull(workspace, vec![cursor], 0)
        .await
        .expect("a pull")
        .pages
        .0[0]
        .status
}

/// A grantee reads nothing below the floor its grant set, and a member's
/// new device and the device its kit restores keep the member's floor
/// (§9).
#[tokio::test]
async fn floors_hold_for_a_grantee_a_new_device_and_a_restored_device() {
    use app_core::sync::recovery::{Recovery, open_kit};
    use std::sync::Arc;
    use sync_protocol::messages::PageStatus;
    use sync_support::MemorySecrets;

    let server = Server::start().await;
    let mut team = team(&server).await;
    let domain = team.restrict(Level::Write).await;
    team.folder.write("Pay/Early.md", b"early\n");
    team.folder.write("Plan.md", b"# Plan, edited\n");
    team.settle().await;
    let workspace = team.sync.workspace();
    let workspace_domain = team.sync.domain();
    let (own, ben, cy) = (
        team.owner.credentials.account,
        team.grantee_account(),
        team.outsider_account(),
    );
    let list = [
        Access {
            account: own,
            level: Level::Manage,
        },
        Access {
            account: ben,
            level: Level::Write,
        },
        Access {
            account: cy,
            level: Level::Read,
        },
    ];
    team.sync
        .set_access(&mut team.owner.service, domain, &list)
        .await
        .expect("the grant commits");
    team.settle().await;
    assert_eq!(
        first_page(&mut team.outsider.service, workspace, domain).await,
        PageStatus::BeforeHistoryFloor
    );
    assert!(
        team.outsider_folder.files().contains_key("Pay/Early.md"),
        "a grantee reads what's live at the floor's checkpoint"
    );
    assert_eq!(
        first_page(&mut team.owner.service, workspace, domain).await,
        PageStatus::Ok
    );

    // Cy's new device keeps Cy's floor.
    let new = sync_support::approve(
        &server,
        &mut team.outsider,
        std::slice::from_mut(team.outsider_sync.remote_mut().expect("connected")),
    )
    .await;
    let mut service = new.connect_through(&server.base).await;
    assert_eq!(
        first_page(&mut service, workspace, workspace_domain).await,
        PageStatus::BeforeHistoryFloor
    );

    // So does the device Cy's kit restores.
    team.outsider_sync
        .round(&mut team.outsider.service, 0)
        .await
        .expect("a round");
    let outside = tempfile::tempdir().unwrap();
    let path = outside.path().join("Noura recovery kit");
    let export = team
        .outsider
        .service
        .export_kit(
            &path,
            &[],
            std::slice::from_mut(team.outsider_sync.remote_mut().expect("connected")),
        )
        .await
        .expect("exported");
    let kit = open_kit(&path, export.secret.as_ref()).expect("the kit opens");
    let signed_in = server.sign_in(cy, &server.base).await;
    let secrets = Arc::new(MemorySecrets::default());
    let state = tempfile::tempdir().unwrap();
    let recovery = Recovery::begin(&signed_in, kit, secrets.clone(), state.path())
        .await
        .expect("the kit's identity proves");
    let (mut service, _, _) = recovery.finish(&[], &*secrets).await.expect("recovered");
    assert_eq!(
        first_page(&mut service, workspace, workspace_domain).await,
        PageStatus::BeforeHistoryFloor
    );
}

/// Runs `sync` for `rounds` rounds, with its move wait gone.
async fn run(sync: &mut WorkspaceSync, service: &mut SyncService, rounds: usize) {
    sync.set_move_wait(Duration::ZERO);
    for _ in 0..rounds {
        sync.round(service, 0).await.expect("a round");
    }
}

/// The checkpoint that covers `create_domain`, signed by `sync`'s device
/// over some workspace-domain work, so a new device bootstraps past that
/// entry.
async fn checkpoint_past_the_restriction(team: &mut Team) {
    team.sync.set_checkpoint_wait(Duration::ZERO);
    for i in 0..8 {
        team.folder.write(&format!("Filler {i}.md"), b"filler\n");
    }
    team.settle().await;
    team.settle().await;
}

/// §9 on a device that bootstrapped past `create_domain`: only an object
/// signed before the restriction waits for its move. A file an outsider
/// writes later goes under ` (shared)` there too, a bootstrapped manager
/// doesn't take it into the domain, so the outsider keeps it, and neither
/// a later write nor a stale one takes a path from the domain's own file.
#[tokio::test]
async fn an_outsiders_later_file_stays_out_of_the_root_on_a_bootstrapped_device() {
    let server = Server::start_with_interval(6).await;
    let mut team = team(&server).await;
    let account = team.grantee_account();
    // The outsider hasn't heard of the restriction when it writes `Same.md`.
    let domain = team
        .sync
        .restrict_folder(
            &mut team.owner.service,
            "Pay",
            &[Access {
                account,
                level: Level::Manage,
            }],
        )
        .await
        .expect("restricted");
    team.folder.write("Pay/Same.md", b"restricted\n");
    for _ in 0..3 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
    }
    team.outsider_folder
        .write("Pay/Same.md", b"stale outside\n");
    team.outsider_sync.capture().expect("captured");
    team.outsider_sync
        .push(&mut team.outsider.service)
        .await
        .expect("pushed");
    team.settle().await;

    // Once it knows, it writes under the root anyway.
    team.outsider_folder.write("Pay/Late.md", b"late outside\n");
    team.settle().await;
    checkpoint_past_the_restriction(&mut team).await;
    assert_eq!(
        team.folder.files().get("Pay/Same.md").map(Vec::as_slice),
        Some(&b"restricted\n"[..])
    );

    // The grantee's new device, whose account manages the domain.
    let new = sync_support::approve(
        &server,
        &mut team.grantee,
        std::slice::from_mut(team.grantee_sync.remote_mut().expect("connected")),
    )
    .await;
    let mut service = new.connect_through(&server.base).await;
    let mut folder = Folder::new("Downloaded");
    let mut sync = WorkspaceSync::download(
        &mut service,
        folder.engine.clone(),
        team.sync.workspace(),
        &mut folder.registry,
    )
    .await
    .expect("the download starts");
    run(&mut sync, &mut service, 4).await;
    assert!(sync.bootstrapped_past(&domain), "it never saw the entry");

    let files = folder.files();
    assert_eq!(
        files.get("Pay/Same.md").map(Vec::as_slice),
        Some(&b"restricted\n"[..]),
        "the domain's file keeps its path: {:?}",
        files.keys().collect::<Vec<_>>()
    );
    assert!(!files.contains_key("Pay/Same (2).md"));
    assert_eq!(
        files.get("Pay (shared)/Same.md").map(Vec::as_slice),
        Some(&b"stale outside\n"[..])
    );
    assert_eq!(
        files.get("Pay (shared)/Late.md").map(Vec::as_slice),
        Some(&b"late outside\n"[..])
    );
    assert!(!files.contains_key("Pay/Late.md"));
    let late = sync.rid_at("Pay (shared)/Late.md").expect("mapped");
    assert_eq!(sync.object_domain(&late), None);

    // The bootstrapped manager moved neither, so the outsider keeps both.
    team.settle().await;
    run(&mut sync, &mut service, 2).await;
    team.settle().await;
    let outside = team.outsider_folder.files();
    assert!(outside.contains_key("Pay/Late.md"), "{:?}", outside.keys());
    assert!(outside.contains_key("Pay/Same.md"));
}

/// A device that bootstrapped past `create_domain` still keeps a file that
/// predates the root at its path, and a manager's device finishes its move.
#[tokio::test]
async fn a_bootstrapped_manager_finishes_a_move_of_a_file_that_predates_the_root() {
    let server = Server::start_with_interval(6).await;
    let mut team = team(&server).await;
    team.folder.write("Pay/One.md", b"one\n");
    team.settle().await;
    let account = team.grantee_account();
    let domain = team
        .sync
        .restrict_folder(
            &mut team.owner.service,
            "Pay",
            &[Access {
                account,
                level: Level::Manage,
            }],
        )
        .await
        .expect("restricted");
    // The creating device stops, and the workspace goes on without it. The
    // grantee holds off too, so the move is still waiting.
    team.grantee_sync.set_move_wait(Duration::from_secs(3_600));
    team.grantee_sync.set_checkpoint_wait(Duration::ZERO);
    for i in 0..8 {
        team.grantee_folder
            .write(&format!("Filler {i}.md"), b"filler\n");
    }
    for _ in 0..4 {
        team.grantee_sync
            .round(&mut team.grantee.service, 0)
            .await
            .expect("a round");
    }
    let before = team.grantee_sync.rid_at("Pay/One.md").expect("mapped");
    assert_eq!(team.grantee_sync.object_domain(&before), None);

    let new = sync_support::approve(
        &server,
        &mut team.grantee,
        std::slice::from_mut(team.grantee_sync.remote_mut().expect("connected")),
    )
    .await;
    let mut service = new.connect_through(&server.base).await;
    let mut folder = Folder::new("Downloaded");
    let mut sync = WorkspaceSync::download(
        &mut service,
        folder.engine.clone(),
        team.sync.workspace(),
        &mut folder.registry,
    )
    .await
    .expect("the download starts");
    sync.set_move_wait(Duration::from_secs(3_600));
    for _ in 0..3 {
        sync.round(&mut service, 0).await.expect("a round");
    }
    assert!(sync.bootstrapped_past(&domain), "it never saw the entry");
    assert!(folder.files().contains_key("Pay/One.md"));
    assert!(!folder.files().keys().any(|p| p.contains("(shared)")));

    run(&mut sync, &mut service, 3).await;
    let moved = sync.rid_at("Pay/One.md").expect("mapped");
    assert_eq!(sync.object_domain(&moved), Some(domain));
}

/// Two people edit a restricted note offline and one of them answers the
/// conflict: the answer goes to the folder's readers and to nobody else.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conflict_in_a_restricted_folder_is_settled_there() {
    for mine in [true, false] {
        for delete in [false, true] {
            let server = Server::start().await;
            let mut team = Box::pin(team(&server)).await;
            team.restrict(Level::Write).await;
            team.folder.write("Pay/Raise.md", b"# Raise\n");
            team.settle().await;
            team.folder.write("Pay/Raise.md", b"# Raise\nana\n");
            if delete {
                std::fs::remove_file(team.grantee_folder.path("Pay/Raise.md")).unwrap();
            } else {
                team.grantee_folder.write("Pay/Raise.md", b"# Raise\nben\n");
            }
            team.sync.capture().expect("signed");
            team.grantee_sync.capture().expect("signed");
            team.settle().await;
            let conflict = team.sync.conflicts().pop().expect("a conflict");
            let own = team.owner.credentials.keys.device();
            let branch = conflict
                .branches
                .iter()
                .find(|b| (b.device == own) == mine)
                .expect("a branch");
            team.sync.choose(conflict.rid, branch.key).expect("chosen");
            team.settle().await;
            let case = format!("mine {mine}, the other a delete {delete}");
            let outside: Vec<String> = team.outsider_folder.files().into_keys().collect();
            assert_eq!(outside, ["Plan.md"], "{case}");
            assert_eq!(team.folder.files(), team.grantee_folder.files(), "{case}");
            for sync in [&team.sync, &team.grantee_sync] {
                assert_eq!(sync.conflicts(), [], "{case}");
                assert_eq!(sync.status().pending, 0, "{case}");
            }
        }
    }
}

/// A large attachment that goes up in many turns.
fn scan(seed: u8) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend((0..6_000_000_u32).map(|i| (i.wrapping_mul(31) % 251) as u8 ^ seed));
    bytes
}

/// Runs rounds until the attachment `bytes` arrived in the grantee's and the
/// owner's `Pay`, and checks after each that the outsider never holds it.
async fn arrives_only_in_pay(team: &mut Team, bytes: &Vec<u8>) {
    for _ in 0..24 {
        team.sync
            .round(&mut team.owner.service, 0)
            .await
            .expect("a round");
        team.grantee_sync
            .round(&mut team.grantee.service, 0)
            .await
            .expect("a round");
        team.outsider_sync
            .round(&mut team.outsider.service, 0)
            .await
            .expect("a round");
        let files = team.outsider_folder.files();
        let seen: Vec<_> = files.iter().filter(|(_, b)| *b == bytes).collect();
        assert!(seen.is_empty(), "the outsider holds {:?}", seen[0].0);
    }
    for folder in [&team.folder, &team.grantee_folder] {
        let files = folder.files();
        let held = files.get("Pay/Scan.png") == Some(bytes);
        assert!(held, "{:?}", files.keys());
    }
    for sync in [&team.sync, &team.grantee_sync, &team.outsider_sync] {
        assert!(!sync.uploading());
        assert_eq!(sync.status().pending, 0);
    }
}

async fn restrict_pay(team: &mut Team) {
    let account = team.grantee_account();
    let level = Level::Write;
    team.sync
        .restrict_folder(&mut team.owner.service, "Pay", &[Access { account, level }])
        .await
        .expect("restricted");
}

/// The folder becomes restricted halfway through a large upload, on the
/// computer that uploads and on another one: the member without access never
/// gets the file.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_attachment_on_its_way_up_stays_in_a_folder_that_becomes_restricted() {
    for by_owner in [true, false] {
        let server = Server::start().await;
        let mut team = Box::pin(team(&server)).await;
        team.sync.set_upload_turn(Duration::ZERO);
        team.grantee_sync.set_upload_turn(Duration::ZERO);
        let bytes = scan(1);
        let (folder, sync, service) = if by_owner {
            (&team.folder, &mut team.sync, &mut team.owner.service)
        } else {
            (
                &team.grantee_folder,
                &mut team.grantee_sync,
                &mut team.grantee.service,
            )
        };
        folder.write("Pay/Scan.png", &bytes);
        sync.round(service, 0).await.expect("a round");
        assert!(sync.uploading());
        restrict_pay(&mut team).await;
        arrives_only_in_pay(&mut team, &bytes).await;
    }
}

/// The same for a new version of an attachment everyone already holds.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_attachments_new_version_stays_in_a_folder_that_becomes_restricted() {
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    let old = vec![7; 400_000];
    team.folder.write("Pay/Scan.png", &old);
    team.settle().await;
    assert_eq!(team.outsider_folder.files().get("Pay/Scan.png"), Some(&old));
    team.sync.set_upload_turn(Duration::ZERO);
    let bytes = scan(2);
    team.folder.write("Pay/Scan.png", &bytes);
    team.sync
        .round(&mut team.owner.service, 0)
        .await
        .expect("a round");
    assert!(team.sync.uploading());
    restrict_pay(&mut team).await;
    arrives_only_in_pay(&mut team, &bytes).await;
}

/// You move an attachment into the restricted folder on its way up, and
/// between the last look at the folder and the record.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_attachment_moved_into_the_folder_on_its_way_up_stays_there() {
    for in_turns in [true, false] {
        let server = Server::start().await;
        let mut team = Box::pin(team(&server)).await;
        team.restrict(Level::Write).await;
        let bytes = scan(3);
        team.folder.write("Scan.png", &bytes);
        if in_turns {
            team.sync.set_upload_turn(Duration::ZERO);
            team.sync
                .round(&mut team.owner.service, 0)
                .await
                .expect("a round");
            assert!(team.sync.uploading());
            rename(&team.folder, "Scan.png", "Pay/Scan.png");
        } else {
            team.sync.capture().expect("signed");
            rename(&team.folder, "Scan.png", "Pay/Scan.png");
            team.sync
                .push_everything(&mut team.owner.service)
                .await
                .expect("a push");
        }
        arrives_only_in_pay(&mut team, &bytes).await;
    }
}

/// The owner's app quits and starts again.
fn restart_owner(team: &mut Team) {
    team.sync.lose_saves();
    team.sync = WorkspaceSync::open(
        team.folder.engine.clone(),
        team.owner.credentials.clone(),
        team.owner.secrets(),
        &team.folder.registry,
    )
    .expect("the journal opens");
}

/// You restrict a folder and take it back before its files moved, also when
/// you quit in between. Their moves can't finish any more, and nothing waits
/// behind them.
#[tokio::test]
async fn a_restriction_taken_back_at_once_holds_up_nothing() {
    for (restarts, first_moved) in [(false, false), (true, false), (false, true)] {
        let case = format!("restarts {restarts}, first moved {first_moved}");
        let server = Server::start().await;
        let mut team = team(&server).await;
        team.folder.write("Pay/One.md", b"one\n");
        team.folder.write("Pay/Two.md", b"two\n");
        team.settle().await;
        let domain = team
            .sync
            .restrict_folder(&mut team.owner.service, "Pay", &[])
            .await
            .expect("restricted");
        if first_moved {
            let service = &mut team.owner.service;
            team.sync.round(service, 0).await.expect("a round");
            team.folder.write("Pay/Late.md", b"late\n");
            rename(&team.folder, "Plan.md", "Pay/Plan.md");
            team.sync.capture().expect("signed");
        }
        team.sync
            .delete_domain(&mut team.owner.service, domain)
            .await
            .expect("taken back");
        if restarts {
            restart_owner(&mut team);
        }
        team.folder.write("Later.md", b"later\n");
        team.settle().await;
        let outside = team.outsider_folder.files();
        assert!(outside.contains_key("Later.md"), "{case}: it goes out");

        // The files wait for you, as after any restriction you take back.
        assert_eq!(team.sync.status().held_roots, 1, "{case}");
        team.folder.write("Pay/One.md", b"one, later\n");
        team.settle().await;
        let outside = team.outsider_folder.files();
        assert_ne!(
            outside.get("Pay/One.md").map(Vec::as_slice),
            Some(&b"one, later\n"[..]),
            "{case}"
        );

        let people = team.sync.held_files()[0].readers.clone();
        team.sync.confirm_held("Pay", &people).expect("confirmed");
        team.settle().await;
        team.settle().await;
        assert_eq!(team.sync.status().pending, 0, "{case}");
        let mine = team.folder.files();
        let outside = team.outsider_folder.files();
        assert_eq!(
            outside.get("Pay/One.md").unwrap(),
            b"one, later\n",
            "{case}"
        );
        let names = |files: &std::collections::BTreeMap<String, Vec<u8>>| {
            let names = files.keys().filter(|name| !name.starts_with('.'));
            names.cloned().collect::<Vec<_>>()
        };
        assert_eq!(names(&mine), names(&outside), "{case}");
    }
}

/// Someone takes the folder from you and gives it back while your app is
/// open and hasn't looked. It opens again without a restart, with what you
/// wrote meanwhile.
#[tokio::test]
async fn a_folder_you_got_back_opens_without_a_restart() {
    for wrote in [false, true] {
        let server = Server::start().await;
        let mut team = team(&server).await;
        let domain = team.restrict(Level::Write).await;
        team.folder.write("Pay/One.md", b"one\n");
        team.settle().await;
        let grantee = team.grantee_account();
        let owner = team.owner.credentials.account;
        let list = |back: bool| {
            let mut list = vec![Access {
                account: owner,
                level: Level::Manage,
            }];
            list.extend(back.then_some(Access {
                account: grantee,
                level: Level::Write,
            }));
            list
        };
        for back in [false, true] {
            team.sync
                .set_access(&mut team.owner.service, domain, &list(back))
                .await
                .expect("changed");
        }
        if wrote {
            team.grantee_folder.write("Pay/Mine.md", b"mine\n");
        }
        team.folder.write("Pay/Back.md", b"back\n");
        team.settle().await;
        team.settle().await;
        assert!(team.grantee_folder.files().contains_key("Pay/Back.md"));
        assert_eq!(team.folder.files().contains_key("Pay/Mine.md"), wrote);
        assert!(!team.outsider_folder.files().contains_key("Pay/Mine.md"));
        assert_eq!(team.grantee_sync.status().pending, 0);
    }
}
