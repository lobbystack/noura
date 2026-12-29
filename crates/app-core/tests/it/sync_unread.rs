//! What a look couldn't read says nothing about a restricted file that is
//! missing (docs/workspace-format/sync-v2.md §9): it may be the one that
//! left, so nothing about it is settled until it reads.

use app_core::sync::workspace::WorkspaceSync;
use app_core::sync::workspace::rebuild::HeldChoice;
use local_core::StandIn;
use sync_protocol::records::Level;

use crate::sync_left_copies::reopen;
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

/// One test for each way to report file IDs, so that none takes long on
/// Windows.
macro_rules! each_way {
    ($case:ident) => {
        mod $case {
            use super::StandIn;

            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn as_the_system_reports_ids() {
                Box::pin(super::$case(None)).await;
            }

            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn with_ids_on_request() {
                Box::pin(super::$case(Some(StandIn::OnRequest))).await;
            }

            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn without_ids() {
                Box::pin(super::$case(Some(StandIn::Never))).await;
            }

            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn with_linux_ids() {
                Box::pin(super::$case(Some(StandIn::Linux))).await;
            }
        }
    };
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

/// The ways to report file IDs that differ for a locked file. Windows has
/// its own, so it needs no stand-in for Linux.
#[cfg(unix)]
const LOCKED: [Option<StandIn>; 4] = EVERY;
#[cfg(windows)]
const LOCKED: [Option<StandIn>; 2] = [None, Some(StandIn::Never)];

/// Keeps sync from reading what is at a path until it drops: Windows by an
/// app that opened the file for itself alone, and elsewhere by its
/// permissions.
struct Locked {
    #[cfg(windows)]
    _file: std::fs::File,
    #[cfg(unix)]
    was: (std::path::PathBuf, std::fs::Permissions),
}

impl Locked {
    fn new(folder: &Folder, path: &str) -> Self {
        let path = folder.path(path);
        #[cfg(windows)]
        let locked = {
            use std::os::windows::fs::OpenOptionsExt;
            let mut options = std::fs::File::options();
            let options = options.read(true).write(true).share_mode(0);
            let _file = options.open(&path).unwrap();
            Self { _file }
        };
        #[cfg(unix)]
        let locked = {
            use std::os::unix::fs::PermissionsExt;
            let was = std::fs::metadata(&path).unwrap().permissions();
            std::fs::set_permissions(&path, PermissionsExt::from_mode(0o000)).unwrap();
            Self {
                was: (path.clone(), was),
            }
        };
        assert!(std::fs::read(&path).is_err(), "{path:?} is locked");
        locked
    }
}

#[cfg(unix)]
impl Drop for Locked {
    fn drop(&mut self) {
        let (path, was) = &self.was;
        std::fs::set_permissions(path, was.clone()).unwrap();
    }
}

/// The note only moves between places in restricted folders while an app
/// has it locked, and leaves before the next look.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_note_that_moves_inside_while_locked_asks_when_it_leaves() {
    let mut wrong = Vec::new();
    // What moves, where to, what then doesn't open, and the note there.
    for (from, to, shut, note) in [
        (
            "Pay/In/Boss.md",
            "Pay/In/Raise.md",
            "Pay/In/Raise.md",
            "Pay/In/Raise.md",
        ),
        ("Pay/In", "Pay/Out", "Pay/Out/Boss.md", "Pay/Out/Boss.md"),
        // Windows has no lock for a folder.
        #[cfg(unix)]
        ("Pay/In", "Pay/Out", "Pay/Out", "Pay/Out/Boss.md"),
        ("Pay/In/Boss.md", "Hr/Boss.md", "Hr/Boss.md", "Hr/Boss.md"),
        ("Pay/In", "Hr/Out", "Hr/Out/Boss.md", "Hr/Out/Boss.md"),
    ] {
        for ids in LOCKED {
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
            let locked = Locked::new(&team.folder, shut);
            team.settle().await;
            let stays = team.grantee_folder.files().contains_key("Pay/In/Boss.md");
            drop(locked);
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
    for ids in LOCKED {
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
            let locked = Locked::new(&team.folder, "Pay/Other.md");
            if before {
                team.settle().await;
            }
            std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
            team.settle().await;
            let waits = team.grantee_folder.files().contains_key("Pay/Boss.md");
            eprintln!("OTHER {ids:?} before {before} edited {edited}: waits {waits}");
            let unclear = ids == Some(StandIn::Never) && edited && !before;
            assert_eq!(waits, unclear, "{ids:?} {before} {edited}");
            drop(locked);
            team.settle().await;
            let theirs = team.grantee_folder.files();
            assert!(!theirs.contains_key("Pay/Boss.md"), "{ids:?}: it goes");
            assert!(theirs.contains_key("Pay/Other.md"), "{ids:?}: it stays");
        }
    }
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
async fn a_file_windows_locks_asks_once_it_reads(ids: Option<StandIn>) {
    use std::io::{Seek, Write};
    use std::os::windows::fs::OpenOptionsExt;
    let mut wrong = Vec::new();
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
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[cfg(windows)]
each_way!(a_file_windows_locks_asks_once_it_reads);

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

/// A file that waits for your answer goes on somewhere else, while the
/// system won't say what is at its old place, or something else is there.
async fn a_held_file_waits_wherever_it_goes(ids: Option<StandIn>) {
    let mut wrong = Vec::new();
    for how in [
        "no answer",
        "closed folder",
        "new file",
        "backup",
        "over another",
    ] {
        if cfg!(not(unix)) && how == "closed folder" {
            continue;
        }
        let server = Server::start().await;
        let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
        std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
        team.settle().await;
        team.folder.write("Out/Boss.md", b"# secret\n");
        team.settle().await;
        let first = asked(&team.sync);
        // An edit no journal knows, so only the hold tells.
        save_new(&team.folder, "Out/Boss.md", b"# secret, edited\n");
        team.settle().await;
        let to = match how {
            "backup" => "Out/Boss.old.md",
            "over another" => "Plan.md",
            _ => "Other/Boss 2.md",
        };
        rename(&team.folder, "Out/Boss.md", to);
        match how {
            "no answer" => team.folder.engine.stand_in_no_answer(Some("Out/Boss.md")),
            "new file" => team.folder.write("Out/Boss.md", b"# another one\n"),
            "backup" => team.folder.write("Out/Boss.md", b"# secret, saved again\n"),
            "over another" => {}
            _ => shut(&team.folder, "Out", true),
        }
        team.sync.capture().expect("a look");
        team.folder.engine.stand_in_no_answer(None);
        team.settle().await;
        save_new(&team.folder, to, b"# secret, edited more\n");
        team.settle().await;
        shut(&team.folder, "Out", false);
        team.settle().await;
        let asks = asked(&team.sync);
        let line = format!(
            "{ids:?} {how}: first {first:?}, asks {asks:?}, leaks {:?}",
            leaks(&team)
        );
        eprintln!("WHEREVER {line}");
        if !asks.iter().any(|path| path == to) || !leaks(&team).is_empty() {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

each_way!(a_held_file_waits_wherever_it_goes);

/// Closes a folder to everyone, or opens it again.
fn shut(folder: &Folder, path: &str, closed: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if closed { 0 } else { 0o755 };
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(folder.path(path), mode).unwrap();
    }
    #[cfg(not(unix))]
    let _ = (folder, path, closed);
}

/// A note moves into a restricted folder while a member's file holds an edit
/// sync hasn't read, and the system won't say what is at its new place.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_members_edit_follows_its_note_without_an_answer() {
    for ids in EVERY {
        let server = Server::start().await;
        let mut team = on(&server, ids, &[]).await;
        team.grantee_folder.engine.stand_in_file_ids(ids);
        rename(&team.folder, "Plan.md", "Pay/Plan.md");
        for _ in 0..3 {
            let round = team.sync.round(&mut team.owner.service, 0).await;
            round.expect("a round");
        }
        let edited = b"# Plan\nwritten meanwhile\n";
        team.grantee_folder.write("Plan.md", edited);
        let member = &team.grantee_folder.engine;
        member.stand_in_no_answer(Some("Pay/Plan.md"));
        let pulled = team.grantee_sync.pull(&mut team.grantee.service, 0).await;
        pulled.expect("pulled");
        team.grantee_folder.engine.stand_in_no_answer(None);
        team.settle().await;
        eprintln!(
            "MEMBER {ids:?}: asks {:?}, conflicts {}, member {:?}, owner {:?}",
            asked(&team.grantee_sync),
            team.grantee_sync.conflicts().len(),
            team.grantee_folder.files().keys(),
            String::from_utf8_lossy(&team.folder.files()["Pay/Plan.md"]),
        );
        assert_eq!(team.folder.files()["Pay/Plan.md"], edited, "{ids:?}");
        assert!(!team.outsider_folder.files().contains_key("Plan.md"));
    }
}

/// What someone does with a restricted note, one step per look: where it was
/// and is after the step, and what it then holds.
type Steps = &'static [(&'static str, &'static str, &'static str)];

/// Deleted, put back elsewhere, saved, renamed and saved again.
const PUT_BACK: Steps = &[
    ("Pay/Boss.md", "", ""),
    ("", "Out/Boss.md", "# secret\n"),
    ("Out/Boss.md", "Out/Boss.md", "# secret, 1\n"),
    ("Out/Boss.md", "Other/new.md", ""),
    ("Other/new.md", "Other/new.md", "# secret, 2\n"),
];

/// Saved inside twice, moved out under another name and saved there.
const MOVED_OUT: Steps = &[
    ("Pay/Boss.md", "Pay/Boss.md", "# secret, 1\n"),
    ("Pay/Boss.md", "Pay/Boss.md", "# secret, 2\n"),
    ("Pay/Boss.md", "Other/new.md", ""),
    ("Other/new.md", "Other/new.md", "# secret, 3\n"),
];

/// For one look, after any step, the system tells no ID of the note's file,
/// says nothing about the place it left, or doesn't let sync read it.
async fn one_look_without_an_answer(ids: Option<StandIn>, name: &str, steps: Steps) {
    let mut runs = Vec::new();
    for fault in ["no id", "no answer", "locked"] {
        for at in 0..steps.len() {
            // Nothing says where a file came from that sync never read
            // before its text changed.
            if (name, fault, at) != ("put back", "locked", 1) {
                runs.push((fault, at));
            }
        }
    }
    let mut wrong = Vec::new();
    for (fault, at) in runs {
        let server = Server::start().await;
        let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
        let mut place = "";
        for (index, (from, to, text)) in steps.iter().enumerate() {
            if to.is_empty() {
                std::fs::remove_file(team.folder.path(from)).unwrap();
            } else {
                if !from.is_empty() && from != to {
                    rename(&team.folder, from, to);
                }
                if !text.is_empty() {
                    std::fs::create_dir_all(team.folder.path(to).parent().unwrap()).unwrap();
                    save_new(&team.folder, to, text.as_bytes());
                }
            }
            place = to;
            let engine = &team.folder.engine;
            let mut locked = None;
            if index == at {
                match fault {
                    "no id" => engine.stand_in_no_id(Some(to)),
                    "no answer" => engine.stand_in_no_answer(Some(from)),
                    _ if !to.is_empty() => locked = Some(Locked::new(&team.folder, to)),
                    _ => {}
                }
            }
            team.sync.capture().expect("a look");
            drop(locked);
            team.folder.engine.stand_in_no_id(None);
            team.folder.engine.stand_in_no_answer(None);
            // The next step comes before another look when this one was the
            // odd one out.
            if index != at {
                team.settle().await;
            }
        }
        team.settle().await;
        let line = format!(
            "{ids:?} {name}, {fault} after step {at}: asks {:?}, leaks {:?}",
            asked(&team.sync),
            leaks(&team)
        );
        eprintln!("ONCE {line}");
        if asked(&team.sync) != [place] || !leaks(&team).is_empty() {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_look_without_an_answer_after_a_file_is_put_back() {
    Box::pin(one_look_without_an_answer(None, "put back", PUT_BACK)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_look_without_an_answer_after_a_file_is_put_back_on_linux() {
    Box::pin(one_look_without_an_answer(
        Some(StandIn::Linux),
        "put back",
        PUT_BACK,
    ))
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_look_without_an_answer_after_a_file_moves_out() {
    Box::pin(one_look_without_an_answer(None, "moved out", MOVED_OUT)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_look_without_an_answer_after_a_file_moves_out_on_linux() {
    Box::pin(one_look_without_an_answer(
        Some(StandIn::Linux),
        "moved out",
        MOVED_OUT,
    ))
    .await;
}

/// A note goes to a place outside the workspace, its delete reaches everyone,
/// Noura starts again, and the note comes back elsewhere with other text. Its
/// file ID still tells, until you say it may go out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_id_is_known_until_you_answer() {
    for ids in [None, Some(StandIn::OnRequest), Some(StandIn::Linux)] {
        let server = Server::start().await;
        let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
        rename(&team.folder, "Pay/Boss.md", "../Boss.md");
        team.settle().await;
        assert!(!team.grantee_folder.files().contains_key("Pay/Boss.md"));
        reopen(&mut team);
        team.folder.engine.stand_in_file_ids(ids);
        team.settle().await;
        std::fs::write(team.folder.path("../Boss.md"), "# secret, edited\n").unwrap();
        rename(&team.folder, "../Boss.md", "Other.md");
        team.settle().await;
        assert_eq!(asked(&team.sync), ["Other.md"], "{ids:?}");
        assert_eq!(leaks(&team), [""; 0], "{ids:?}");

        let rid = team.sync.held()[0].0;
        let yes = team.sync.resolve_held(rid, HeldChoice::KeepMine);
        yes.expect("sent");
        for text in ["# secret, shared\n", "# secret, shared again\n"] {
            std::fs::write(team.folder.path("Other.md"), text).unwrap();
            team.settle().await;
            assert_eq!(asked(&team.sync), [""; 0], "{ids:?}: asks once");
            let theirs = &team.outsider_folder.files()["Other.md"];
            assert_eq!(theirs, text.as_bytes(), "{ids:?}");
        }
    }
}

/// An app that saves by replacing the file leaves an ID behind each time.
/// Those no file has any more go, and one that is still somewhere stays.
#[cfg(any(target_os = "macos", windows))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn many_saves_keep_the_list_of_file_ids_short() {
    let server = Server::start().await;
    let files: [(&str, &[u8]); 2] = [("Pay/Boss.md", b"# 0\n"), ("Pay/Gone.md", b"# secret\n")];
    let mut team = on(&server, None, &files).await;
    rename(&team.folder, "Pay/Gone.md", "../Gone.md");
    team.sync.capture().expect("a look");
    let mut most = 0;
    for n in 1..=1_100 {
        save_new(&team.folder, "Pay/Boss.md", format!("# {n}\n").as_bytes());
        team.sync.capture().expect("a look");
        most = most.max(team.sync.listed_file_ids());
    }
    let left = team.sync.listed_file_ids();
    assert!(
        (900..=1_001).contains(&most) && left < 200,
        "{most}, {left}"
    );
    std::fs::write(team.folder.path("../Gone.md"), "# secret, edited\n").unwrap();
    rename(&team.folder, "../Gone.md", "Other.md");
    team.settle().await;
    assert_eq!(asked(&team.sync), ["Other.md"]);
    assert_eq!(leaks(&team), [""; 0]);
}

/// A name sync can't carry, here one that is no Windows alias, sits in the
/// workspace. It is no file that didn't read: edits of restricted notes still
/// go out, and a held file that is saved and renamed still waits.
async fn a_name_sync_cant_carry_hides_nothing(ids: Option<StandIn>) {
    let mut wrong = Vec::new();
    for at in ["", "Pay/", "Out/"] {
        let server = Server::start().await;
        let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
        team.folder.write("Pay/Other.md", b"# other secret\n");
        team.folder.set_windows_sync_names(true);
        team.settle().await;
        std::fs::remove_file(team.folder.path("Pay/Boss.md")).unwrap();
        team.settle().await;
        team.folder.write("Out/Boss.md", b"# secret\n");
        team.settle().await;
        let odd = team.folder.dir.path().join(at).join("\u{f0ff}");
        std::fs::write(odd, "").unwrap();
        save_new(&team.folder, "Out/Boss.md", b"# secret, edited\n");
        let edited = b"# other secret, edited\n";
        save_new(&team.folder, "Pay/Other.md", edited);
        team.settle().await;
        let arrived = team.grantee_folder.files()["Pay/Other.md"] == edited;
        rename(&team.folder, "Out/Boss.md", "Other/new.md");
        team.settle().await;
        let line = format!(
            "{ids:?} {at:?}: arrived {arrived}, asks {:?}, leaks {:?}",
            asked(&team.sync),
            leaks(&team)
        );
        eprintln!("NAME {line}");
        if !arrived || asked(&team.sync) != ["Other/new.md"] || !leaks(&team).is_empty() {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

each_way!(a_name_sync_cant_carry_hides_nothing);

/// Something in the workspace that sync leaves out for good, there before or
/// since the same moment, keeps nothing about the restricted folder from
/// going on: saves by replacing, a move out under a new name, and a delete.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_sync_leaves_out_for_good_holds_nothing_up() {
    let kinds = [
        "a link",
        "a closed folder",
        "a file only in the cloud",
        "a locked file",
        #[cfg(target_os = "macos")]
        "a long name",
        "a name sync can't carry",
        #[cfg(target_os = "linux")]
        "a name that is no text",
    ];
    let mut wrong = Vec::new();
    for ids in EVERY {
        for kind in kinds {
            for before in [true, false] {
                let server = Server::start().await;
                let files: [(&str, &[u8]); 2] =
                    [("Pay/Boss.md", b"# secret\n"), ("Pay/Gone.md", b"# gone\n")];
                let mut team = on(&server, ids, &files).await;
                team.folder.set_windows_sync_names(kind.contains("carry"));
                let root = team.folder.dir.path().to_owned();
                let put = |folder: &Folder| match kind {
                    "a link" => std::os::unix::fs::symlink("Plan.md", root.join("Link.md")),
                    "a closed folder" => {
                        folder.write("Shut/In.md", b"# in\n");
                        shut(folder, "Shut", true);
                        Ok(())
                    }
                    "a file only in the cloud" => std::fs::write(root.join(".Cloud.md.icloud"), ""),
                    "a locked file" => {
                        folder.write("Locked.md", b"# locked\n");
                        shut(folder, "Locked.md", true);
                        Ok(())
                    }
                    // Linux takes 255 bytes at most.
                    #[cfg(target_os = "macos")]
                    "a long name" => {
                        std::fs::write(root.join(format!("{}.md", "é".repeat(127))), "x")
                    }
                    // APFS takes no such name.
                    #[cfg(target_os = "linux")]
                    "a name that is no text" => {
                        use std::os::unix::ffi::OsStrExt;
                        std::fs::write(root.join(std::ffi::OsStr::from_bytes(b"\xff.md")), "")
                    }
                    _ => std::fs::write(root.join("\u{f0ff}"), ""),
                };
                if before {
                    put(&team.folder).unwrap();
                    team.settle().await;
                }
                save_new(&team.folder, "Pay/Boss.md", b"# secret, 1\n");
                if !before {
                    put(&team.folder).unwrap();
                }
                team.settle().await;
                let theirs = team.grantee_folder.files();
                let arrived = theirs["Pay/Boss.md"] == b"# secret, 1\n";
                std::fs::remove_file(team.folder.path("Pay/Gone.md")).unwrap();
                team.settle().await;
                let deleted = !team.grantee_folder.files().contains_key("Pay/Gone.md");
                rename(&team.folder, "Pay/Boss.md", "Other/new.md");
                team.settle().await;
                save_new(&team.folder, "Other/new.md", b"# secret, 2\n");
                team.settle().await;
                let asks = asked(&team.sync);
                let line = format!(
                    "{ids:?} {kind}, before {before}: arrived {arrived}, deleted {deleted}, \
                     asks {asks:?}, leaks {:?}",
                    leaks(&team)
                );
                eprintln!("STAYS {line}");
                shut(
                    &team.folder,
                    if kind.contains("folder") { "Shut" } else { "" },
                    false,
                );
                // Without file IDs, what appears unread together with a save
                // may be the note that was there: the save waits, or it asks.
                let unsure = ids == Some(StandIn::Never) && !before;
                let asks_all = asks.iter().any(|path| path == "Other/new.md");
                let calm = arrived && asks.len() == 1;
                if !(deleted && asks_all && leaks(&team).is_empty() && (calm || unsure)) {
                    wrong.push(line);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An app saves a note that waits, and keeps the old file as a backup. Both
/// hold restricted text, so both ask, and an answer about one sends only
/// that one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_note_and_its_backup_both_ask() {
    for ids in EVERY {
        let server = Server::start().await;
        let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
        rename(&team.folder, "Pay/Boss.md", "Out.md");
        team.settle().await;
        assert_eq!(asked(&team.sync), ["Out.md"], "{ids:?}");
        rename(&team.folder, "Out.md", "Out.bak");
        team.folder.write("Out.md", b"# secret, saved\n");
        team.sync.capture().expect("a look");
        assert_eq!(asked(&team.sync), ["Out.bak", "Out.md"], "{ids:?}");
        reopen(&mut team);
        team.folder.engine.stand_in_file_ids(ids);
        team.settle().await;
        assert_eq!(asked(&team.sync), ["Out.bak", "Out.md"], "{ids:?}");
        assert_eq!(leaks(&team), [""; 0], "{ids:?}");

        let held = team.sync.held().into_iter();
        for (rid, _) in held.filter(|(_, path)| path == "Out.md") {
            let yes = team.sync.resolve_held(rid, HeldChoice::KeepMine);
            yes.expect("sent");
        }
        let reviews = team.sync.moves_for_review().to_vec().into_iter();
        for review in reviews.filter(|review| review.path == "Out.md") {
            team.sync.confirm_move_as_asked(review.rid);
        }
        team.settle().await;
        assert_eq!(leaks(&team), ["Out.md"], "{ids:?}");
        assert_eq!(asked(&team.sync), ["Out.bak"], "{ids:?}");
    }
}

/// A restricted note leaves under its own name and is edited there by an app
/// that replaces the file, all between two looks. It asks, also where a
/// public note of that name was.
async fn a_note_that_keeps_its_name_asks(ids: Option<StandIn>) {
    let mut wrong = Vec::new();
    for closed in [true, false] {
        for over in [false, true] {
            let server = Server::start().await;
            let mut team = on(&server, ids, &[("Pay/Boss.md", b"# secret\n")]).await;
            if over {
                team.folder.write("Out/Boss.md", b"# Public\n");
                team.settle().await;
            }
            rename(&team.folder, "Pay/Boss.md", "Out/Boss.md");
            save_new(&team.folder, "Out/Boss.md", b"# secret, edited\n");
            if closed {
                reopen(&mut team);
                team.folder.engine.stand_in_file_ids(ids);
            }
            team.settle().await;
            if asked(&team.sync) != ["Out/Boss.md"] || !leaks(&team).is_empty() {
                wrong.push(format!(
                    "{ids:?} closed {closed}, over {over}: asks {:?}, leaks {:?}",
                    asked(&team.sync),
                    leaks(&team)
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

each_way!(a_note_that_keeps_its_name_asks);

/// A restricted note goes into a chat's `files` folder under another name
/// and is edited there by an app that replaces the file, all between two
/// looks. Noura gives such a file no identity, but the ID in its text still
/// says where it came from. A copy you make while the note stays syncs.
async fn a_note_put_in_a_chats_files_asks(ids: Option<StandIn>) {
    const NOTE: &str = "---\nid: note_01j9z3y7q8r2s4t6v8w0x2y4z6\ntype: note\n---\n";
    const THERE: &str = "Chats/plan--abc123/files/Other.md";
    let before = format!("{NOTE}# secret\n");
    let after = format!("{NOTE}# secret, edited\n");
    for closed in [true, false] {
        let server = Server::start().await;
        let mut team = on(&server, ids, &[("Pay/Boss.md", before.as_bytes())]).await;
        rename(&team.folder, "Pay/Boss.md", THERE);
        save_new(&team.folder, THERE, after.as_bytes());
        if closed {
            reopen(&mut team);
            team.folder.engine.stand_in_file_ids(ids);
        }
        team.settle().await;
        assert_eq!(asked(&team.sync), [THERE], "{ids:?} closed {closed}");
        assert!(leaks(&team).is_empty(), "{ids:?} closed {closed}");
    }

    for at_first in ["Pay/Boss.md", "Boss.md"] {
        let server = Server::start().await;
        let mut team = on(&server, ids, &[(at_first, before.as_bytes())]).await;
        if at_first != "Pay/Boss.md" {
            rename(&team.folder, at_first, "Pay/Boss.md");
            team.settle().await;
        }
        team.folder.write(THERE, after.as_bytes());
        team.settle().await;
        assert!(asked(&team.sync).is_empty(), "{ids:?} from {at_first}");
        assert!(leaks(&team).contains(&THERE.to_owned()), "{ids:?}");
    }
}

each_way!(a_note_put_in_a_chats_files_asks);
