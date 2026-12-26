//! Films of two people's windows side by side, to judge by eye: `NOURA_FILM`
//! names the folder they go to, the first window is light and the second
//! dark. Each film is a list of frames that `ffmpeg -f concat` joins.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use app_core::members::{MembersAction, MembersBackend};
use app_core::{App, Platform};
use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;

use super::link::Quality;
use super::loss::{conflicts, other_member, task};
use super::smooth::{Room, Who};
use super::support::{FakeSystem, scenes};
use super::{Computer, Ui};

/// How long a frame stays.
const FRAME: Duration = Duration::from_millis(80);

fn folder() -> Option<PathBuf> {
    std::env::var_os("NOURA_FILM").map(PathBuf::from)
}

/// The theme of the next window while a film is made.
pub fn theme() -> Option<Theme> {
    static SECOND: AtomicBool = AtomicBool::new(false);
    folder()?;
    Some(if SECOND.fetch_xor(true, Ordering::Relaxed) {
        Theme::Dark
    } else {
        Theme::Light
    })
}

/// The app in a window that draws as the desktop's does.
pub fn window(app_data: &Path, theme: Theme, register: impl FnOnce(&mut App)) -> Ui {
    let mut app = App::launch_with(app_data, FakeSystem::new(Platform::Linux));
    register(&mut app);
    scenes::window(app, Platform::Linux, theme, true, 1.0 / 60.0, ())
}

pub struct Film {
    folder: PathBuf,
    started: Instant,
    last: Option<Instant>,
    list: String,
    frames: usize,
}

impl Film {
    fn new(name: &str) -> Option<Self> {
        let folder = folder()?.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        Some(Self {
            folder,
            started: Instant::now(),
            last: None,
            list: "ffconcat version 1.0\n".to_owned(),
            frames: 0,
        })
    }

    /// Adds both windows as they are now, when the last frame has shown
    /// long enough.
    pub fn take(&mut self, a: &mut Computer, b: &mut Computer) {
        let now = Instant::now();
        if self.last.is_some_and(|last| now - last < FRAME) {
            return;
        }
        if let Some(last) = self.last.replace(now) {
            writeln!(self.list, "duration {:.3}", (now - last).as_secs_f64()).unwrap();
        }
        let left = a.harness.render().expect("the window renders");
        let right = b.harness.render().expect("the window renders");
        let mut both = image::RgbaImage::new(
            left.width() + right.width(),
            left.height().max(right.height()),
        );
        image::imageops::replace(&mut both, &left, 0, 0);
        image::imageops::replace(&mut both, &right, i64::from(left.width()), 0);
        let name = format!("{:05}.png", self.frames);
        both.save(self.folder.join(&name)).unwrap();
        writeln!(self.list, "file {name}").unwrap();
        self.frames += 1;
    }

    /// Writes the frames' list, and says where the film is.
    fn end(self) {
        std::fs::write(self.folder.join("film.txt"), self.list).unwrap();
        println!(
            "{} frames over {:?} in {}",
            self.frames,
            self.started.elapsed(),
            self.folder.display()
        );
    }
}

/// Types `text` on one side, or on both at once, as fast as people do.
fn write(room: &mut Room, a: &str, b: &str) {
    let (mut a, mut b) = (a.chars(), b.chars());
    loop {
        let (left, right) = (a.next(), b.next());
        if left.is_none() && right.is_none() {
            return;
        }
        if let Some(letter) = left {
            room.type_a(&letter.to_string());
        }
        room.rest(Duration::from_millis(60));
        if let Some(letter) = right {
            room.type_b(&letter.to_string());
        }
        room.rest(Duration::from_millis(60));
    }
}

fn names(room: &Room) -> (Option<String>, Option<String>) {
    let of = |computer: &Computer| {
        computer
            .cursors()
            .into_iter()
            .find_map(|cursor| cursor.name)
    };
    (of(&room.a), of(&room.b))
}

#[test]
fn a_persons_name_shows_beside_their_moving_cursor() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(30));
    assert_eq!(names(&room), (None, None), "nobody gave a name");
    MembersBackend::act(&*room.a.account, MembersAction::SetName("Ana Lima".into()));
    room.rest(Duration::from_secs(6));
    for _ in 0..20 {
        room.type_a("word ");
        room.rest(Duration::from_millis(500));
        if names(&room).1.is_some() {
            break;
        }
    }
    assert_eq!(names(&room).1.as_deref(), Some("Ana Lima"));
    room.within("the name goes", Duration::from_secs(8), |_, b| {
        b.cursors().iter().all(|cursor| cursor.name.is_none())
    });
    assert!(!room.b.cursors().is_empty(), "the cursor stays");
}

/// Your connection goes silent and then drops while the other writes:
/// their name and cursor go in time, though nothing says they left.
#[test]
fn a_cursor_goes_when_the_connection_does() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(30));
    MembersBackend::act(&*room.a.account, MembersAction::SetName("Ana Lima".into()));
    room.rest(Duration::from_secs(6));
    for _ in 0..20 {
        room.type_a("word ");
        room.rest(Duration::from_millis(500));
        if names(&room).1.is_some() {
            break;
        }
    }
    assert_eq!(names(&room).1.as_deref(), Some("Ana Lima"));
    room.link_b.silence();
    room.type_b("alone ");
    room.within("the name goes", Duration::from_secs(5), |_, b| {
        b.cursors().iter().all(|cursor| cursor.name.is_none())
    });
    room.link_b.cut();
    room.within("the cursor goes", Duration::from_secs(32), |_, b| {
        b.carets().is_empty()
    });
}

#[test]
fn your_own_other_computer_has_no_name() {
    let mut room = Room::live(Who::OnePerson, Quality::round_trip(30));
    MembersBackend::act(&*room.a.account, MembersAction::SetName("Ana Lima".into()));
    room.rest(Duration::from_secs(6));
    room.type_a("word ");
    room.within("the cursor shows", Duration::from_secs(10), |_, b| {
        !b.cursors().is_empty()
    });
    assert_eq!(names(&room).1, None);
}

#[test]
#[ignore = "draws two windows to PNG files, which needs a GPU and NOURA_FILM"]
fn two_people_write_on_film() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(100));
    MembersBackend::act(&*room.a.account, MembersAction::SetName("Ana Lima".into()));
    MembersBackend::act(&*room.b.account, MembersAction::SetName("Ben".into()));
    room.rest(Duration::from_secs(8));
    room.film = Film::new("writing");
    write(&mut room, "\n\nWe meet on Friday at nine.", "");
    room.rest(Duration::from_secs(1));
    write(&mut room, "", "\nI'll bring the seeds. ");
    write(
        &mut room,
        "Then we plant the tomatoes near the wall.",
        "The water is on the left of the shed.",
    );
    room.rest(Duration::from_secs(5));
    room.film.take().unwrap().end();

    room.film = Film::new("dropped");
    room.link_b.silence();
    write(&mut room, " While you're away. ", " On the train. ");
    room.rest(Duration::from_secs(20));
    room.link_b.restore();
    room.same(Duration::from_secs(70));
    room.rest(Duration::from_secs(4));
    room.film.take().unwrap().end();
}

/// Shows the Files page in both windows, where sync says what it needs.
fn files_page(room: &mut Room) {
    for computer in [&mut room.a, &mut room.b] {
        computer
            .harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .get_by_role_and_label(Role::Link, "Files")
            .click();
        computer.harness.run_steps(4);
    }
}

#[test]
#[ignore = "draws two windows to PNG files, which needs a GPU and NOURA_FILM"]
fn a_conflict_and_a_removal_on_film() {
    let mut room = Room::live(Who::TwoPeople, Quality::round_trip(100));
    let water = |room: &Room| {
        (
            room.a.folder.join("Water.md"),
            room.b.folder.join("Water.md"),
        )
    };
    std::fs::write(water(&room).0, task("status: todo")).unwrap();
    room.until("the task arrives", |_, b| {
        b.folder.join("Water.md").exists()
    });
    room.rest(Duration::from_secs(3));
    files_page(&mut room);
    room.film = Film::new("conflict");
    room.link_a.cut();
    room.link_b.cut();
    room.rest(Duration::from_secs(1));
    let (mine, theirs) = water(&room);
    std::fs::write(mine, task("status: done")).unwrap();
    std::fs::write(theirs, task("status: doing")).unwrap();
    room.rest(Duration::from_secs(5));
    room.link_a.restore();
    room.link_b.restore();
    room.until("the conflict", |a, b| {
        conflicts(a) == 1 && conflicts(b) == 1
    });
    room.rest(Duration::from_secs(4));
    let choose = room.b.harness.query_by_role_and_label(Role::Link, "Choose");
    choose.expect("the Files page asks").click();
    room.b.harness.run_steps(8);
    room.rest(Duration::from_secs(5));
    room.film.take().unwrap().end();

    let ben = other_member(&mut room);
    room.film = Film::new("removed");
    MembersBackend::act(&*room.a.account, MembersAction::Remove(ben));
    room.rest(Duration::from_secs(12));
    room.film.take().unwrap().end();
}
