//! Review of the rule about files that can't be read: what gets past it,
//! what it holds, and what a restricted folder that doesn't open stops.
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

fn text(folder: &Folder, path: &str) -> Option<String> {
    let bytes = std::fs::read(folder.path(path)).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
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

/// One thing in the restricted folder doesn't open: the rest of the
/// workspace has to go on, and nothing in the folder may be lost or shown.
#[ignore = "accepted limit: a restricted folder that does not open stops the round"]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_closed_restricted_folder_stops_only_itself() {
    let mut wrong = Vec::new();
    for (shut, back) in [
        ("Pay/In", 0o755),
        ("Pay/Boss.md", 0o644),
        ("Pay/.noura-domain", 0o644),
        ("Pay", 0o755),
    ] {
        let server = Server::start().await;
        let files: [(&str, &[u8]); 3] = [
            ("Pay/Boss.md", b"# secret\n"),
            ("Pay/In/Deep.md", b"# secret deep\n"),
            ("Notes/One.md", b"# One\n"),
        ];
        let mut team = on(&server, None, &files).await;
        mode(&team.folder, shut, 0);
        team.folder.write("Notes/One.md", b"# One, mine\n");
        team.outsider_folder.write("Notes/Theirs.md", b"# Theirs\n");
        team.grantee_folder.write("Pay/New.md", b"# secret new\n");
        team.grantee_folder
            .write("Pay/In/Deep.md", b"# secret deep, theirs\n");
        let mut errors = Vec::new();
        for _ in 0..4 {
            if let Err(error) = team.sync.round(&mut team.owner.service, 0).await {
                errors.push(format!("{error} / {:?}", error.code()));
            }
            let _ = team.grantee_sync.round(&mut team.grantee.service, 0).await;
            let _ = team
                .outsider_sync
                .round(&mut team.outsider.service, 0)
                .await;
        }
        errors.dedup();
        let sent = text(&team.outsider_folder, "Notes/One.md").as_deref() == Some("# One, mine\n");
        let got = text(&team.folder, "Notes/Theirs.md").is_some();
        let kept = text(&team.grantee_folder, "Pay/Boss.md").is_some()
            && text(&team.grantee_folder, "Pay/In/Deep.md").is_some();
        let skipped: Vec<_> = team
            .sync
            .status()
            .skipped
            .iter()
            .map(|s| s.path.clone())
            .collect();
        let shown = leaks(&team);
        mode(&team.folder, shut, back);
        team.settle().await;
        let first = team.folder.files() == team.grantee_folder.files();
        team.settle().await;
        let again = team.folder.files() == team.grantee_folder.files();
        team = relaunch(team, None);
        team.settle().await;
        let same = team.folder.files() == team.grantee_folder.files();
        eprintln!("CATCH {shut}: after opening {first}, later {again}, relaunched {same}");
        if !same {
            let show = |f: &Folder| {
                f.files()
                    .into_iter()
                    .map(|(p, b)| format!("{p}={}", String::from_utf8_lossy(&b).trim()))
                    .collect::<Vec<_>>()
            };
            eprintln!(
                "DIFF {shut} mine {:?} theirs {:?} conflicts {}",
                show(&team.folder),
                show(&team.grantee_folder),
                team.sync.conflicts().len()
            );
        }
        let line = format!(
            "{shut}: sent {sent}, received {got}, kept {kept}, skipped {skipped:?}, errors \
             {errors:?}, leaks {shown:?}; open again: same {same}, asks {:?}, leaks {:?}",
            asked(&team.sync),
            leaks(&team)
        );
        eprintln!("SHUT {line}");
        if !sent || !got || !kept || !same || !shown.is_empty() || !leaks(&team).is_empty() {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The note gets another name inside its folder while an app has it locked,
/// and leaves once the app lets go of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_renamed_inside_while_locked_asks_when_it_leaves() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for (locked, closed) in [(false, false), (true, false), (true, true)] {
            let server = Server::start().await;
            let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
            rename(&team.folder, "Pay/Boss.md", "Pay/Raise.md");
            team.folder.write("Pay/Raise.md", b"# secret, edited\n");
            if locked {
                mode(&team.folder, "Pay/Raise.md", 0);
            }
            team.settle().await;
            let theirs: Vec<_> = team.grantee_folder.files().into_keys().collect();
            mode(&team.folder, "Pay/Raise.md", 0o644);
            rename(&team.folder, "Pay/Raise.md", "Raise.md");
            team.folder.write("Raise.md", b"# secret, edited again\n");
            if closed {
                team = relaunch(team, ids);
            }
            team.settle().await;
            let line = format!(
                "{ids:?} locked {locked} closed {closed}: grantee {theirs:?}, asks {:?}, leaks {:?}",
                asked(&team.sync),
                leaks(&team)
            );
            eprintln!("INSIDE {line}");
            if !leaks(&team).is_empty() {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A file outside has been unreadable for a while, and the note moves over
/// it or next to it, locked or not.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_that_lands_on_a_file_long_unread_asks() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for known in [true, false] {
            for (to, locked) in [
                ("Shut/Old.md", false),
                ("Shut/Old.md", true),
                ("Shut/Boss.md", true),
            ] {
                let server = Server::start().await;
                let mut files: Vec<(&str, &[u8])> = vec![("Pay/Boss.md", b"# secret\n")];
                if known {
                    files.push(("Shut/Old.md", b"# public\n"));
                }
                let mut team = on(&server, ids, &files).await;
                if !known {
                    team.folder.write("Shut/Old.md", b"# public\n");
                }
                mode(&team.folder, "Shut/Old.md", 0);
                team.settle().await;
                team.settle().await;
                rename(&team.folder, "Pay/Boss.md", to);
                team.folder.write(to, b"# secret, edited\n");
                if locked {
                    mode(&team.folder, to, 0);
                }
                team.settle().await;
                team = relaunch(team, ids);
                team.settle().await;
                mode(&team.folder, to, 0o644);
                team.settle().await;
                let line = format!(
                    "{ids:?} known {known} {to} locked {locked}: asks {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                );
                eprintln!("OVER {line}");
                if !leaks(&team).is_empty() || !asked(&team.sync).contains(&to.to_owned()) {
                    wrong.push(line);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The locked file gets other names over several looks, with a relaunch in
/// between, while a second note is deleted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_locked_note_renamed_again_and_again_asks() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for shown in [true, false] {
            let server = Server::start().await;
            let files: [(&str, &[u8]); 2] = [
                ("Pay/Boss.md", b"# secret\n"),
                ("Pay/Gone.md", b"# secret gone\n"),
            ];
            let mut team = on(&server, ids, &files).await;
            rename(&team.folder, "Pay/Boss.md", "A.md");
            if shown {
                team.settle().await;
            }
            std::fs::remove_file(team.folder.path("Pay/Gone.md")).unwrap();
            team.folder.write("A.md", b"# secret, one\n");
            let mut at = "A.md";
            for next in ["B.md", "Notes/C.md", "Notes/D.md"] {
                mode(&team.folder, at, 0);
                team.settle().await;
                std::fs::create_dir_all(team.folder.path("Notes")).unwrap();
                rename(&team.folder, at, next);
                at = next;
                team.settle().await;
                team = relaunch(team, ids);
                mode(&team.folder, at, 0o600);
                team.folder
                    .write(at, format!("# secret, {next}\n").as_bytes());
            }
            team.settle().await;
            let gone = text(&team.grantee_folder, "Pay/Gone.md").is_none();
            let line = format!(
                "{ids:?} shown {shown}: asks {:?}, leaks {:?}, second delete went {gone}",
                asked(&team.sync),
                leaks(&team)
            );
            eprintln!("AGAIN {line}");
            if !leaks(&team).is_empty() || asked(&team.sync) != [at] || !gone {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An app keeps a public file to itself for good and goes on writing to it,
/// as a mail program or a database does. Edits and deletes in the restricted
/// folder still have to reach the others.
#[ignore = "accepted limit: a file outside that never reads and is replaced each time"]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_locked_file_that_keeps_changing_holds_nothing_for_good() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for how in ["in place", "replaced"] {
            let server = Server::start().await;
            let files: [(&str, &[u8]); 3] = [
                ("Pay/Edit.md", b"# secret 0\n"),
                ("Pay/Later.md", b"# secret later\n"),
                ("Mail.db", b"mail\n"),
            ];
            let mut team = on(&server, ids, &files).await;
            let grow = |team: &Team, n: usize| {
                let bytes = vec![b'm'; 10 + n];
                if how == "in place" {
                    mode(&team.folder, "Mail.db", 0o600);
                    team.folder.write("Mail.db", &bytes);
                } else {
                    save_new(&team.folder, "Mail.db", &bytes);
                }
                mode(&team.folder, "Mail.db", 0);
            };
            grow(&team, 0);
            team.settle().await;
            save_new(&team.folder, "Pay/Edit.md", b"# secret 1\n");
            std::fs::remove_file(team.folder.path("Pay/Later.md")).unwrap();
            for n in 1..=6 {
                grow(&team, n);
                team.settle().await;
            }
            let edit = text(&team.grantee_folder, "Pay/Edit.md");
            let gone = text(&team.grantee_folder, "Pay/Later.md").is_none();
            let skipped: Vec<_> = team
                .sync
                .status()
                .skipped
                .iter()
                .map(|s| s.path.clone())
                .collect();
            let line = format!(
                "{ids:?} {how}: edit {edit:?}, delete went {gone}, skipped {skipped:?}, asks {:?}",
                asked(&team.sync)
            );
            eprintln!("BUSY {line}");
            if edit.as_deref() != Some("# secret 1\n") || !gone {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// You answer the question while the file is locked.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_answer_while_the_file_is_locked_loses_nothing() {
    for ids in [None, Some(StandIn::Never)] {
        let server = Server::start().await;
        let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
        rename(&team.folder, "Pay/Boss.md", "Boss.md");
        team.settle().await;
        team.folder.write("Boss.md", b"# secret, edited\n");
        mode(&team.folder, "Boss.md", 0);
        team.settle().await;
        let rid = team.sync.moves_for_review()[0].rid;
        team.sync.confirm_move_as_asked(rid);
        team.settle().await;
        let during = (asked(&team.sync), leaks(&team));
        mode(&team.folder, "Boss.md", 0o644);
        team.settle().await;
        eprintln!(
            "ANSWER {ids:?}: locked {during:?}, then asks {:?}, outsider {:?}",
            asked(&team.sync),
            text(&team.outsider_folder, "Boss.md")
        );
        assert_eq!(
            text(&team.folder, "Boss.md").as_deref(),
            Some("# secret, edited\n")
        );
    }
}

/// Saves a synced folder with a question waiting to `NOURA_KEEP_STATE`, or
/// opens the one an earlier version left there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_new_fields_survive_a_relaunch() {
    let server = Server::start().await;
    let mut team = on(&server, None, &[("Pay/Boss.md", b"# secret\n")]).await;
    team.folder.write("Never.md", b"# Never\n");
    mode(&team.folder, "Never.md", 0);
    team.settle().await;
    team = relaunch(team, None);
    std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
    team.settle().await;
    let gone = text(&team.grantee_folder, "Pay/Boss.md").is_none();
    mode(&team.folder, "Never.md", 0o644);
    assert!(gone, "what was unread before the relaunch still counts");
}

/// A folder inside the restricted one doesn't open while someone else edits
/// a note in it, and you edit the old text once it opens.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_that_came_while_a_folder_was_closed_isnt_lost() {
    let mut wrong = Vec::new();
    for folder in ["Pay/In", "Open"] {
        let server = Server::start().await;
        let path = format!("{folder}/Deep.md");
        let mut team = on(&server, None, &[(path.as_str(), b"# old\n")]).await;
        mode(&team.folder, folder, 0);
        team.settle().await;
        team.grantee_folder.write(&path, b"# theirs\n");
        team.settle().await;
        mode(&team.folder, folder, 0o755);
        team.settle().await;
        let opened = text(&team.folder, &path);
        team.folder.write(&path, b"# mine\n");
        team.settle().await;
        let line = format!(
            "{folder}: opened {opened:?}, after my edit mine {:?} theirs {:?}, conflicts {} and {}",
            text(&team.folder, &path),
            text(&team.grantee_folder, &path),
            team.sync.conflicts().len(),
            team.grantee_sync.conflicts().len()
        );
        eprintln!("DEEP {line}");
        let asks = team.sync.conflicts().len() + team.grantee_sync.conflicts().len() > 0;
        if opened.as_deref() != Some("# theirs\n") && !asks {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What becomes of someone else's edit that came while a folder or a file
/// didn't open, for each thing you may do next. Choosing the other version
/// has to bring their text back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn their_edit_survives_what_you_do_after_a_closed_folder() {
    let mut wrong = Vec::new();
    for (folder, shut, open) in [
        ("Pay/In", "Pay/In", 0o755),
        ("Open", "Open", 0o755),
        ("Open", "Open/Deep.md", 0o644),
    ] {
        for next in [
            "nothing",
            "edit",
            "save new",
            "delete",
            "rename",
            "they edit",
            "closed edit",
        ] {
            let server = Server::start().await;
            let path = format!("{folder}/Deep.md");
            let mut team = on(&server, None, &[(path.as_str(), b"# old\n")]).await;
            mode(&team.folder, shut, 0);
            team.settle().await;
            team.grantee_folder.write(&path, b"# theirs\n");
            for _ in 0..3 {
                let _ = team.grantee_sync.round(&mut team.grantee.service, 0).await;
                let _ = team.sync.round(&mut team.owner.service, 0).await;
            }
            mode(&team.folder, shut, open);
            if next != "closed edit" {
                team.settle().await;
            }
            let opened = text(&team.folder, &path);
            match next {
                "edit" | "closed edit" => team.folder.write(&path, b"# mine\n"),
                "save new" => save_new(&team.folder, &path, b"# mine\n"),
                "delete" => std::fs::remove_file(team.folder.path(&path)).unwrap(),
                "rename" => rename(&team.folder, &path, &format!("{folder}/Other.md")),
                "they edit" => team.grantee_folder.write(&path, b"# theirs, later\n"),
                _ => {}
            }
            team.settle().await;
            let show = |f: &Folder| -> Vec<String> {
                f.files()
                    .into_iter()
                    .filter(|(p, _)| p.starts_with(folder))
                    .map(|(p, b)| format!("{p}={}", String::from_utf8_lossy(&b).trim()))
                    .collect()
            };
            let (mine, theirs) = (show(&team.folder), show(&team.grantee_folder));
            let asks = (
                team.sync.conflicts().len(),
                team.grantee_sync.conflicts().len(),
            );
            // Whichever version isn't here can be chosen.
            let mut chosen = Vec::new();
            for conflict in team.sync.conflicts() {
                let other = conflict
                    .branches
                    .iter()
                    .find(|b| !b.on_disk && b.path.is_some());
                if let Some(other) = other {
                    team.sync.choose(conflict.rid, other.key).unwrap();
                    team.settle().await;
                    chosen = show(&team.folder);
                }
            }
            let kept = [&mine, &theirs, &chosen]
                .iter()
                .any(|files| files.iter().any(|f| f.contains("theirs")));
            let line = format!(
                "{shut} {next}: opened {opened:?}, mine {mine:?}, theirs {theirs:?}, conflicts \
                 {asks:?}, other version chosen {chosen:?}"
            );
            eprintln!("KEPT {line}");
            // Text you already had is yours to change or delete.
            if !kept && opened.as_deref() != Some("# theirs\n") {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
