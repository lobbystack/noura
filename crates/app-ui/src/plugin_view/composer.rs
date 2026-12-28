//! Files in a chat's message box: the button, drops and pastes that attach
//! them, the chips that show them, and the menu that `@` opens to name
//! one. `conversation` draws the box and asks this for its parts.
//!
//! A box takes files when its plugin said where it sends, with
//! `ai.attach-to`. The kernel holds what's attached; [`Draft`] holds the
//! text and what the interface needs between frames.

mod at_menu;
mod chips;
mod keys;
mod pictures;
pub(super) mod sent;
mod written;

use std::{
    ops::Range,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use app_core::{App, AppError, ChatAttachment, DEFAULT_ORB_ID, i18n::Lang};
use egui::{
    Context, Event, EventFilter, FontSelection, Galley, Id, ImeEvent, Key, Rect, TextBuffer,
    TextFormat, Ui,
    accesskit::Role,
    text::{CCursor, CCursorRange, CharIndex, LayoutJob},
    text_edit::{TextEditOutput, TextEditState},
};

use self::{
    at_menu::{AtMenu, Picked, Waited},
    written::{Mention, Written, moved},
};
use super::{Kit, Place};
use crate::{
    common::{Btn, NodeBounds},
    dialogs::{Dialogs, Purpose},
    icons,
    theme::{Palette, SPACE_4, SPACE_12, SUPPORTING_SIZE, anim_time, margin_xy},
};

/// How many problems show at once.
const PROBLEMS: usize = 3;

/// How long the highlight for files over the page takes to come and go, in
/// seconds.
const HIGHLIGHT: f32 = 0.12;

/// Where a box attaches files.
#[derive(Clone, PartialEq, Eq)]
struct Target {
    plugin: String,
    /// The chat or the Orb.
    to: String,
}

/// A message on its way: its plugin hasn't answered yet.
#[derive(Clone)]
struct Sent {
    written: Written,
    /// The attachments that go with it.
    files: Vec<String>,
}

/// Pictures you pasted, once another thread has encoded them.
#[derive(Default)]
struct Pasted {
    encoding: usize,
    ready: Vec<Option<Vec<u8>>>,
}

/// What a message box remembers between frames, in egui's memory under
/// its ID.
#[derive(Clone)]
pub(super) struct Draft {
    id: Id,
    /// The value the plugin drew last.
    drawn: String,
    written: Written,
    target: Option<Target>,
    files: Vec<ChatAttachment>,
    /// What `files` was read for: the target, and the kernel's count of
    /// changes.
    read: Option<(Target, u64)>,
    sent: Option<Sent>,
    menu: AtMenu,
    /// Where the `@` the menu is open for starts.
    at: f32,
    /// An input method composes a character.
    composing: bool,
    pasted: Arc<Mutex<Pasted>>,
    /// How strongly the box shows that a drop attaches files, up to 1.
    pub(super) highlight: f32,
    /// The text as the frame began.
    before: String,
    /// What had the keyboard when the box drew last.
    focus: Option<Id>,
    /// The keys pressed after an Enter that waits for the menu's files.
    later: Vec<Event>,
    /// An Enter that waited sends the message now.
    enter: bool,
    /// The pass the box drew in last.
    pass: u64,
    /// It didn't draw in the pass before this one.
    appeared: bool,
    /// Your unsent words as Noura kept them last, once the box looked.
    kept: Option<Kept>,
}

/// The unsent words a box and Noura agreed on last.
#[derive(Clone)]
struct Kept {
    key: String,
    version: u64,
    words: String,
}

impl Draft {
    /// The box `node`, which the plugin drew holding `value`. The text
    /// stays until the plugin draws another value or you send it.
    pub(super) fn load(ui: &Ui, node: &str, value: &str, kit: &mut Kit) -> Self {
        let id = kit.id(node);
        let before = ui
            .data_mut(|data| data.remove_temp::<Option<Self>>(id))
            .flatten();
        let first = before.is_none();
        let mut draft = before
            .filter(|draft| draft.drawn == value)
            .unwrap_or_else(|| Self {
                id,
                drawn: value.to_owned(),
                written: read(kit.app, value),
                target: None,
                files: Vec::new(),
                read: None,
                sent: None,
                menu: AtMenu::default(),
                at: 0.0,
                composing: false,
                pasted: Arc::default(),
                highlight: 0.0,
                before: String::new(),
                focus: None,
                later: Vec::new(),
                enter: false,
                pass: 0,
                appeared: true,
                kept: None,
            });
        if draft.sent.is_some()
            && !kit.app.is_plugin_work_pending()
            && let Some(sent) = draft.sent.take()
            // The plugin still holds the message, so it didn't go out.
            && draft.written.text.is_empty()
            && !value.is_empty()
            && sent.written.message() == value
        {
            draft.written = sent.written;
        }
        draft.target = match kit.place {
            Place::Page(page) => App::plugin_of_page(page).and_then(|plugin| {
                let to = kit.app.composer_attaches_to(plugin, node)?;
                Some(Target {
                    plugin: plugin.to_owned(),
                    to,
                })
            }),
            _ => None,
        };
        draft.keep(kit.app, first);
        if let Some(target) = &draft.target
            && let Some(words) = kit.app.take_composer_words(&target.to)
        {
            // What you were writing stays, after the new words, and an
            // Enter that waited doesn't send them.
            draft.menu.close();
            let mine = draft.written.message();
            draft.written = if mine.trim().is_empty() || mine == words {
                Written::read(&words, [])
            } else {
                read(kit.app, &format!("{words}\n\n{mine}"))
            };
        }
        draft.keep(kit.app, false);
        draft.refresh(kit.app);
        draft
    }

    /// Keep the text on this device until you send it, and take the text
    /// another window or the last launch left. What the box itself changed
    /// wins. When the box draws for the `first` time, what Noura kept does.
    fn keep(&mut self, app: &mut App, first: bool) {
        let Some(target) = &self.target else {
            return;
        };
        let key = app.unsent_key(&target.to);
        let mine = self.written.message();
        let version = app.unsent_version();
        let yours = match &self.kept {
            Some(kept) if kept.key == key => {
                if kept.words == mine && kept.version == version {
                    return;
                }
                kept.words != mine
            }
            // A new chat has its files now, so its words go with it, unless
            // another window sent them.
            Some(kept) => {
                let moves = !mine.is_empty()
                    && (kept.words != mine
                        || app.unsent_words(&kept.key).as_deref() == Some(mine.as_str()));
                if moves {
                    app.keep_unsent_words(&kept.key, "");
                }
                moves
            }
            None => !mine.is_empty() && !(first && app.unsent_words(&key).is_some()),
        };
        if yours {
            app.keep_unsent_words(&key, &mine);
        } else {
            let words = app.unsent_words(&key).unwrap_or_default();
            // Noura keeps no blank words, and the box may hold some.
            if words != mine && !(words.is_empty() && mine.trim().is_empty()) {
                self.written = read(app, &words);
            }
        }
        self.kept = Some(Kept {
            key,
            version: app.unsent_version(),
            words: self.written.message(),
        });
    }

    /// Whether the box of a chat you're starting just appeared, as after
    /// New chat, so it takes the keyboard.
    pub(super) fn starts_a_chat(&self) -> bool {
        self.appeared
            && self
                .target
                .as_ref()
                .is_some_and(|target| target.plugin == "chat" && target.to == DEFAULT_ORB_ID)
    }

    pub(super) fn store(self, ui: &Ui) {
        let id = self.id;
        ui.data_mut(|data| data.insert_temp(id, Some(self)));
    }

    /// Read what's attached again when it may have changed.
    fn refresh(&mut self, app: &App) {
        let read = self
            .target
            .clone()
            .map(|target| (target, app.attachments_version()));
        if self.read == read {
            return;
        }
        self.files = self.target.as_ref().map_or_else(Vec::new, |target| {
            app.attachments(&target.plugin, &target.to)
        });
        self.read = read;
    }

    /// The attached files that show: all but those of a message on its way.
    fn shown(&self) -> impl Iterator<Item = &ChatAttachment> {
        self.files.iter().filter(|file| {
            self.sent
                .as_ref()
                .is_none_or(|sent| !sent.files.contains(&file.id))
        })
    }

    /// Whether there's something to send.
    pub(super) fn ready(&self) -> bool {
        let encoding = lock(&self.pasted).encoding > 0;
        !encoding && (!self.written.text.trim().is_empty() || self.shown().next().is_some())
    }

    /// Whether the box's plugin takes messages while something is under way.
    pub(super) fn sends_while_working(&self) -> bool {
        self.target.is_some()
    }

    /// Whether the box sends while something is under way: its plugin takes
    /// messages meanwhile, and there's one to send.
    pub(super) fn sends_along(&self) -> bool {
        self.sends_while_working() && self.ready()
    }

    /// Whether Escape was pressed for the box, with nothing open that it
    /// closes first: while you write in the box, or in nothing at all.
    pub(super) fn escaped(&mut self, ui: &Ui, text: Id) -> bool {
        let ctx = ui.ctx();
        // egui takes the keyboard from a widget that Escape reaches before
        // anything draws, so what had it is what the last frame saw.
        let focus = ctx.memory(|memory| memory.focused());
        let before = std::mem::replace(&mut self.focus, focus);
        let here = focus.or(before).is_none_or(|focus| focus == text);
        here && !self.composing
            && !crate::escape::kept(ctx)
            && ui.is_enabled()
            && ctx.input_mut(|input| {
                let pressed = input.events.iter().any(crate::escape::pressed);
                input.events.retain(|event| !crate::escape::pressed(event));
                pressed
            })
    }

    /// The text, for the text field to edit.
    pub(super) fn text(&mut self) -> &mut String {
        &mut self.written.text
    }

    /// Before the box draws: take the files dropped on the page and the
    /// pictures pasted, and the keys the open menu and the names use. `text`
    /// is the text field, which has the keyboard when `focused`.
    pub(super) fn begin(&mut self, ui: &Ui, text: Id, focused: bool, kit: &mut Kit) {
        let ctx = ui.ctx();
        self.before.clone_from(&self.written.text);
        self.drops(ui, kit.app);
        self.pastes(ctx, focused, kit.app);
        self.refresh(kit.app);
        if let Some(target) = self.target.clone() {
            self.menu.search(ctx, kit.app, &target.to);
            self.take_turns(ctx, text, focused);
        }
        if focused {
            ctx.input(|input| {
                for event in &input.events {
                    match event {
                        Event::Ime(ImeEvent::Preedit { text, .. }) => {
                            self.composing = !text.is_empty();
                        }
                        Event::Ime(ImeEvent::Commit(_)) => self.composing = false,
                        _ => {}
                    }
                }
            });
        } else {
            self.composing = false;
        }
        if self.target.is_none() || self.menu.holds_keys() {
            return;
        }
        if focused && !self.composing {
            let picked = self.menu.keys(ctx);
            self.pick(ctx, text, picked);
            self.delete_whole_names(ctx, text);
        }
        if focused {
            self.copied_names(ctx, text);
        }
    }

    /// Copying or cutting text remembers the files it names, and pasting
    /// that text in a message box names them again. Other apps get the
    /// text as it shows.
    fn copied_names(&mut self, ctx: &Context, text: Id) {
        let copied_id = Id::unique("copied-mentions");
        let selected = |written: &Written| {
            let range = TextEditState::load(ctx, text)?
                .cursor
                .char_range()?
                .as_sorted_char_range();
            Some(byte_of(&written.text, range.start)..byte_of(&written.text, range.end))
        };
        let copies = ctx.input(|input| {
            let mut events = input.events.iter();
            events.any(|event| matches!(event, Event::Copy | Event::Cut))
        });
        if copies
            && let Some(range) = selected(&self.written)
            && !range.is_empty()
        {
            let part = self.written.part(range);
            ctx.data_mut(|data| data.insert_temp(copied_id, part));
        }
        let Some(part) = ctx
            .data(|data| data.get_temp::<Written>(copied_id))
            .filter(|part| !part.mentions().is_empty())
        else {
            return;
        };
        let pasted = ctx.input_mut(|input| {
            let events = &mut input.events;
            let paste = |event: &Event| matches!(event, Event::Paste(text) if *text == part.text);
            events.iter().position(paste).map(|at| events.remove(at))
        });
        if pasted.is_some()
            && let Some(range) = selected(&self.written)
        {
            self.replace(ctx, text, range.end, |written| written.put(range, &part));
        }
    }

    /// Backspace after a name, or Delete before one, takes the whole name:
    /// select it, and the key deletes it.
    fn delete_whole_names(&self, ctx: &Context, text: Id) {
        if self.written.mentions().is_empty() {
            return;
        }
        let pressed = |key| ctx.input(|input| input.key_pressed(key) && input.modifiers.is_none());
        let (back, forward) = (pressed(Key::Backspace), pressed(Key::Delete));
        if !back && !forward {
            return;
        }
        let Some(mut state) = TextEditState::load(ctx, text) else {
            return;
        };
        let Some(caret) = caret(&state, &self.written.text) else {
            return;
        };
        let name =
            self.written.mentions().iter().find(|name| {
                back && name.range.end == caret || forward && name.range.start == caret
            });
        if let Some(name) = name {
            let Range { start, end } = name.range;
            state
                .cursor
                .set_char_range(Some(selection(&self.written.text, start, end)));
            state.store(ctx, text);
        }
    }

    /// Put the name of the file you picked in the text, which gets the
    /// keyboard back.
    fn pick(&mut self, ctx: &Context, text: Id, picked: Picked) {
        if picked.0.is_some() {
            ctx.memory_mut(|memory| memory.request_focus(text));
        }
        self.name(ctx, text, picked);
    }

    fn name(&mut self, ctx: &Context, text: Id, picked: Picked) {
        let Some((word, file)) = picked.0 else {
            return;
        };
        self.replace(ctx, text, word.end, |written| {
            written.mention(word, &file.title, &file.link)
        });
        ctx.request_repaint();
    }

    /// Edit the text with `edit`, which returns the byte the caret goes
    /// to. Undo brings it back with the caret at the byte `caret`.
    fn replace(
        &mut self,
        ctx: &Context,
        text: Id,
        caret: usize,
        edit: impl FnOnce(&mut Written) -> usize,
    ) {
        let mut state = TextEditState::load(ctx, text).unwrap_or_default();
        let mut undo = state.undoer();
        let old = selection(&self.written.text, caret, caret);
        undo.add_undo(&(old, self.written.text.clone()));
        let end = edit(&mut self.written);
        let new = selection(&self.written.text, end, end);
        undo.add_undo(&(new, self.written.text.clone()));
        state.set_undoer(undo);
        state.cursor.set_char_range(Some(new));
        state.store(ctx, text);
        self.before.clone_from(&self.written.text);
        self.forget_problems(ctx);
    }

    /// The keys the text field keeps for itself this frame.
    /// Escape is one while it stops what's under way, when `stops`.
    pub(super) fn keys(&self, stops: bool) -> EventFilter {
        let open = self.menu.is_open() || self.menu.waits();
        EventFilter {
            tab: open,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: open || stops,
        }
    }

    /// Whether Enter sends the message: it was pressed now, in the text
    /// field when that's `focused`, or it waited for the menu's files. An
    /// input method that composes a character keeps it.
    pub(super) fn entered(&mut self, ctx: &Context, focused: bool) -> bool {
        let waited = std::mem::take(&mut self.enter);
        let pressed = || ctx.input(|input| input.events.iter().any(keys::enters));
        waited || (focused && !self.composing && pressed())
    }

    /// Lays the text out with its names in the brand color.
    pub(super) fn layouter(&self) -> impl FnMut(&Ui, &dyn TextBuffer, f32) -> Arc<Galley> + use<> {
        let before = self.written.text.clone();
        let names = self.written.mentions().to_vec();
        move |ui, text, width| {
            // The field lays out again after an edit, before the names move.
            let names = moved(&before, &names, text.as_str());
            let job = lay_out(ui, text.as_str(), &names, width);
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        }
    }

    /// After the text field drew: follow what was typed.
    pub(super) fn end(&mut self, ui: &Ui, text: Id, drawn: &TextEditOutput, kit: &mut Kit) {
        let ctx = ui.ctx();
        let edited = self.before != self.written.text;
        if edited {
            let before = std::mem::take(&mut self.before);
            self.written.edited(&before);
            self.forget_problems(ctx);
        }
        let Some(target) = self.target.clone() else {
            return;
        };
        let focused = drawn.response.has_focus();
        if self.menu.holds_keys() {
            // The word stays the one Enter was pressed on.
        } else if focused && !self.composing {
            let word =
                caret(&drawn.state, &self.written.text).and_then(|at| self.written.word_at(at));
            let undone = edited
                && ctx.input(|input| {
                    input.events.iter().any(|event| {
                        matches!(event, Event::Key { key: Key::Z | Key::Y, pressed: true, modifiers, .. }
                            if modifiers.command)
                    })
                });
            if undone {
                self.menu.stay_closed(word);
            } else {
                self.menu.follow(&self.written.text, word, edited);
            }
        } else if !focused && !self.menu.waits() && !self.menu.pressed(ctx) {
            self.menu.close();
        }
        self.menu.search(ctx, kit.app, &target.to);
        let picked = self.menu.picked();
        self.pick(ctx, text, picked);
        // The window may close before the next frame.
        self.keep(kit.app, false);
        if let Some(at) = self.menu.at() {
            let at = CCursor::new(self.written.text[..at].chars().count());
            let at = drawn.galley.pos_from_cursor(at);
            self.at = drawn.galley_pos.x + at.left();
        }
    }

    /// Once the box drew, at `card`: draw the open menu over it.
    pub(super) fn menu(&mut self, ui: &Ui, text: Id, card: Rect, kit: &Kit) {
        let name = kit.app.lang().pick("Files", "Fichiers", "Archivos");
        let picked = self.menu.show(ui, self.id, text, (card, self.at), name);
        self.pick(ui.ctx(), text, picked);
    }

    /// The attached files and what went wrong, over the text.
    pub(super) fn chips(&mut self, ui: &mut Ui, kit: &mut Kit) {
        let lang = kit.app.lang();
        if let Some(target) = self.target.clone() {
            let files: Vec<&ChatAttachment> = self.shown().collect();
            if !files.is_empty() {
                crate::image_decoders::install(ui.ctx());
                let (app, ctx) = (&*kit.app, ui.ctx().clone());
                let removed = chips::attached(ui, self.id, &files, lang, |file| {
                    (file.kind == app_core::FileKind::Image).then(|| {
                        let side = chips::TILE_PIXELS;
                        pictures::attached(&ctx, app, &target.plugin, &file.id, side)
                    })
                });
                if let Some(id) = removed {
                    kit.app.remove_attachment(&target.plugin, &id);
                    self.forget_problems(ui.ctx());
                }
            }
        }
        let problems: Vec<String> =
            ui.data(|data| data.get_temp(problems_id(self.id)).unwrap_or_default());
        for problem in &problems {
            alert(ui, problem);
        }
    }

    /// The button that attaches files.
    pub(super) fn attach_button(&self, ui: &mut Ui, kit: &Kit) {
        let Some(target) = &self.target else {
            return;
        };
        let pressed = Btn::icon_only(icons::PLUS, attach_label(kit.app.lang()))
            .quiet()
            .show(ui)
            .clicked();
        if pressed {
            let ask = Attach {
                target: target.clone(),
                composer: self.id,
            };
            let id = ask_id(ui.ctx());
            ui.data_mut(|data| data.insert_temp(id, Some(ask)));
        }
    }

    /// Take the message to send out of the box.
    pub(super) fn send(&mut self, ctx: &Context, app: &mut App) -> String {
        let written = std::mem::take(&mut self.written);
        let message = written.message();
        self.sent = Some(Sent {
            written,
            files: self.files.iter().map(|file| file.id.clone()).collect(),
        });
        self.menu.close();
        self.forget_problems(ctx);
        self.keep(app, false);
        message
    }

    fn forget_problems(&self, ctx: &Context) {
        ctx.data_mut(|data| data.remove::<Vec<String>>(problems_id(self.id)));
    }

    /// Attach the files dropped anywhere on the page, and light the box up
    /// while they're over it.
    fn drops(&mut self, ui: &Ui, app: &mut App) {
        let ctx = ui.ctx();
        let mut over = false;
        if let Some(target) = &self.target {
            let (hovering, dropped, pointer) = ctx.input(|input| {
                let dropped: Vec<PathBuf> = input
                    .raw
                    .dropped_files
                    .iter()
                    .map(|file| file.path().to_owned())
                    .collect();
                let hovering = !input.raw.hovered_files.is_empty();
                (hovering, dropped, input.pointer.latest_pos())
            });
            if hovering || !dropped.is_empty() {
                // Without a pointer, as on Linux, the file tree takes the
                // drop when it shows.
                let here = pointer.map_or_else(
                    || !crate::tree::takes_unplaced(ctx),
                    |pointer| ui.clip_rect().contains(pointer),
                );
                over = here && ctx.memory(|memory| memory.is_above_modal_layer(ui.layer_id()));
            }
            if over && !dropped.is_empty() {
                attach(ctx, app, target, self.id, &dropped);
                over = false;
            }
        }
        let seconds = anim_time(ctx, HIGHLIGHT);
        self.highlight = ctx.animate_bool_with_time(self.id.with("drop"), over, seconds);
    }

    /// Attach the pictures pasted in the box. Encoding one takes a moment,
    /// so another thread does it.
    fn pastes(&mut self, ctx: &Context, focused: bool, app: &mut App) {
        let Some(target) = &self.target else {
            return;
        };
        if focused {
            let images = ctx.input(|input| {
                let images = input.events.iter().filter_map(|event| match event {
                    Event::PasteImage(image) => Some(image.clone()),
                    _ => None,
                });
                images.collect::<Vec<_>>()
            });
            for image in images {
                lock(&self.pasted).encoding += 1;
                let (pasted, ctx, viewport) = (self.pasted.clone(), ctx.clone(), ctx.viewport_id());
                std::thread::spawn(move || {
                    let encoded = crate::image_decoders::encode_png(&image);
                    lock(&pasted).ready.push(encoded);
                    ctx.request_repaint_of(viewport);
                });
            }
        }
        let ready = {
            let mut pasted = lock(&self.pasted);
            let ready = std::mem::take(&mut pasted.ready);
            pasted.encoding -= ready.len();
            ready
        };
        let lang = app.lang();
        let name = lang.pick("Pasted image", "Image collée", "Imagen pegada");
        let name = format!("{name}.png");
        for bytes in ready {
            let added = match bytes {
                Some(bytes) => app.attach_bytes(&target.plugin, &target.to, &name, bytes),
                None => Err(AppError::new("chat_file_unreadable", "")),
            };
            let problems = added.err().map(|error| problem(&error, &name, lang));
            set_problems(ctx, self.id, problems.into_iter().collect());
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `value`, a message as the plugin holds it, with names for its links.
fn read(app: &App, value: &str) -> Written {
    if !value.contains("[[") {
        return Written::read(value, []);
    }
    let files = app.message_files(value).into_iter();
    let named = files.filter(|file| !file.attached && file.path.is_some());
    Written::read(value, named.map(|file| (file.range, file.name)))
}

/// The byte the caret is at, when nothing is selected.
fn caret(state: &TextEditState, text: &str) -> Option<usize> {
    let caret = state.cursor.char_range()?.single()?;
    Some(byte_of(text, caret.index))
}

fn byte_of(text: &str, index: CharIndex) -> usize {
    text.char_indices()
        .nth(index.0)
        .map_or(text.len(), |(byte, _)| byte)
}

/// The selection of the bytes from `start` to `end` of `text`.
fn selection(text: &str, start: usize, end: usize) -> CCursorRange {
    let at = |byte: usize| CCursor::new(text[..byte].chars().count());
    CCursorRange::two(at(start), at(end))
}

/// `text` as the text field lays plain text out, with `names` in the brand
/// color.
fn lay_out(ui: &Ui, text: &str, names: &[Mention], width: f32) -> LayoutJob {
    let palette = Palette::of(ui.ctx());
    let font = FontSelection::Default.resolve(ui.style());
    let height = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let format = |color| TextFormat {
        line_height: Some(height + ui.spacing().extra_text_line_spacing),
        ..TextFormat::simple(font.clone(), color)
    };
    let mut job = LayoutJob {
        keep_trailing_whitespace: true,
        ..LayoutJob::default()
    };
    job.wrap.max_width = width;
    for (part, name) in parts(text, names.iter().map(|name| name.range.clone())) {
        let color = if name.is_some() {
            palette.brand
        } else {
            palette.foreground
        };
        job.append(&text[part], 0.0, format(color));
    }
    if text.is_empty() {
        job.append("", 0.0, format(palette.foreground));
    }
    job
}

/// The bytes of `text` in order, those of each of `names` with its place
/// among them.
fn parts(
    text: &str,
    names: impl IntoIterator<Item = Range<usize>>,
) -> Vec<(Range<usize>, Option<usize>)> {
    let mut parts = Vec::new();
    let mut from = 0;
    for (index, name) in names.into_iter().enumerate() {
        if from < name.start {
            parts.push((from..name.start, None));
        }
        from = name.end;
        parts.push((name, Some(index)));
    }
    if from < text.len() {
        parts.push((from..text.len(), None));
    }
    parts
}

fn attach_label(lang: Lang) -> &'static str {
    lang.pick("Attach files", "Joindre des fichiers", "Adjuntar archivos")
}

/// The attach button was pressed: the window asks for files once the page
/// has drawn, and attaches them here.
#[derive(Clone)]
pub(crate) struct Attach {
    target: Target,
    composer: Id,
}

fn ask_id(ctx: &Context) -> Id {
    Id::unique(("chat-attach", ctx.viewport_id()))
}

/// Open the system's file dialog when the attach button was pressed.
pub(crate) fn ask_attach(ctx: &Context, app: &App, dialogs: &mut Dialogs) {
    let id = ask_id(ctx);
    let ask = ctx.data_mut(|data| data.remove_temp::<Option<Attach>>(id));
    if let Some(ask) = ask.flatten() {
        dialogs.ask(ctx, Purpose::Attach(ask), attach_label(app.lang()));
    }
}

/// Attach the files picked in the dialog that `to` asked for, and give its
/// box the keyboard.
pub(crate) fn attach_picked(ctx: &Context, app: &mut App, to: &Attach, picked: &[PathBuf]) {
    if !picked.is_empty() {
        attach(ctx, app, &to.target, to.composer, picked);
    }
    ctx.memory_mut(|memory| memory.request_focus(text_id(to.composer)));
}

/// The text field of the box `composer`.
pub(super) fn text_id(composer: Id) -> Id {
    composer.with("text")
}

/// Attach the files at `paths` and say in the box which ones it can't.
fn attach(ctx: &Context, app: &mut App, target: &Target, composer: Id, paths: &[PathBuf]) {
    let lang = app.lang();
    let mut problems: Vec<String> = Vec::new();
    for path in paths {
        let Err(error) = app.attach_file(&target.plugin, &target.to, path) else {
            continue;
        };
        let name = path.file_name().unwrap_or(path.as_os_str());
        let problem = problem(&error, &name.to_string_lossy(), lang);
        if problems.len() < PROBLEMS && !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    set_problems(ctx, composer, problems);
}

fn problems_id(composer: Id) -> Id {
    composer.with("problems")
}

fn set_problems(ctx: &Context, composer: Id, problems: Vec<String>) {
    ctx.data_mut(|data| data.insert_temp(problems_id(composer), problems));
}

/// Why `name` wasn't attached, and what to do.
fn problem(error: &AppError, name: &str, lang: Lang) -> String {
    let say = |en: &str, fr: &str, es: &str| lang.pick(en, fr, es).replace("{}", name);
    match error.code.as_str() {
        "chat_file_missing" => say(
            "“{}” isn’t there anymore. Find it and attach it again.",
            "« {} » n’est plus là. Retrouvez-le et joignez-le de nouveau.",
            "«{}» ya no está ahí. Búscalo y adjúntalo de nuevo.",
        ),
        "chat_file_not_a_file" => say(
            "“{}” is a folder or a link. Attach the file itself.",
            "« {} » est un dossier ou un lien. Joignez le fichier lui-même.",
            "«{}» es una carpeta o un enlace. Adjunta el archivo.",
        ),
        "chat_file_unreadable" => say(
            "“{}” can’t be read. Check that you can open it, then try again.",
            "« {} » est illisible. Vérifiez que vous pouvez l’ouvrir, puis réessayez.",
            "«{}» no se puede leer. Comprueba que puedes abrirlo. Inténtalo de nuevo.",
        ),
        "chat_file_too_large" => say(
            "“{}” is over 50 MB. Attach a smaller file.",
            "« {} » dépasse 50 Mo. Joignez un fichier plus petit.",
            "«{}» supera los 50 MB. Adjunta un archivo más pequeño.",
        ),
        "too_many_attachments" => say(
            "A message takes up to 20 files. Send these, then attach the rest.",
            "Un message accepte 20 fichiers au plus. Envoyez ceux-ci, puis joignez les autres.",
            "Un mensaje admite hasta 20 archivos. Envía estos y luego adjunta el resto.",
        ),
        _ => say(
            "“{}” wasn’t attached. Try again.",
            "« {} » n’a pas été joint. Réessayez.",
            "«{}» no se adjuntó. Inténtalo de nuevo.",
        ),
    }
}

/// A problem, in one line that wraps.
fn alert(ui: &mut Ui, problem: &str) {
    let color = Palette::of(ui.ctx()).destructive;
    let builder = egui::UiBuilder::new()
        .accessibility_role(Role::Alert)
        .accessibility_label(problem);
    ui.bounded_scope(builder, |ui| {
        let text = egui::RichText::new(problem)
            .size(SUPPORTING_SIZE)
            .color(color);
        egui::Frame::NONE
            .inner_margin(margin_xy(SPACE_12, SPACE_4))
            .show(ui, |ui| ui.add(egui::Label::new(text).wrap()));
    });
}
