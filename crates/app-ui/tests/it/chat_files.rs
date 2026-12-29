//! Files in a chat's message box through AccessKit: picking, dropping and
//! pasting them, their chips, sending them, the menu `@` opens, and what a
//! sent message shows of them.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{Sender, channel},
    },
    time::Duration,
};

use app_core::Platform;
use egui::{Event, ImeEvent, Key, Modifiers, Pos2, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};

use crate::support::{
    FakePicker, FakeSystem, create_workspace, harness_on, harness_with,
    images::png_at,
    kit::{Ui, open_orb, open_page},
    orbs::{say, scripted, write_file},
    plugins::{self, CHAT, ORBS},
    press, press_with, set_up_provider, settle, test_window, wait_until,
};

pub const CHAT_BOX: &str = "Ask anything";

const SHED: (&str, &str) = ("Notes/Shed.md", "---\naliases: [Toolhouse]\n---\nRakes.\n");
pub const ORB_BOX: &str = "Message Gardener";

pub const GARDENER_ID: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r8d";

const GARDENER: &str = "---\nid: orb_01jd8x3k9q2m7v4c6b1n0p5r8d\ntype: orb\ntitle: Gardener\n\
     provider: Local\nmodel: claude-sonnet-5-5\nreads:\n- '[[Garden]]'\n---\n\
     You look after the garden.\n";

pub struct Desk {
    pub harness: Ui,
    picker: FakePicker,
    root: PathBuf,
    /// What each request to the model said last.
    asked: Arc<Mutex<Vec<String>>>,
    folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with a few files, opened on a new chat. `None` when the
/// plugins aren't built.
pub fn chat() -> Option<Desk> {
    chat_with(&[])
}

/// [`chat`] with `more` files, by path, in the workspace from the start.
fn chat_with(more: &[(&str, &str)]) -> Option<Desk> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    for (path, text) in [
        ("Notes/Garden.md", "Beds.\n"),
        ("Notes/Garlic.md", "Cloves.\n"),
        ("Journal/Été.md", "Chaud.\n"),
        ("Orbs/Gardener/Gardener.md", GARDENER),
    ] {
        write_file(&root, path, text);
    }
    for (path, text) in more {
        write_file(&root, path, text);
    }
    plugins::install_shipped(app_data.path(), parent.path(), &[CHAT, ORBS], true)?;
    set_up_provider(app_data.path());
    let picker = FakePicker::default();
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), picker.clone(), system);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    harness
        .state_mut()
        .app_mut()
        .set_ai_client(scripted(move |request| {
            let last = request.messages.last();
            log.lock().unwrap().push(format!("{last:?}"));
            say("Done.")
        }));
    settle(&mut harness);
    // The Orb's file is new to this device, so it waits for your approval.
    let app = harness.state_mut().app_mut();
    app.review_orb(GARDENER_ID).unwrap();
    app.answer_orb_review(GARDENER_ID, true).unwrap();
    settle(&mut harness);
    open_page(&mut harness, "Chat");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, CHAT_BOX)
            .is_some()
    });
    Some(Desk {
        harness,
        picker,
        root,
        asked,
        folders: (app_data, parent),
    })
}

impl Desk {
    /// Quit Noura and open it again on the same files, with `client` as
    /// the provider.
    pub fn restarted(self, client: Arc<dyn app_core::ai_client::AiStreamer>) -> Self {
        drop(self.harness);
        let system = FakeSystem::new(Platform::current());
        let app_data = self.folders.0.path();
        // Drawing the window can take longer than Noura waits before it takes
        // up what a quit left, so the hold comes first.
        let mut harness = harness_on(app_data, self.picker.clone(), system, |app| {
            app.hold_orb_checks();
            app.set_ai_client(client);
        });
        settle(&mut harness);
        Self { harness, ..self }
    }

    /// A file outside the workspace.
    pub fn outside(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let folder = self.folders.1.path().join("Outside");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// Press the attach button of the box `name` and pick `files`.
    pub fn attach(&mut self, name: &str, files: &[PathBuf]) {
        self.attach_named(name, "Attach files", files);
    }

    /// [`attach`](Self::attach) with the button that's called `button`.
    pub fn attach_named(&mut self, name: &str, button: &str, files: &[PathBuf]) {
        self.picker.answer_files(files);
        self.harness
            .get_by_role_and_label(Role::Form, name)
            .get_by_role_and_label(Role::Button, button)
            .click();
        settle(&mut self.harness);
    }

    fn drop_at(&mut self, files: &[PathBuf], at: Option<Pos2>) {
        self.hover_files(files, at);
        self.harness.input_mut().hovered_files.clear();
        self.harness.input_mut().dropped_files = files
            .iter()
            .map(|path| Arc::new(Dropped(path.clone())) as egui::DroppedFileHandle)
            .collect();
        settle(&mut self.harness);
    }

    fn hover_files(&mut self, files: &[PathBuf], at: Option<Pos2>) {
        self.harness.input_mut().hovered_files = files
            .iter()
            .map(|path| egui::HoveredFile {
                path: Some(path.clone()),
                ..Default::default()
            })
            .collect();
        match at {
            Some(at) => self.harness.hover_at(at),
            None => self.harness.event(Event::PointerGone),
        }
        self.harness.run_steps(30);
    }

    pub fn type_in(&mut self, name: &str, text: &str) {
        self.harness
            .get_by_role_and_label(Role::MultilineTextInput, name)
            .focus();
        settle(&mut self.harness);
        self.harness
            .get_by_role_and_label(Role::MultilineTextInput, name)
            .type_text(text);
        settle(&mut self.harness);
    }

    pub fn text(&self, name: &str) -> String {
        self.harness
            .get_by_role_and_label(Role::MultilineTextInput, name)
            .value()
            .unwrap_or_default()
    }

    /// Wait until the box `name` holds `text`, as after picking a file
    /// whose search still runs on its thread.
    fn wait_for_text(&mut self, name: &str, text: &str) {
        // What moves on screen never settles while the clock stands still.
        for _ in 0..500 {
            if self.text(name) == text {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
            self.harness.step();
        }
        assert_eq!(self.text(name), text);
    }

    /// Stop the clock, so nothing runs out of time however slow the
    /// computer is.
    fn stop_clock(&mut self) {
        self.later(0.0);
        settle(&mut self.harness);
    }

    /// Put the stopped clock `seconds` ahead.
    fn later(&mut self, seconds: f64) {
        let now = self.harness.ctx.input(|input| input.time);
        self.harness.input_mut().time = Some(now + seconds);
    }

    fn clock_runs(&mut self) {
        self.harness.input_mut().time = None;
        settle(&mut self.harness);
    }

    /// Keep the searches for files from looking until the sender sends.
    fn hold_searches(&mut self) -> Sender<()> {
        let (open, wait) = channel();
        let wait = Mutex::new(wait);
        let gate = move |_: &str| {
            // Once the sender is gone, searches run freely.
            let _ = wait.lock().unwrap().recv();
        };
        let app = self.harness.state_mut().app_mut();
        app.set_chat_mention_gate(Some(Arc::new(gate)));
        open
    }

    /// The names on the chips over the text.
    fn chips(&self) -> Vec<String> {
        labels(&self.harness, Role::ListItem, "Attached files", Role::List)
    }

    /// The files the open `@` menu offers, none while it's closed.
    fn menu(&self) -> Vec<String> {
        labels(&self.harness, Role::ListBoxOption, "Files", Role::ListBox)
    }

    fn chosen(&self) -> Option<String> {
        self.harness
            .query_by_role_and_label(Role::ListBox, "Files")?
            .query_all(By::new().role(Role::ListBoxOption))
            .find(|option| option.accesskit_node().is_selected() == Some(true))
            .and_then(|option| option.accesskit_node().label())
    }

    fn menu_rect(&self) -> egui::Rect {
        let menu = self.harness.get_by_role_and_label(Role::ListBox, "Files");
        menu.rect()
    }

    fn form(&self) -> egui::Rect {
        let form = self.harness.get_by_role_and_label(Role::Form, CHAT_BOX);
        form.rect()
    }

    pub fn menu_shows(&mut self, files: &[&str]) {
        // A search runs on a thread of its own.
        let wanted: Vec<String> = files.iter().map(|&file| file.to_owned()).collect();
        for _ in 0..500 {
            if self.menu() == wanted {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
            settle(&mut self.harness);
        }
        assert_eq!(self.menu(), wanted);
    }

    /// Give a search time to end, for a menu that must stay closed.
    fn menu_stays_closed(&mut self) {
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(10));
            settle(&mut self.harness);
            assert_eq!(self.menu(), Vec::<String>::new());
        }
    }

    fn can_send(&self, name: &str) -> bool {
        !self
            .harness
            .get_by_role_and_label(Role::Form, name)
            .get_by_role_and_label(Role::Button, "Send")
            .accesskit_node()
            .is_disabled()
    }

    pub fn send(&mut self, name: &str) {
        self.harness
            .get_by_role_and_label(Role::Form, name)
            .get_by_role_and_label(Role::Button, "Send")
            .click();
        settle(&mut self.harness);
    }

    /// Your messages as their files hold them.
    pub fn said(&self) -> Vec<String> {
        let engine = self.harness.state().app().workspace_engine().unwrap();
        let mut said = Vec::new();
        for chat in engine.list_chats().unwrap() {
            for message in engine.read_chat(&chat.id).unwrap().messages {
                if format!("{:?}", message.kind) == "User" {
                    said.push(message.content.trim().to_owned());
                }
            }
        }
        said
    }

    fn wait_for_answer(&mut self) {
        wait_until(&mut self.harness, |harness| {
            harness
                .query_by_role_and_label(Role::Article, "You")
                .is_some()
                && harness.query_by_label("Done.").is_some()
        });
    }

    fn alerts(&self) -> Vec<String> {
        self.harness
            .query_all(By::new().role(Role::Alert))
            .filter_map(|node| node.accesskit_node().label())
            .collect()
    }
}

fn labels(harness: &Ui, role: Role, list: &str, list_role: Role) -> Vec<String> {
    harness
        .query_by_role_and_label(list_role, list)
        .map(|list| {
            list.query_all(By::new().role(role))
                .filter_map(|node| node.accesskit_node().label())
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|error| error.to_string())
    }
}

/// A point on the messages, away from the box.
fn on_page(harness: &Ui) -> Pos2 {
    let form = harness.get_by_role_and_label(Role::Form, CHAT_BOX).rect();
    Pos2::new(form.center().x, form.top() - 120.0)
}

#[test]
fn picked_files_show_as_chips_you_can_take_off() {
    let Some(mut desk) = chat() else { return };
    let photo = desk.outside("photo.png", &png_at(40, 20, None));
    let report = desk.outside(
        "A very long name for the soil report of the garden 2026.pdf",
        b"%PDF-1.4",
    );
    assert!(!desk.can_send(CHAT_BOX));
    desk.attach(CHAT_BOX, &[photo, report.clone()]);
    assert_eq!(*desk.picker.titles.lock().unwrap(), ["Attach files"]);
    let long = report.file_name().unwrap().to_str().unwrap().to_owned();
    assert_eq!(desk.chips(), ["photo.png".to_owned(), long.clone()]);
    assert_eq!(desk.harness.unnamed_widgets(), Vec::<String>::new());
    assert!(desk.can_send(CHAT_BOX));

    // Backspace in the empty box leaves them.
    desk.harness
        .get_by_role_and_label(Role::MultilineTextInput, CHAT_BOX)
        .focus();
    settle(&mut desk.harness);
    press(&mut desk.harness, Key::Backspace);
    assert_eq!(desk.chips().len(), 2);

    desk.harness.get_by_label("Remove photo.png").click();
    settle(&mut desk.harness);
    assert_eq!(desk.chips(), [long]);
    // A picker you cancel adds nothing.
    desk.attach(CHAT_BOX, &[]);
    assert_eq!(desk.chips().len(), 1);
}

#[test]
fn the_window_keeps_working_while_the_file_dialog_is_open() {
    let Some(mut desk) = chat() else { return };
    let photo = desk.outside("photo.png", &png_at(40, 20, None));
    *desk.picker.open.lock().unwrap() = Some(Vec::new());
    desk.attach(CHAT_BOX, &[]);
    assert_eq!(desk.picker.titles.lock().unwrap().len(), 1);

    // The window draws and takes clicks meanwhile, and opens no second
    // dialog.
    desk.attach(CHAT_BOX, &[]);
    assert_eq!(desk.picker.titles.lock().unwrap().len(), 1);
    assert!(desk.chips().is_empty());

    let answer = desk.picker.open.lock().unwrap().as_mut().unwrap().remove(0);
    answer.send(vec![photo]);
    settle(&mut desk.harness);
    assert_eq!(desk.chips(), ["photo.png"]);

    // The next press opens a dialog again, and one that goes away without
    // an answer is canceled.
    desk.attach(CHAT_BOX, &[]);
    desk.picker.open.lock().unwrap().as_mut().unwrap().clear();
    desk.attach(CHAT_BOX, &[]);
    assert_eq!(desk.picker.titles.lock().unwrap().len(), 3);
    assert_eq!(desk.chips(), ["photo.png"]);
}

#[test]
fn many_files_leave_the_text_and_send_in_view() {
    let Some(mut desk) = chat() else { return };
    let files: Vec<PathBuf> = (0..20)
        .map(|at| desk.outside(&format!("measurement number {at}.txt"), b"1"))
        .collect();
    desk.attach(CHAT_BOX, &files);
    assert_eq!(desk.chips().len(), 20);
    let window = desk.harness.ctx.viewport_rect();
    let form = desk.harness.get_by_role_and_label(Role::Form, CHAT_BOX);
    assert!(window.contains_rect(form.rect()), "{:?}", form.rect());
    for (role, name) in [(Role::MultilineTextInput, CHAT_BOX), (Role::Button, "Send")] {
        let rect = form.get_by_role_and_label(role, name).rect();
        assert!(form.rect().contains_rect(rect), "{name}: {rect:?}");
    }
    assert!(form.rect().height() < 220.0, "{:?}", form.rect());
    // One more than fits says so.
    let more = desk.outside("more.txt", b"1");
    desk.attach(CHAT_BOX, &[more]);
    assert_eq!(
        desk.alerts(),
        ["A message takes up to 20 files. Send these, then attach the rest."]
    );
}

#[test]
fn files_dropped_on_the_page_attach_and_light_the_box_up() {
    let Some(mut desk) = chat() else { return };
    let file = desk.outside("scan.pdf", b"%PDF-1.4");
    let page = on_page(&desk.harness);
    let fill = |desk: &Desk| {
        let form = desk.harness.get_by_role_and_label(Role::Form, CHAT_BOX);
        fill_of(&desk.harness, form.rect())
    };
    let rest = fill(&desk);
    desk.hover_files(std::slice::from_ref(&file), Some(page));
    assert_ne!(fill(&desk), rest);
    // Over the sidebar the box doesn't take them.
    desk.hover_files(std::slice::from_ref(&file), Some(Pos2::new(120.0, 400.0)));
    assert_eq!(fill(&desk), rest);
    desk.drop_at(std::slice::from_ref(&file), Some(Pos2::new(120.0, 400.0)));
    assert_eq!(desk.chips(), Vec::<String>::new());

    desk.drop_at(std::slice::from_ref(&file), Some(page));
    assert_eq!(desk.chips(), ["scan.pdf"]);
    assert_eq!(fill(&desk), rest);
    assert!(!desk.root.join("scan.pdf").exists());

    // Nothing says where the pointer is, as on Linux: the page takes it
    // while no file tree shows.
    let other = desk.outside("other.pdf", b"%PDF-1.4");
    desk.drop_at(std::slice::from_ref(&other), None);
    assert_eq!(desk.chips(), ["scan.pdf", "other.pdf"]);
    assert!(!desk.root.join("other.pdf").exists());

    // A folder says what to do.
    let folder = other.parent().unwrap().to_owned();
    desk.drop_at(&[folder], Some(page));
    assert_eq!(
        desk.alerts(),
        ["“Outside” is a folder or a link. Attach the file itself."]
    );
}

/// The fill of the largest rectangle the last frame painted in `area`.
fn fill_of(harness: &Ui, area: egui::Rect) -> egui::Color32 {
    fn find(shape: &egui::Shape, area: egui::Rect, best: &mut (f32, egui::Color32)) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| find(shape, area, best)),
            egui::Shape::Rect(rect)
                if area.expand(2.0).contains_rect(rect.rect)
                    && rect.fill.a() == 255
                    && rect.rect.area() > best.0 =>
            {
                *best = (rect.rect.area(), rect.fill);
            }
            _ => {}
        }
    }
    let mut best = (0.0, egui::Color32::TRANSPARENT);
    for clipped in &harness.output().shapes {
        find(&clipped.shape, area, &mut best);
    }
    best.1
}

#[test]
fn a_pasted_picture_attaches_and_pasted_text_stays_text() {
    let Some(mut desk) = chat() else { return };
    desk.type_in(CHAT_BOX, "See ");
    let picture = egui::ColorImage::filled([30, 20], egui::Color32::RED);
    desk.harness.event(Event::PasteImage(Arc::new(picture)));
    // Another thread encodes it.
    wait_until(&mut desk.harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListItem, "Pasted image.png")
            .is_some()
    });
    desk.harness.event(Event::Paste("this".to_owned()));
    settle(&mut desk.harness);
    assert_eq!(desk.text(CHAT_BOX), "See this");
    assert_eq!(desk.chips(), ["Pasted image.png"]);
    desk.send(CHAT_BOX);
    desk.wait_for_answer();
    let said = desk.said().remove(0);
    let path = said.split("![[").nth(1).unwrap().trim_end_matches("]]");
    let sent = image::load_from_memory(&std::fs::read(desk.root.join(path)).unwrap()).unwrap();
    assert_eq!((sent.width(), sent.height()), (30, 20));
    assert_eq!(sent.to_rgba8().get_pixel(3, 3).0, [255, 0, 0, 255]);
}

#[test]
fn files_alone_send_from_chat_and_from_an_orb() {
    let Some(mut desk) = chat() else { return };
    let photo = desk.outside("photo.png", &png_at(40, 20, None));
    desk.attach(CHAT_BOX, std::slice::from_ref(&photo));
    assert!(desk.can_send(CHAT_BOX));
    // Enter sends them too: the box has the keyboard after you pick.
    press(&mut desk.harness, Key::Enter);
    desk.wait_for_answer();
    assert_eq!(desk.chips(), Vec::<String>::new());
    assert_eq!(desk.said().len(), 1);
    assert!(desk.said()[0].starts_with("![[Chats/"), "{:?}", desk.said());

    open_orb(&mut desk.harness, "Gardener");
    let plan = desk.outside("plan.txt", b"Dig.");
    desk.attach(ORB_BOX, &[plan]);
    assert_eq!(desk.chips(), ["plan.txt"]);
    desk.send(ORB_BOX);
    desk.wait_for_answer();
    assert_eq!(desk.said().len(), 2);
    assert_eq!(desk.chips(), Vec::<String>::new());
    assert_eq!(desk.asked.lock().unwrap().len(), 2);
}

#[test]
fn a_message_that_fails_keeps_its_text_and_its_files_each_time() {
    let Some(mut desk) = chat() else { return };
    let plan = desk.outside("plan.txt", b"Dig.");
    desk.attach(CHAT_BOX, std::slice::from_ref(&plan));
    desk.type_in(CHAT_BOX, "Read @garden");
    desk.menu_shows(&["Garden, Notes", "Gardener, Orbs/Gardener"]);
    press(&mut desk.harness, Key::Enter);
    desk.type_in(CHAT_BOX, "and this");
    std::fs::remove_file(&plan).unwrap();
    for _ in 0..3 {
        desk.send(CHAT_BOX);
        assert_eq!(desk.text(CHAT_BOX), "Read Garden and this");
        assert_eq!(desk.chips(), ["plan.txt"]);
        assert_eq!(desk.said(), Vec::<String>::new());
    }
    std::fs::write(&plan, "Dig.").unwrap();
    desk.send(CHAT_BOX);
    desk.wait_for_answer();
    assert_eq!(desk.text(CHAT_BOX), "");
    let said = desk.said().remove(0);
    assert!(
        said.starts_with("Read [[Garden]] and this\n\n![["),
        "{said}"
    );
}

#[test]
fn a_file_over_50_mb_says_so() {
    let Some(mut desk) = chat() else { return };
    let film = desk.outside("film.mov", b"");
    let file = std::fs::File::options().write(true).open(&film).unwrap();
    file.set_len(50 * 1024 * 1024 + 1).unwrap();
    desk.attach(CHAT_BOX, &[film]);
    assert_eq!(desk.chips(), Vec::<String>::new());
    assert_eq!(
        desk.alerts(),
        ["“film.mov” is over 50 MB. Attach a smaller file."]
    );
    assert!(!desk.can_send(CHAT_BOX));
    // Typing on clears it.
    desk.type_in(CHAT_BOX, "a");
    assert_eq!(desk.alerts(), Vec::<String>::new());
}

#[test]
fn an_at_offers_files_and_its_keys_pick_one() {
    let Some(mut desk) = chat() else { return };
    let offered = ["Garden, Notes", "Gardener, Orbs/Gardener"];
    desk.type_in(CHAT_BOX, "Read @garde");
    desk.menu_shows(&offered);
    assert_eq!(desk.harness.unnamed_widgets(), Vec::<String>::new());
    assert_eq!(desk.chosen().as_deref(), Some(offered[0]));
    press(&mut desk.harness, Key::ArrowDown);
    assert_eq!(desk.chosen().as_deref(), Some(offered[1]));
    press(&mut desk.harness, Key::ArrowDown);
    assert_eq!(desk.chosen().as_deref(), Some(offered[0]));
    press(&mut desk.harness, Key::ArrowUp);
    assert_eq!(desk.chosen().as_deref(), Some(offered[1]));
    press(&mut desk.harness, Key::ArrowUp);
    let menu = desk.menu_rect();
    assert!(desk.harness.ctx.viewport_rect().contains_rect(menu));

    // Enter picks, and sends nothing.
    press(&mut desk.harness, Key::Enter);
    assert_eq!(desk.text(CHAT_BOX), "Read Garden ");
    desk.menu_stays_closed();
    assert_eq!(desk.said(), Vec::<String>::new());

    // Tab picks as well.
    desk.type_in(CHAT_BOX, "and @garl");
    desk.menu_shows(&["Garlic, Notes"]);
    press(&mut desk.harness, Key::Tab);
    assert_eq!(desk.text(CHAT_BOX), "Read Garden and Garlic ");

    // A click does, and the box keeps the keyboard.
    desk.type_in(CHAT_BOX, "or @garde");
    desk.menu_shows(&offered);
    desk.harness
        .get_by_role_and_label(Role::ListBoxOption, offered[1])
        .click();
    settle(&mut desk.harness);
    assert_eq!(desk.text(CHAT_BOX), "Read Garden and Garlic or Gardener ");
    assert!(
        desk.harness
            .get_by_role_and_label(Role::MultilineTextInput, CHAT_BOX)
            .is_focused()
    );

    // Backspace takes a name whole.
    press(&mut desk.harness, Key::Backspace);
    press(&mut desk.harness, Key::Backspace);
    assert_eq!(desk.text(CHAT_BOX), "Read Garden and Garlic or ");
    desk.type_in(CHAT_BOX, "none");
    press(&mut desk.harness, Key::Enter);
    desk.wait_for_answer();
    assert_eq!(desk.said(), ["Read [[Garden]] and [[Garlic]] or none"]);
}

/// What you wrote to a chat keeps its files and the files it names there,
/// and a menu you left open doesn't open again when you come back.
#[test]
fn an_unsent_message_keeps_its_files_in_its_own_chat() {
    let Some(mut desk) = chat() else { return };
    desk.type_in(CHAT_BOX, "Plan the beds.");
    desk.send(CHAT_BOX);
    desk.wait_for_answer();
    let (soil, pots) = (
        desk.outside("soil.pdf", b"1"),
        desk.outside("pots.pdf", b"2"),
    );
    desk.attach(CHAT_BOX, &[soil]);
    desk.type_in(CHAT_BOX, "Read @garl");
    desk.menu_shows(&["Garlic, Notes"]);
    press(&mut desk.harness, Key::Enter);
    desk.type_in(CHAT_BOX, "and @garde");
    desk.menu_shows(&["Garden, Notes", "Gardener, Orbs/Gardener"]);

    let open = |desk: &mut Desk, chat: Option<&str>| {
        match chat {
            Some(chat) => desk
                .harness
                .get_by_role_and_label(Role::ListBox, "Chats")
                .get_by_role_and_label(Role::ListBoxOption, chat)
                .click(),
            None => desk
                .harness
                .get_by_role_and_label(Role::Button, "New chat")
                .click(),
        }
        settle(&mut desk.harness);
    };
    open(&mut desk, None);
    assert_eq!(desk.text(CHAT_BOX), "");
    assert_eq!(desk.chips(), Vec::<String>::new());
    desk.attach(CHAT_BOX, &[pots]);
    desk.type_in(CHAT_BOX, "Which pots?");

    open(&mut desk, Some("Plan the beds."));
    assert_eq!(desk.text(CHAT_BOX), "Read Garlic and @garde");
    assert_eq!(desk.chips(), ["soil.pdf"]);
    desk.menu_stays_closed();
    desk.send(CHAT_BOX);
    wait_until(&mut desk.harness, |harness| {
        harness
            .query_all(By::new().role(Role::Article).label("You"))
            .count()
            == 2
    });
    let said = desk.said();
    assert!(
        said[1].starts_with("Read [[Garlic]] and @garde"),
        "{said:?}"
    );
    assert!(said[1].ends_with("/files/soil.pdf]]"), "{said:?}");

    open(&mut desk, None);
    assert_eq!(desk.text(CHAT_BOX), "Which pots?");
    assert_eq!(desk.chips(), ["pots.pdf"]);
}

#[test]
fn escape_closes_the_menu_and_the_word_stays_text() {
    let Some(mut desk) = chat() else { return };
    desk.type_in(CHAT_BOX, "@garl");
    desk.menu_shows(&["Garlic, Notes"]);
    press(&mut desk.harness, Key::Escape);
    assert_eq!(desk.text(CHAT_BOX), "@garl");
    desk.menu_stays_closed();
    assert!(
        desk.harness
            .get_by_role_and_label(Role::MultilineTextInput, CHAT_BOX)
            .is_focused()
    );
    // It stays closed for this word, and Enter sends it as text.
    desk.type_in(CHAT_BOX, "i");
    desk.menu_stays_closed();
    press(&mut desk.harness, Key::Enter);
    desk.wait_for_answer();
    assert_eq!(desk.said(), ["@garli"]);
}

#[test]
fn the_menu_stays_closed_in_an_email_address_and_without_a_match() {
    let Some(mut desk) = chat() else { return };
    desk.type_in(CHAT_BOX, "Write to me@garden");
    desk.menu_stays_closed();
    desk.type_in(CHAT_BOX, " or @garde");
    desk.menu_shows(&["Garden, Notes", "Gardener, Orbs/Gardener"]);
    desk.type_in(CHAT_BOX, "zzz");
    desk.menu_shows(&[]);
    desk.menu_stays_closed();
    assert_eq!(desk.text(CHAT_BOX), "Write to me@garden or @gardezzz");
}

#[test]
fn the_menu_takes_accents_and_leaves_keys_to_an_input_method() {
    let Some(mut desk) = chat() else { return };
    desk.type_in(CHAT_BOX, "@");
    // A dead key composes the accent first.
    let preedit = |text: &str| {
        Event::Ime(ImeEvent::Preedit {
            text: text.to_owned(),
            active_range_chars: None,
        })
    };
    desk.harness.event(preedit("´"));
    settle(&mut desk.harness);
    // Enter belongs to the input method while it composes.
    press(&mut desk.harness, Key::Enter);
    assert_eq!(desk.said(), Vec::<String>::new());
    desk.harness
        .event(Event::Ime(ImeEvent::Commit("é".to_owned())));
    settle(&mut desk.harness);
    desk.type_in(CHAT_BOX, "t");
    assert_eq!(desk.text(CHAT_BOX), "@ét");
    // The list for "é" stays until the one for "ét" is in, and Enter picks
    // from that one.
    desk.menu_shows(&["Été, Journal"]);
    press(&mut desk.harness, Key::Enter);
    desk.wait_for_text(CHAT_BOX, "Été ");
    press(&mut desk.harness, Key::Enter);
    desk.wait_for_answer();
    assert_eq!(desk.said(), ["[[Été]]"]);
}

/// An Enter pressed before the first files are in picks the one that
/// matches, and what you type after it comes after the name.
#[test]
fn a_quick_enter_waits_for_the_file() {
    let Some(mut desk) = chat() else { return };
    desk.stop_clock();
    let searches = desk.hold_searches();
    desk.type_in(CHAT_BOX, "Read @garl");
    press(&mut desk.harness, Key::Enter);
    desk.type_in(CHAT_BOX, "now");
    assert_eq!(desk.text(CHAT_BOX), "Read @garl");
    drop(searches);
    desk.wait_for_text(CHAT_BOX, "Read Garlic now");
    assert_eq!(desk.said(), Vec::<String>::new());

    // A second Enter waits its turn and sends.
    let searches = desk.hold_searches();
    desk.type_in(CHAT_BOX, " and @ét");
    press(&mut desk.harness, Key::Enter);
    press(&mut desk.harness, Key::Enter);
    drop(searches);
    desk.wait_for_text(CHAT_BOX, "");
    desk.clock_runs();
    desk.wait_for_answer();
    assert_eq!(desk.said(), ["Read [[Garlic]] now and [[Été]]"]);
}

/// After Noura was busy, one frame brings the word and its Enter.
#[test]
fn an_enter_in_the_same_frame_as_its_word_picks_too() {
    let Some(mut desk) = chat_with(&[SHED]) else {
        return;
    };
    desk.type_in(CHAT_BOX, "See ");
    desk.stop_clock();
    // A note's other name takes a longer read, which Enter waits for too.
    for (word, text) in [
        ("@garl", "See Garlic "),
        ("@toolh", "See Garlic Toolhouse "),
    ] {
        let enter = |pressed| Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let events = &mut desk.harness.input_mut().events;
        events.extend([Event::Text(word.to_owned()), enter(true), enter(false)]);
        desk.wait_for_text(CHAT_BOX, text);
    }
    assert_eq!(desk.said(), Vec::<String>::new());
}

#[test]
fn a_quick_enter_sends_once_when_nothing_matches() {
    let Some(mut desk) = chat() else { return };
    desk.stop_clock();
    let searches = desk.hold_searches();
    desk.type_in(CHAT_BOX, "Ask @nobody");
    press(&mut desk.harness, Key::Enter);
    assert_eq!(desk.text(CHAT_BOX), "Ask @nobody");
    drop(searches);
    desk.wait_for_text(CHAT_BOX, "");
    desk.clock_runs();
    desk.wait_for_answer();
    desk.menu_stays_closed();
    assert_eq!(desk.said(), ["Ask @nobody"]);
}

#[test]
fn a_quick_enter_sends_once_when_the_search_is_slow() {
    let Some(mut desk) = chat() else { return };
    desk.stop_clock();
    let searches = desk.hold_searches();
    desk.type_in(CHAT_BOX, "Read @garl");
    press(&mut desk.harness, Key::Enter);
    desk.type_in(CHAT_BOX, "Then rest");
    desk.later(0.4);
    settle(&mut desk.harness);
    assert_eq!(desk.text(CHAT_BOX), "Read @garl");
    // What you typed after it is the next message.
    desk.later(0.2);
    desk.wait_for_text(CHAT_BOX, "Then rest");
    desk.clock_runs();
    desk.wait_for_answer();
    // The files come too late to change anything.
    drop(searches);
    desk.menu_stays_closed();
    assert_eq!(desk.text(CHAT_BOX), "Then rest");
    assert_eq!(desk.said(), ["Read @garl"]);
}

#[test]
fn escape_takes_back_a_quick_enter() {
    let Some(mut desk) = chat() else { return };
    desk.stop_clock();
    let searches = desk.hold_searches();
    desk.type_in(CHAT_BOX, "Read @garl");
    press(&mut desk.harness, Key::Enter);
    press(&mut desk.harness, Key::Escape);
    drop(searches);
    desk.later(2.0);
    desk.menu_stays_closed();
    assert_eq!(desk.text(CHAT_BOX), "Read @garl");
    // The box still has the keyboard.
    desk.harness.event(Event::Text("ic".to_owned()));
    settle(&mut desk.harness);
    assert_eq!(desk.text(CHAT_BOX), "Read @garlic");
    assert_eq!(desk.said(), Vec::<String>::new());
    desk.clock_runs();
    press(&mut desk.harness, Key::Enter);
    desk.wait_for_answer();
    assert_eq!(desk.said(), ["Read @garlic"]);
}

/// Send, pressed while an Enter waits, sends the message; the Enter
/// doesn't send it again.
#[test]
fn send_replaces_a_waiting_enter() {
    let Some(mut desk) = chat() else { return };
    desk.stop_clock();
    let searches = desk.hold_searches();
    desk.type_in(CHAT_BOX, "Read @garl");
    press(&mut desk.harness, Key::Enter);
    desk.harness
        .get_by_role_and_label(Role::Form, CHAT_BOX)
        .get_by_role_and_label(Role::Button, "Send")
        .click();
    desk.wait_for_text(CHAT_BOX, "");
    drop(searches);
    desk.clock_runs();
    desk.wait_for_answer();
    desk.menu_stays_closed();
    assert_eq!(desk.text(CHAT_BOX), "");
    assert_eq!(desk.said(), ["Read @garl"]);
}

/// Reading the notes' other names can end before the search that asked for
/// it does. The menu then searches again.
#[test]
fn a_note_shows_by_its_other_name_when_the_names_come_first() {
    let Some(mut desk) = chat_with(&[SHED]) else {
        return;
    };
    let (open, wait) = channel::<()>();
    let wait = Mutex::new(wait);
    let gate = move |step: &str| {
        if step == "found" {
            // Once the sender is gone, searches run freely.
            let _ = wait.lock().unwrap().recv();
        }
    };
    let app = desk.harness.state_mut().app_mut();
    app.set_chat_mention_gate(Some(Arc::new(gate)));
    desk.type_in(CHAT_BOX, "@toolh");
    desk.menu_stays_closed();
    drop(open);
    desk.menu_shows(&["Toolhouse, Notes"]);
}

#[test]
fn undo_brings_back_what_you_typed() {
    let Some(mut desk) = chat() else { return };
    desk.type_in(CHAT_BOX, "Read @garl");
    desk.menu_shows(&["Garlic, Notes"]);
    press(&mut desk.harness, Key::Enter);
    assert_eq!(desk.text(CHAT_BOX), "Read Garlic ");
    press_with(&mut desk.harness, Modifiers::COMMAND, Key::Z);
    assert_eq!(desk.text(CHAT_BOX), "Read @garl");
    desk.menu_stays_closed();
    press_with(
        &mut desk.harness,
        Modifiers::COMMAND | Modifiers::SHIFT,
        Key::Z,
    );
    assert_eq!(desk.text(CHAT_BOX), "Read Garlic ");
    press(&mut desk.harness, Key::Enter);
    desk.wait_for_answer();
    assert_eq!(desk.said(), ["Read [[Garlic]]"]);
}

#[test]
fn an_orbs_box_offers_only_the_files_it_reads() {
    let Some(mut desk) = chat() else { return };
    open_orb(&mut desk.harness, "Gardener");
    desk.type_in(ORB_BOX, "@gar");
    desk.menu_shows(&["Garden, Notes", "Gardener, Orbs/Gardener"]);
    press(&mut desk.harness, Key::Escape);
    desk.type_in(ORB_BOX, " @garl");
    desk.menu_stays_closed();
}

#[test]
fn a_sent_message_shows_its_files_and_opens_them() {
    let Some(mut desk) = chat() else { return };
    let photo = desk.outside("photo.png", &png_at(40, 20, None));
    let report = desk.outside("report.pdf", b"%PDF-1.4");
    desk.attach(CHAT_BOX, &[photo, report]);
    desk.type_in(CHAT_BOX, "Compare @garl");
    desk.menu_shows(&["Garlic, Notes"]);
    press(&mut desk.harness, Key::Enter);
    press(&mut desk.harness, Key::Enter);
    desk.wait_for_answer();
    let yours = desk.harness.get_by_role_and_label(Role::Article, "You");
    yours.get_by_role_and_label(Role::Button, "photo.png");
    yours.get_by_role_and_label(Role::Button, "report.pdf");
    let shown: Vec<_> = yours
        .query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect();
    assert_eq!(shown, ["Compare Garlic"]);
    assert_eq!(desk.harness.unnamed_widgets(), Vec::<String>::new());

    // The files go, and the message says so.
    let said = desk.said().remove(0);
    let folder = said.split("![[").nth(1).unwrap();
    let folder = folder.rsplit_once('/').unwrap().0.to_owned();
    std::fs::remove_file(desk.root.join(&folder).join("report.pdf")).unwrap();
    wait_until(&mut desk.harness, |harness| {
        harness
            .query_by_role_and_label(Role::Label, "report.pdf, Missing")
            .is_some()
    });

    desk.harness
        .get_by_role_and_label(Role::Article, "You")
        .get_by_role_and_label(Role::Link, "Garlic")
        .click();
    settle(&mut desk.harness);
    let open = |desk: &Desk| {
        let tab = desk.harness.state().app().active_tab();
        tab.and_then(|tab| tab.file().map(|file| file.relative_path.clone()))
    };
    assert_eq!(open(&desk).as_deref(), Some("Notes/Garlic.md"));
}

#[test]
fn a_file_an_answer_links_to_opens_from_the_answer() {
    let Some(mut desk) = chat() else { return };
    desk.harness
        .state_mut()
        .app_mut()
        .set_ai_client(scripted(|_| {
            say("I made [[Garlic]], from [your beds](Notes/Garden.md).")
        }));
    desk.type_in(CHAT_BOX, "Plan the garlic");
    press(&mut desk.harness, Key::Enter);
    wait_until(&mut desk.harness, |harness| {
        harness
            .query_by_role_and_label(Role::Link, "Garlic")
            .is_some()
    });
    assert!(
        desk.harness
            .query_by_role_and_label(Role::Link, "your beds")
            .is_some()
    );
    desk.harness
        .get_by_role_and_label(Role::Link, "Garlic")
        .click();
    settle(&mut desk.harness);
    let app = desk.harness.state().app();
    let open = app.active_tab().and_then(|tab| tab.file());
    assert_eq!(
        open.map(|file| file.relative_path.as_str()),
        Some("Notes/Garlic.md")
    );
}

#[test]
fn the_menu_opens_over_the_box_and_covers_no_file() {
    let Some(mut desk) = chat() else { return };
    let files: Vec<PathBuf> = (0..8)
        .map(|at| desk.outside(&format!("measurement number {at}.txt"), b"1"))
        .collect();
    desk.attach(CHAT_BOX, &files);
    desk.type_in(CHAT_BOX, "@garde");
    desk.menu_shows(&["Garden, Notes", "Gardener, Orbs/Gardener"]);
    let window = desk.harness.ctx.viewport_rect();
    let (menu, form) = (desk.menu_rect(), desk.form());
    assert!(window.contains_rect(menu), "{menu:?}");
    assert!(menu.bottom() <= form.top(), "{menu:?} covers {form:?}");
    let start = menu.left();
    press(&mut desk.harness, Key::Escape);

    // It lines up with its "@", not with the box or the caret.
    desk.type_in(CHAT_BOX, " and a few words, then @garde");
    desk.menu_shows(&["Garden, Notes", "Gardener, Orbs/Gardener"]);
    let along = desk.menu_rect().left();
    assert!(along > start + 80.0, "{along} after {start}");
    desk.type_in(CHAT_BOX, "n");
    desk.menu_shows(&["Garden, Notes", "Gardener, Orbs/Gardener"]);
    assert!((desk.menu_rect().left() - along).abs() < 0.5);
}

#[test]
fn a_chips_name_is_whole_while_it_fits() {
    let Some(mut desk) = chat() else { return };
    let long = "A very long name for the soil report of the garden 2026.pdf";
    let endless = format!("{}.pdf", "soil and water ".repeat(11).trim_end());
    let files = [desk.outside(long, b"1"), desk.outside(&endless, b"2")];
    desk.attach(CHAT_BOX, &files);
    let shows = |desk: &Desk, text: &str| {
        let shapes = &desk.harness.output().shapes;
        shapes.iter().any(|clipped| holds(&clipped.shape, text))
    };
    assert!(shows(&desk, long));
    assert!(!shows(&desk, &endless));
    let form = desk.form();
    let chip = desk
        .harness
        .get_by_role_and_label(Role::ListItem, &endless)
        .rect();
    assert!(form.contains_rect(chip), "{chip:?} in {form:?}");
    // The whole name shows on hover.
    desk.harness
        .hover_at(chip.left_center() + egui::vec2(60.0, 0.0));
    desk.harness.run_steps(60);
    assert!(shows(&desk, &endless));

    desk.send(CHAT_BOX);
    desk.wait_for_answer();
    desk.harness.hover_at(Pos2::new(1.0, 1.0));
    desk.harness.run_steps(60);
    assert!(shows(&desk, long));
    assert!(!shows(&desk, &endless));
    let sent = desk
        .harness
        .get_by_role_and_label(Role::Button, &endless)
        .rect();
    let yours = desk.harness.get_by_role_and_label(Role::Article, "You");
    assert!(yours.rect().expand(1.0).contains_rect(sent), "{sent:?}");
    desk.harness.hover_at(sent.center());
    desk.harness.run_steps(60);
    assert!(shows(&desk, &endless));
}

/// Whether `shape` draws a text that is `text`, wrapped or not.
fn holds(shape: &egui::Shape, text: &str) -> bool {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().any(|shape| holds(shape, text)),
        egui::Shape::Text(drawn) => drawn.galley.text() == text,
        _ => false,
    }
}

#[test]
fn a_copied_mention_pastes_as_a_mention() {
    let Some(mut desk) = chat() else { return };
    desk.type_in(CHAT_BOX, "Read @garl");
    desk.menu_shows(&["Garlic, Notes"]);
    press(&mut desk.harness, Key::Enter);
    press_with(&mut desk.harness, Modifiers::COMMAND, Key::A);
    desk.harness.event(Event::Copy);
    desk.harness.run_steps(1);
    let plain = desk.harness.output().platform_output.commands.clone();
    let plain = plain.into_iter().find_map(|command| match command {
        egui::OutputCommand::CopyText(text) => Some(text),
        _ => None,
    });
    assert_eq!(plain.as_deref(), Some("Read Garlic "));
    press(&mut desk.harness, Key::ArrowRight);
    desk.harness.event(Event::Paste("Read Garlic ".to_owned()));
    settle(&mut desk.harness);
    assert_eq!(desk.text(CHAT_BOX), "Read Garlic Read Garlic ");
    desk.menu_stays_closed();

    // Cut, and pasted in another box. The same name typed stays text.
    press_with(&mut desk.harness, Modifiers::COMMAND, Key::A);
    desk.harness.event(Event::Cut);
    settle(&mut desk.harness);
    assert_eq!(desk.text(CHAT_BOX), "");
    open_orb(&mut desk.harness, "Gardener");
    desk.type_in(ORB_BOX, "So: ");
    let cut = "Read Garlic Read Garlic ".to_owned();
    desk.harness.event(Event::Paste(cut));
    settle(&mut desk.harness);
    desk.type_in(ORB_BOX, "and Garlic");
    desk.send(ORB_BOX);
    desk.wait_for_answer();
    let said = desk.said().remove(0);
    assert_eq!(said, "So: Read [[Garlic]] Read [[Garlic]] and Garlic");
}

/// Everything under `folder` whose bytes hold `words`.
fn files_with(folder: &Path, words: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_with(&path, words));
        } else if std::fs::read(&path).is_ok_and(|bytes| {
            bytes
                .windows(words.len())
                .any(|part| part == words.as_bytes())
        }) {
            found.push(path);
        }
    }
    found
}

fn open_chat(desk: &mut Desk, chat: &str) {
    desk.harness
        .get_by_role_and_label(Role::ListBox, "Chats")
        .get_by_role_and_label(Role::ListBoxOption, chat)
        .click();
    settle(&mut desk.harness);
}

fn new_chat(desk: &mut Desk) {
    desk.harness
        .get_by_role_and_label(Role::Button, "New chat")
        .click();
    settle(&mut desk.harness);
}

#[test]
fn what_you_havent_sent_is_still_in_its_box_after_a_restart() {
    let Some(mut desk) = chat() else { return };
    desk.type_in(CHAT_BOX, "Plan the beds.");
    desk.send(CHAT_BOX);
    desk.wait_for_answer();
    desk.type_in(CHAT_BOX, "Read @garl");
    desk.menu_shows(&["Garlic, Notes"]);
    press(&mut desk.harness, Key::Enter);
    desk.type_in(CHAT_BOX, "zucchini");
    new_chat(&mut desk);
    desk.type_in(CHAT_BOX, "Which pots?");
    open_orb(&mut desk.harness, "Gardener");
    // Noura quits right after the last key.
    desk.type_in(ORB_BOX, "Water them");

    let mut desk = desk.restarted(scripted(|_| say("Done.")));
    open_page(&mut desk.harness, "Chat");
    new_chat(&mut desk);
    desk.wait_for_text(CHAT_BOX, "Which pots?");
    open_chat(&mut desk, "Plan the beds.");
    desk.wait_for_text(CHAT_BOX, "Read Garlic zucchini");
    // The test's keychain starts empty, so the Orb waits for you again.
    open_orb(&mut desk.harness, "Gardener, Review");
    desk.wait_for_text(ORB_BOX, "Water them");
    assert_eq!(
        files_with(&desk.root, "zucchini"),
        Vec::<PathBuf>::new(),
        "nothing you haven't sent reaches the workspace"
    );

    // Sent words are gone from the box for good.
    open_page(&mut desk.harness, "Chat");
    open_chat(&mut desk, "Plan the beds.");
    desk.send(CHAT_BOX);
    wait_until(&mut desk.harness, |harness| {
        harness
            .query_all(By::new().role(Role::Article).label("You"))
            .count()
            == 2
    });
    assert_eq!(desk.text(CHAT_BOX), "");
    assert_eq!(desk.said()[1], "Read [[Garlic]] zucchini");
    let mut desk = desk.restarted(scripted(|_| say("Done.")));
    open_page(&mut desk.harness, "Chat");
    new_chat(&mut desk);
    desk.wait_for_text(CHAT_BOX, "Which pots?");
    open_chat(&mut desk, "Plan the beds.");
    settle(&mut desk.harness);
    assert_eq!(desk.text(CHAT_BOX), "");
    let app_data = desk.folders.0.path().join("workspaces");
    let kept: Vec<PathBuf> = files_with(&app_data, "zucchini");
    assert!(
        kept.iter()
            .all(|path| !path.ends_with("unsent-messages.json")),
        "{kept:?}"
    );
}

#[test]
fn two_windows_share_a_chats_unsent_words_and_sending_clears_both() {
    let Some(mut desk) = chat() else { return };
    let second = desk
        .harness
        .state_mut()
        .app_mut()
        .new_window()
        .expect("the workspace is open");
    let mut second = test_window(second, Platform::current(), FakePicker::default(), ());
    settle(&mut second);
    open_page(&mut second, "Chat");
    let written = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, CHAT_BOX)
            .value()
            .unwrap_or_default()
    };

    desk.type_in(CHAT_BOX, "Which pots");
    settle(&mut second);
    assert_eq!(written(&second), "Which pots");
    // The other window goes on where this one stopped.
    second
        .get_by_role_and_label(Role::MultilineTextInput, CHAT_BOX)
        .focus();
    settle(&mut second);
    press(&mut second, Key::End);
    second
        .get_by_role_and_label(Role::MultilineTextInput, CHAT_BOX)
        .type_text(" fit?");
    settle(&mut second);
    settle(&mut desk.harness);
    assert_eq!(desk.text(CHAT_BOX), "Which pots fit?");

    desk.send(CHAT_BOX);
    desk.wait_for_answer();
    settle(&mut second);
    assert_eq!(desk.text(CHAT_BOX), "");
    assert_eq!(written(&second), "");
    assert_eq!(desk.said(), ["Which pots fit?"]);
}
