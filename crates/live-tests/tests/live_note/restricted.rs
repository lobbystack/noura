//! A folder that someone restricts while one computer is offline
//! (sync-v2.md §9): two people, each with the whole app over the real
//! server, and one of them restricts the folder on another computer.

use std::path::Path;
use std::time::{Duration, Instant};

use app_core::folder_sync::FolderSyncBackend;
use app_core::sync::workspace::WorkspaceSync;

use super::link::{Link, Quality};
use super::sync_support::{self, Desktop, Folder, Pair, Server, approve};
use super::{Computer, SqliteBackend};

const WORDS: &str = "written on the train";
const NOTES: [&str; 3] = ["Pay/Raise.md", "Pay/2026/Deep.md", "Pay/Offers.md"];

/// Ana's laptop and Ben's desktop, and Ana's computer at work, which runs
/// sync without a window.
struct People {
    /// None while the app is closed.
    ana: Option<Box<Computer>>,
    ben: Box<Computer>,
    link: Link,
    work: Desktop,
    work_sync: WorkspaceSync,
    work_folder: Folder,
    laptop: Desktop,
    laptop_folder: Folder,
    _desktop: Desktop,
    _desktop_folder: Folder,
    _server: Server<SqliteBackend>,
    _proxy: sync_support::Proxy,
    runtime: tokio::runtime::Runtime,
}

/// The files under `at` that hold the words, with what the app keeps.
fn holds_words(at: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(at) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(holds_words(&path));
        } else if std::fs::read(&path)
            .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(WORDS))
        {
            found.push(path.to_string_lossy().into_owned());
        }
    }
    found
}

impl People {
    fn new() -> Box<Self> {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let server = runtime.block_on(Box::pin(Server::start()));
        let mut pair =
            Box::new(runtime.block_on(Box::pin(sync_support::pair_of_accounts_on(server))));
        pair.a.write("Pay/Raise.md", b"raise\n");
        pair.a.write("Pay/2026/Deep.md", b"deep\n");
        runtime.block_on(Box::pin(sync_support::rounds(&mut pair)));
        let mut work = runtime.block_on(Box::pin(approve(
            &pair.server,
            &mut pair.laptop,
            std::slice::from_mut(pair.sync_a.remote_mut().expect("connected")),
        )));
        let workspace = pair.sync_a.workspace();
        let (work_folder, mut work_sync) = runtime.block_on(Box::pin(
            sync_support::downloaded_folder(&mut work.service, workspace, "Work"),
        ));
        for _ in 0..2 {
            runtime
                .block_on(Box::pin(work_sync.round(&mut work.service, 0)))
                .expect("a round");
        }
        runtime.block_on(Box::pin(sync_support::rounds(&mut pair)));
        let link = runtime.block_on(Box::pin(Link::to(
            &pair.server.base,
            Quality::round_trip(40),
        )));
        let Pair {
            server,
            proxy,
            laptop,
            service,
            a,
            sync_a,
            desktop,
            b,
            sync_b,
        } = *pair;
        drop((service, sync_a, sync_b));
        let start = |folder: &Folder, device: &Desktop, base: &str| {
            Box::new(Computer::start(
                folder.app_data.path(),
                folder.dir.path(),
                device,
                base,
                &server.base,
            ))
        };
        let ana = start(&a, &laptop, &link.base);
        let ben = start(&b, &desktop, &server.base);
        Box::new(Self {
            ana: Some(ana),
            ben,
            link,
            work,
            work_sync,
            work_folder,
            laptop,
            laptop_folder: a,
            _desktop: desktop,
            _desktop_folder: b,
            _server: server,
            _proxy: proxy,
            runtime,
        })
    }

    fn ana(&mut self) -> &mut Computer {
        self.ana.as_deref_mut().expect("Ana's app runs")
    }

    fn turn(&mut self) {
        self.ana().harness.step();
        self.ben.harness.step();
        std::thread::sleep(Duration::from_millis(10));
    }

    fn rest(&mut self, time: Duration) {
        let end = Instant::now() + time;
        while Instant::now() < end {
            self.turn();
        }
    }

    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(90);
        while !done(self) {
            self.turn();
            let says = |c: &Computer| FolderSyncBackend::screen(&*c.account).last_error;
            assert!(
                Instant::now() < deadline,
                "{what}: Ana's sync says {:?}, Ben's {:?}, and the words are in {:?}, {:?}",
                self.ana.as_deref().map(says),
                says(&self.ben),
                holds_words(self.laptop_folder.dir.path()),
                holds_words(self.work_folder.dir.path()),
            );
        }
    }

    fn work_rounds(&mut self, times: usize) {
        for _ in 0..times {
            self.runtime
                .block_on(Box::pin(self.work_sync.round(&mut self.work.service, 0)))
                .expect("a round at work");
        }
    }

    /// Fails once anything Ana wrote offline is on Ben's computer.
    fn ben_has_nothing(&self) {
        let seen = holds_words(&self.ben.folder);
        assert!(seen.is_empty(), "Ben holds {seen:?}");
    }
}

fn written_offline_stays_with_its_readers(quits: bool) {
    let mut people = People::new();
    people.until("both sync", |p| {
        p.ana().signed_in_and_syncing() && p.ben.signed_in_and_syncing()
    });
    people.ana().open("Pay");
    people.ana().open("Raise");
    people.ana().typing("today ");
    people.until("Ana's first word arrives", |p| {
        p.ana().in_text_mode() && p.ben.file("Pay/Raise.md").contains("today ")
    });

    // On the train, Ana goes on in the open note, edits a file with another
    // app and adds one.
    people.link.cut();
    people.ana().typing(&format!("{WORDS} "));
    let folder = people.ana().folder.clone();
    std::fs::write(folder.join(NOTES[1]), format!("deep\n{WORDS}\n")).unwrap();
    std::fs::write(folder.join(NOTES[2]), format!("{WORDS}\n")).unwrap();
    people.rest(Duration::from_secs(4));
    people.ben_has_nothing();
    if quits {
        // The old app goes first: one app at a time holds the folder.
        people.ana = None;
        let app_data = people.laptop_folder.app_data.path();
        let again = Box::new(Computer::run(
            app_data,
            &folder,
            people.laptop.secrets.clone(),
        ));
        people.ana = Some(again);
        people.rest(Duration::from_secs(2));
    }

    // Meanwhile Ana restricts the folder to themselves at work.
    people.work_rounds(1);
    people
        .runtime
        .block_on(Box::pin(people.work_sync.restrict_folder(
            &mut people.work.service,
            "Pay",
            &[],
        )))
        .expect("restricted");
    people.work_rounds(3);
    people.until("the folder leaves Ben", |p| {
        !p.ben.folder.join(NOTES[0]).exists()
    });

    people.link.restore();
    people.until("the words reach Ana's computer at work", |p| {
        p.ben_has_nothing();
        p.work_rounds(1);
        NOTES.iter().all(|note| {
            std::fs::read_to_string(p.work_folder.path(note)).is_ok_and(|text| text.contains(WORDS))
        })
    });
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        people.turn();
        people.ben_has_nothing();
    }
    let screen = FolderSyncBackend::screen(&*people.ana().account);
    assert_eq!(
        (screen.pending, screen.conflicts.len(), screen.held.len()),
        (0, 0, 0),
        "nothing waits or asks"
    );
}

#[test]
fn a_folder_restricted_while_you_were_offline_keeps_your_words() {
    written_offline_stays_with_its_readers(false);
}

#[test]
fn a_folder_restricted_after_you_quit_offline_keeps_your_words() {
    written_offline_stays_with_its_readers(true);
}
