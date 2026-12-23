//! What two people feel while they write in one note: how long a letter
//! takes to reach the other screen, and what a dropped or silent
//! connection does. The windows here draw only when the app asks, as the
//! desktop's do, so a change nobody announces stays off the screen.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::link::{Link, Quality};
use super::sync_support::{self, Pair, Server};
use super::{Computer, FolderSyncBackend, SqliteBackend};

/// When a window draws next, as the desktop's event loop decides it.
struct Screen {
    due: Arc<Mutex<Option<Instant>>>,
    /// How long each frame took.
    frames: Vec<Duration>,
}

impl Screen {
    fn of(computer: &Computer) -> Self {
        let due = Arc::new(Mutex::new(Some(Instant::now())));
        let asked = due.clone();
        computer
            .harness
            .ctx
            .set_request_repaint_callback(move |info| {
                let at = Instant::now() + info.delay;
                let mut due = asked.lock().unwrap();
                if due.is_none_or(|due| at < due) {
                    *due = Some(at);
                }
            });
        Self {
            due,
            frames: Vec::new(),
        }
    }

    fn ask(&self) {
        *self.due.lock().unwrap() = Some(Instant::now());
    }

    /// Draws the frame that is due, if one is.
    fn draw(&mut self, computer: &mut Computer) -> bool {
        {
            let mut due = self.due.lock().unwrap();
            if due.is_none_or(|due| due > Instant::now()) {
                return false;
            }
            *due = None;
        }
        let started = Instant::now();
        computer.harness.step();
        self.frames.push(started.elapsed());
        let delay = computer
            .harness
            .output()
            .viewport_output
            .values()
            .map(|view| view.repaint_delay)
            .min()
            .unwrap_or(Duration::MAX);
        if let Some(at) = started.checked_add(delay) {
            // A screen draws at most 60 times a second.
            let at = at.max(started + Duration::from_millis(16));
            let mut due = self.due.lock().unwrap();
            if due.is_none_or(|due| at < due) {
                *due = Some(at);
            }
        }
        true
    }
}

/// Two computers, each on a connection of its own.
pub struct Room {
    pub a: Computer,
    pub b: Computer,
    screen_a: Screen,
    screen_b: Screen,
    pub link_a: Link,
    pub link_b: Link,
    _server: Server<SqliteBackend>,
    _proxy: sync_support::Proxy,
    _devices: (sync_support::Desktop, sync_support::Desktop),
    _folders: (sync_support::Folder, sync_support::Folder),
    _runtime: tokio::runtime::Runtime,
}

/// Whose computers they are.
#[derive(Clone, Copy, Debug)]
pub enum Who {
    OnePerson,
    TwoPeople,
}

impl Room {
    pub fn new(who: Who, quality: Quality) -> Self {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (pair, link_a, link_b) = runtime.block_on(async {
            let server = Server::start().await;
            let pair = match who {
                Who::OnePerson => sync_support::pair_on(server).await,
                Who::TwoPeople => sync_support::pair_of_accounts_on(server).await,
            };
            let link_a = Link::to(&pair.server.base, quality).await;
            let link_b = Link::to(&pair.server.base, quality).await;
            (pair, link_a, link_b)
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
        let one = Computer::start(
            a.app_data.path(),
            a.dir.path(),
            &laptop,
            &link_a.base,
            &server.base,
        );
        let two = Computer::start(
            b.app_data.path(),
            b.dir.path(),
            &desktop,
            &link_b.base,
            &server.base,
        );
        let mut room = Self {
            screen_a: Screen::of(&one),
            screen_b: Screen::of(&two),
            a: one,
            b: two,
            link_a,
            link_b,
            _server: server,
            _proxy: proxy,
            _devices: (laptop, desktop),
            _folders: (a, b),
            _runtime: runtime,
        };
        room.until("both sync", |a, b| {
            a.signed_in_and_syncing() && b.signed_in_and_syncing()
        });
        room.a.open("Plan");
        room.b.open("Plan");
        room.screen_a.ask();
        room.screen_b.ask();
        room
    }

    /// Both notes in their documents, each after a first word.
    pub fn live(who: Who, quality: Quality) -> Self {
        let mut room = Self::new(who, quality);
        room.type_a("Ana ");
        room.until("Ana's words arrive", |a, b| {
            a.in_text_mode() && b.file("Plan.md").contains("Ana ")
        });
        room.type_b("Ben ");
        room.until("Ben's words arrive", |a, b| {
            b.in_text_mode() && a.file("Plan.md").contains("Ben ")
        });
        room.rest(Duration::from_secs(2));
        room
    }

    pub fn type_a(&mut self, text: &str) {
        self.a.typing(text);
        self.screen_a.ask();
    }

    pub fn type_b(&mut self, text: &str) {
        self.b.typing(text);
        self.screen_b.ask();
    }

    /// Draws what is due. Returns whether each window drew.
    pub fn turn(&mut self) -> (bool, bool) {
        let drew = (
            self.screen_a.draw(&mut self.a),
            self.screen_b.draw(&mut self.b),
        );
        if drew == (false, false) {
            std::thread::sleep(Duration::from_millis(1));
        }
        drew
    }

    pub fn rest(&mut self, time: Duration) {
        let end = Instant::now() + time;
        while Instant::now() < end {
            self.turn();
        }
    }

    pub fn until(&mut self, what: &str, done: impl Fn(&Computer, &Computer) -> bool) -> Duration {
        self.within(what, Duration::from_secs(90), done)
    }

    pub fn within(
        &mut self,
        what: &str,
        limit: Duration,
        done: impl Fn(&Computer, &Computer) -> bool,
    ) -> Duration {
        let started = Instant::now();
        while !done(&self.a, &self.b) {
            assert!(
                started.elapsed() < limit,
                "{what}: not after {limit:?}; A's sync says {:?}, B's {:?}; A's file {:?}, B's {:?}; A shows {:?}, B {:?}; live {} {}",
                FolderSyncBackend::screen(&*self.a.account).last_error,
                FolderSyncBackend::screen(&*self.b.account).last_error,
                self.a.file("Plan.md"),
                self.b.file("Plan.md"),
                self.a.shown(),
                self.b.shown(),
                self.a.in_text_mode(),
                self.b.in_text_mode(),
            );
            self.turn();
        }
        started.elapsed()
    }

    /// [`Self::same`], once A's file holds `words`.
    pub fn same_after(&mut self, limit: Duration, words: &str) -> String {
        self.within(words, limit, |a, _| a.file("Plan.md").contains(words));
        self.same(limit)
    }

    /// Both files and both screens hold the same text.
    pub fn same(&mut self, limit: Duration) -> String {
        self.within("both hold the same text", limit, |a, b| {
            let file = a.file("Plan.md");
            file == b.file("Plan.md") && a.shown() == file && b.shown() == file
        });
        self.a.file("Plan.md")
    }
}

fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    sorted[(sorted.len() * percent / 100).min(sorted.len() - 1)]
}

/// Types `text` on A a letter at a time and returns how long each took to
/// show on B's screen.
fn delays(room: &mut Room, text: &str, every: Duration) -> Vec<Duration> {
    let marks: Vec<char> = text.chars().collect();
    let before = room.b.shown().matches('~').count();
    let mut typed = Vec::new();
    let mut delays = Vec::new();
    let mut next = Instant::now();
    let limit = Instant::now() + every * marks.len() as u32 + Duration::from_secs(60);
    while delays.len() < marks.len() {
        assert!(
            Instant::now() < limit,
            "{} of {} letters came",
            delays.len(),
            marks.len()
        );
        if typed.len() < marks.len() && Instant::now() >= next {
            typed.push(Instant::now());
            room.type_a("~");
            next += every;
        }
        if room.turn().1 {
            let seen = room.b.shown().matches('~').count() - before;
            while delays.len() < seen {
                delays.push(typed[delays.len()].elapsed());
            }
        }
    }
    delays
}

/// The numbers for the report. Run it in a release build with
/// `--ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn how_long_a_letter_takes() {
    for (name, quality) in [
        ("30 ms", Quality::round_trip(30)),
        ("100 ms", Quality::round_trip(100)),
        ("300 ms", Quality::round_trip(300)),
        (
            "100 ms, 2% lost",
            Quality {
                lost_per_mille: 20,
                ..Quality::round_trip(100)
            },
        ),
        (
            "100 ms, 32 KB/s up",
            Quality {
                upload: 32_000,
                ..Quality::round_trip(100)
            },
        ),
    ] {
        let mut room = Room::live(Who::TwoPeople, quality);
        room.screen_b.frames.clear();
        room.link_a.take_traffic();
        room.link_b.take_traffic();
        let mut took = delays(&mut room, &"~".repeat(240), Duration::from_millis(125));
        took.sort();
        let mut frames = room.screen_b.frames.clone();
        frames.sort();
        println!(
            "{name}: letter median {:?} p95 {:?} max {:?}; {} frames median {:?} p95 {:?} max {:?}; A sent/received {:?}, B {:?}",
            percentile(&took, 50),
            percentile(&took, 95),
            took[took.len() - 1],
            frames.len(),
            percentile(&frames, 50),
            percentile(&frames, 95),
            frames[frames.len() - 1],
            room.link_a.take_traffic(),
            room.link_b.take_traffic(),
        );
    }
}

/// The account's refresh asks the server many things. Letters go out
/// between them, not after the last one.
#[test]
fn letters_never_wait_for_the_accounts_refresh() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(300));
    let mut took = delays(&mut room, &"~".repeat(60), Duration::from_millis(500));
    took.sort();
    println!(
        "letters far away: median {:?}, p95 {:?}, longest {:?}",
        percentile(&took, 50),
        percentile(&took, 95),
        took[took.len() - 1]
    );
    assert!(
        took[took.len() - 1] < Duration::from_millis(3_500),
        "the letters took {took:?}"
    );
}

/// What a computer asks the server for while nobody does anything.
#[test]
#[ignore = "a measurement, not a check"]
fn what_a_quiet_computer_asks_for() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(300));
    room.rest(Duration::from_secs(5));
    room.link_a.take_requests();
    room.link_a.take_traffic();
    let started = tokio::time::Instant::now();
    room.rest(Duration::from_secs(40));
    let requests = room.link_a.take_requests();
    println!(
        "{} requests, {:?} bytes",
        requests.len(),
        room.link_a.take_traffic()
    );
    for (at, line) in requests {
        println!("{:>7.2?} {line}", at - started);
    }
}

/// Ben starts typing at the moment Ana's first words reach his file, before
/// his window shows them. Nobody has to choose a version, and both end with
/// both.
#[test]
fn words_typed_as_the_first_ones_arrive_merge() {
    let mut asked = Vec::new();
    let near = [0, 20, 60, 150, 400, 1_000].map(|wait| (30, wait));
    let far = [0, 0, 150, 1_000].map(|wait| (300, wait));
    for (round_trip, wait) in near.into_iter().chain(far) {
        let mut room = Room::new(Who::TwoPeople, Quality::round_trip(round_trip));
        room.type_a("Ana ");
        room.until("Ana's words arrive", |_, b| {
            b.file("Plan.md").contains("Ana ")
        });
        room.rest(Duration::from_millis(wait));
        let shown = room.b.shown();
        room.type_b("Ben ");
        room.rest(Duration::from_secs(8));
        if room.b.asks_which_version() || room.a.asks_which_version() {
            asked.push((round_trip, wait, shown));
            continue;
        }
        let text = room.same_after(Duration::from_secs(20), "Ben ");
        assert!(text.contains("Ana "), "{text:?}");
    }
    assert!(
        asked.is_empty(),
        "the note asked which version to keep: {asked:?}"
    );
}

/// The document a window takes over tells it of a collaborator's letter, so
/// the window draws it without waiting for something else to happen.
#[test]
fn a_collaborators_letter_wakes_the_window() {
    let rid = app_core::folder_sync::Id([7; 16]);
    let (document, shared) = app_core::text_bridge::TextBridge::document_for_testing(rid, "Plan\n");
    let mut document = document.catch_up("Plan\n", "Plan\n");
    let woken = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let wake = woken.clone();
    document.set_waker(Arc::new(move || {
        wake.store(true, std::sync::atomic::Ordering::SeqCst);
    }));
    shared
        .merge_text("Plan\n".into(), "Plan!\n".into(), 0)
        .unwrap();
    shared.settle().unwrap();
    assert!(woken.load(std::sync::atomic::Ordering::SeqCst));
}

/// A letter shows on the other screen without anybody touching it.
#[test]
fn a_letter_shows_on_a_screen_nobody_touches() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(30));
    let mut took = delays(&mut room, "~~~~~~~~", Duration::from_millis(1_300));
    took.sort();
    assert!(
        took[took.len() - 1] < Duration::from_secs(2),
        "the letters took {took:?}"
    );
}

/// A connection that went silent, as after sleep or a change of network,
/// ends, and the edits of both sides meet on a new one.
#[test]
fn a_silent_connection_gives_way_to_a_new_one() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(30));
    room.link_a.silence();
    room.type_a("asleep ");
    room.type_b("awake ");
    room.rest(Duration::from_secs(5));
    room.link_a.restore();
    let started = Instant::now();
    let text = room.same(Duration::from_secs(70));
    println!(
        "the silent connection gave way after {:?}",
        started.elapsed()
    );
    assert!(
        text.contains("asleep ") && text.contains("awake "),
        "{text:?}"
    );
}

/// Nobody writes, and the connection goes silent under the reader alone.
#[test]
fn a_reader_whose_connection_went_silent_catches_up() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(30));
    room.link_b.silence();
    room.type_a("later ");
    room.rest(Duration::from_secs(5));
    room.link_b.restore();
    let started = Instant::now();
    let text = room.same(Duration::from_secs(70));
    println!("the reader caught up after {:?}", started.elapsed());
    assert!(text.contains("later "), "{text:?}");
}
