//! The menu of files that typing `@` opens over a message box, in line
//! with the `@`. It narrows as you type; Up and Down move through it, Enter, Tab or
//! a click picks, and Escape closes it. It stays closed for an `@` you
//! closed it on, and while nothing matches.
//!
//! Another thread searches, one search at a time. Until it ends the last
//! files found stay on screen, and what it finds for text you've changed
//! since is dropped. Enter waits for the search a moment, so typing fast
//! picks what typing slowly does.

use std::{
    ops::Range,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use app_core::{App, ChatMention, FileKind};
use egui::{
    Align2, Context, Event, Id, Key, Popup, PopupCloseBehavior, PopupKind, Rect, RectAlign,
    ScrollArea, Sense, Ui, UiBuilder, WidgetInfo, accesskit::Role, pos2, vec2,
};

use crate::{
    common::NodeBounds,
    escape,
    icons::{self, Icon},
    plugin_view::grouped_picker::line,
    theme::{
        BODY_SIZE, ICON_SMALL, MENU_ROW, Palette, SPACE_4, SPACE_8, SPACE_16, SUPPORTING_SIZE,
        Weight, control_radius, font, popover_frame,
    },
};

/// How wide the menu is, its frame included, when the window has room.
const WIDTH: f32 = 340.0;

/// How many rows show before it scrolls, and the fewest it opens over the
/// box for when there's more room under it.
const ROWS: f32 = 8.0;
const FEWEST: f32 = 3.0;

/// How long Enter waits for the first files, before it sends the message
/// as typed, in seconds.
const MOMENT: f64 = 0.5;

/// A read of the notes' other names that may still run, counted until it
/// ends.
struct Reading(Arc<AtomicUsize>);

impl Reading {
    fn start(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count.clone())
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// What an Enter that waited does.
pub(super) enum Waited {
    Picks(Picked),
    Sends,
}

/// What a search leaves for the interface.
#[derive(Default)]
struct Answer {
    /// What was typed, and the files found for it.
    found: Option<(String, Vec<ChatMention>)>,
    /// The notes' other names were read since: search again.
    again: bool,
}

/// The menu's state between frames.
#[derive(Clone, Default)]
pub(super) struct AtMenu {
    /// The `@` word being typed, in bytes of the text.
    word: Option<Range<usize>>,
    /// What's typed after its `@`.
    typed: String,
    /// The `@` you closed the menu on, by its byte.
    closed: Option<usize>,
    answer: Arc<Mutex<Answer>>,
    /// The text a thread searches for now.
    searching: Option<String>,
    /// The notes' other names were read since that search began, or since
    /// the files on screen were found.
    again: bool,
    /// The files on screen, what was typed for them, and the version of
    /// the workspace's files they come from.
    found: Option<(String, u64, Vec<ChatMention>)>,
    selected: usize,
    scroll: bool,
    /// You picked before the files for what you typed were in: pick the
    /// first once they are.
    pick: bool,
    /// Since when an Enter waits for the files for what's typed.
    waits: Option<f64>,
    /// The time of this frame, on egui's clock.
    now: f64,
    /// The reads of the notes' other names under way.
    reading: Arc<AtomicUsize>,
    /// Where it drew last frame.
    rect: Option<Rect>,
}

/// What the menu's keys did.
#[derive(Default)]
pub(super) struct Picked(pub(super) Option<(Range<usize>, ChatMention)>);

impl AtMenu {
    /// Whether the menu shows.
    pub(super) fn is_open(&self) -> bool {
        self.word.is_some()
            && self
                .found
                .as_ref()
                .is_some_and(|(_, _, found)| !found.is_empty())
    }

    pub(super) fn close(&mut self) {
        self.word = None;
        self.found = None;
        self.selected = 0;
        self.pick = false;
        self.waits = None;
        self.rect = None;
    }

    /// Whether files for what's typed may still come, so it's too soon to
    /// say what Enter does.
    pub(super) fn pending(&self) -> bool {
        if self.word.is_none() {
            return false;
        }
        let none = match &self.found {
            Some((typed, _, files)) => files.is_empty() && self.within(typed),
            None => false,
        };
        if none {
            // Another search may find a file by its other name.
            let answer = self.answer.lock().unwrap_or_else(PoisonError::into_inner);
            return self.searching.is_some()
                || self.reading.load(Ordering::SeqCst) > 0
                || answer.again;
        }
        self.found
            .as_ref()
            .is_none_or(|(typed, ..)| *typed != self.typed)
    }

    /// Whether what's typed matches nothing `typed` doesn't: more letters
    /// match no more files. A bare `@` offers recent files, not all.
    fn within(&self, typed: &str) -> bool {
        *typed == self.typed || (!typed.trim().is_empty() && self.typed.starts_with(typed))
    }

    /// Enter was pressed while [`Self::pending`].
    pub(super) fn wait(&mut self) {
        self.waits = Some(self.now);
    }

    /// Draw again when that Enter has waited long enough. A search that
    /// ends sooner asks for a frame itself.
    pub(super) fn wake(&self, ctx: &Context) {
        if let Some(since) = self.waits.filter(|_| self.holds_keys()) {
            let left = since + MOMENT - self.now;
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
    }

    pub(super) fn waits(&self) -> bool {
        self.waits.is_some()
    }

    /// Whether the keys pressed after that Enter wait too.
    pub(super) fn holds_keys(&self) -> bool {
        self.waits.is_some_and(|since| self.now - since < MOMENT)
    }

    /// Escape: the Enter that waits does nothing, and the word stays text.
    pub(super) fn cancel(&mut self) {
        self.closed = self.at();
        self.close();
    }

    /// What the Enter that waits does, once that's known. While files are
    /// on screen it picks one, however long the search takes.
    pub(super) fn waited(&mut self) -> Option<Waited> {
        self.waits?;
        if self.pending() && (self.is_open() || self.holds_keys()) {
            return None;
        }
        self.waits = None;
        if self.pending() || !self.is_open() {
            return Some(Waited::Sends);
        }
        self.pick = true;
        Some(Waited::Picks(self.picked()))
    }

    /// Whether a press is on the menu, which takes the keyboard from the
    /// box until the click lands.
    pub(super) fn pressed(&self, ctx: &Context) -> bool {
        self.rect.is_some_and(|rect| {
            ctx.input(|input| {
                let at = input
                    .pointer
                    .press_origin()
                    .or(input.pointer.interact_pos());
                (input.pointer.any_down() || input.pointer.any_released())
                    && at.is_some_and(|at| rect.contains(at))
            })
        })
    }

    /// Take the keys that drive the open menu before the box sees them.
    /// Only the keys alone: Shift-Up still selects text.
    pub(super) fn keys(&mut self, ctx: &Context) -> Picked {
        if !self.is_open() {
            return Picked::default();
        }
        let [up, down, enter, tab, escape] = ctx.input_mut(|input| {
            [
                Key::ArrowUp,
                Key::ArrowDown,
                Key::Enter,
                Key::Tab,
                Key::Escape,
            ]
            .map(|wanted| {
                let mut count = 0;
                input.events.retain(|event| {
                    let taken = matches!(
                        event,
                        Event::Key { key, pressed: true, modifiers, .. }
                            if *key == wanted && modifiers.is_none()
                    );
                    count += usize::from(taken);
                    !taken
                });
                count
            })
        });
        let count = self.found.as_ref().map_or(0, |(_, _, found)| found.len());
        if up + down > 0 {
            self.selected = (self.selected + down + count * up - up) % count;
            self.scroll = true;
        }
        if escape > 0 {
            self.closed = self.word.as_ref().map(|word| word.start);
            self.close();
            return Picked::default();
        }
        if enter + tab > 0 {
            self.pick = true;
        }
        self.picked()
    }

    /// The file you picked, once the files for what's typed are in.
    pub(super) fn picked(&mut self) -> Picked {
        let current = self
            .found
            .as_ref()
            .filter(|(typed, ..)| self.pick && *typed == self.typed)
            .and_then(|(_, _, found)| found.get(self.selected).cloned());
        Picked(current.zip(self.word.clone()).map(|(file, word)| {
            self.close();
            (word, file)
        }))
    }

    /// The caret is in the `@` word `word` of `text` now, or in none.
    /// `edited` says the text just changed by typing: only that opens the
    /// menu, so moving the caret through old text doesn't.
    pub(super) fn follow(&mut self, text: &str, word: Option<Range<usize>>, edited: bool) {
        let Some(word) = word else {
            self.closed = None;
            self.close();
            return;
        };
        let same = self
            .word
            .as_ref()
            .is_some_and(|held| held.start == word.start);
        if self.closed == Some(word.start) || (!same && !edited) {
            self.close();
            return;
        }
        if !same {
            self.close();
        }
        self.closed = None;
        text[word.start + 1..word.end].clone_into(&mut self.typed);
        self.word = Some(word);
    }

    /// Keep it closed for the `@` word `word`, as after undoing a pick.
    pub(super) fn stay_closed(&mut self, word: Option<Range<usize>>) {
        self.closed = word.map(|word| word.start);
        self.close();
    }

    /// Take what the last search found, and start one when what's typed
    /// has none.
    pub(super) fn search(&mut self, ctx: &Context, app: &App, to: &str) {
        self.now = ctx.input(|input| input.time);
        let version = app.chat_files_version();
        let (found, again) = {
            let mut answer = self.answer.lock().unwrap_or_else(PoisonError::into_inner);
            (answer.found.take(), std::mem::take(&mut answer.again))
        };
        self.again |= again;
        if let Some((typed, files)) = found {
            self.searching = None;
            if self.word.is_some() && typed == self.typed {
                if self
                    .found
                    .as_ref()
                    .is_none_or(|(before, ..)| *before != typed)
                {
                    self.selected = 0;
                    self.scroll = true;
                }
                self.selected = self.selected.min(files.len().saturating_sub(1));
                self.pick &= !files.is_empty();
                self.found = Some((typed, version, files));
            }
        }
        if self.word.is_none() || self.searching.is_some() {
            return;
        }
        if std::mem::take(&mut self.again)
            && let Some((_, seen, _)) = &mut self.found
        {
            // No listing has this version, so this one is out of date.
            *seen = u64::MAX;
        }
        let known = self.found.as_ref().is_some_and(|(typed, seen, files)| {
            let narrower = files.is_empty() && self.within(typed);
            *seen == version && (*typed == self.typed || narrower)
        });
        if known {
            return;
        }
        self.searching = Some(self.typed.clone());
        let viewport = ctx.viewport_id();
        let (answer, waker) = (self.answer.clone(), ctx.clone());
        let reading = Reading::start(&self.reading);
        let read = move || {
            answer.lock().unwrap_or_else(PoisonError::into_inner).again = true;
            drop(reading);
            waker.request_repaint_of(viewport);
        };
        let (answer, waker, typed) = (self.answer.clone(), ctx.clone(), self.typed.clone());
        app.find_chat_mentions(to, &self.typed, read, move |files| {
            answer.lock().unwrap_or_else(PoisonError::into_inner).found = Some((typed, files));
            waker.request_repaint_of(viewport);
        });
    }

    /// The byte of the `@` it's open for.
    pub(super) fn at(&self) -> Option<usize> {
        self.word.as_ref().map(|word| word.start)
    }

    /// Draw it over the message box `card`, or under it when there's no
    /// room over it, from `left` on, for the text field `text`. Returns
    /// the file you clicked.
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        id: Id,
        text: Id,
        (card, left): (Rect, f32),
        name: &str,
    ) -> Picked {
        if !self.is_open() {
            self.rect = None;
            return Picked::default();
        }
        let Some((_, _, files)) = self.found.clone() else {
            return Picked::default();
        };
        escape::keep(ui.ctx(), ui.layer_id());
        let window = ui.ctx().content_rect();
        let width = WIDTH.min(window.width() - SPACE_16);
        let rows = MENU_ROW * (files.len() as f32).min(ROWS);
        // The menu's own frame, the gap and a little air at the edge.
        let room = |side: f32| side - SPACE_8 - SPACE_4 * 2.0;
        let over = room(card.top() - window.top());
        let under = room(window.bottom() - card.bottom());
        let (side, height) = if over >= rows.min(MENU_ROW * FEWEST) || over >= under {
            (RectAlign::TOP_START, over)
        } else {
            (RectAlign::BOTTOM_START, under)
        };
        let left = left.min(window.right() - SPACE_8 - width);
        let anchor = Rect::from_x_y_ranges(left..=left, card.y_range());
        let moved = ui.input(|input| input.pointer.delta() != egui::Vec2::ZERO);
        let scroll = std::mem::take(&mut self.scroll);
        let mut clicked = None;
        let shown = Popup::new(id.with("files"), ui.ctx().clone(), anchor, ui.layer_id())
            .kind(PopupKind::Popup)
            .open(true)
            .close_behavior(PopupCloseBehavior::IgnoreClicks)
            .frame(popover_frame(ui.ctx()))
            .align(side)
            .align_alternatives(&[])
            .gap(SPACE_4)
            .width(width)
            .show(|ui| {
                ui.set_width(width - SPACE_8);
                ui.spacing_mut().item_spacing.y = 0.0;
                let builder = UiBuilder::new()
                    .accessibility_role(Role::ListBox)
                    .accessibility_label(name);
                ui.bounded_scope(builder, |ui| {
                    ScrollArea::vertical()
                        .max_height(rows.min(height).max(MENU_ROW))
                        .show(ui, |ui| {
                            for (index, file) in files.iter().enumerate() {
                                let selected = index == self.selected;
                                let row = row(ui, id.with(("file", index)), file, selected);
                                if selected {
                                    ui.ctx().accesskit_node_builder(text, |node| {
                                        node.set_active_descendant(row.id.accesskit_id());
                                    });
                                    if scroll {
                                        row.scroll_to_me(None);
                                    }
                                }
                                if row.hovered() && moved {
                                    self.selected = index;
                                }
                                if row.clicked() {
                                    clicked = Some(file.clone());
                                }
                            }
                        });
                });
            });
        self.rect = shown.map(|shown| shown.response.rect);
        Picked(clicked.zip(self.word.clone()).map(|(file, word)| {
            self.close();
            (word, file)
        }))
    }
}

/// A file's row: its icon, its title, and its folder at the end.
fn row(ui: &mut Ui, id: Id, file: &ChatMention, selected: bool) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), MENU_ROW), Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| {
        let name = if file.folder.is_empty() {
            file.title.clone()
        } else {
            format!("{}, {}", file.title, file.folder)
        };
        WidgetInfo::selected(Role::ListBoxOption, true, selected, name)
    });
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_selected(selected));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, control_radius(), palette.accent);
    }
    let icon = Rect::from_center_size(
        pos2(rect.left() + SPACE_8 + ICON_SMALL / 2.0, rect.center().y),
        vec2(ICON_SMALL, ICON_SMALL),
    );
    icons::paint(
        painter,
        icon_of(file),
        icon,
        palette.muted_foreground,
        false,
    );
    let left = icon.right() + SPACE_8;
    let room = rect.right() - SPACE_8 - left;
    let title = line(
        ui,
        &file.title,
        font(ui.ctx(), BODY_SIZE, Weight::Regular),
        room,
    );
    let folder_room = room - title.size().x - SPACE_16;
    let at = Align2::LEFT_CENTER.anchor_size(pos2(left, rect.center().y), title.size());
    painter.galley(at.min, title, palette.foreground);
    if folder_room > SPACE_16 * 2.0 && !file.folder.is_empty() {
        let quiet = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
        let folder = line(ui, &file.folder, quiet, folder_room);
        let end = pos2(rect.right() - SPACE_8, rect.center().y);
        let at = Align2::RIGHT_CENTER.anchor_size(end, folder.size());
        painter.galley(at.min, folder, palette.muted_foreground);
    }
    response
}

/// The icon of an object by its type, or of another file by its kind.
fn icon_of(file: &ChatMention) -> Icon {
    match file.object_type.as_deref() {
        Some("task") => icons::TASKS,
        Some("project") => icons::PROJECTS,
        Some("event") => icons::CALENDAR,
        Some("orb") => icons::AI,
        _ => of_kind(file.kind),
    }
}

/// The icon of a file of `kind`.
pub(super) fn of_kind(kind: FileKind) -> Icon {
    match kind {
        FileKind::Markdown | FileKind::Document => icons::NOTE,
        FileKind::Presentation => icons::FILES,
        FileKind::Spreadsheet => icons::PROJECTS,
        FileKind::Image => icons::IMAGE,
        FileKind::Pdf => icons::PDF,
        FileKind::Other => icons::FILE,
    }
}
