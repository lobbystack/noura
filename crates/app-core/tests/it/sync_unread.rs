//! What a look couldn't read says nothing about a restricted file that is
//! missing (docs/workspace-format/sync-v2.md §9): it may be the one that
//! left, so nothing about it is settled until it reads.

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

const NOTE: &[u8] = b"---\nid: note_01hzy3v7q2w4k8m6n0p5r9s1t3\ntype: note\n---\n# secret\n";
const EDITED: &[u8] =
    b"---\nid: note_01hzy3v7q2w4k8m6n0p5r9s1t3\ntype: note\n---\n# secret, edited\n";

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

/// Saves a file as most apps do, by replacing the one that is there.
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

#[cfg(unix)]
mod permissions {
    use super::*;

    /// What the outsider has at `path`.
    fn theirs(team: &Team, path: &str) -> Option<String> {
        let files = team.outsider_folder.files();
        let bytes = files.get(path)?;
        Some(String::from_utf8_lossy(bytes).into_owned())
    }

    fn mode(folder: &Folder, path: &str, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(folder.path(path), mode).unwrap();
    }

    /// An app keeps the note that left to itself, and saves a new one where
    /// it was, in one look.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_locked_file_asks_though_a_new_one_took_its_place() {
        let mut wrong = Vec::new();
        for ids in EVERY {
            for shown in [true, false] {
                for to in ["Boss.md", "Moved.md"] {
                    let server = Server::start().await;
                    let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
                    rename(&team.folder, "Pay/Boss.md", to);
                    if shown {
                        team.settle().await;
                    }
                    team.folder.write(to, b"# secret, edited\n");
                    mode(&team.folder, to, 0);
                    save_new(&team.folder, "Pay/Boss.md", b"# secret, inside\n");
                    team.settle().await;
                    team.settle().await;
                    let locked = asked(&team.sync);
                    mode(&team.folder, to, 0o644);
                    team.settle().await;
                    let line = format!(
                        "{ids:?} shown {shown} {to}: locked {locked:?}, asks {:?}, leaks {:?}",
                        asked(&team.sync),
                        leaks(&team)
                    );
                    eprintln!("REPLACED {line}");
                    // Without an ID nothing ties the locked file to the note
                    // before it asked once.
                    let knows = shown || ids != Some(StandIn::Never);
                    if !leaks(&team).is_empty()
                        || !asked(&team.sync).contains(&to.to_owned())
                        || (knows && locked != [to])
                    {
                        wrong.push(line);
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The note only moves between places in restricted folders while an app
    /// has it locked, and leaves before the next look.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_note_that_moves_inside_while_locked_asks_when_it_leaves() {
        let mut wrong = Vec::new();
        // What moves, where to, what then doesn't open, and the note there.
        for (from, to, shut, note) in [
            ("Pay/In", "Pay/Out", "Pay/Out/Boss.md", "Pay/Out/Boss.md"),
            ("Pay/In", "Pay/Out", "Pay/Out", "Pay/Out/Boss.md"),
            ("Pay/In/Boss.md", "Hr/Boss.md", "Hr/Boss.md", "Hr/Boss.md"),
            ("Pay/In", "Hr/Out", "Hr/Out/Boss.md", "Hr/Out/Boss.md"),
        ] {
            for ids in EVERY {
                let server = Server::start().await;
                let mut team = on(&server, ids, &[("Pay/In/Boss.md", b"# secret\n")]).await;
                let restricted = team
                    .sync
                    .restrict_folder(&mut team.owner.service, "Hr", &[])
                    .await;
                restricted.expect("restricted");
                team.settle().await;
                rename(&team.folder, from, to);
                team.folder.write(note, b"# secret, edited\n");
                let was = std::fs::metadata(team.folder.path(shut)).unwrap();
                mode(&team.folder, shut, 0);
                team.settle().await;
                let stays = team.grantee_folder.files().contains_key("Pay/In/Boss.md");
                std::fs::set_permissions(team.folder.path(shut), was.permissions()).unwrap();
                rename(&team.folder, note, "Raise.md");
                team.folder.write("Raise.md", b"# secret, edited again\n");
                team.settle().await;
                let line = format!(
                    "{ids:?} {from} to {shut}: stays {stays}, asks {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                );
                eprintln!("BETWEEN {line}");
                if !stays || asked(&team.sync) != ["Raise.md"] || !leaks(&team).is_empty() {
                    wrong.push(line);
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Another note in the folder is locked while you delete one: the delete
    /// goes out. It waits only when that note was edited too and no file ID
    /// tells the two apart.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_locked_note_inside_holds_no_other_ones_delete() {
        for ids in EVERY {
            for (before, edited) in [(true, false), (true, true), (false, false), (false, true)] {
                let server = Server::start().await;
                let files: [(&str, &[u8]); 2] = [
                    ("Pay/Boss.md", b"# secret\n"),
                    ("Pay/Other.md", b"# secret too\n"),
                ];
                let mut team = on(&server, ids, &files).await;
                if edited {
                    team.folder.write("Pay/Other.md", b"# secret too, edited\n");
                }
                mode(&team.folder, "Pay/Other.md", 0);
                if before {
                    team.settle().await;
                }
                std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
                team.settle().await;
                let waits = team.grantee_folder.files().contains_key("Pay/Boss.md");
                eprintln!("OTHER {ids:?} before {before} edited {edited}: waits {waits}");
                let unclear = ids == Some(StandIn::Never) && edited && !before;
                assert_eq!(waits, unclear, "{ids:?} {before} {edited}");
                mode(&team.folder, "Pay/Other.md", 0o644);
                team.settle().await;
                let theirs = team.grantee_folder.files();
                assert!(!theirs.contains_key("Pay/Boss.md"), "{ids:?}: it goes");
                assert!(theirs.contains_key("Pay/Other.md"), "{ids:?}: it stays");
            }
        }
    }

    /// Someone in the folder edits the note while the file that left it is
    /// locked, whether the note is open somewhere or not.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_locked_file_asks_though_the_note_changed_inside() {
        let mut wrong = Vec::new();
        for ids in EVERY {
            for (shown, live) in [(false, false), (true, false), (false, true), (true, true)] {
                let server = Server::start().await;
                let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
                if live {
                    drop(team.sync.open_text("Pay/Boss.md").expect("opens"));
                    team.sync.close_text("Pay/Boss.md").expect("closes");
                    team.settle().await;
                    let rid = team.sync.text_rid("Pay/Boss.md").expect("text mode");
                    assert!(team.sync.in_text_mode(&rid));
                }
                rename(&team.folder, "Pay/Boss.md", "Moved.md");
                if shown {
                    team.settle().await;
                }
                team.folder.write("Moved.md", b"# secret, edited\n");
                mode(&team.folder, "Moved.md", 0);
                team.settle().await;
                let theirs = b"# secret\n\nsecret from Ben\n";
                team.grantee_folder.write("Pay/Boss.md", theirs);
                team.settle().await;
                team.settle().await;
                mode(&team.folder, "Moved.md", 0o644);
                team.settle().await;
                let line = format!(
                    "{ids:?} shown {shown} live {live}: asks {:?}, conflicts {}, files {:?}, leaks {:?}",
                    asked(&team.sync),
                    team.sync.status().conflicts,
                    team.folder.files().keys().collect::<Vec<_>>(),
                    leaks(&team)
                );
                eprintln!("INSIDE {line}");
                if !leaks(&team).is_empty() || !asked(&team.sync).contains(&"Moved.md".into()) {
                    wrong.push(line);
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The note went into a folder that then can't be opened.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_file_in_a_folder_that_cant_be_opened_asks_once_it_opens() {
        let mut wrong = Vec::new();
        for ids in EVERY {
            for (shown, replaced) in [(false, false), (true, false), (false, true)] {
                let server = Server::start().await;
                let files: [(&str, &[u8]); 2] =
                    [("Pay/Boss.md", b"# secret\n"), ("Open/Known.md", b"# K\n")];
                let mut team = on(&server, ids, &files).await;
                rename(&team.folder, "Pay/Boss.md", "Open/Moved.md");
                if shown {
                    team.settle().await;
                }
                team.folder.write("Open/Moved.md", b"# secret, edited\n");
                mode(&team.folder, "Open", 0);
                if replaced {
                    save_new(&team.folder, "Pay/Boss.md", b"# secret, inside\n");
                }
                team.settle().await;
                team.settle().await;
                mode(&team.folder, "Open", 0o755);
                team.settle().await;
                let line = format!(
                    "{ids:?} shown {shown} replaced {replaced}: asks {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                );
                eprintln!("FOLDER {line}");
                if asked(&team.sync) != ["Open/Moved.md"] || !leaks(&team).is_empty() {
                    wrong.push(line);
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Nobody deleted what sits in a folder that can't be opened.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_folder_that_cant_be_opened_deletes_nothing() {
        for folder in ["Open", "Pay/In"] {
            let server = Server::start().await;
            let files: [(&str, &[u8]); 2] = [
                ("Pay/In/Boss.md", b"# In\n"),
                ("Open/In/Known.md", b"# K\n"),
            ];
            let mut team = on(&server, None, &files).await;
            let before = team.outsider_folder.files();
            let inside = team.grantee_folder.files();
            mode(&team.folder, folder, 0);
            team.settle().await;
            team.settle().await;
            eprintln!(
                "CLOSED {folder}: outsider {:?} grantee {:?}",
                team.outsider_folder.files().keys().collect::<Vec<_>>(),
                team.grantee_folder.files().keys().collect::<Vec<_>>()
            );
            mode(&team.folder, folder, 0o755);
            assert_eq!(team.outsider_folder.files(), before, "{folder}");
            assert_eq!(team.grantee_folder.files(), inside, "{folder}");
        }
    }

    /// A copy that waits for you moves, and no longer reads.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_held_copy_that_cant_be_read_stays_held() {
        let mut wrong = Vec::new();
        for ids in EVERY {
            for how in ["in place", "folder", "moved"] {
                let server = Server::start().await;
                let files: [(&str, &[u8]); 2] = [("Pay/Boss.md", NOTE), ("Out/Known.md", b"# K\n")];
                let mut team = on(&server, ids, &files).await;
                std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
                team.settle().await;
                // It comes back outside, and its frontmatter ID tells.
                team.folder.write("Out/Boss.md", EDITED);
                team.settle().await;
                let first = asked(&team.sync);
                team.folder.write("Out/Boss.md", b"# secret, edited more\n");
                let at = match how {
                    "moved" => {
                        rename(&team.folder, "Out/Boss.md", "Out/Other.md");
                        "Out/Other.md"
                    }
                    _ => "Out/Boss.md",
                };
                let shut = if how == "folder" { "Out" } else { at };
                mode(&team.folder, shut, 0);
                team.settle().await;
                team.settle().await;
                mode(
                    &team.folder,
                    shut,
                    if how == "folder" { 0o755 } else { 0o644 },
                );
                team.settle().await;
                let line = format!(
                    "{ids:?} {how}: first {first:?}, asks {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                );
                eprintln!("COPY {line}");
                if asked(&team.sync) != [at] || !leaks(&team).is_empty() {
                    wrong.push(line);
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// A file that never reads holds up nothing but a restricted note that
    /// goes missing when it first shows up.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_file_that_never_reads_stops_nothing_else() {
        for ids in EVERY {
            for from_the_start in [true, false] {
                let server = Server::start().await;
                let files: [(&str, &[u8]); 5] = [
                    ("Pay/Boss.md", b"# secret\n"),
                    ("Pay/Edit.md", b"# secret edit\n"),
                    ("Pay/Later.md", b"# secret later\n"),
                    ("Notes/One.md", b"# One\n"),
                    ("Notes/Two.md", b"# Two\n"),
                ];
                let mut team = on(&server, ids, &files).await;
                let lock = |team: &Team| {
                    team.folder.write("Shut/Never.md", b"# Never\n");
                    mode(&team.folder, "Shut/Never.md", 0);
                };
                if from_the_start {
                    lock(&team);
                    team.settle().await;
                }
                let case = format!("{ids:?} from the start {from_the_start}");
                let inside = |team: &Team, path: &str| {
                    let files = team.grantee_folder.files();
                    files
                        .get(path)
                        .map(|b| String::from_utf8_lossy(b).into_owned())
                };
                std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
                if !from_the_start {
                    lock(&team);
                }
                save_new(&team.folder, "Notes/One.md", b"# One, edited\n");
                std::fs::remove_file(team.folder.path("Notes/Two.md")).unwrap();
                team.folder.write("Notes/Three.md", b"# Three\n");
                team.settle().await;
                // Without IDs, a note that changed as a restricted one left
                // asks, whatever else reads.
                if ids != Some(StandIn::Never) {
                    let one = theirs(&team, "Notes/One.md");
                    assert_eq!(one.as_deref(), Some("# One, edited\n"), "{case}");
                    let three = theirs(&team, "Notes/Three.md");
                    assert_eq!(three.as_deref(), Some("# Three\n"), "{case}");
                }
                assert_eq!(theirs(&team, "Notes/Two.md"), None, "{case}");
                // The delete goes when the file was there before it.
                let boss = inside(&team, "Pay/Boss.md");
                assert_eq!(boss.is_none(), from_the_start, "{case}: {boss:?}");
                // An app saves the other notes, each as a new file.
                for text in ["# secret edit 2\n", "# secret edit 3\n"] {
                    save_new(&team.folder, "Pay/Edit.md", text.as_bytes());
                    team.settle().await;
                    let edit = inside(&team, "Pay/Edit.md");
                    assert_eq!(edit.as_deref(), Some(text), "{case}");
                }
                std::fs::remove_file(team.folder.path("Pay/Later.md")).unwrap();
                team.settle().await;
                assert_eq!(inside(&team, "Pay/Later.md"), None, "{case}");
                // Once it reads, the delete goes, and it asks or uploads.
                mode(&team.folder, "Shut/Never.md", 0o644);
                team.settle().await;
                assert_eq!(leaks(&team), [""; 0], "{case}");
                let held = asked(&team.sync).contains(&"Shut/Never.md".to_owned());
                let went = theirs(&team, "Shut/Never.md").is_some();
                assert!(held || went, "{case}: {:?}", asked(&team.sync));
                assert_eq!(inside(&team, "Pay/Boss.md"), None, "{case}");
            }
        }
    }
}

/// Two files share the note's frontmatter ID, or it has a name sync can't
/// carry: neither is a sign that it was deleted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_sync_leaves_out_isnt_a_deleted_one() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for how in ["twins", "name"] {
            let server = Server::start().await;
            let note: &[u8] = if how == "twins" { NOTE } else { b"# secret\n" };
            let edited: &[u8] = if how == "twins" {
                EDITED
            } else {
                b"# secret, edited\n"
            };
            let mut team = on(&server, ids, &[("Pay/Boss.md", note)]).await;
            rename(&team.folder, "Pay/Boss.md", "Moved.md");
            team.folder.write("Moved.md", edited);
            // A component of 256 bytes breaks the path rules, and a file
            // system that counts UTF-16 still takes it.
            let long = format!("{}.md", "é".repeat(127));
            let refused = if how == "twins" {
                team.folder.write("Twin.md", edited);
                None
            } else if std::fs::rename(team.folder.path("Moved.md"), team.folder.path(&long)).is_ok()
            {
                Some(long)
            } else {
                continue;
            };
            team.settle().await;
            team.settle().await;
            let between = asked(&team.sync);
            match refused {
                None => std::fs::remove_file(team.folder.path("Twin.md")).unwrap(),
                Some(long) => rename(&team.folder, &long, "Moved.md"),
            }
            team.settle().await;
            let line = format!(
                "{ids:?} {how}: between {between:?}, asks {:?}, leaks {:?}",
                asked(&team.sync),
                leaks(&team)
            );
            eprintln!("LEFT OUT {line}");
            if !leaks(&team).is_empty() || asked(&team.sync) != ["Moved.md"] {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The note leaves while a page from the server is half applied, when a new
/// file can't be told apart yet.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_that_leaves_during_a_page_asks_after_it() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for replaced in [false, true] {
            let server = Server::start().await;
            let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
            team.grantee_folder.write("Ben.md", b"# From Ben\n");
            let pushed = team.grantee_sync.round(&mut team.grantee.service, 0).await;
            pushed.expect("a round");
            team.sync.kill_after_page();
            let killed = team.sync.pull(&mut team.owner.service, 0).await;
            assert!(killed.is_err(), "the kill: {killed:?}");
            team.sync = WorkspaceSync::open(
                team.folder.engine.clone(),
                team.owner.credentials.clone(),
                team.owner.secrets(),
                &team.folder.registry,
            )
            .expect("the journal opens");
            rename(&team.folder, "Pay/Boss.md", "Moved.md");
            team.folder.write("Moved.md", b"# secret, edited\n");
            if replaced {
                save_new(&team.folder, "Pay/Boss.md", b"# secret, inside\n");
            }
            team.sync.capture().expect("a look");
            team.sync.capture().expect("another look");
            team.settle().await;
            let line = format!(
                "{ids:?} replaced {replaced}: asks {:?}, leaks {:?}",
                asked(&team.sync),
                leaks(&team)
            );
            eprintln!("PAGE {line}");
            if !leaks(&team).is_empty() || asked(&team.sync) != ["Moved.md"] {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A cloud folder takes the note that left off this computer, and only the
/// name tells: another name holds no delete back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_the_cloud_took_away_waits_by_its_name() {
    for ids in EVERY {
        for (name, waits) in [("Boss", true), ("Other", false)] {
            let server = Server::start().await;
            let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
            let cloud = format!(".{name}.md.icloud");
            rename(&team.folder, "Pay/Boss.md", &cloud);
            team.settle().await;
            let inside = team.grantee_folder.files().contains_key("Pay/Boss.md");
            assert_eq!(inside, waits, "{ids:?} {name}: the delete waits");
            if waits {
                rename(&team.folder, &cloud, "Boss.md");
                team.folder.write("Boss.md", b"# secret, edited\n");
                team.settle().await;
                assert_eq!(asked(&team.sync), ["Boss.md"], "{ids:?}");
            }
            assert_eq!(leaks(&team), [""; 0], "{ids:?} {name}");
        }
    }
}

/// A cloud folder takes the marker off this computer: the folder stays
/// restricted and everything goes on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_marker_only_in_the_cloud_stops_nothing() {
    let server = Server::start().await;
    let mut team = on(&server, None, &[("Pay/Boss.md", b"# secret\n")]).await;
    let engine = team.folder.engine.clone();
    engine.stand_in_online_only(Some("Pay/.noura-domain"));
    team.folder.write("Plan.md", b"# Plan, edited\n");
    team.folder.write("Pay/New.md", b"# secret, new\n");
    team.grantee_folder
        .write("Pay/Boss.md", b"# secret, theirs\n");
    team.settle().await;
    assert_eq!(team.folder.files(), team.grantee_folder.files());
    assert_eq!(team.outsider_folder.files()["Plan.md"], b"# Plan, edited\n");
    assert_eq!(leaks(&team), [""; 0]);
    engine.stand_in_online_only(None);
    team.settle().await;
    assert_eq!(team.folder.files(), team.grantee_folder.files());
}

/// Only the marker at its own place counts: one in the cloud somewhere else
/// neither moves the restriction nor ends it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_marker_in_the_cloud_elsewhere_lifts_no_restriction() {
    for moved in [false, true] {
        let server = Server::start().await;
        let mut team = on(&server, None, &[("Pay/Boss.md", b"# secret\n")]).await;
        let elsewhere = Some("Open/.noura-domain");
        team.folder.engine.stand_in_online_only(elsewhere);
        if moved {
            rename(&team.folder, "Pay", "Open");
        } else {
            std::fs::create_dir(team.folder.path("Open")).unwrap();
            rename(&team.folder, "Pay/.noura-domain", "Open/.noura-domain");
        }
        team.folder.write("Pay/New.md", b"# secret, new\n");
        team.settle().await;
        team.settle().await;
        assert_eq!(leaks(&team), [""; 0], "moved {moved}");
        let theirs = team.grantee_folder.files();
        assert!(theirs.contains_key("Pay/New.md"), "moved {moved}: goes on");
        assert!(team.folder.files().contains_key("Pay/.noura-domain"));
        if moved {
            assert_eq!(asked(&team.sync), ["Open/Boss.md"]);
        }
    }
}

/// Windows refuses to read a file that an app opened for itself alone.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_windows_locks_asks_once_it_reads() {
    use std::io::{Seek, Write};
    use std::os::windows::fs::OpenOptionsExt;
    let mut wrong = Vec::new();
    for ids in EVERY {
        for (shown, replaced) in [(true, false), (false, false), (true, true), (false, true)] {
            for to in ["Boss.md", "Moved.md"] {
                let server = Server::start().await;
                let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
                rename(&team.folder, "Pay/Boss.md", to);
                if shown {
                    team.settle().await;
                }
                let mut options = std::fs::File::options();
                let options = options.read(true).write(true).share_mode(0);
                let mut locked = options.open(team.folder.path(to)).unwrap();
                assert!(std::fs::read(team.folder.path(to)).is_err());
                if ids.is_none() {
                    // Its ID still reads, so sync knows which file it is.
                    let files = team.folder.engine.synced_listing().unwrap().files;
                    let file = files.iter().find(|file| file.relative_path == to);
                    assert!(file.is_some_and(|file| file.file_id.is_some()), "{to}");
                }
                if replaced {
                    save_new(&team.folder, "Pay/Boss.md", b"# secret, inside\n");
                }
                team.settle().await;
                locked.rewind().unwrap();
                locked.write_all(b"# secret, edited\n").unwrap();
                locked.sync_all().unwrap();
                team.settle().await;
                drop(locked);
                team.settle().await;
                let line = format!(
                    "{ids:?} shown {shown} replaced {replaced} {to}: asks {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                );
                if !leaks(&team).is_empty() || !asked(&team.sync).contains(&to.to_owned()) {
                    wrong.push(line);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The system tells that the note left before it tells where it went.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_report_that_a_note_left_takes_a_look_around() {
    let mut wrong = Vec::new();
    for ids in EVERY {
        for held in [false, true] {
            let server = Server::start().await;
            let mut team = on(&server, ids, &[("Pay/Boss.md", NOTE)]).await;
            team.sync.follow_changes();
            team.settle().await;
            let from = if held {
                std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
                heard(&team.folder, "Pay/Boss.md");
                team.settle().await;
                team.folder.write("Out.md", EDITED);
                heard(&team.folder, "Out.md");
                team.settle().await;
                assert_eq!(asked(&team.sync), ["Out.md"], "{ids:?}");
                "Out.md"
            } else {
                "Pay/Boss.md"
            };
            rename(&team.folder, from, "Moved.md");
            heard(&team.folder, from);
            team.settle().await;
            let between = asked(&team.sync);
            team.folder.write("Moved.md", b"# secret, edited more\n");
            heard(&team.folder, "Moved.md");
            team.settle().await;
            let line = format!(
                "{ids:?} held {held}: between {between:?}, asks {:?}, leaks {:?}",
                asked(&team.sync),
                leaks(&team)
            );
            eprintln!("REPORT {line}");
            if !leaks(&team).is_empty() || asked(&team.sync) != ["Moved.md"] {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Tells `folder`'s engine that `path` changed, as the native watcher does.
fn heard(folder: &Folder, path: &str) {
    let path = folder.engine.root().join(path);
    folder.engine.inject_watch_event(vec![path]);
    let wait = std::time::Duration::from_millis(1);
    folder.engine.poll_external_changes(wait).expect("reported");
}
