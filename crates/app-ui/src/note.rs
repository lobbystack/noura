//! The note screen: the note's name, what the plugin that holds the
//! object's type draws for it, a notice when a save failed or the
//! properties at the top don't parse, and the editor. The editor shows
//! notes in the live preview, and plain-text and code files and notes with
//! broken properties as source.

use std::{collections::HashMap, sync::Arc, time::Instant};

use app_core::sync::workspace::presence::SelectionRange;
use app_core::{App, ConflictChoice, OpenAs, Platform, PluginEvent, PluginPlace, TabId, View};
use editor_egui::{Editor, MdConfig, RemoteCursor, SpellChecker};
use egui::{
    Color32, Event, Frame, Id, Key, Modifiers, RichText, ScrollArea, Shape, Stroke, StrokeKind,
    TextEdit, Ui, UiBuilder,
    accesskit::{Action, NodeId, Role},
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
};

use crate::theme::{HAIRLINE, ROW_HEIGHT, SPACE_4, SPACE_6, SPACE_8, control_sm_radius, margin_xy};
use crate::{
    common::{Btn, NodeBounds, Size, Variant, muted, status_callout},
    theme::{ICON_SMALL, Palette, SUPPORTING_SIZE, TITLE_SIZE},
};

/// The height of the line the note's name sits on.
const NAME_LINE: f32 = 24.0;

/// The most of the note's height that a plugin's panel takes before it
/// scrolls.
const PANEL_SHARE: f32 = 0.5;

/// The editors of the notes open in tabs.
#[derive(Default)]
pub(crate) struct NoteView {
    notes: HashMap<TabId, OpenNote>,
    /// The notes this frame drew (main pane and side panel).
    drawn: Vec<TabId>,
    /// The system's spell checker, which notes use while the Check
    /// spelling setting is on.
    pub(crate) spell_checker: Option<Arc<dyn SpellChecker>>,
}

/// One note's editor and the fields around it.
struct OpenNote {
    editor: Editor,
    /// Whether `editor` shows the file's whole text rather than a managed
    /// note's text after its frontmatter.
    whole_file: bool,
    /// What the name field holds while you type in it; `None` shows the
    /// file's name.
    name: Option<String>,
    /// Move the keyboard to the name field on the next frame.
    focus_name: bool,
    /// Whether the text opened with a heading that says the note's name,
    /// for the name it was checked against. It is checked when the note
    /// opens and after a rename, never while you type, so the text never
    /// moves under the caret.
    heading_repeats_name: Option<(String, bool)>,
    /// The widget to hand the keyboard back to after the editor's first
    /// frame: a note opened from the keyboard, as with Enter in the file
    /// tree, leaves the keyboard where it was. A click puts the caret in
    /// the text.
    give_focus_back: Option<Id>,
    /// The note path the editor's links resolve from, which a rename
    /// changes.
    links_source: Option<String>,
    /// Whether the editor checks spelling.
    checks_spelling: bool,
    /// The selection last sent to the note's collaborators, and whether
    /// you were typing.
    sent_selection: Option<((usize, usize), bool)>,
    /// The text version the note's document last heard your selection in.
    shared_selection: Option<u64>,
    /// The collaborators' cursors as the editor last placed them, and the
    /// text version it placed them in.
    shown_cursors: (Vec<app_core::sync::workspace::presence::Cursor>, u64),
    /// What the note's view shares with the PDF embeds its editor draws.
    pdfs: Arc<crate::note_images::NotePdfs>,
}

impl NoteView {
    /// Whether the editor of the note in `tab` has the keyboard.
    pub(crate) fn editor_focused(&self, ctx: &egui::Context, tab: Option<TabId>) -> bool {
        tab.and_then(|tab| self.notes.get(&tab))
            .is_some_and(|note| note.editor.focused(ctx))
    }

    /// Whether some text is selected in the editor of `tab`.
    pub(crate) fn has_selection(&self, tab: Option<TabId>) -> bool {
        tab.and_then(|tab| self.notes.get(&tab))
            .is_some_and(|note| {
                let (anchor, caret) = note.editor.selection();
                anchor != caret
            })
    }

    /// Where the editor in `tab` draws the collaborators' carets, in
    /// characters of its text.
    pub(crate) fn remote_carets(&self, tab: TabId) -> Vec<usize> {
        self.notes.get(&tab).map_or_else(Vec::new, |note| {
            let cursors = note.editor.edit.remote_cursors.iter();
            cursors.map(|cursor| cursor.head.0).collect()
        })
    }

    /// Drop the editors of tabs that closed, and start a frame that draws
    /// no note yet.
    pub(crate) fn retain(&mut self, app: &App) {
        self.notes.retain(|tab, _| {
            app.tabs().iter().any(|open| open.id() == *tab)
                || app.side_tabs().iter().any(|open| open.id() == *tab)
        });
        self.drawn.clear();
    }

    /// Waits up to `timeout` for the spell checker's answers about every
    /// open note. Returns whether none is left.
    pub(crate) fn wait_for_spelling(&self, timeout: std::time::Duration) -> bool {
        let deadline = Instant::now() + timeout;
        self.notes.values().all(|note| {
            note.editor
                .wait_for_spelling(deadline.saturating_duration_since(Instant::now()))
        })
    }

    /// Whether a name field holds typing that hasn't gone to the note yet.
    pub(crate) fn has_drafts(&self) -> bool {
        self.notes.values().any(|note| note.name.is_some())
    }

    /// Hand what the name fields hold to their notes, as leaving the
    /// fields does: the name renames the file. A command, closing the window and quitting
    /// do this first, since they can close a note before its fields lose
    /// the keyboard.
    pub(crate) fn commit_drafts(&mut self, app: &mut App) {
        for (tab, note) in &mut self.notes {
            commit(app, *tab, note);
        }
    }

    /// Hand the typing in the fields of the notes this frame didn't draw
    /// to their notes, as after a switch to another tab while you typed in
    /// one: egui reports no lost focus for a field it doesn't draw.
    pub(crate) fn commit_hidden_drafts(&mut self, app: &mut App) {
        for (tab, note) in &mut self.notes {
            if !self.drawn.contains(tab) {
                commit(app, *tab, note);
            }
        }
    }

    /// Hand the typing in a field to its note when this frame's pointer
    /// press, or a click from assistive technology, lands anywhere else,
    /// as leaving the field does. The window calls this before any view
    /// handles the frame's input: egui reports the lost keyboard only when
    /// the field draws again, and a click on the tab's close button or in
    /// the file tree can close the note first.
    pub(crate) fn commit_drafts_left(&mut self, ctx: &egui::Context, app: &mut App) {
        let (pressed, clicked) = ctx.input(|input| {
            let clicked: Vec<NodeId> = input
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::AccessKitActionRequest(request) if request.action == Action::Click => {
                        Some(request.target_node)
                    }
                    _ => None,
                })
                .collect();
            (input.pointer.any_pressed(), clicked)
        });
        if !pressed && clicked.is_empty() {
            return;
        }
        let left = |id: Id| {
            let pressed_elsewhere = pressed
                && !ctx
                    .read_response(id)
                    .is_some_and(|response| response.contains_pointer());
            pressed_elsewhere || clicked.iter().any(|node| *node != id.accesskit_id())
        };
        for (tab, note) in &mut self.notes {
            if note.name.is_some() && left(name_field_id(*tab)) {
                commit_name(app, *tab, note);
            }
        }
    }
}

/// Hand the typing in the note's name field to the note.
fn commit(app: &mut App, tab: TabId, note: &mut OpenNote) {
    commit_name(app, tab, note);
}

/// Rename the note's file to what its name field holds.
fn commit_name(app: &mut App, tab: TabId, note: &mut OpenNote) {
    if let Some(typed) = note.name.take() {
        app.rename_note(tab, &typed);
    }
}

/// Eight collaborator cursor colors tuned for light backgrounds.
const CURSOR_COLORS_LIGHT: [Color32; 8] = [
    Color32::from_rgb(0xd9, 0x4f, 0x4f),
    Color32::from_rgb(0x2f, 0x8f, 0x5b),
    Color32::from_rgb(0x3b, 0x6f, 0xd9),
    Color32::from_rgb(0xc2, 0x7a, 0x12),
    Color32::from_rgb(0x8e, 0x4f, 0xc9),
    Color32::from_rgb(0x12, 0x8f, 0x9e),
    Color32::from_rgb(0xc9, 0x4f, 0x9a),
    Color32::from_rgb(0x6f, 0x7f, 0x2a),
];

/// Eight collaborator cursor colors brightened for dark backgrounds.
const CURSOR_COLORS_DARK: [Color32; 8] = [
    Color32::from_rgb(0xff, 0x6b, 0x6b),
    Color32::from_rgb(0x4f, 0xc9, 0x87),
    Color32::from_rgb(0x69, 0x9b, 0xff),
    Color32::from_rgb(0xf2, 0xb0, 0x3b),
    Color32::from_rgb(0xb9, 0x83, 0xf2),
    Color32::from_rgb(0x3b, 0xc4, 0xd6),
    Color32::from_rgb(0xf2, 0x7b, 0xbf),
    Color32::from_rgb(0xa3, 0xb8, 0x4f),
];

/// The color of a collaborator's cursor, the same slot on every device.
fn cursor_color(index: u8, dark: bool) -> Color32 {
    let palette = if dark {
        &CURSOR_COLORS_DARK
    } else {
        &CURSOR_COLORS_LIGHT
    };
    palette[usize::from(index) % palette.len()]
}

fn name_field_id(tab: TabId) -> Id {
    Id::unique(("note-name", tab))
}

/// Draw the note in `tab`, or why it couldn't open, in the window whose ID
/// salt is `window`. Returns whether the tab shows a note.
pub(crate) fn show(
    ui: &mut Ui,
    app: &mut App,
    view: &mut NoteView,
    window: Id,
    tab: TabId,
) -> bool {
    let lang = app.lang();
    if let Some(error) = app.note_unreadable(tab) {
        let message = lang.message(&error.message).into_owned();
        let mut retry = false;
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            muted(ui, &message);
            ui.add_space(SPACE_8);
            retry = Btn::new(lang.pick("Try again", "Réessayer", "Reintentar"))
                .show(ui)
                .clicked();
        });
        if retry {
            app.retry_note(tab);
        }
        return true;
    }
    let Some(session) = app.note(tab) else {
        return false;
    };
    let shows_source = session.shows_source();
    let whole_file = session.shows_whole_file();
    let mac_keys = app.platform() == Platform::MacOs;
    let note = view.notes.entry(tab).or_insert_with(|| {
        let clicked = ui.input(|input| input.pointer.any_released());
        OpenNote {
            editor: editor_for(ui.ctx(), session, mac_keys),
            whole_file,
            name: None,
            focus_name: false,
            heading_repeats_name: None,
            give_focus_back: if clicked {
                None
            } else {
                ui.memory(|memory| memory.focused())
            },
            links_source: None,
            checks_spelling: false,
            sent_selection: None,
            shared_selection: None,
            shown_cursors: (Vec::new(), 0),
            pdfs: Arc::default(),
        }
    });
    // The file shows another way now, as when a save left a note's
    // properties readable or a rename made a text file Markdown: the editor
    // starts again from the note's text, with an empty undo history, and
    // keeps the keyboard.
    if (note.editor.plaintext_mode() != shows_source || note.whole_file != whole_file)
        && let Some(session) = app.note(tab)
    {
        let focused = note.editor.focused(ui.ctx());
        note.editor = editor_for(ui.ctx(), session, mac_keys);
        note.checks_spelling = false;
        note.links_source = None;
        note.whole_file = whole_file;
        if focused {
            note.editor.focus(ui.ctx());
        }
        app.take_note_sync(tab);
        app.take_note_reset(tab);
    }
    // Links resolve from the note's path, so a renamed or moved note
    // resolves them from where it is now.
    if let Some(links) = app.note_links(tab)
        && note.links_source.as_deref() != Some(links.source())
    {
        note.links_source = Some(links.source().to_owned());
        note.editor
            .set_embed_resolver(Box::new(crate::note_images::WorkspaceImages::new(
                links.clone(),
                ui.ctx().clone(),
                note.pdfs.clone(),
            )));
        note.editor
            .set_link_resolver(Box::new(crate::note_links::WorkspaceLinks {
                links,
                ctx: ui.ctx().clone(),
                embedded: false,
            }));
    }
    // The Check spelling setting reaches every open note.
    let spelling = app
        .preferences()
        .spell_check
        .then(|| view.spell_checker.clone())
        .flatten();
    if spelling.is_some() != note.checks_spelling {
        note.checks_spelling = spelling.is_some();
        note.editor.set_spell_checker(spelling);
    }
    // A save brought the file in line with the editor, or merged an edit
    // made outside Noura.
    if let Some(sync) = app.take_note_sync(tab) {
        note.editor.record_disk_save(sync.saved.0, sync.saved.1);
        if let Some(merged) = sync.merged {
            note.editor.apply_disk_version(merged);
        }
    }
    // Discard changes dropped the edits that weren't on disk: the editor
    // takes the file's text as an outside edit of everything it shows.
    if let Some(text) = app.take_note_reset(tab) {
        let (version, shown) = note.editor.flush_for_save();
        note.editor.record_disk_save(version, shown);
        note.editor.apply_disk_version(text);
    }
    // The note's document ended or moved on: what the editor holds goes
    // back to the file, which the document stopped following.
    if note.editor.edit.renderer.in_text_mode()
        && app.take_note_left(tab, || {
            note.editor.edit.renderer.sync_text_mode();
            (note.editor.version(), note.editor.text().to_owned())
        })
    {
        note.editor.edit.renderer.leave_text_mode();
        note.editor.edit.remote_cursors.clear();
    }
    // The note's document arrived: the editor sends it your edits from
    // here on, and shows what it merges as it arrives.
    if !note.editor.edit.renderer.in_text_mode()
        && let Some(document) = app.take_note_document(tab, note.editor.text())
    {
        note.editor.edit.renderer.enter_text_mode(document);
    }
    // Remote edits and cursors arrive without any input: the note's
    // document and the sync thread wake the window when they do.
    if note.editor.edit.renderer.in_text_mode() {
        note.editor.edit.renderer.sync_text_mode();
        let selection = (
            note.editor.edit.renderer.selection_utf16(),
            note.editor.focused(ui.ctx()),
        );
        let text_seq = note.editor.edit.renderer.text_seq;
        if note.sent_selection != Some(selection) || note.shared_selection != Some(text_seq) {
            note.shared_selection = Some(text_seq);
            note.editor.edit.renderer.share_selection();
            note.sent_selection = Some(selection);
            let ((anchor, head), typing) = selection;
            app.set_note_selections(
                tab,
                vec![SelectionRange {
                    anchor: anchor as u32,
                    head: head as u32,
                }],
                typing,
            );
        }
        let cursors = app.note_cursors(tab);
        if let Some(at) = cursors.iter().map(|cursor| cursor.changes_at()).min() {
            ui.ctx()
                .request_repaint_after(at.saturating_duration_since(Instant::now()));
        }
        // A cursor's place in the text moves with the text.
        if (&cursors, text_seq) != (&note.shown_cursors.0, note.shown_cursors.1) {
            let selections: Vec<_> = cursors
                .iter()
                .flat_map(|cursor| {
                    cursor
                        .selections
                        .iter()
                        .map(|range| (range.anchor as usize, range.head as usize, cursor.moment))
                })
                .collect();
            // While a change is on its way, the cursors move with the text:
            // the sync thread wakes the window with their places in it.
            if note.editor.edit.renderer.place_collaborators(&selections) {
                note.shown_cursors = (cursors, text_seq);
            }
            let dark = ui.visuals().dark_mode;
            let places = note.editor.edit.renderer.collaborators();
            note.editor.edit.remote_cursors = note
                .shown_cursors
                .0
                .iter()
                .flat_map(|cursor| cursor.selections.iter().map(move |_| cursor))
                .zip(places)
                .map(|(cursor, (anchor, head))| RemoteCursor {
                    anchor,
                    head,
                    color: cursor_color(cursor.color, dark),
                    name: cursor.name.clone(),
                })
                .collect();
        }
    } else {
        note.sent_selection = None;
        note.shared_selection = None;
        note.shown_cursors = (Vec::new(), 0);
    }
    // A link opened the note at a heading or a block.
    if let Some(range) = app.take_note_reveal(tab) {
        note.editor.open_navigate(range);
    }
    view.drawn.push(tab);
    let plugin_view = app.plugin_panel(tab);
    let inline_action = plugin_view
        .as_ref()
        .and_then(inline_plugin_action)
        .map(|(id, label)| (id.to_owned(), label.to_owned()));
    let show_name = shows_name(ui, app, note, tab);
    if show_name {
        header(ui, app, note, tab, inline_action.as_ref());
    }
    // The toolbar has the same place in every note, so what only some notes
    // show comes after it.
    bars(ui, app, note);
    properties_notice(ui, app, tab);
    file_notice(ui, app, tab);
    match (&inline_action, &plugin_view) {
        // A panel of one button, such as Open task, sits in the header.
        (Some(_), _) if show_name => {}
        (Some((node_id, label)), _) => inline_action_row(ui, app, note, tab, node_id, label),
        (None, Some(view)) => plugin_panel(ui, app, note, (window, tab), view),
        (None, None) => {}
    }
    body(ui, app, note, tab);
    note.pdfs.frame_done();
    // An embed's Open in tab button opens its PDF at the page its link
    // names.
    let opens = std::mem::take(&mut *note.pdfs.opens.lock().unwrap());
    for (path, page) in opens {
        app.open_pdf_page(&path, page, app_core::OpenAs::Kept);
    }
    // The prompt before leaving the note asks first.
    if app.unsaved_prompt().is_none() {
        conflict_review(ui, app, tab);
    }
    true
}

/// An editor for the note `session` shows: its text as source for a
/// plain-text or code file and a note whose properties don't parse, or in
/// the live preview with the formatting toolbar. Its shortcuts work and
/// read as the app's platform has them, as ⌘B on macOS.
fn editor_for(ctx: &egui::Context, session: &app_core::NoteSession, mac_keys: bool) -> Editor {
    let config = if session.shows_source() {
        // Any extension but `md` shows the text as source.
        MdConfig {
            ext: "txt".into(),
            mac_keys: Some(mac_keys),
            ..MdConfig::default()
        }
    } else {
        MdConfig {
            toolbar: true,
            mac_keys: Some(mac_keys),
            ..MdConfig::default()
        }
    };
    Editor::new(ctx, session.text(), config)
}

/// Why the properties at the top of a Markdown file don't parse, above
/// its text, where you fix them.
fn properties_notice(ui: &mut Ui, app: &App, tab: TabId) {
    let lang = app.lang();
    let Some(reason) = app
        .note(tab)
        .and_then(|session| session.broken_properties())
    else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let title = lang.pick(
        "Properties can\u{2019}t be read",
        "Propriétés illisibles",
        "No se pueden leer las propiedades",
    );
    let builder = UiBuilder::new()
        .accessibility_role(Role::Alert)
        .accessibility_label(title);
    ui.bounded_scope(builder, |ui| {
        status_callout(ui.ctx(), true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().color(palette.destructive));
            crate::common::message_label(ui, reason);
        });
    });
    ui.add_space(SPACE_8);
}

/// Whether the note's name shows above its text. It doesn't when the text
/// opens with a heading that says the name, as the tab says it too, so the
/// name isn't said three times. It shows again for a rename, as with F2
/// in the text, and while the name has a problem.
fn shows_name(ui: &Ui, app: &App, note: &mut OpenNote, tab: TabId) -> bool {
    let Some(session) = app.note(tab) else {
        return false;
    };
    let name = session.name();
    let repeats = match &note.heading_repeats_name {
        Some((checked, repeats)) if *checked == name => *repeats,
        _ => {
            let repeats = session.heading_repeats_name();
            note.heading_repeats_name = Some((name, repeats));
            repeats
        }
    };
    !repeats
        || note.focus_name
        || note.name.is_some()
        || session.name_problem().is_some()
        || ui.memory(|memory| memory.has_focus(name_field_id(tab)))
}

/// A single-button plugin panel such as Open project, Open task, Open event,
/// or Open chat renders inline in the note header.
fn inline_plugin_action(view: &View) -> Option<(&str, &str)> {
    let [child] = view.root().children.as_slice() else {
        return None;
    };
    if !child.children.is_empty() {
        return None;
    }
    match &child.kind {
        app_core::ViewKind::Button { label } => Some((child.id.as_str(), label.as_str())),
        _ => None,
    }
}

/// The Open [thing] button on its own right-aligned line when the note's text
/// starts with a heading (so the separate filename header is hidden).
fn inline_action_row(
    ui: &mut Ui,
    app: &mut App,
    note: &OpenNote,
    tab: TabId,
    node_id: &str,
    label: &str,
) {
    let indent = text_indent(ui, app, note);
    let available = ui.available_rect_before_wrap();
    let row_width = (available.width() - indent * 2.0).max(0.0);
    let rect = egui::Rect::from_min_size(
        egui::pos2(available.left() + indent, available.top()),
        egui::vec2(row_width, ROW_HEIGHT),
    );
    ui.allocate_rect(
        egui::Rect::from_min_size(available.min, egui::vec2(available.width(), ROW_HEIGHT)),
        egui::Sense::hover(),
    );
    let mut pressed = false;
    ui.bounded_scope(UiBuilder::new().max_rect(rect), |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            pressed = Btn::new(label)
                .icon(crate::icons::ARROW_UP_RIGHT)
                .variant(Variant::Outline)
                .size(Size::Sm)
                .show(ui)
                .clicked();
        });
    });
    if pressed {
        app.send_plugin_event(
            &PluginPlace::Panel(tab),
            &PluginEvent::Pressed(node_id.to_owned()),
        );
    }
    ui.add_space(SPACE_6); // half-step: the plugin bar to the note
}

/// The note's name, which renames its file: Enter or leaving the field
/// renames, and Escape keeps the old name. When the file belongs to a plugin
/// with an inline Open button (Open project, Open task, Open event, Open
/// chat), that button sits on the right of the same row.
fn header(
    ui: &mut Ui,
    app: &mut App,
    note: &mut OpenNote,
    tab: TabId,
    inline_action: Option<&(String, String)>,
) {
    let Some(session) = app.note(tab) else {
        return;
    };
    let shown = session.name();
    let problem = session.name_problem().map(str::to_owned);
    let id = name_field_id(tab);
    let mut draft = note.name.clone().unwrap_or_else(|| shown.clone());
    // The name on one 24 px line over the toolbar, whose line closes the
    // header, starting where the text starts, as the note's title: it
    // rises by half that line. A button beside it stands out as far above
    // the line as below, so the toolbar stays where it is without one.
    let over = if inline_action.is_some() {
        (ROW_HEIGHT - NAME_LINE) / 2.0
    } else {
        0.0
    };
    ui.add_space(-NAME_LINE / 2.0 - over);
    let indent = text_indent(ui, app, note);
    let mut rect = ui.available_rect_before_wrap();
    rect.min.x += indent;
    if inline_action.is_some() {
        rect.max.x = (rect.max.x - indent).max(rect.min.x);
    }
    let mut open_clicked = false;
    let palette = Palette::of(ui.ctx());
    let line_height = if inline_action.is_some() {
        ROW_HEIGHT
    } else {
        NAME_LINE
    };
    ui.bounded_scope(UiBuilder::new().max_rect(rect), |ui| {
        let interact = ui.spacing().interact_size.y;
        ui.spacing_mut().interact_size.y = line_height;
        let response = ui
            .horizontal(|ui| {
                if let Some((_, label)) = inline_action {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let button = Btn::new(label)
                            .icon(crate::icons::ARROW_UP_RIGHT)
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .show(ui);
                        open_clicked = button.clicked();
                        ui.add_space(SPACE_8);
                        // The name keeps a line of its usual height, centered
                        // on the button.
                        let line = egui::Rect::from_center_size(
                            egui::pos2(
                                ui.available_rect_before_wrap().center().x,
                                button.rect.center().y,
                            ),
                            egui::vec2(ui.available_width(), NAME_LINE),
                        );
                        let builder = UiBuilder::new()
                            .max_rect(line)
                            .layout(egui::Layout::left_to_right(egui::Align::Center));
                        let mut ui = ui.new_child(builder);
                        ui.spacing_mut().interact_size.y = NAME_LINE;
                        name_input(&mut ui, id, &mut draft, &palette)
                    })
                    .inner
                } else {
                    name_input(ui, id, &mut draft, &palette)
                }
            })
            .inner;
        ui.spacing_mut().interact_size.y = interact;
        if response.changed() {
            note.name = Some(draft);
        }
        if note.focus_name {
            note.focus_name = false;
            response.request_focus();
            let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
            let end = CCursor::new(shown.chars().count());
            state
                .cursor
                .set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
            state.store(ui.ctx(), id);
        }
        if response.lost_focus() {
            let (enter, escape) = ui.input(|input| {
                (
                    input.key_pressed(Key::Enter),
                    input.key_pressed(Key::Escape),
                )
            });
            let typed = note.name.take();
            if !escape && let Some(typed) = typed {
                app.rename_note(tab, &typed);
            }
            if enter || escape {
                // The key ended the field's edit, so the editor, which draws
                // after this and takes the keyboard now, must not see it too.
                ui.input_mut(|input| {
                    input.consume_key(Modifiers::NONE, Key::Enter);
                    input.consume_key(Modifiers::NONE, Key::Escape);
                });
                note.editor.focus(ui.ctx());
            }
        }
        if let Some(problem) = problem {
            let palette = Palette::of(ui.ctx());
            let problem = crate::common::message(ui.ctx(), &problem);
            ui.bounded_scope(UiBuilder::new().accessibility_role(Role::Alert), |ui| {
                ui.label(
                    RichText::new(problem)
                        .size(SUPPORTING_SIZE)
                        .color(palette.destructive),
                );
            });
        }
    });
    if open_clicked && let Some((node_id, _)) = inline_action {
        app.send_plugin_event(
            &PluginPlace::Panel(tab),
            &PluginEvent::Pressed(node_id.to_owned()),
        );
    }
    ui.add_space(SPACE_8 - over);
}

/// The editable file name field with subtle hover and focus affordances.
fn name_input(ui: &mut Ui, id: Id, draft: &mut String, palette: &Palette) -> egui::Response {
    let lang = crate::common::lang(ui.ctx());
    let affordance = ui.painter().add(Shape::Noop);
    let response = ui
        .add(
            TextEdit::singleline(draft)
                .id(id)
                .hint_text(lang.pick("Untitled", "Sans titre", "Sin título"))
                .font(crate::theme::font(
                    ui.ctx(),
                    TITLE_SIZE,
                    crate::theme::Weight::Semibold,
                ))
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .desired_width(f32::INFINITY),
        )
        .accessible_name(lang.pick("File name", "Nom du fichier", "Nombre del archivo"));
    let frame_rect = response.rect.expand2(egui::vec2(SPACE_4, 2.0));
    if response.has_focus() {
        ui.painter().set(
            affordance,
            Shape::rect_stroke(
                frame_rect,
                control_sm_radius(),
                Stroke::new(HAIRLINE, palette.ring),
                StrokeKind::Inside,
            ),
        );
    } else if response.hovered() {
        ui.painter().set(
            affordance,
            Shape::rect_filled(frame_rect, control_sm_radius(), palette.accent),
        );
    }
    response
}

/// How far right of the note's pane its text starts: the column the line
/// width setting allows, centered, and the editor's margin inside it.
fn text_indent(ui: &Ui, app: &App, note: &OpenNote) -> f32 {
    let left = ui.available_rect_before_wrap().left();
    column(ui, app).left() - left + note.editor.edit.renderer.layout.margin
}

/// What keeps the note's edits off the disk: another app's edit of the
/// same text, a deleted file, or a failed save.
fn file_notice(ui: &mut Ui, app: &mut App, tab: TabId) {
    let lang = app.lang();
    let Some(session) = app.note(tab) else {
        return;
    };
    if session.conflict().is_some() {
        let compare = banner(
            ui,
            lang.pick(
                "This file changed in another app",
                "Ce fichier a été modifié dans une autre application",
                "Este archivo cambió en otra aplicación",
            ),
            lang.pick(
                "Your text is still here.",
                "Votre texte est toujours ici.",
                "Tu texto sigue aquí.",
            ),
            None,
            lang.pick("Compare", "Comparer", "Comparar"),
            false,
        );
        if compare {
            app.review_conflict(tab);
        }
    } else if session.is_deleted() {
        let problem = session
            .restore_problem()
            .map(|problem| lang.message(problem).into_owned());
        let restore = banner(
            ui,
            lang.pick(
                "This file was deleted",
                "Ce fichier a été supprimé",
                "Este archivo se eliminó",
            ),
            lang.pick(
                "Your text is still here.",
                "Votre texte est toujours ici.",
                "Tu texto sigue aquí.",
            ),
            problem.as_deref(),
            lang.pick("Restore", "Restaurer", "Restaurar"),
            true,
        );
        if restore {
            app.restore_note(tab);
        }
    } else {
        save_notice(ui, app, tab);
    }
}

/// A notice in the note with one button, drawn with the shared status
/// callout: a warning icon, its title and text, and the button at its end.
/// Returns whether the button was clicked.
fn banner(
    ui: &mut Ui,
    title: &str,
    text: &str,
    problem: Option<&str>,
    button: &str,
    destructive: bool,
) -> bool {
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::Alert)
        .accessibility_label(title);
    let clicked = ui
        .bounded_scope(builder, |ui| {
            status_callout(ui.ctx(), destructive)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_icon;
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(ICON_SMALL, 20.0),
                            egui::Sense::hover(),
                        );
                        let icon = egui::Rect::from_center_size(
                            rect.center(),
                            egui::vec2(ICON_SMALL, ICON_SMALL),
                        );
                        crate::icons::paint(
                            ui.painter(),
                            crate::icons::WARNING,
                            icon,
                            if destructive {
                                palette.destructive
                            } else {
                                palette.foreground
                            },
                            false,
                        );
                        let mut clicked = false;
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            clicked = crate::common::Btn::new(button)
                                .size(crate::common::Size::Sm)
                                .show(ui)
                                .clicked();
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y =
                                    crate::theme::spacing(ui.ctx()).gap_tight;
                                crate::common::field_label(ui, title);
                                crate::common::description(ui, text);
                                if let Some(problem) = problem {
                                    ui.label(RichText::new(problem).color(palette.destructive));
                                }
                            });
                        });
                        clicked
                    })
                    .inner
                })
                .inner
        })
        .inner;
    ui.add_space(SPACE_8);
    clicked
}

/// The conflict review: my version and the file's side by side, with
/// Keep editing, Use file's version and Use my version. Each choice
/// asks for confirmation first. Escape keeps editing.
fn conflict_review(ui: &mut Ui, app: &mut App, tab: TabId) {
    let lang = app.lang();
    let focus_key = Id::unique(("conflict-focused", tab));
    let Some(conflict) = app
        .note(tab)
        .and_then(|session| session.conflict())
        .filter(|conflict| conflict.is_reviewing())
    else {
        ui.ctx().data_mut(|data| data.remove::<bool>(focus_key));
        return;
    };
    let confirming = conflict.confirming();
    let last_confirm: Option<bool> = ui.ctx().data(|data| data.get_temp(focus_key));
    let should_focus = last_confirm != Some(confirming.is_some());
    let problem = conflict
        .problem()
        .map(|problem| lang.message(problem).into_owned());
    let theirs = conflict.file_text().to_owned();
    let mine = app.note(tab).map(|session| session.text().to_owned());
    let mine = mine.unwrap_or_default();
    let palette = Palette::of(ui.ctx());
    let mut chosen = None;
    let mut keep = false;
    let mut cancel = false;
    let mut confirm = false;
    let modal = crate::common::dialog(ui.ctx(), Id::unique(("conflict-review", tab))).show(
        ui.ctx(),
        |ui| {
            if let Some(choice) = confirming {
                let (title, text) = match choice {
                    ConflictChoice::Mine => (
                        lang.pick(
                            "Use my version?",
                            "Utiliser ma version ?",
                            "¿Usar mi versión?",
                        ),
                        lang.pick(
                            "The file\u{2019}s version is kept as a backup first.",
                            "La version du fichier est d'abord sauvegardée.",
                            "Antes se guarda una copia de la versión del archivo.",
                        ),
                    ),
                    ConflictChoice::File => (
                        lang.pick(
                            "Use file\u{2019}s version?",
                            "Utiliser la version du fichier ?",
                            "¿Usar la versión del archivo?",
                        ),
                        lang.pick(
                            "My version is kept as a backup first.",
                            "Ma version est d'abord sauvegardée.",
                            "Antes se guarda una copia de mi versión.",
                        ),
                    ),
                };
                let builder = UiBuilder::new()
                    .accessibility_role(Role::AlertDialog)
                    .accessibility_label(title);
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(360.0);
                    crate::common::dialog_title(ui, title);
                    crate::common::description(ui, text);
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            crate::common::Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                            crate::common::Btn::new(lang.pick(
                                "Continue",
                                "Continuer",
                                "Continuar",
                            ))
                            .variant(crate::common::Variant::Default),
                        ],
                    );
                    if should_focus {
                        pressed[1].request_focus();
                    }
                    cancel = pressed[0].clicked();
                    confirm = pressed[1].clicked();
                });
                return;
            }
            let builder = UiBuilder::new()
                .accessibility_role(Role::Dialog)
                .accessibility_label(lang.pick(
                    "Choose a version",
                    "Choisir une version",
                    "Elige una versión",
                ));
            ui.bounded_scope(builder, |ui| {
                let width = (ui.ctx().content_rect().width() - 96.0).clamp(360.0, 960.0);
                ui.set_width(width);
                crate::common::dialog_title(
                    ui,
                    lang.pick(
                        "Choose a version",
                        "Choisir une version",
                        "Elige una versión",
                    ),
                );
                if let Some(problem) = &problem {
                    ui.label(RichText::new(problem).color(palette.destructive));
                }
                ui.add_space(SPACE_8);
                let height = (ui.ctx().content_rect().height() * 0.5).max(160.0);
                ui.columns(2, |columns| {
                    version(
                        &mut columns[0],
                        ("conflict-mine", tab),
                        lang.pick("My version", "Ma version", "Mi versión"),
                        &mine,
                        height,
                    );
                    version(
                        &mut columns[1],
                        ("conflict-file", tab),
                        lang.pick(
                            "File\u{2019}s version",
                            "Version du fichier",
                            "Versión del archivo",
                        ),
                        &theirs,
                        height,
                    );
                });
                {
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            crate::common::Btn::new(lang.pick(
                                "Keep editing",
                                "Continuer l'édition",
                                "Seguir editando",
                            )),
                            crate::common::Btn::new(lang.pick(
                                "Use file\u{2019}s version",
                                "Utiliser celle du fichier",
                                "Usar la del archivo",
                            )),
                            crate::common::Btn::new(lang.pick(
                                "Use my version",
                                "Utiliser la mienne",
                                "Usar la mía",
                            ))
                            .variant(crate::common::Variant::Default),
                        ],
                    );
                    let (keep_button, file_button, mine_button) =
                        (&pressed[0], &pressed[1], &pressed[2]);
                    // Focus Keep editing once when the review opens so users
                    // can freely click into either text pane to select or scroll.
                    if should_focus {
                        keep_button.request_focus();
                    }
                    keep = keep_button.clicked();
                    if file_button.clicked() {
                        chosen = Some(ConflictChoice::File);
                    }
                    if mine_button.clicked() {
                        chosen = Some(ConflictChoice::Mine);
                    }
                }
            });
        },
    );
    ui.ctx()
        .data_mut(|data| data.insert_temp(focus_key, confirming.is_some()));
    // Escape answers as a click outside does, through `App::escape`.
    let outside = crate::common::clicked_outside(&modal);
    if confirm {
        app.confirm_version(tab);
    } else if cancel || (outside && confirming.is_some()) {
        app.cancel_version_choice(tab);
    } else if let Some(choice) = chosen {
        app.choose_version(tab, choice);
    } else if keep || outside {
        app.close_conflict_review(tab);
    }
}

/// One side of the conflict review: a heading and the text, read-only.
fn version(ui: &mut Ui, id: (&str, TabId), heading: &str, text: &str, height: f32) {
    ui.label(RichText::new(heading).strong());
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(&mut &*text)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace),
            )
            .accessible_name(heading);
        });
}

/// Why the last save failed, with Try again. The next edit tries again too.
fn save_notice(ui: &mut Ui, app: &mut App, tab: TabId) {
    let lang = app.lang();
    let Some(problem) = app
        .note(tab)
        .and_then(|session| session.save_problem())
        .cloned()
    else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::Alert)
        .accessibility_label(lang.pick(
            "Changes aren\u{2019}t saved",
            "Modifications non enregistrées",
            "Cambios sin guardar",
        ));
    ui.bounded_scope(builder, |ui| {
        status_callout(ui.ctx(), true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(lang.pick(
                    "Changes aren\u{2019}t saved",
                    "Modifications non enregistrées",
                    "Cambios sin guardar",
                ))
                .strong()
                .color(palette.destructive),
            );
            crate::common::message_label(ui, &problem.reason);
            if Btn::new(lang.pick("Try again", "Réessayer", "Reintentar"))
                .size(Size::Sm)
                .show(ui)
                .clicked()
            {
                app.save_note_now(tab);
            }
        });
    });
    ui.add_space(SPACE_8);
}

/// The formatting toolbar and the find bar, as wide as the text.
fn bars(ui: &mut Ui, app: &App, note: &mut OpenNote) {
    // F2 in the text moves to the name field.
    if note.editor.focused(ui.ctx())
        && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F2))
    {
        note.focus_name = true;
        ui.ctx().request_repaint();
    }
    if note.editor.has_bars() {
        let builder = UiBuilder::new().max_rect(column(ui, app));
        ui.bounded_scope(builder, |ui| note.editor.show_bars(ui));
    } else {
        note.editor.show_bars(ui);
    }
}

/// What's left of the note's pane, as wide as the line width setting lets
/// the text run, centered.
fn column(ui: &Ui, app: &App) -> egui::Rect {
    let available = ui.available_rect_before_wrap();
    let width = app
        .preferences()
        .line_width
        .points()
        .map_or(available.width(), |points| points.min(available.width()));
    let left = available.left() + (available.width() - width) / 2.0;
    egui::Rect::from_min_size(
        egui::pos2(left, available.top()),
        egui::vec2(width, available.height()),
    )
}

/// The text, with its size and font from the settings.
fn body(ui: &mut Ui, app: &mut App, note: &mut OpenNote, tab: TabId) {
    let lang = app.lang();
    let rect = column(ui, app);
    let preferences = app.preferences();
    note.editor.edit.renderer.layout.max_width = rect.width();
    note.editor.set_text_size(preferences.text_size.points());
    note.editor.set_font(match preferences.editor_font {
        app_core::EditorFont::Sans => editor_egui::EditorFont::Sans,
        app_core::EditorFont::Serif => editor_egui::EditorFont::Serif,
        app_core::EditorFont::Mono => editor_egui::EditorFont::Mono,
    });
    let builder = UiBuilder::new()
        .max_rect(rect)
        .accessibility_role(Role::Document)
        .accessibility_label(lang.pick("Note text", "Texte de la note", "Texto de la nota"));
    // The editor reports itself as the note's text field, "Note text".
    let response = ui
        .bounded_scope(builder, |ui| note.editor.show_note(ui))
        .inner;
    if let Some(id) = note.give_focus_back.take() {
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    // The note's session compares the text itself and ignores an edit
    // that changed nothing.
    if response.text_updated {
        app.edit_note(
            tab,
            note.editor.version(),
            note.editor.text(),
            Instant::now(),
        );
    }
    // A link opens what it leads to as a single click in the tree does.
    // Cmd-click, Ctrl-click and a middle-click open it in a new tab.
    for link in response.opened_links {
        let how = if link.new_tab {
            OpenAs::Kept
        } else {
            OpenAs::Preview
        };
        match &link.from {
            Some(path) => app.follow_embedded_link(path, &link.target, how),
            None => app.follow_note_link(tab, &link.target, how),
        }
    }
}

/// The properties panel the plugin that holds the object's type draws,
/// under the toolbar in line with the text. A tall one scrolls and leaves
/// the text its half of the note.
fn plugin_panel(
    ui: &mut Ui,
    app: &mut App,
    note: &OpenNote,
    (window, tab): (Id, TabId),
    view: &View,
) {
    let lang = app.lang();
    let indent = text_indent(ui, app, note);
    let available = ui.available_rect_before_wrap();
    // Room for a field's edge, whose text starts where the note's does, and
    // for a focus ring.
    let edge = SPACE_8.min(indent);
    let mut rect = available.shrink2(egui::vec2(indent - edge, 0.0));
    rect.max.y = rect.min.y + available.height() * PANEL_SHARE;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(lang.pick("Properties", "Propriétés", "Propiedades"))
        .max_rect(rect);
    ui.bounded_scope(builder, |ui| {
        // A wide view, such as a board, scrolls sideways.
        ScrollArea::both()
            .id_salt(crate::plugin_view::panel_area(tab))
            .max_height(rect.height())
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let inside = margin_xy(edge, SPACE_4);
                Frame::new().inner_margin(inside).show(ui, |ui| {
                    crate::plugin_view::show_panel(ui, app, window, tab, view);
                });
            });
    });
    ui.add_space(SPACE_4);
}

/// The prompt when a note couldn't save before something closed: Try
/// again, Keep editing or Discard changes. Escape keeps editing.
pub(crate) fn unsaved_prompt(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let Some(prompt) = app.unsaved_prompt().cloned() else {
        return;
    };
    let mut retry = false;
    let mut keep = false;
    let mut discard = false;
    let modal = crate::common::dialog(ui.ctx(), Id::unique("unsaved-note")).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::AlertDialog)
            .accessibility_label(prompt.title.clone());
        ui.bounded_scope(builder, |ui| {
            ui.set_width(360.0);
            crate::common::dialog_title(ui, &prompt.title);
            crate::common::description(ui, &prompt.message);
            {
                let pressed = crate::common::dialog_footer(
                    ui,
                    vec![
                        crate::common::Btn::new(lang.pick(
                            "Discard changes",
                            "Abandonner les modifications",
                            "Descartar cambios",
                        ))
                        .variant(crate::common::Variant::Destructive),
                        crate::common::Btn::new(lang.pick(
                            "Keep editing",
                            "Continuer l'édition",
                            "Seguir editando",
                        )),
                        crate::common::Btn::new(lang.pick("Try again", "Réessayer", "Reintentar"))
                            .variant(crate::common::Variant::Default),
                    ],
                );
                let (discard_button, keep_button, try_again) =
                    (&pressed[0], &pressed[1], &pressed[2]);
                // The keyboard stays in the prompt, starting on Try again,
                // so nothing typed reaches the note behind it.
                let ids = [discard_button.id, keep_button.id, try_again.id];
                if !ui.memory(|memory| memory.focused().is_some_and(|id| ids.contains(&id))) {
                    try_again.request_focus();
                }
                discard = discard_button.clicked();
                keep = keep_button.clicked();
                retry = try_again.clicked();
            }
        });
    });
    if retry {
        app.retry_leaving();
    } else if discard {
        app.discard_and_leave();
    } else if keep || crate::common::clicked_outside(&modal) {
        app.keep_editing();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collaborators_get_distinct_colors_that_stay_with_their_device() {
        for dark in [false, true] {
            let colors: std::collections::HashSet<_> =
                (0..8).map(|index| cursor_color(index, dark)).collect();
            assert_eq!(colors.len(), 8);
            assert_eq!(cursor_color(3, dark), cursor_color(3 + 8, dark));
        }
    }
}
