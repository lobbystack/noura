//! This version beside another one, as two people have it while one of them
//! hasn't updated yet. `NOURA_PEER_BINARY` names the other version's build
//! of these tests, whose `peer` runs as Ben in a process of its own.
//! Without it, both sides run this version.

use std::io::{BufRead as _, Write as _};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use app_core::folder_sync::FolderSyncBackend;

use super::link::{Link, Quality};
use super::sync_support::{self, Pair, Server};
use super::{Computer, SqliteBackend};

/// The other version's computer.
struct Peer {
    process: Child,
    answers: Receiver<serde_json::Value>,
    folder: std::path::PathBuf,
}

/// Which build a computer runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Version {
    This,
    Other,
}

impl Peer {
    fn start(at: &std::path::Path, version: Version) -> Self {
        let binary = std::env::var_os("NOURA_PEER_BINARY")
            .filter(|_| version == Version::Other)
            .map_or_else(|| std::env::current_exe().unwrap(), Into::into);
        let mut process = Command::new(binary)
            .args(["--exact", "peer", "--ignored", "--nocapture"])
            .env("NOURA_PEER", at)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = std::io::BufReader::new(process.stdout.take().unwrap());
        let (send, answers) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                if let Some(answer) = line.strip_prefix("peer: ") {
                    let _ = send.send(serde_json::from_str(answer).unwrap());
                }
            }
        });
        Self {
            process,
            answers,
            folder: std::path::PathBuf::new(),
        }
    }

    fn tell(&mut self, command: &str) {
        let input = self.process.stdin.as_mut().unwrap();
        writeln!(input, "{command}").unwrap();
    }

    fn ask(&mut self, command: &str) -> serde_json::Value {
        while self.answers.try_recv().is_ok() {}
        self.tell(command);
        self.answers
            .recv_timeout(Duration::from_secs(30))
            .expect("the peer answers")
    }

    /// Quits the app and waits until it's gone.
    fn quit(&mut self) {
        self.tell("quit");
        assert!(self.process.wait().unwrap().success(), "it quits");
    }

    fn file(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.folder.join(name)).ok()
    }

    /// The format of the folder's sync journal, and the ID it got when its
    /// sync first started: one that starts again gets another.
    fn journal(&self) -> Option<(u64, String)> {
        let journals = std::fs::read_dir(self.folder.join(".noura/sync")).ok()?;
        let text = journals
            .flatten()
            .find_map(|device| std::fs::read_to_string(device.path().join("journal.json")).ok())?;
        let state = serde_json::Deserializer::from_str(&text[text.find('{')?..])
            .into_iter::<serde_json::Value>()
            .next()?
            .ok()?;
        Some((
            state["version"].as_u64()?,
            state["replica"].as_str()?.to_owned(),
        ))
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Ana on this version and Ben on the other.
struct Mixed {
    ana: Computer,
    ben: Peer,
    link_b: Link,
    /// Ana's other computer, on the other version too.
    second: Option<(Peer, Link)>,
    /// The server's database.
    database: std::path::PathBuf,
    /// The folder that says how Ben's app starts.
    at: tempfile::TempDir,
    _kept: Box<dyn std::any::Any>,
}

impl Mixed {
    fn new() -> Self {
        Self::with(Version::Other)
    }

    fn with(version: Version) -> Self {
        Self::pair(version, 10_000, false, |_| true)
    }

    /// A pair whose devices `fits` takes, on a server where a checkpoint
    /// falls due every `entries` log entries.
    fn pair(
        version: Version,
        entries: u64,
        second: bool,
        fits: impl Fn(&Pair<SqliteBackend>) -> bool,
    ) -> Self {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let quality = Quality::round_trip(100);
        let (pair, link_a, link_b, third) = runtime.block_on(async {
            let mut pair = loop {
                let server = Server::<SqliteBackend>::start_with_interval(entries).await;
                let pair = sync_support::pair_of_accounts_on(server).await;
                if fits(&pair) {
                    break pair;
                }
            };
            let link_a = Link::to(&pair.server.base, quality).await;
            let link_b = Link::to(&pair.server.base, quality).await;
            let third = if second {
                let mut device = sync_support::approve(
                    &pair.server,
                    &mut pair.laptop,
                    std::slice::from_mut(pair.sync_a.remote_mut().unwrap()),
                )
                .await;
                sync_support::rounds(&mut pair).await;
                let workspace = pair.sync_a.workspace();
                let (folder, _) =
                    sync_support::downloaded_folder(&mut device.service, workspace, "Second").await;
                let link = Link::to(&pair.server.base, quality).await;
                Some((device, folder, link))
            } else {
                None
            };
            (pair, link_a, link_b, third)
        });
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
        } = pair;
        drop((service, sync_a, sync_b));
        let mut ana = Computer::start(
            a.app_data.path(),
            a.dir.path(),
            &laptop,
            &link_a.base,
            &server.base,
        );
        let peer = |device: &sync_support::Desktop, folder: &sync_support::Folder, link: &Link| {
            Computer::prepare(
                folder.app_data.path(),
                folder.dir.path(),
                device,
                &link.base,
                &server.base,
            );
            let at = tempfile::tempdir().unwrap();
            let setup = serde_json::json!({
                "app_data": folder.app_data.path(),
                "folder": folder.dir.path(),
                "secrets": device.secrets.all(),
            });
            std::fs::write(at.path().join("peer.json"), setup.to_string()).unwrap();
            let mut peer = Peer::start(at.path(), version);
            folder.dir.path().clone_into(&mut peer.folder);
            (peer, at)
        };
        let (mut ben, at) = peer(&desktop, &b, &link_b);
        let (mut second, kept) = match third {
            Some((device, folder, link)) => {
                let (peer, at) = peer(&device, &folder, &link);
                (Some((peer, link)), Some((device, folder, at)))
            }
            None => (None, None),
        };
        let limit = Instant::now() + Duration::from_secs(90);
        while !(ana.signed_in_and_syncing()
            && ben.ask("say")["syncing"] == true
            && second
                .as_mut()
                .is_none_or(|(peer, _)| peer.ask("say")["syncing"] == true))
        {
            let sync = FolderSyncBackend::screen(&*ana.account);
            assert!(
                Instant::now() < limit,
                "all sync: Ana's {:?} {:?}, Ben's {}",
                sync.phase,
                sync.last_error,
                ben.ask("say")
            );
            ana.harness.step();
            // A peer draws only while no command comes, so asking again at
            // once could keep its window from ever opening the workspace.
            std::thread::sleep(Duration::from_millis(50));
        }
        ana.open("Plan");
        ben.tell("open Plan");
        if let Some((peer, _)) = &mut second {
            peer.tell("open Plan");
        }
        Self {
            ana,
            ben,
            link_b,
            second,
            database: server.dir.path().join("data").join(sync_support::DATABASE),
            at,
            _kept: Box::new((
                (server, proxy, laptop, desktop),
                (a, b, kept, link_a, runtime),
            )),
        }
    }

    /// How many checkpoints the workspace's own log holds.
    fn checkpoints(&self) -> u64 {
        rusqlite::Connection::open(&self.database)
            .unwrap()
            .query_row("SELECT count(*) FROM checkpoints", [], |row| row.get(0))
            .unwrap()
    }

    /// Quits Ben's app and starts `version` on the same folder.
    fn ben_moves_to(&mut self, version: Version) {
        self.ben.quit();
        self.ben_starts(version);
    }

    fn ben_starts(&mut self, version: Version) {
        let folder = std::mem::take(&mut self.ben.folder);
        self.ben = Peer::start(self.at.path(), version);
        self.ben.folder = folder;
        let started = Instant::now();
        while self.ben.ask("say")["syncing"] != true {
            assert!(
                started.elapsed() < Duration::from_secs(90),
                "Ben syncs again: {}",
                self.ben.ask("say")
            );
            self.rest(Duration::from_millis(50));
        }
        self.ben.tell("open Plan");
    }

    fn rest(&mut self, time: Duration) {
        let end = Instant::now() + time;
        while Instant::now() < end {
            self.ana.harness.step();
            std::thread::sleep(Duration::from_millis(8));
        }
    }

    /// How long until both files and both windows hold the same text, which
    /// passes `check`.
    fn same(&mut self, what: &str, name: &str, check: impl Fn(&str) -> bool) -> Duration {
        let started = Instant::now();
        loop {
            let mine = std::fs::read_to_string(self.ana.folder.join(name)).ok();
            let theirs = self.ben.file(name);
            if let Some(text) = &mine
                && mine == theirs
                && check(text)
                && self.ana.shown() == *text
                && self.ben.ask("say")["shown"] == **text
            {
                return started.elapsed();
            }
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "{what}: Ana {mine:?}, Ben {theirs:?}, Ben's window {}, Ana's sync {:?}",
                self.ben.ask("say"),
                FolderSyncBackend::screen(&*self.ana.account).last_error,
            );
            self.rest(Duration::from_millis(50));
        }
    }
}

#[test]
fn two_versions_write_one_note_together() {
    let mut room = Mixed::new();
    room.ana.typing("Ana ");
    room.same("Ana's first words", "Plan.md", |text| text.contains("Ana "));
    room.ben.tell("type Ben ");
    room.same("Ben's first words", "Plan.md", |text| text.contains("Ben "));

    for _ in 0..60 {
        room.ana.typing("à");
        room.rest(Duration::from_millis(60));
        room.ben.tell("type ß");
        room.rest(Duration::from_millis(60));
    }
    let all = |text: &str| text.matches('à').count() == 60 && text.matches('ß').count() == 60;
    println!(
        "typing met after {:?}",
        room.same("both type", "Plan.md", all)
    );

    room.link_b.cut();
    for _ in 0..10 {
        room.ana.typing("é");
        room.ben.tell("type ñ");
        room.rest(Duration::from_millis(100));
    }
    room.link_b.restore();
    let all = |text: &str| text.matches('é').count() == 10 && text.matches('ñ').count() == 10;
    println!("a drop met after {:?}", room.same("a drop", "Plan.md", all));

    std::fs::write(room.ben.folder.join("Ben's.bin"), vec![7u8; 6 << 20]).unwrap();
    std::fs::write(room.ana.folder.join("Ana's.bin"), vec![9u8; 6 << 20]).unwrap();
    let started = Instant::now();
    let size = |at: std::path::PathBuf| std::fs::metadata(at).map_or(0, |file| file.len());
    while size(room.ana.folder.join("Ben's.bin")) != 6 << 20
        || size(room.ben.folder.join("Ana's.bin")) != 6 << 20
    {
        assert!(
            started.elapsed() < Duration::from_secs(200),
            "attachments: Ana has {} bytes of Ben's, Ben {} of Ana's; Ben says {}; Ana's sync {:?}",
            size(room.ana.folder.join("Ben's.bin")),
            size(room.ben.folder.join("Ana's.bin")),
            room.ben.ask("say"),
            FolderSyncBackend::screen(&*room.ana.account),
        );
        room.rest(Duration::from_millis(100));
    }
    println!("attachments met after {:?}", started.elapsed());

    room.ana.typing("last ");
    room.same("still live", "Plan.md", |text| text.contains("last "));
    assert_eq!(room.ben.ask("say")["conflicts"], 0);
}

/// Two people write for `MINUTES` in one open note, long enough for a
/// version that keeps every edit of a session (0.7.1) to run out of its
/// allowance. Once they stop, its device catches up and misses nothing.
#[test]
#[ignore = "takes most of an hour, for the other version's build"]
fn an_older_version_catches_up_after_a_long_session() {
    let minutes = std::env::var("MINUTES").map_or(30, |n| n.parse().expect("a number"));
    // The lowest device writes the snapshots that the other one checks.
    let mut room = Mixed::pair(Version::Other, 10_000, false, |pair| {
        pair.sync_a.device() < pair.sync_b.device()
    });
    room.ana.typing("Ana ");
    room.same("Ana's first words", "Plan.md", |text| text.contains("Ana "));
    room.ben.tell("type Ben ");
    room.same("Ben's first words", "Plan.md", |text| text.contains("Ben "));
    let started = Instant::now();
    let (mut words, mut told) = (0usize, Instant::now());
    let count = |text: &str, word: &str| text.matches(word).count();
    while started.elapsed() < Duration::from_secs(60 * minutes) {
        room.ana.typing("ab ");
        room.rest(Duration::from_millis(250));
        room.ben.tell("type cd ");
        room.rest(Duration::from_millis(250));
        words += 1;
        if told.elapsed() >= Duration::from_secs(60) {
            told = Instant::now();
            let (ana, ben) = (room.ana.file("Plan.md"), room.ben.file("Plan.md").unwrap());
            println!(
                "{:.0?}: {words} words each; Ben's file has {} of Ana's, Ana's {} of Ben's",
                started.elapsed(),
                count(&ben, "ab "),
                count(&ana, "cd ")
            );
        }
    }
    let stopped = Instant::now();
    loop {
        let (ana, ben) = (room.ana.file("Plan.md"), room.ben.file("Plan.md").unwrap());
        if ana == ben && count(&ana, "ab ") == words && count(&ana, "cd ") == words {
            break;
        }
        assert!(
            stopped.elapsed() < Duration::from_secs(3_600),
            "Ana has {} and {} of {words} words, Ben {} and {}",
            count(&ana, "ab "),
            count(&ana, "cd "),
            count(&ben, "ab "),
            count(&ben, "cd ")
        );
        room.rest(Duration::from_secs(1));
    }
    println!(
        "both hold all {words} words of each after {:.0?}",
        stopped.elapsed()
    );
    assert_eq!(room.ben.ask("say")["conflicts"], 0);
}

/// Ben writes on one version, quits with words nobody else has, and goes on
/// with the other version in the same folder.
fn ben_changes_version(from: Version, to: Version) {
    let mut room = Mixed::with(from);
    room.ana.typing("Ana ");
    room.same("Ana's first words", "Plan.md", |text| text.contains("Ana "));
    room.ben.tell("type Ben ");
    room.same("Ben's first words", "Plan.md", |text| text.contains("Ben "));
    for _ in 0..40 {
        room.ana.typing("à");
        room.ben.tell("type ß");
        room.rest(Duration::from_millis(600));
    }
    let all = |text: &str| text.matches('à').count() == 40 && text.matches('ß').count() == 40;
    room.same("both type", "Plan.md", all);
    room.link_b.cut();
    room.ben.tell("type unsent ");
    room.ana.typing("meanwhile ");
    room.rest(Duration::from_secs(3));
    room.link_b.restore();
    room.ben_moves_to(to);
    println!(
        "{from:?} to {to:?}: Ben syncs again: {}",
        room.ben.ask("say")
    );
    let met = room.same("the change of version", "Plan.md", |text| {
        text.contains("unsent ") && text.contains("meanwhile ") && all(text)
    });
    room.ben.tell("type after ");
    room.same("words after it", "Plan.md", |text| text.contains("after "));
    println!("{from:?} to {to:?}: met after {met:?}");
    assert_eq!(room.ben.ask("say")["conflicts"], 0);
}

#[test]
fn a_folder_an_older_version_wrote_goes_on_after_the_update() {
    ben_changes_version(Version::Other, Version::This);
}

/// Ben goes back to the older version. One that can't read this one's journal
/// starts its sync again from the files.
#[test]
#[ignore = "needs the other version's build"]
fn going_back_to_an_older_version_goes_on() {
    let mut room = Mixed::with(Version::This);
    room.ana.typing("Ana ");
    room.same("Ana's first words", "Plan.md", |text| text.contains("Ana "));
    room.ben.tell("type Ben ");
    room.same("Ben's first words", "Plan.md", |text| text.contains("Ben "));
    room.ben_moves_to(Version::Other);
    room.ana.typing("meanwhile ");
    let met = room.same("going back", "Plan.md", |text| text.contains("meanwhile "));
    room.ben.tell("type after ");
    room.same("words after it", "Plan.md", |text| text.contains("after "));
    println!("met after {met:?}");
    let screen = room.ben.ask("say");
    assert_eq!(
        (&screen["conflicts"], &screen["held"]),
        (&0.into(), &0.into())
    );
}

/// The same with words that never left Ben's computer. A version that reads
/// this one's journal goes on with it, so his words and Ana's meet. An older
/// one starts its sync again: his version stays in his file and waits for his
/// choice, and Ana's stays as it is.
#[test]
#[ignore = "needs the other version's build"]
fn going_back_with_unsent_words_loses_none() {
    let mut room = Mixed::with(Version::This);
    room.ana.typing("Ana ");
    room.same("Ana's first words", "Plan.md", |text| text.contains("Ana "));
    room.ben.tell("type Ben ");
    room.same("Ben's first words", "Plan.md", |text| text.contains("Ben "));
    room.link_b.cut();
    room.ben.tell("type unsent ");
    room.ana.typing("meanwhile ");
    room.rest(Duration::from_secs(3));
    room.ben.quit();
    assert!(!room.ana.file("Plan.md").contains("unsent "), "it's unsent");
    let before = room.ben.journal().expect("a journal");
    room.link_b.restore();
    room.ben_starts(Version::Other);
    let once = |text: &str| {
        ["Ana ", "Ben ", "unsent ", "meanwhile "]
            .iter()
            .all(|words| text.matches(words).count() == 1)
    };
    let started = Instant::now();
    let asks = loop {
        if room.ben.ask("say")["held"] == 1 {
            break true;
        }
        if once(&room.ana.file("Plan.md")) && room.ben.file("Plan.md").is_some_and(|b| once(&b)) {
            break false;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the words meet or he's asked: {}",
            room.ben.ask("say")
        );
        room.rest(Duration::from_millis(50));
    };
    room.rest(Duration::from_secs(10));
    let after = room.ben.journal().expect("a journal");
    println!("{before:?} to {after:?}, asks: {asks}");
    assert_eq!(asks, before.0 != after.0, "only an older version asks");
    if !asks {
        assert_eq!(before, after, "it goes on with the journal it found");
        room.same("everyone's words", "Plan.md", once);
        let screen = room.ben.ask("say");
        assert_eq!(
            (&screen["conflicts"], &screen["held"]),
            (&0.into(), &0.into())
        );
        room.ben.tell("type after ");
        room.same("words after it", "Plan.md", |text| {
            once(text) && text.contains("after ")
        });
        return;
    }
    let (ana, ben) = (room.ana.file("Plan.md"), room.ben.file("Plan.md").unwrap());
    assert!(ben.contains("unsent ") && ben.contains("Ben "), "{ben}");
    assert!(
        ana.contains("meanwhile ") && !ana.contains("unsent "),
        "{ana}"
    );
}

/// Ben, and Ana's other computer when `both`, go offline on the older
/// version with words nobody else has. Ana writes past three checkpoints,
/// below which her app keeps no history, and they come back.
fn back_from_before_the_checkpoint(both: bool) {
    let mut room = Mixed::pair(Version::Other, 40, both, |_| true);
    room.ana.typing("Ana ");
    room.same("Ana's first words", "Plan.md", |text| text.contains("Ana "));
    room.ben.tell("type Ben ");
    room.same("Ben's first words", "Plan.md", |text| text.contains("Ben "));
    if let Some((peer, _)) = &mut room.second {
        peer.tell("type Cy ");
        room.same("the second computer", "Plan.md", |text| {
            text.contains("Cy ")
        });
    }

    room.link_b.cut();
    if let Some((_, link)) = &room.second {
        link.cut();
    }
    let started = Instant::now();
    let before = room.checkpoints();
    let mut typed = 0;
    while room.checkpoints() < before + 3 {
        assert!(started.elapsed() < Duration::from_secs(600), "checkpoints");
        room.ana.typing("à");
        typed += 1;
        if typed <= 30 {
            room.ben.tell("type ß");
            if let Some((peer, _)) = &mut room.second {
                peer.tell("type ñ");
            }
        }
        room.rest(Duration::from_millis(600));
    }
    println!(
        "offline for {:.0?}, {typed} edits and 3 checkpoints",
        started.elapsed()
    );
    room.link_b.restore();
    if let Some((_, link)) = &room.second {
        link.restore();
    }
    let all = |text: &str| {
        text.matches('à').count() == typed
            && text.matches('ß').count() == 30
            && text.matches('ñ').count() == if both { 30 } else { 0 }
            && ["Ana ", "Ben "].iter().all(|word| text.contains(word))
    };
    println!("met after {:?}", room.same("back", "Plan.md", all));
    let shared = room.ana.file("Plan.md");
    if let Some((mut peer, link)) = room.second.take() {
        let limit = Instant::now() + Duration::from_secs(60);
        while peer.file("Plan.md").as_ref() != Some(&shared) {
            assert!(Instant::now() < limit, "{}", peer.ask("say"));
            room.rest(Duration::from_millis(50));
        }
        assert_eq!(peer.ask("say")["conflicts"], 0);
        drop(link);
    }
    room.ben.tell("undo");
    room.ben.tell("type after ");
    room.same("words after it", "Plan.md", |text| {
        text.contains("after ") && text.matches('à').count() == typed
    });
    assert_eq!(room.ben.ask("say")["conflicts"], 0);
}

#[test]
#[ignore = "takes minutes: a checkpoint waits up to one"]
fn an_older_version_back_from_before_the_checkpoint_loses_nothing() {
    back_from_before_the_checkpoint(false);
}

#[test]
#[ignore = "takes minutes: a checkpoint waits up to one"]
fn two_older_versions_back_from_before_the_checkpoint_lose_nothing() {
    back_from_before_the_checkpoint(true);
}

/// A workspace where 0.7.1 kept every edit of a long history opens in this
/// version. Nobody does anything for it, and no frame waits for it.
#[test]
#[ignore = "takes minutes, and needs a 0.7.1 build with `long_history`"]
fn a_long_history_from_an_older_version_opens_smoothly() {
    let binary = std::env::var_os("NOURA_PEER_BINARY").expect("a 0.7.1 build");
    let mut process = Command::new(binary)
        .args(["--exact", "long_history", "--ignored", "--nocapture"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let setups: Vec<serde_json::Value> = std::io::BufReader::new(process.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
        .find_map(|line| Some(serde_json::from_str(line.strip_prefix("peer: ")?).unwrap()))
        .expect("the older version wrote it");
    let journal = |folder: &std::path::Path| -> u64 { size_beneath(&folder.join(".noura/sync")) };
    let mut computers = Vec::new();
    for setup in &setups {
        let path = |name: &str| std::path::PathBuf::from(setup[name].as_str().unwrap());
        let before = journal(&path("folder"));
        let secrets = std::sync::Arc::new(sync_support::MemorySecrets::default());
        for (name, value) in setup["secrets"].as_object().unwrap() {
            local_core::SyncCredentials::write(&*secrets, name, value.as_str().unwrap()).unwrap();
        }
        let started = Instant::now();
        let mut computer = Computer::run(&path("app_data"), &path("folder"), secrets);
        let first = started.elapsed();
        let mut slowest = Duration::ZERO;
        let mut step = |computer: &mut Computer| {
            let at = Instant::now();
            computer.harness.step();
            slowest = slowest.max(at.elapsed());
            std::thread::sleep(Duration::from_millis(8));
        };
        while !computer.signed_in_and_syncing() {
            assert!(started.elapsed() < Duration::from_secs(120), "it syncs");
            step(&mut computer);
        }
        let syncing = started.elapsed();
        while started.elapsed() < syncing + Duration::from_secs(20) {
            step(&mut computer);
        }
        println!(
            "opened in {first:?}, syncing after {syncing:?}, slowest frame {slowest:?}, journal {before} to {} bytes",
            journal(&path("folder"))
        );
        computers.push(computer);
    }
    for computer in &mut computers {
        let at = Instant::now();
        computer.open("Plan");
        println!("the note opened in {:?}", at.elapsed());
    }
    let count = |computer: &Computer| computer.file("Plan.md").matches('é').count();
    for letter in 1..=5 {
        computers[0].typing("é");
        let at = Instant::now();
        let mut slowest = Duration::ZERO;
        while count(&computers[1]) < letter {
            assert!(at.elapsed() < Duration::from_secs(60), "letter {letter}");
            for computer in &mut computers {
                let frame = Instant::now();
                computer.harness.step();
                slowest = slowest.max(frame.elapsed());
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        println!(
            "letter {letter} in the other file after {:?}, slowest frame {slowest:?}",
            at.elapsed()
        );
    }
    let _ = process.kill();
    let _ = process.wait();
}

/// The bytes of every file beneath `folder`.
fn size_beneath(folder: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(data) if data.is_dir() => size_beneath(&entry.path()),
            Ok(data) => data.len(),
            Err(_) => 0,
        })
        .sum()
}
