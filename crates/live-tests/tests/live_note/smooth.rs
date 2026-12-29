//! What two people feel while they write in one note: how long a letter
//! takes to reach the other screen, and what a dropped or silent
//! connection does. The windows here draw only when the app asks, as the
//! desktop's do, so a change nobody announces stays off the screen.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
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
    pub film: Option<super::film::Film>,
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
            film: None,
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

    /// Quits the app on the second computer, whatever it was doing, and
    /// starts it again.
    pub fn restart_b(mut self) -> Self {
        drop(self.b);
        self.b = Computer::run(
            self._folders.1.app_data.path(),
            self._folders.1.dir.path(),
            self._devices.1.secrets.clone(),
        );
        self.screen_b = Screen::of(&self.b);
        self.screen_b.ask();
        self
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
        if let Some(film) = &mut self.film {
            film.take(&mut self.a, &mut self.b);
        }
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

/// This process's CPU time and memory: two apps, their server and the
/// connections between them.
fn spent() -> (Duration, u64) {
    let ps = std::process::Command::new("ps")
        .args(["-o", "time=,rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let text = String::from_utf8(ps.stdout).unwrap();
    let mut parts = text.split_whitespace();
    let seconds = parts
        .next()
        .unwrap()
        .split([':', '-'])
        .fold(0.0, |sum, part| sum * 60.0 + part.parse::<f64>().unwrap());
    let kilobytes: u64 = parts.next().unwrap().parse().unwrap();
    (Duration::from_secs_f64(seconds), kilobytes / 1024)
}

/// What two apps cost while nobody types, while one does, after `MINUTES`
/// of both typing, and in a note of `KILOBYTES`.
#[test]
#[ignore = "a measurement, not a check"]
fn what_it_costs() {
    let set = |name: &str, or: u64| {
        std::env::var(name).map_or(or, |value| value.parse().expect("a number"))
    };
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(100));
    let kilobytes = set("KILOBYTES", 0);
    if kilobytes > 0 {
        let line = "A line of a long note, with a few words to wrap and draw.\n\n";
        let text = line.repeat(kilobytes as usize * 1024 / line.len());
        room.a.harness.event(egui::Event::Paste(text));
        room.screen_a.ask();
        let took = room.until("the long text arrives", |a, b| {
            let file = b.file("Plan.md");
            file.len() as u64 > kilobytes * 1000 && file == a.file("Plan.md")
        });
        println!("{kilobytes} KB arrived after {took:?}");
    }
    let report = |room: &mut Room, what: &str, typing: bool, time: u64| {
        room.link_a.take_traffic();
        room.screen_a.frames.clear();
        room.screen_b.frames.clear();
        let (before, _) = spent();
        let started = Instant::now();
        let mut letters = Vec::new();
        if typing {
            letters = delays(
                room,
                &"~".repeat(time as usize * 8),
                Duration::from_millis(125),
            );
            letters.sort();
        } else {
            room.rest(Duration::from_secs(time));
        }
        let took = started.elapsed();
        let (after, memory) = spent();
        let frames = |screen: &Screen| {
            let mut frames = screen.frames.clone();
            frames.sort();
            if frames.is_empty() {
                return "no frames".to_owned();
            }
            format!(
                "{} frames, p95 {:.1?}, max {:.1?}",
                frames.len(),
                percentile(&frames, 95),
                frames[frames.len() - 1]
            )
        };
        let letters = if letters.is_empty() {
            String::new()
        } else {
            format!(
                ", letter median {:.0?} p95 {:.0?}",
                percentile(&letters, 50),
                percentile(&letters, 95)
            )
        };
        println!(
            "{what}: CPU {:.1}% for both, {memory} MB{letters}; writer {}; reader {}; writer sent/received {:?} in {took:.0?}",
            after.saturating_sub(before).as_secs_f64() / took.as_secs_f64() * 100.0,
            frames(&room.screen_a),
            frames(&room.screen_b),
            room.link_a.take_traffic(),
        );
    };
    report(&mut room, "idle", false, 60);
    report(&mut room, "typing", true, 30);
    let end = Instant::now() + Duration::from_secs(60 * set("MINUTES", 0));
    if Instant::now() < end {
        let mut told = (Instant::now(), spent().0);
        while Instant::now() < end {
            room.type_a("ab ");
            room.rest(Duration::from_millis(150));
            room.type_b("cd ");
            room.rest(Duration::from_millis(150));
            if told.0.elapsed() >= Duration::from_secs(60) {
                let (now, memory) = spent();
                let behind = |typist: &Computer, reader: &Computer, word: &str| {
                    let count = |computer: &Computer| computer.shown().matches(word).count();
                    count(typist).saturating_sub(count(reader))
                };
                println!(
                    "  {} letters; behind by {} and {} words; CPU {:.0}%, {memory} MB",
                    room.a.shown().len(),
                    behind(&room.a, &room.b, "ab "),
                    behind(&room.b, &room.a, "cd "),
                    now.saturating_sub(told.1).as_secs_f64() / told.0.elapsed().as_secs_f64()
                        * 100.0,
                );
                told = (Instant::now(), now);
            }
        }
        room.rest(Duration::from_secs(10));
        report(&mut room, "idle, later", false, 60);
        report(&mut room, "typing, later", true, 30);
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

/// Where the words `text` stand on the screen, if they show.
fn stands_at(computer: &Computer, text: &str) -> Option<f32> {
    use egui_kittest::kittest::NodeT as _;
    computer
        .harness
        .query_all_by_role(Role::TextRun)
        .find(|node| {
            let node = node.accesskit_node();
            node.value().is_some_and(|value| value.contains(text))
        })
        .map(|node| node.rect().top())
}

/// What you read, your selection and the letters an input method hasn't
/// finished stay where they are while someone writes above them.
#[test]
fn your_place_stays_while_the_other_writes_above() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(30));
    let long: String = (1..=80)
        .map(|n| format!("\n\nParagraph {n} here."))
        .collect();
    room.type_a(&long);
    room.same_after(Duration::from_secs(30), "Paragraph 80 here.");
    let command = egui::Modifiers::COMMAND;
    room.a.harness.key_press_modifiers(command, egui::Key::End);
    room.a.harness.run_steps(3);
    for _ in 0..4 {
        room.a
            .harness
            .key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowLeft);
        room.a.harness.run_steps(1);
    }
    room.rest(Duration::from_secs(1));
    room.b.harness.get_by_role(Role::MultilineTextInput).focus();
    room.b.harness.key_press_modifiers(command, egui::Key::Home);
    room.b.harness.run_steps(3);

    let selected = |computer: &Computer| {
        use egui_kittest::kittest::NodeT as _;
        let note = computer.harness.get_by_role(Role::MultilineTextInput);
        let node = note.accesskit_node();
        node.text_selection().map(|range| range.text())
    };
    let place = stands_at(&room.a, "Paragraph 78 here").expect("it shows");
    assert_eq!(selected(&room.a).as_deref(), Some("lan\n"));
    for letter in "Above\n\nit all\n\n".chars() {
        room.type_b(&letter.to_string());
        let end = Instant::now() + Duration::from_millis(150);
        while Instant::now() < end {
            room.turn();
            assert_eq!(stands_at(&room.a, "Paragraph 78 here"), Some(place));
        }
    }
    room.within("the words arrive", Duration::from_secs(10), |a, _| {
        a.shown().contains("it all\n\n")
    });
    assert_eq!(stands_at(&room.a, "Paragraph 78 here"), Some(place));
    assert_eq!(selected(&room.a).as_deref(), Some("lan\n"));

    // Half a word in Japanese, then the rest of it.
    room.a.harness.key_press_modifiers(command, egui::Key::End);
    room.a.harness.run_steps(3);
    let ime = |room: &mut Room, event| {
        room.a.harness.event(egui::Event::Ime(event));
        room.a.harness.run_steps(2);
    };
    let half = |text: &str| egui::ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: Some(0..text.chars().count()),
    };
    ime(&mut room, half("に"));
    room.type_b("while you compose ");
    room.within("the words arrive", Duration::from_secs(10), |a, _| {
        a.shown().contains("while you compose ")
    });
    assert!(!room.b.shown().contains('に'), "the half word went out");
    ime(&mut room, half("にほん"));
    ime(&mut room, egui::ImeEvent::Commit("日本".into()));
    let text = room.same_after(Duration::from_secs(20), "日本");
    assert!(text.ends_with("# Plan\n日本"), "{text}");
}

/// While both type, each one's cursor on the other's screen stands at the
/// end of what they typed, not letters behind it.
#[test]
fn a_cursor_keeps_up_with_its_text() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(100));
    let mut gaps = Vec::new();
    let mut gone = 0;
    // The first letters take a few seconds on a busy computer, whose pushes
    // are slow, but they arrive while both type on.
    let limit = Instant::now() + Duration::from_secs(15);
    let (mut turn, mut measured) = (0, 0);
    while measured < 60 {
        room.type_a("à");
        room.rest(Duration::from_millis(60));
        room.type_b("ß");
        let arrived = room.a.shown().contains('ß') && room.b.shown().contains('à');
        assert!(
            arrived || Instant::now() < limit,
            "no letters arrived while both typed"
        );
        let measure = arrived && turn >= 20;
        turn += 1;
        measured += usize::from(measure);
        let end = Instant::now() + Duration::from_millis(60);
        while Instant::now() < end {
            room.turn();
            if !measure {
                continue;
            }
            for (screen, letter) in [(&room.a, 'ß'), (&room.b, 'à')] {
                let text = screen.shown();
                let last = text.rfind(letter).expect("letters arrived") + letter.len_utf8();
                let last = text[..last].chars().count();
                match screen.carets().first() {
                    Some(at) => gaps.push(last.abs_diff(*at)),
                    None => gone += 1,
                }
            }
        }
    }
    gaps.sort_unstable();
    let (median, most) = (gaps[gaps.len() / 2], gaps[gaps.len() - 1]);
    println!("a cursor trails by {median} letters, at most {most}; gone {gone} times");
    assert!(
        median <= 1 && most <= 6 && gone == 0,
        "{median} {most} {gone}"
    );
}

/// Two people type at a normal speed for two minutes in a note that already
/// holds `letters`, in paragraphs or in a single one. Neither side may fall
/// behind, and both hold the same text soon after they stop.
fn two_people_in_a_long_note(letters: usize, one_paragraph: bool) {
    const EVERY: Duration = Duration::from_millis(125);
    // Ben writes 'x' and Ana 'z', which the text doesn't use, eight letters
    // a second each.
    const WORDS: [&str; 6] = ["x", "x", "x", "x", "x", " "];
    let seconds = std::env::var("SECONDS").map_or(120, |n| n.parse().expect("a number"));
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(100));
    let line = "Some words of a long note, to wrap and draw in a line.";
    let text = if one_paragraph {
        format!("{line} ").repeat(letters / (line.len() + 1))
    } else {
        format!("{line}\n\n").repeat(letters / (line.len() + 2))
    };
    room.a.harness.event(egui::Event::Paste(text));
    room.screen_a.ask();
    room.until("the long text arrives", |a, b| {
        let file = b.file("Plan.md");
        file.len() > letters * 9 / 10 && file == a.file("Plan.md") && b.shown() == file
    });
    room.rest(Duration::from_secs(5));
    let _ = app_core::sync::journal::stats::take_kinds();
    room.screen_a.frames.clear();
    room.screen_b.frames.clear();
    let ((before, _), started) = (spent(), Instant::now());
    let (mut typed, mut most, mut lags) = (0usize, (0, 0), Vec::new());
    let mut next = Instant::now();
    while started.elapsed() < Duration::from_secs(seconds) {
        if Instant::now() >= next {
            let letter = WORDS[typed % WORDS.len()];
            room.type_a(if letter == " " { " " } else { "z" });
            room.type_b(letter);
            typed += 1;
            next += EVERY;
            if typed.is_multiple_of(8) {
                let behind = |typist: &Computer, reader: &Computer, letter: char| {
                    let count = |computer: &Computer| computer.shown().matches(letter).count();
                    count(typist).saturating_sub(count(reader))
                };
                let now = (behind(&room.a, &room.b, 'z'), behind(&room.b, &room.a, 'x'));
                most = (most.0.max(now.0), most.1.max(now.1));
                lags.push(now.0.max(now.1));
            }
        }
        room.turn();
    }
    let took = started.elapsed();
    let (after, memory) = spent();
    let writes = app_core::sync::journal::stats::take_kinds();
    let stopped = Instant::now();
    let text = room.same(Duration::from_secs(30));
    let met = stopped.elapsed();
    room.rest(Duration::from_secs(5));
    let (rested, idle) = (spent().0, Instant::now());
    room.rest(Duration::from_secs(10));
    let idle =
        spent().0.saturating_sub(rested).as_secs_f64() / idle.elapsed().as_secs_f64() * 100.0;
    lags.sort_unstable();
    let mut frames: Vec<_> = [&room.screen_a, &room.screen_b]
        .iter()
        .flat_map(|screen| screen.frames.iter().copied())
        .collect();
    frames.sort();
    println!(
        "{} letters, {}: {typed} letters each in {took:.0?}; behind by at most {} and {} letters, median {}; met {met:.1?} after they stopped; CPU {:.0}% for both, {idle:.0}% at rest, {memory} MB; frames p95 {:.1?}, max {:.1?}",
        text.len(),
        if one_paragraph {
            "one paragraph"
        } else {
            "paragraphs"
        },
        most.0,
        most.1,
        lags[lags.len() / 2],
        after.saturating_sub(before).as_secs_f64() / took.as_secs_f64() * 100.0,
        percentile(&frames, 95),
        frames[frames.len() - 1],
    );
    for (kind, (count, bytes)) in &writes {
        println!(
            "    {kind:20} {:6.1} writes and {:8.1} KB a second",
            *count as f64 / took.as_secs_f64(),
            *bytes as f64 / 1024.0 / took.as_secs_f64()
        );
    }
    let wanted = typed - typed / WORDS.len();
    assert!(text.matches('x').count() >= wanted && text.matches('z').count() >= wanted);
    assert!(
        typed as u64 >= seconds * 8 * 9 / 10,
        "the windows kept up with only {typed} letters"
    );
    // Three seconds of typing.
    assert!(most.0 <= 24 && most.1 <= 24, "behind by {most:?} letters");
    assert!(met < Duration::from_secs(5), "met after {met:?}");
}

#[test]
#[ignore = "takes two minutes and a release build"]
fn two_people_in_20_000_letters_of_paragraphs() {
    two_people_in_a_long_note(20_000, false);
}

#[test]
#[ignore = "takes two minutes and a release build"]
fn two_people_in_20_000_letters_of_one_paragraph() {
    two_people_in_a_long_note(20_000, true);
}

#[test]
#[ignore = "takes two minutes and a release build"]
fn two_people_in_60_000_letters_of_paragraphs() {
    two_people_in_a_long_note(60_000, false);
}

#[test]
#[ignore = "takes two minutes and a release build"]
fn two_people_in_60_000_letters_of_one_paragraph() {
    two_people_in_a_long_note(60_000, true);
}
