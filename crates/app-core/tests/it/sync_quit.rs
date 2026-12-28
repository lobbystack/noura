//! What you typed in a synced note right before Noura ends, in a process of
//! its own that really ends: its sync thread goes with it, wherever it is.
//! This process holds the server, the line to it and a second device.

use std::{
    collections::HashMap,
    io::{BufRead as _, BufReader, Write as _},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::Poll,
    time::{Duration, Instant},
};

use app_core::{
    PendingUpdate, UpdateError, UpdateSource, account::live::LiveAccount,
    folder_sync::FolderSyncAction, folder_sync::FolderSyncBackend, folder_sync::FolderSyncPhase,
};
use local_core::{CoreError, ErrorCategory, SyncCredentials};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use zeroize::Zeroizing;

use app_core::sync::workspace::{WorkspaceSync, text::Entered};
use collab_sandbox::SandboxDocument;
use editor_core::text_mode::{CollabDocument as _, Utf16Splice};
use sync_protocol::records::{Access, Level};

use crate::{
    sync_delete::start_app,
    sync_lost_typing::Window,
    sync_moves::team,
    sync_support::{Folder, Pair, Server, pair, rounds},
};

const NOTE: &str = "Plan.md";
const SETUP: &str = "NOURA_TEST_SYNC_QUIT";

/// How Noura lets go of the note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Way {
    /// Quit, from the menu or the keyboard.
    Quit,
    /// The system ends Noura, as at logout.
    SystemQuits,
    /// Closing the last window, which quits on Windows and Linux.
    CloseWindow,
    /// Closing the last window on macOS, which keeps Noura open.
    HideWindow,
    /// Restart to update.
    Restart,
    /// Another workspace opens.
    Switch,
}

/// The line to the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Up,
    /// Connections stay open and new ones open, and nothing comes through.
    Hangs,
    /// Nobody answers there.
    Down,
}

/// What a quitting Noura is told once its note is live.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Plan {
    way: Way,
    /// Which words these are.
    run: usize,
    /// How many words, and how long between two.
    words: usize,
    every: u64,
    /// How long after the last word Noura quits.
    pause: u64,
    /// How long the process goes on once Noura let go of everything. On a
    /// Mac it took 10 to 20 ms.
    linger: u64,
    /// Whether letting go takes no time of its own, as when the real app is
    /// at its fastest. In a test build it takes 100 to 300 ms.
    fast: bool,
    /// How long Noura stays open after a way that keeps it open.
    stays: u64,
    /// Whether sync is paused while you type.
    paused: bool,
    /// Whether someone types on the laptop, in the same note, until you
    /// quit.
    together: bool,
    /// When the line hangs from, in milliseconds after you start to type.
    hangs_after: Option<u64>,
    /// Whether the app asks for a save twice while you type.
    saves: bool,
}

/// When things happened, in milliseconds before the quit began.
#[derive(Debug, Serialize, Deserialize)]
struct Told {
    typed: Vec<u64>,
    /// How long the quit took until the process ended.
    took: u64,
    /// When each step of the quit was done, after it began, and whether the
    /// file held the last word by then.
    steps: Vec<(String, u64, bool)>,
}

#[derive(Serialize, Deserialize)]
struct Setup {
    app_data: PathBuf,
    folder: PathBuf,
    other: PathBuf,
    secrets: PathBuf,
}

/// A credential store in a file, for a device that goes on in another
/// process. Only this test's own keys are in it.
struct FileSecrets(PathBuf, Mutex<()>);

impl FileSecrets {
    fn all(&self) -> HashMap<String, String> {
        serde_json::from_slice(&std::fs::read(&self.0).unwrap()).unwrap()
    }
}

impl SyncCredentials for FileSecrets {
    fn read(&self, reference: &str) -> local_core::Result<Zeroizing<String>> {
        self.read_optional(reference)?.ok_or_else(|| {
            CoreError::new(
                "sync_credentials_unavailable",
                ErrorCategory::Credential,
                "no such credential",
                "sync",
            )
        })
    }

    fn read_optional(&self, reference: &str) -> local_core::Result<Option<Zeroizing<String>>> {
        let _held = self.1.lock().unwrap();
        Ok(self.all().get(reference).cloned().map(Zeroizing::new))
    }

    fn write(&self, reference: &str, value: &str) -> local_core::Result<()> {
        let _held = self.1.lock().unwrap();
        let mut all = self.all();
        all.insert(reference.to_owned(), value.to_owned());
        let next = self.0.with_extension("next");
        std::fs::write(&next, serde_json::to_vec(&all).unwrap()).unwrap();
        std::fs::rename(next, &self.0).unwrap();
        Ok(())
    }
}

/// An update that is there at once, and a restart that only quits.
struct Feed(Arc<AtomicBool>);
struct Newer;

impl UpdateSource for Feed {
    fn check(&self) -> Result<Option<Box<dyn PendingUpdate>>, UpdateError> {
        Ok(Some(Box::new(Newer)))
    }

    fn restart(&self) -> Result<(), UpdateError> {
        self.0.store(true, Ordering::SeqCst);
        Ok(())
    }
}

impl PendingUpdate for Newer {
    fn version(&self) -> &str {
        "99.0.0"
    }

    fn notes(&self) -> Option<&str> {
        None
    }

    fn download(&mut self) -> Result<(), UpdateError> {
        Ok(())
    }

    fn install(&mut self) -> Result<(), UpdateError> {
        Ok(())
    }
}

fn word(run: usize, index: usize) -> String {
    format!("r{run}w{index} ")
}

fn frames(window: &mut Window, until: Instant) {
    while Instant::now() < until {
        window.frame();
        std::thread::sleep(Duration::from_millis(4).min(until - Instant::now().min(until)));
    }
}

/// Noura itself, which the tests start as a process of its own.
#[test]
#[ignore = "the other tests start it"]
fn types_and_ends() {
    let Ok(setup) = std::env::var(SETUP) else {
        return;
    };
    let setup: Setup = serde_json::from_str(&setup).unwrap();
    let secrets = Arc::new(FileSecrets(setup.secrets, Mutex::new(())));
    let account = LiveAccount::start(setup.app_data.clone(), secrets, Arc::new(|_| Ok(())));
    let mut window = Window::open_at(account, &setup.app_data, &setup.folder, NOTE);
    let restarts = Arc::new(AtomicBool::new(false));
    window
        .app
        .enable_updates("0.0.1", Arc::new(Feed(restarts.clone())), Instant::now());
    window.app.check_for_updates();
    window.wait("an update waits", |w| w.app.updates().offers_restart());
    window.wait("sync runs", |w| {
        let screen = FolderSyncBackend::screen(&*w.account);
        if screen.phase == FolderSyncPhase::Paused {
            w.app.folder_sync_action(FolderSyncAction::Resume);
        }
        screen.phase == FolderSyncPhase::On && screen.last_success.is_some()
    });
    window.go_live();
    let path = setup.folder.join(NOTE);
    let shown = |w: &Window| std::fs::read_to_string(&path).is_ok_and(|t| t.ends_with(&w.text));
    window.wait("the file holds the note", shown);

    let mut told = String::new();
    let mut asked = std::io::stdin().lock();
    say("live");
    // The window goes on drawing until the test says what to do.
    asked.read_line(&mut told).unwrap();
    let plan: Plan = serde_json::from_str(&told).unwrap();
    if plan.paused {
        window.app.folder_sync_action(FolderSyncAction::Pause);
        window.wait("sync pauses", |w| {
            w.app.folder_sync().phase == FolderSyncPhase::Paused
        });
    }
    // The line changes now.
    say("ready");
    asked.read_line(&mut told).unwrap();
    let start = Instant::now();
    let mut typed = Vec::new();
    let (mut saves, mut asked_at, mut answered) = (Vec::new(), 0, false);
    for index in 0..plan.words {
        frames(
            &mut window,
            start + Duration::from_millis(plan.every) * index as u32,
        );
        window.type_words(&word(plan.run, index));
        typed.push(Instant::now());
        let asks = plan.saves && !answered && index >= 20;
        if asks && saves.is_empty() {
            saves = vec![window.account.save_typing(), window.account.save_typing()];
            asked_at = index;
        }
        let answers: Vec<_> = saves.iter().filter_map(|save| save.on_disk()).collect();
        if asks && answers.len() == saves.len() {
            saves.clear();
            // A slow computer may answer no, and then the app asks again.
            answered = answers == [true; 2];
            let text = std::fs::read_to_string(&path).unwrap();
            for index in (0..=asked_at).filter(|_| answered) {
                assert!(text.contains(&word(plan.run, index)), "{index}: {text}");
            }
            assert!(window.document.is_some(), "the note stays open");
        }
    }
    assert_eq!(answered, plan.saves, "it answers while you type on");
    let last = *typed.last().unwrap();
    frames(&mut window, last + Duration::from_millis(plan.pause));

    let began = Instant::now();
    let limit = began + Duration::from_secs(60);
    let mut steps = Vec::new();
    let last_word = word(plan.run, plan.words - 1);
    let mut step = |name: &str| {
        let took = began.elapsed().as_millis() as u64;
        let held = std::fs::read_to_string(&path).is_ok_and(|text| text.contains(&last_word));
        steps.push((name.to_owned(), took, held));
    };
    step("asked");
    match plan.way {
        Way::SystemQuits => {}
        Way::Quit => {
            window.app.request_quit();
            while !window.app.take_quit() {
                assert!(Instant::now() < limit, "it never quit");
                window.frame();
            }
        }
        Way::Restart => {
            window.app.restart_to_update();
            while !restarts.load(Ordering::SeqCst) {
                assert!(Instant::now() < limit, "it never restarted");
                window.frame();
            }
        }
        Way::CloseWindow => {
            window.app.close_window();
            while !window.app.is_closed() {
                assert!(Instant::now() < limit, "it never closed");
                window.frame();
            }
        }
        Way::HideWindow => {
            window.app.hide_when_last_closes(true);
            window.app.close_window();
            while !window.app.is_hidden() {
                assert!(Instant::now() < limit, "it never closed");
                window.frame();
            }
            frames(
                &mut window,
                Instant::now() + Duration::from_millis(plan.stays),
            );
        }
        Way::Switch => {
            window.app.open_folder(setup.other.clone());
            let other = setup.other.canonicalize().unwrap();
            let opened = |w: &Window| {
                let root = w.app.workspace().map(|w| PathBuf::from(w.root()));
                root.and_then(|root| root.canonicalize().ok()) == Some(other.clone())
            };
            while !opened(&window) {
                assert!(Instant::now() < limit, "it never switched");
                window.app.poll();
            }
            frames(
                &mut window,
                Instant::now() + Duration::from_millis(plan.stays),
            );
        }
    }
    step("left");
    // What the desktop does from here: the root window closes in the next
    // pass, eframe calls `on_exit`, and the process ends.
    if !window.app.is_closed() {
        frames(&mut window, Instant::now() + Duration::from_millis(8));
        window.app.save_notes_before_exit();
    }
    step("saved");
    let writes = window.app.pending_writes().clone();
    if plan.fast {
        let Window { app, account, .. } = window;
        app.set_folder_sync_backend(Arc::new(app_core::folder_sync::NoFolderSync::default()));
        assert_eq!(Arc::strong_count(&account), 1, "the account goes now");
        drop(account);
        std::mem::forget(app);
    } else {
        drop(window);
    }
    step("let go");
    writes.wait_for_running(Duration::from_secs(30));
    std::thread::sleep(Duration::from_millis(plan.linger));
    step("ended");
    let before = |at: &Instant| began.duration_since(*at).as_millis() as u64;
    say(&serde_json::to_string(&Told {
        typed: typed.iter().map(before).collect(),
        took: began.elapsed().as_millis() as u64,
        steps,
    })
    .unwrap());
    std::process::exit(0);
}

fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "noura: {line}").unwrap();
    out.flush().unwrap();
}

/// Passes on what comes `delay` later, unless the line hangs, until it goes
/// down.
fn line(
    runtime: &tokio::runtime::Runtime,
    to: &str,
    delay: Duration,
) -> (String, tokio::sync::watch::Sender<Line>) {
    let port: u16 = to.rsplit_once(':').unwrap().1.parse().unwrap();
    let (state, heard) = tokio::sync::watch::channel(Line::Up);
    let listener = runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let base = format!("http://localhost:{}", listener.local_addr().unwrap().port());
    runtime.spawn(async move {
        while let Ok((near, _)) = listener.accept().await {
            let mut state = heard.clone();
            if *state.borrow_and_update() == Line::Down {
                continue;
            }
            tokio::spawn(async move {
                let mut down = state.clone();
                let bridge = async {
                    if state.wait_for(|line| *line == Line::Up).await.is_err() {
                        return;
                    }
                    let Ok(far) = tokio::net::TcpStream::connect(("127.0.0.1", port)).await else {
                        return;
                    };
                    let (near_in, near_out) = near.into_split();
                    let (far_in, far_out) = far.into_split();
                    tokio::join!(
                        pass(near_in, far_out, state.clone(), delay),
                        pass(far_in, near_out, state.clone(), delay)
                    );
                };
                tokio::select! {
                    () = bridge => {}
                    _ = down.wait_for(|line| *line == Line::Down) => {}
                }
            });
        }
    });
    (base, state)
}

async fn pass(
    mut from: tokio::net::tcp::OwnedReadHalf,
    mut to: tokio::net::tcp::OwnedWriteHalf,
    mut state: tokio::sync::watch::Receiver<Line>,
    delay: Duration,
) {
    let mut bytes = vec![0; 64 * 1024];
    while let Ok(read @ 1..) = from.read(&mut bytes).await {
        tokio::time::sleep(delay).await;
        if state.wait_for(|line| *line == Line::Up).await.is_err()
            || to.write_all(&bytes[..read]).await.is_err()
        {
            return;
        }
    }
}

/// Noura on the desktop as a process of its own, and the laptop in this one.
struct Desks {
    setup: String,
    note: PathBuf,
    line: tokio::sync::watch::Sender<Line>,
    laptop: app_core::sync::SyncService,
    sync: app_core::sync::workspace::WorkspaceSync,
    a: Folder,
    /// What goes last, once nothing uses it.
    _kept: Box<dyn std::any::Any>,
    runtime: tokio::runtime::Runtime,
}

/// A running Noura.
struct Running {
    child: Child,
    told: ChildStdin,
    says: BufReader<ChildStdout>,
}

impl Running {
    fn next(&mut self) -> String {
        loop {
            let mut line = String::new();
            assert!(self.says.read_line(&mut line).unwrap() > 0, "Noura failed");
            // The harness prints before the first line without a break.
            if let Some((_, said)) = line.trim_end().split_once("noura: ") {
                return said.to_owned();
            }
        }
    }
}

/// What became of the words of one run.
#[derive(Debug)]
struct Outcome {
    told: Told,
    /// How often each word is in the file once the process ended, in the
    /// file after Noura started again, and on the laptop.
    file: Vec<usize>,
    reopened: Vec<usize>,
    laptop: Vec<usize>,
}

impl Outcome {
    /// How many words are nowhere after a new start, and how long before the
    /// quit the first of them was typed.
    fn lost(&self) -> (usize, u64) {
        let lost = |(count, at): (&usize, &u64)| (*count == 0).then_some(*at);
        let gone: Vec<u64> = self
            .reopened
            .iter()
            .zip(&self.told.typed)
            .filter_map(lost)
            .collect();
        (gone.len(), gone.into_iter().max().unwrap_or(0))
    }

    fn twice(&self) -> usize {
        [&self.file, &self.reopened, &self.laptop]
            .into_iter()
            .flatten()
            .filter(|count| **count > 1)
            .count()
    }
}

impl Desks {
    fn new(delay: Duration) -> Self {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let pair = runtime.block_on(async {
            let mut pair = pair().await;
            rounds(&mut pair).await;
            pair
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
        drop(sync_b);
        let (base, line) = line(&runtime, &proxy.base, delay);
        start_app(&desktop, &b, &base, &server.base).stop();
        let Folder {
            dir,
            app_data,
            engine,
            registry,
        } = b;
        drop((engine, registry));
        let secrets = app_data.path().join("test-secrets.json");
        std::fs::write(
            &secrets,
            serde_json::to_vec(&desktop.secrets.all()).unwrap(),
        )
        .unwrap();
        let other = app_data.path().join("folders/Other");
        std::fs::create_dir(&other).unwrap();
        local_core::WorkspaceEngine::create_with_app_data(&other, app_data.path()).unwrap();
        let setup = serde_json::to_string(&Setup {
            app_data: app_data.path().to_owned(),
            folder: dir.path().to_owned(),
            other,
            secrets,
        })
        .unwrap();
        let note = dir.path().join(NOTE);
        Self {
            setup,
            note,
            line,
            laptop: service,
            sync: sync_a,
            a,
            _kept: Box::new((server, proxy, laptop, desktop, dir, app_data)),
            runtime,
        }
    }

    /// Starts Noura, and waits until its note is live and on disk.
    fn start(&self) -> Running {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "sync_quit::types_and_ends",
                "--ignored",
                "--nocapture",
            ])
            .env(SETUP, &self.setup)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut running = Running {
            told: child.stdin.take().unwrap(),
            says: BufReader::new(child.stdout.take().unwrap()),
            child,
        };
        assert_eq!(running.next(), "live");
        running
    }

    /// The note here and on the laptop, once both have said the same for a
    /// second, or as they are after a while.
    fn agreed(&mut self) -> [String; 2] {
        let deadline = Instant::now() + Duration::from_secs(40);
        let mut since = Instant::now();
        let mut last = [String::new(), String::new()];
        loop {
            self.runtime
                .block_on(self.sync.round(&mut self.laptop, 0))
                .expect("a round");
            let read = |path| std::fs::read_to_string(path).unwrap();
            let now = [read(self.note.clone()), read(self.a.path(NOTE))];
            if now != last || now[0] != now[1] {
                since = Instant::now();
            }
            last = now;
            if since.elapsed() > Duration::from_secs(1) {
                return last;
            }
            if Instant::now() > deadline {
                println!("the two devices never agreed: {last:?}");
                return last;
            }
        }
    }

    /// Someone adds words at the note's end on the laptop until Noura ended
    /// here. Returns how many.
    fn type_on_the_laptop(&mut self, running: &mut Running, plan: Plan) -> usize {
        let start = Instant::now();
        let mut words = 0;
        while running.child.try_wait().unwrap().is_none() {
            let hangs = plan.hangs_after.map(Duration::from_millis);
            if hangs.is_some_and(|after| start.elapsed() > after) {
                self.line.send_replace(Line::Hangs);
            }
            let path = self.a.path(NOTE);
            let mut text = std::fs::read_to_string(&path).unwrap();
            text.push_str(&format!("t{}w{words} \n", plan.run));
            std::fs::write(&path, text).unwrap();
            words += 1;
            self.runtime
                .block_on(self.sync.round(&mut self.laptop, 0))
                .expect("a round");
            std::thread::sleep(Duration::from_millis(60));
        }
        words
    }

    /// Runs `plan` in `running` with the line as given, and returns what
    /// became of the words, with the Noura that started afterwards.
    fn run(&mut self, mut running: Running, plan: Plan, line: Line) -> (Outcome, Running) {
        writeln!(running.told, "{}", serde_json::to_string(&plan).unwrap()).unwrap();
        assert_eq!(running.next(), "ready");
        self.line.send_replace(line);
        writeln!(running.told, "type").unwrap();
        let theirs = if plan.together {
            self.type_on_the_laptop(&mut running, plan)
        } else {
            0
        };
        let told: Told = serde_json::from_str(&running.next()).unwrap();
        assert!(running.child.wait().unwrap().success());
        let count = |text: &str| -> Vec<usize> {
            (0..plan.words)
                .map(|index| text.matches(&word(plan.run, index)).count())
                .collect()
        };
        let mut text = std::fs::read_to_string(&self.note).unwrap();
        let file = count(&text);
        // Another app adds a line before sync looks at the file again. Words
        // whose base the journal misses would come twice then.
        text.push_str(&format!("closed{} \n", plan.run));
        std::fs::write(&self.note, text).unwrap();
        self.line.send_replace(Line::Up);
        let running = self.start();
        let [here, there] = self.agreed();
        let reopened = count(&here);
        let laptop = count(&there);
        for index in 0..theirs {
            let word = format!("t{}w{index} ", plan.run);
            for (place, text) in [("here", &here), ("on the laptop", &there)] {
                let count = text.matches(&word).count();
                assert_eq!(count, 1, "their {word}{place}: {text}");
            }
        }
        for text in [&here, &there] {
            let line = format!("closed{} ", plan.run);
            assert_eq!(
                text.matches(&line).count(),
                1,
                "the other app's line: {text}"
            );
        }
        let outcome = Outcome {
            told,
            file,
            reopened,
            laptop,
        };
        (outcome, running)
    }

    /// `times` runs with the pause before the quit spread over the half
    /// second between two saves, and a line for each.
    fn measure(&mut self, name: &str, plan: Plan, line: Line, times: usize) -> Vec<Outcome> {
        let mut running = self.start();
        let mut outcomes = Vec::new();
        for run in 0..times {
            let pause = plan.pause + (run as u64 * 500) / times as u64;
            let plan = Plan { run, pause, ..plan };
            let (outcome, next) = self.run(running, plan, line);
            running = next;
            let (words, since) = outcome.lost();
            println!(
                "{name} {run}: pause {pause} ms, quit took {} ms, lost {words}/{} words from the \
                 last {since} ms, not in the file at the end {}, not on the laptop {}, twice {}",
                outcome.told.took,
                plan.words,
                outcome.file.iter().filter(|count| **count == 0).count(),
                outcome.laptop.iter().filter(|count| **count == 0).count(),
                outcome.twice(),
            );
            println!("   {:?}", outcome.told.steps);
            outcomes.push(outcome);
        }
        running.child.kill().unwrap();
        running.child.wait().unwrap();
        let losing = outcomes.iter().filter(|o| o.lost().0 > 0).count();
        let most = outcomes.iter().map(|o| o.lost().1).max().unwrap_or(0);
        let twice: usize = outcomes.iter().map(Outcome::twice).sum();
        println!("SUM {name}: lost in {losing} of {times}, up to {most} ms, words twice: {twice}");
        outcomes
    }
}

const PLAN: Plan = Plan {
    way: Way::Quit,
    run: 0,
    words: 10,
    every: 100,
    pause: 0,
    linger: 15,
    fast: false,
    stays: 0,
    paused: false,
    together: false,
    hangs_after: None,
    saves: false,
};

/// Noura restarts afterwards, or goes on, as on a phone.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_whose_record_doesnt_save_come_once() {
    for restarts in [true, false] {
        a_record_that_doesnt_save(restarts).await;
    }
}

/// The journal takes the record of your words and then fails to keep it, as
/// on a full disk. Nobody gets them twice. When Noura quits they go to the
/// note's file.
#[cfg(unix)]
async fn a_record_that_doesnt_save(restarts: bool) {
    use std::os::unix::fs::PermissionsExt as _;

    let mut pair = pair().await;
    rounds(&mut pair).await;
    let (_, document) = pair.sync_b.open_text(NOTE).expect("it opens");
    let mut document = document.expect("the document");
    type_first(&mut document, "live ");
    rounds(&mut pair).await;

    let mut folders = Vec::new();
    let mut look = vec![
        pair.b.app_data.path().to_owned(),
        pair.b.dir.path().to_owned(),
    ];
    while let Some(at) = look.pop() {
        for entry in std::fs::read_dir(&at).unwrap().flatten() {
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                if path.parent().is_some_and(|parent| parent.ends_with("text")) {
                    folders.push(path.clone());
                }
                look.push(path);
            }
        }
    }
    assert!(!folders.is_empty(), "the note's records have a folder");
    let mode = |mode| {
        for folder in &folders {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    mode(0o555);
    type_first(&mut document, "last ");
    let saved = if restarts {
        pair.sync_b.save_typing_for_testing(false)
    } else {
        pair.sync_b.sign_typing()
    };
    mode(0o755);
    assert!(!saved, "sync couldn't note the words");
    let path = pair.b.path(NOTE);
    if restarts {
        let mut text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("last ").count(), 1, "{text}");
        text.push_str("closed\n");
        std::fs::write(&path, text).unwrap();
        pair.sync_b.lose_saves();
        drop(document);
        pair.sync_b = WorkspaceSync::open(
            pair.b.engine.clone(),
            pair.desktop.credentials.clone(),
            pair.desktop.secrets(),
            &pair.b.registry,
        )
        .expect("the journal opens");
    } else {
        type_first(&mut document, "closed ");
    }
    for _ in 0..3 {
        rounds(&mut pair).await;
    }
    let here = std::fs::read_to_string(&path).unwrap();
    let there = std::fs::read_to_string(pair.a.path(NOTE)).unwrap();
    assert_eq!(here, there);
    for word in ["last ", "live ", "closed"] {
        assert_eq!(here.matches(word).count(), 1, "{word}: {here}");
    }
}

/// The words typed right before Noura ends are on the disk, and once, in
/// whichever way it ends and whatever the server does.
#[test]
fn what_you_typed_last_outlasts_a_quit() {
    let slow = Plan {
        words: 8,
        every: 250,
        ..PLAN
    };
    let ends = |way: Way| Plan { way, ..PLAN };
    let cases = [
        (PLAN, Line::Up),
        (ends(Way::SystemQuits), Line::Up),
        (ends(Way::CloseWindow), Line::Up),
        (ends(Way::Restart), Line::Up),
        (ends(Way::Switch), Line::Up),
        (
            Plan {
                paused: true,
                ..PLAN
            },
            Line::Up,
        ),
        (
            Plan {
                paused: true,
                ..slow
            },
            Line::Hangs,
        ),
        (slow, Line::Hangs),
        (slow, Line::Down),
        (
            Plan {
                together: true,
                ..PLAN
            },
            Line::Up,
        ),
        (
            Plan {
                together: true,
                hangs_after: Some(600),
                ..PLAN
            },
            Line::Up,
        ),
        (
            Plan {
                saves: true,
                words: 80,
                ..PLAN
            },
            Line::Up,
        ),
    ];
    let mut desks = Desks::new(Duration::from_millis(25));
    let mut running = desks.start();
    for (run, (plan, line)) in cases.into_iter().enumerate() {
        let (outcome, next) = desks.run(running, Plan { run, ..plan }, line);
        running = next;
        let case = format!("{plan:?} with the line {line:?}: {outcome:?}");
        assert_eq!(outcome.lost().0, 0, "words are gone, {case}");
        assert_eq!(outcome.twice(), 0, "words came twice, {case}");
        assert!(outcome.file.iter().all(|count| *count == 1), "{case}");
        assert!(outcome.laptop.iter().all(|count| *count == 1), "{case}");
        // A request that hangs takes 20 seconds and more.
        assert!(outcome.told.took < 10_000, "the quit waited, {case}");
    }
    running.child.kill().unwrap();
    running.child.wait().unwrap();
}

/// How often and how much is lost, for a look by hand. `CASE` picks one.
#[test]
#[ignore = "a measurement"]
fn how_much_a_quit_loses() {
    let case = std::env::var("CASE").unwrap();
    let times = std::env::var("TIMES").map_or(20, |times| times.parse().unwrap());
    let delay = std::env::var("DELAY").map_or(0, |delay| delay.parse().unwrap());
    let long = Plan {
        words: 50,
        every: 200,
        ..PLAN
    };
    let (plan, line) = match case.as_str() {
        "quit" => (PLAN, Line::Up),
        "quit-rested" => (
            Plan {
                pause: 2000,
                ..PLAN
            },
            Line::Up,
        ),
        "paused" => (
            Plan {
                paused: true,
                ..PLAN
            },
            Line::Up,
        ),
        "hang-paused" => (
            Plan {
                paused: true,
                ..long
            },
            Line::Hangs,
        ),
        "saves" => (
            Plan {
                saves: true,
                words: 80,
                ..PLAN
            },
            Line::Up,
        ),
        "together" => (
            Plan {
                together: true,
                ..PLAN
            },
            Line::Up,
        ),
        "together-hang" => (
            Plan {
                together: true,
                hangs_after: Some(600),
                ..PLAN
            },
            Line::Up,
        ),
        "quit-fast" => (Plan { fast: true, ..PLAN }, Line::Up),
        "restart-fast" => (
            Plan {
                way: Way::Restart,
                fast: true,
                ..PLAN
            },
            Line::Up,
        ),
        "close-fast" => (
            Plan {
                way: Way::CloseWindow,
                fast: true,
                ..PLAN
            },
            Line::Up,
        ),
        "offline-fast" => (Plan { fast: true, ..PLAN }, Line::Down),
        "quit-lingers" => (
            Plan {
                linger: 150,
                ..PLAN
            },
            Line::Up,
        ),
        "system" => (
            Plan {
                way: Way::SystemQuits,
                ..PLAN
            },
            Line::Up,
        ),
        "close" => (
            Plan {
                way: Way::CloseWindow,
                ..PLAN
            },
            Line::Up,
        ),
        "hide" => (
            Plan {
                way: Way::HideWindow,
                stays: 3000,
                ..PLAN
            },
            Line::Up,
        ),
        "restart" => (
            Plan {
                way: Way::Restart,
                ..PLAN
            },
            Line::Up,
        ),
        "switch" => (
            Plan {
                way: Way::Switch,
                stays: 3000,
                ..PLAN
            },
            Line::Up,
        ),
        "switch-quit" => (
            Plan {
                way: Way::Switch,
                ..PLAN
            },
            Line::Up,
        ),
        "hang" => (long, Line::Hangs),
        "hang-system" => (
            Plan {
                way: Way::SystemQuits,
                ..long
            },
            Line::Hangs,
        ),
        "hang-close" => (
            Plan {
                way: Way::CloseWindow,
                ..long
            },
            Line::Hangs,
        ),
        "hang-hide" => (
            Plan {
                way: Way::HideWindow,
                stays: 3000,
                ..long
            },
            Line::Hangs,
        ),
        "hang-restart" => (
            Plan {
                way: Way::Restart,
                ..long
            },
            Line::Hangs,
        ),
        "hang-switch" => (
            Plan {
                way: Way::Switch,
                stays: 3000,
                ..long
            },
            Line::Hangs,
        ),
        "hang-switch-long" => (
            Plan {
                way: Way::Switch,
                stays: 60_000,
                ..long
            },
            Line::Hangs,
        ),
        "offline" => (long, Line::Down),
        "offline-soon" => (PLAN, Line::Down),
        "offline-close" => (
            Plan {
                way: Way::CloseWindow,
                ..long
            },
            Line::Down,
        ),
        "offline-restart" => (
            Plan {
                way: Way::Restart,
                ..long
            },
            Line::Down,
        ),
        "offline-switch" => (
            Plan {
                way: Way::Switch,
                stays: 3000,
                ..long
            },
            Line::Down,
        ),
        _ => panic!("no case {case}"),
    };
    Desks::new(Duration::from_millis(delay)).measure(&case, plan, line, times);
}

/// `work`'s result, unless it still waits after `times` looks. `meanwhile`
/// runs at each wait, with its number.
async fn drop_after<T>(
    work: impl Future<Output = T>,
    times: usize,
    mut meanwhile: impl FnMut(usize),
) -> Option<T> {
    let mut work = std::pin::pin!(work);
    let mut left = times;
    std::future::poll_fn(|cx| {
        if let Poll::Ready(done) = work.as_mut().poll(cx) {
            return Poll::Ready(Some(done));
        }
        meanwhile(times - left);
        if left == 0 {
            return Poll::Ready(None);
        }
        left -= 1;
        Poll::Pending
    })
    .await
}

fn type_first(document: &mut SandboxDocument, word: &str) {
    document.edit(
        vec![Utf16Splice {
            start: 0,
            removed: 0,
            inserted: word.to_owned(),
        }],
        true,
    );
}

/// A quit drops the round wherever it waits, also while the device stands in
/// a restricted folder's domain, learns of a new one or takes a page in. The
/// words you typed are in the notes' files then, and nobody gets them twice.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_round_dropped_anywhere_keeps_your_words_once() {
    const NOTES: [&str; 2] = ["Plan.md", "Pay/Open.md"];
    // Each note gets words of its own: words of a restricted note don't go
    // to an open one unasked.
    let named = |note: &str, word: &str, run: usize| {
        let name = if note == NOTES[0] { "plan" } else { "open" };
        format!("{name}{word}{run} ")
    };
    let server = Server::start().await;
    let mut team = Box::pin(team(&server)).await;
    team.folder.write(NOTES[1], b"open\n");
    let access = [Access {
        account: team.grantee.credentials.account,
        level: Level::Write,
    }];
    team.settle().await;
    team.sync
        .restrict_folder(&mut team.owner.service, "Pay", &access)
        .await
        .expect("restricted");
    team.settle().await;
    // Both notes are live on both devices from here on.
    for note in NOTES {
        let mut document = loop {
            let (_, document) = team.grantee_sync.open_text(note).expect("it opens");
            match document {
                Some(document) => break document,
                None => team.settle().await,
            }
        };
        type_first(&mut document, &named(note, "live", 0));
        team.settle().await;
        team.grantee_sync.close_text(note).expect("it closes");
        drop(document);
        team.settle().await;
    }
    // One note at a time: when a restricted note and an open one were both
    // written before a save, sync asks after the restart which is which.
    let mut waits = 0;
    let mut finished = [false; 2];
    while finished != [true; 2] && waits < 14 {
        for (which, note) in NOTES.into_iter().enumerate() {
            let run = 2 * waits + which;
            // What the round has to take in: another writer's words, a
            // new file, and now and then a folder whose key it lacks.
            let mut text = std::fs::read_to_string(team.folder.path(note)).unwrap();
            text.push_str(&format!("{}\n", named(note, "owner", run)));
            team.folder.write(note, text.as_bytes());
            let mut round = async |restricted: Option<&str>| {
                let service = &mut team.owner.service;
                if let Some(folder) = restricted {
                    let done = team.sync.restrict_folder(service, folder, &access);
                    done.await.expect("restricted");
                }
                for _ in 0..2 {
                    team.sync.round(service, 0).await.expect("a round");
                }
            };
            let folder = format!("New{run}");
            team.folder.write(&format!("{folder}/A.md"), b"a\n");
            // A download makes the round wait once more after the page.
            let picture = vec![waits as u8; 300_000];
            team.folder.write(&format!("Picture{run}.png"), &picture);
            round(None).await;
            if waits % 3 == 2 {
                round(Some(&folder)).await;
            }

            let (entered, document) = team.grantee_sync.open_text(note).expect("it opens");
            assert_eq!(entered, Entered::Yes, "{note} in run {run}");
            let mut document = document.unwrap();
            type_first(&mut document, &named(note, "before", run));
            let round = team.grantee_sync.round(&mut team.grantee.service, 0);
            // You type on while the round waits, so a word falls between the
            // last signing and the page with the other writer's words.
            let mut typed = 0;
            let done = drop_after(round, waits, |wait| {
                type_first(&mut document, &named(note, &format!("wait{wait}x"), run));
                typed = wait + 1;
            })
            .await;
            let mut yours: Vec<String> = (0..typed).map(|wait| format!("wait{wait}x")).collect();
            yours.extend(["before".to_owned(), "after".to_owned()]);
            // The note's thread is still busy when the last word comes.
            let busy = document.handle();
            busy.hold(true);
            type_first(&mut document, &named(note, "after", run));
            let free = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                busy.hold(false);
            });
            let dropped = done.is_none();
            if let Some(done) = done {
                done.expect("a round");
                finished[which] = true;
            }
            assert!(
                team.grantee_sync.save_typing_for_testing(dropped),
                "the words are on disk in run {run}"
            );
            free.join().unwrap();
            let path = team.grantee_folder.path(note);
            let mut text = std::fs::read_to_string(&path).unwrap();
            for word in yours.iter().map(|word| named(note, word, run)) {
                assert_eq!(text.matches(&word).count(), 1, "{word}in {note}: {text}");
            }
            text.push_str(&format!("{}\n", named(note, "closed", run)));
            std::fs::write(path, text).unwrap();

            // The process ends, and Noura starts again.
            team.grantee_sync.lose_saves();
            drop(document);
            team.grantee_sync = WorkspaceSync::open(
                team.grantee_folder.engine.clone(),
                team.grantee.credentials.clone(),
                team.grantee.secrets(),
                &team.grantee_folder.registry,
            )
            .expect("the journal opens");
            team.settle().await;
            let here = std::fs::read_to_string(team.grantee_folder.path(note)).unwrap();
            let there = std::fs::read_to_string(team.folder.path(note)).unwrap();
            let held = team.grantee_sync.held();
            assert_eq!(here, there, "{note} after run {run}, held {held:?}");
            yours.extend(["closed".to_owned(), "owner".to_owned()]);
            for word in &yours {
                let word = named(note, word, run);
                assert_eq!(here.matches(&word).count(), 1, "{word}in {note}: {here}");
            }
            assert_eq!(team.grantee_sync.conflicts().len(), 0, "run {run}");
            assert!(held.is_empty(), "run {run}: {held:?}");
        }
        waits += 1;
    }
    assert!(waits > 4, "a round waited only {waits} times");
    assert_eq!(finished, [true; 2], "every place it waits had its turn");
}
