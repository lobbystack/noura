//! Review of files that stay inside a restricted folder while they can't be
//! read, and of a marker whose bytes are only in the cloud.
#![cfg(unix)]

use app_core::sync::workspace::WorkspaceSync;
use local_core::StandIn;
use sync_protocol::records::Level;

use crate::sync_moves::{Team, rename, team};
use crate::sync_support::{Folder, Server};

const EVERY: [Option<StandIn>; 4] = [
    None,
    Some(StandIn::OnRequest),
    Some(StandIn::Never),
    Some(StandIn::Linux),
];

async fn on(server: &Server, ids: Option<StandIn>, files: &[(&str, &[u8])]) -> Team {
    let mut team = Box::pin(team(server)).await;
    team.folder.engine.stand_in_file_ids(ids);
    team.restrict(Level::Write).await;
    for (path, bytes) in files {
        team.folder.write(path, bytes);
    }
    team.settle().await;
    team
}

fn save_new(folder: &Folder, path: &str, bytes: &[u8]) {
    let temporary = folder.path(".save-tmp");
    std::fs::write(&temporary, bytes).unwrap();
    std::fs::rename(temporary, folder.path(path)).unwrap();
}

fn asked(sync: &WorkspaceSync) -> Vec<String> {
    let held = sync.held().into_iter().map(|(_, path)| path);
    let moves = sync.moves_for_review().iter().map(|m| m.path.clone());
    let mut asked: Vec<String> = held.chain(moves).collect();
    asked.sort();
    asked
}

fn leaks(team: &Team) -> Vec<String> {
    let files = team.outsider_folder.files().into_iter();
    files
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains("secret"))
        .map(|(path, _)| path)
        .collect()
}

fn mode(folder: &Folder, path: &str, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(folder.path(path), mode).unwrap();
}

/// Closes Noura on the owner's computer and opens it again.
fn relaunch(team: Team, ids: Option<StandIn>) -> Team {
    let Team {
        owner,
        sync,
        mut folder,
        grantee,
        grantee_sync,
        grantee_folder,
        outsider,
        outsider_sync,
        outsider_folder,
    } = team;
    drop(sync);
    folder.reopen();
    folder.engine.stand_in_file_ids(ids);
    let sync = WorkspaceSync::open(
        folder.engine.clone(),
        owner.service.credentials().clone(),
        owner.secrets.clone(),
        &folder.registry,
    )
    .expect("the journal opens");
    Team {
        owner,
        sync,
        folder,
        grantee,
        grantee_sync,
        grantee_folder,
        outsider,
        outsider_sync,
        outsider_folder,
    }
}

const MARK: &str = "Pay/.noura-domain";

/// The marker of `Pay` is only in the cloud or not, and the folder around it
/// is renamed, replaced, copied or takes another folder's marker. Nothing
/// may leave because of it, and `Pay` stays restricted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_marker_in_the_cloud_changes_no_restriction() {
    let mut wrong = Vec::new();
    for how in [
        "nothing",
        "replaced",
        "replaced, old marker gone",
        "copied",
        "swapped",
        "hr's marker",
        "other text",
    ] {
        let mut seen = Vec::new();
        for cloud in [false, true] {
            let server = Server::start().await;
            let files: [(&str, &[u8]); 2] = [
                ("Pay/Boss.md", b"# secret\n"),
                ("Pay/In/Deep.md", b"# secret deep\n"),
            ];
            let mut team = on(&server, None, &files).await;
            team.sync
                .restrict_folder(&mut team.owner.service, "Hr", &[])
                .await
                .expect("restricted");
            team.folder.write("Hr/Own.md", b"# secret hr\n");
            team.settle().await;
            let own = std::fs::read(team.folder.path(MARK)).unwrap();
            let hr = std::fs::read(team.folder.path("Hr/.noura-domain")).unwrap();
            if cloud {
                team.folder.engine.stand_in_online_only(Some(MARK));
            }
            match how {
                "replaced" | "replaced, old marker gone" => {
                    rename(&team.folder, "Pay", "Old");
                    team.folder.write(MARK, &own);
                    if how != "replaced" {
                        std::fs::remove_file(team.folder.path("Old/.noura-domain")).unwrap();
                    }
                    team.folder.write("Old/Boss.md", b"# secret, edited\n");
                }
                "copied" => {
                    team.folder.write("Copy/.noura-domain", &own);
                    rename(&team.folder, "Pay/In", "Copy/In");
                    team.folder
                        .write("Copy/In/Deep.md", b"# secret deep, edited\n");
                }
                "swapped" => {
                    team.folder.write(MARK, &hr);
                    team.folder.write("Hr/.noura-domain", &own);
                }
                "hr's marker" => team.folder.write(MARK, &hr),
                "other text" => team.folder.write(MARK, b"something else\n"),
                _ => {}
            }
            team.folder.write("Pay/New.md", b"# secret new\n");
            for _ in 0..2 {
                team.settle().await;
            }
            let during = (asked(&team.sync), leaks(&team));
            // The bytes come back, and Noura starts again.
            team.folder.engine.stand_in_online_only(None);
            team.settle().await;
            team = relaunch(team, None);
            team.folder.write("Pay/Late.md", b"# secret late\n");
            team.settle().await;
            let after = (asked(&team.sync), leaks(&team));
            let theirs: Vec<String> = team.grantee_folder.files().into_keys().collect();
            let hr_out = theirs.iter().any(|p| p.starts_with("Hr"));
            let marker = std::fs::read(team.folder.path(MARK)).unwrap() == own;
            eprintln!(
                "CLOUD {how} cloud {cloud}: during {during:?}, after {after:?}, marker {marker}, \
                 grantee {theirs:?}"
            );
            if !during.1.is_empty() || !after.1.is_empty() || !marker || hr_out {
                wrong.push(format!("{how} {cloud}"));
            }
            seen.push((after, theirs));
        }
        if seen[0] != seen[1] {
            wrong.push(format!("{how}: the cloud makes a difference"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Ways a locked note goes round inside the folder before it leaves, each
/// also at the first look after an update, when no file ID is known.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_locked_note_that_goes_round_inside_asks_when_it_leaves() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for forget in [false, true] {
            for how in [
                "over another",
                "over another, replaced",
                "folder twice",
                "new inside",
                "to hr",
            ] {
                let server = Server::start().await;
                let files: [(&str, &[u8]); 2] = [
                    ("Pay/In/Boss.md", b"# secret\n"),
                    ("Pay/Other.md", b"# secret other\n"),
                ];
                let mut team = on(&server, ids, &files).await;
                team.sync
                    .restrict_folder(&mut team.owner.service, "Hr", &[])
                    .await
                    .expect("restricted");
                team.settle().await;
                if forget {
                    team.sync.forget_file_ids();
                }
                let from = "Pay/In/Boss.md";
                let mut at = "Pay/Raise.md";
                match how {
                    "over another" | "over another, replaced" => {
                        at = "Pay/Other.md";
                        rename(&team.folder, from, at);
                    }
                    "to hr" => {
                        at = "Hr/Raise.md";
                        rename(&team.folder, from, at);
                    }
                    _ => rename(&team.folder, from, at),
                }
                if how == "over another, replaced" {
                    save_new(&team.folder, at, b"# secret, edited\n");
                } else {
                    team.folder.write(at, b"# secret, edited\n");
                }
                if how == "new inside" {
                    team.folder.write(from, b"# secret, new one\n");
                }
                mode(&team.folder, at, 0);
                team.settle().await;
                if how == "folder twice" {
                    std::fs::create_dir(team.folder.path("Pay/Sub")).unwrap();
                    rename(&team.folder, at, "Pay/Sub/Third.md");
                    at = "Pay/Sub/Third.md";
                    team.settle().await;
                }
                team = relaunch(team, ids);
                team.settle().await;
                mode(&team.folder, at, 0o644);
                rename(&team.folder, at, "Out.md");
                team.folder.write("Out.md", b"# secret, edited again\n");
                team.settle().await;
                let line = format!(
                    "{ids:?} forget {forget} {how}: asks {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                );
                eprintln!("ROUND {line}");
                if !leaks(&team).is_empty() || !asked(&team.sync).contains(&"Out.md".to_owned()) {
                    wrong.push(line);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Files sync never read before they left: one made inside while locked, and
/// one saved under a new name before the first was deleted. Only shows what
/// happens.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_sync_never_read_before_it_left() {
    for how in ["made inside", "saved as"] {
        let server = Server::start().await;
        let mut team = on(&server, None, &[("Pay/Boss.md", b"# secret\n")]).await;
        team.folder.write("Pay/As.md", b"# secret, edited\n");
        mode(&team.folder, "Pay/As.md", 0);
        team.settle().await;
        if how == "saved as" {
            std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
            team.settle().await;
        }
        mode(&team.folder, "Pay/As.md", 0o644);
        rename(&team.folder, "Pay/As.md", "Out.md");
        team.settle().await;
        eprintln!(
            "NEVER {how}: asks {:?}, leaks {:?}",
            asked(&team.sync),
            leaks(&team)
        );
    }
}

/// An app saves a restricted note by replacing it and keeps it locked while
/// it is open, as word processors do. You close the app and move the note
/// out, with or without Noura running.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_saved_while_open_and_moved_out_asks() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for (saved, locked, closed) in [
            ("in place", true, true),
            ("replaced", false, true),
            ("replaced", true, false),
            ("replaced", true, true),
            ("replaced twice", true, false),
        ] {
            for to in ["Boss.md", "Report.md"] {
                let server = Server::start().await;
                let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
                let path = "Pay/Boss.md";
                if saved == "in place" {
                    team.folder.write(path, b"# secret, edited\n");
                } else {
                    save_new(&team.folder, path, b"# secret, edited\n");
                }
                if locked {
                    mode(&team.folder, path, 0);
                }
                team.settle().await;
                if saved == "replaced twice" {
                    save_new(&team.folder, path, b"# secret, edited twice\n");
                    mode(&team.folder, path, 0);
                    team.settle().await;
                }
                if closed {
                    team = relaunch(team, ids);
                }
                mode(&team.folder, path, 0o644);
                rename(&team.folder, path, to);
                if !locked {
                    team.folder.write(to, b"# secret, edited more\n");
                }
                team.settle().await;
                let line = format!(
                    "{ids:?} {saved} locked {locked} closed {closed} to {to}: asks {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                );
                eprintln!("SAVED {line}");
                if !leaks(&team).is_empty() || asked(&team.sync) != [to] {
                    wrong.push(line);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
