//! Single-line inputs, multiline textareas, search inputs, and labeled fields.

use egui::{Align2, FontId, Frame, Id, Margin, Rect, Response, TextEdit, Ui, Vec2};

/// A styled single-line text input wrapping `egui::TextEdit::singleline`.
pub(crate) struct Input<'a> {
    text: &'a mut String,
    id: Option<Id>,
    hint: Option<&'a str>,
    label: Option<&'a str>,
    labelled_by: Option<Id>,
    password: bool,
    width: Option<f32>,
    min_size: Option<Vec2>,
    margin: Option<Margin>,
    font: Option<FontId>,
    align: Option<Align2>,
    frameless: bool,
    char_limit: Option<usize>,
    enabled: bool,
    id_salt: Option<&'a str>,
}

impl<'a> Input<'a> {
    pub(crate) fn new(text: &'a mut String) -> Self {
        Self {
            text,
            id: None,
            hint: None,
            label: None,
            labelled_by: None,
            password: false,
            width: None,
            min_size: None,
            margin: None,
            font: None,
            align: None,
            frameless: false,
            char_limit: None,
            enabled: true,
            id_salt: None,
        }
    }

    pub(crate) fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    pub(crate) fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    pub(crate) fn accessible_name(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub(crate) fn labelled_by(mut self, id: Id) -> Self {
        self.labelled_by = Some(id);
        self
    }

    pub(crate) fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub(crate) fn fill_width(mut self) -> Self {
        self.width = Some(f32::INFINITY);
        self
    }

    pub(crate) fn min_size(mut self, size: Vec2) -> Self {
        self.min_size = Some(size);
        self
    }

    pub(crate) fn margin(mut self, margin: Margin) -> Self {
        self.margin = Some(margin);
        self
    }

    pub(crate) fn font(mut self, font: FontId) -> Self {
        self.font = Some(font);
        self
    }

    pub(crate) fn align(mut self, align: Align2) -> Self {
        self.align = Some(align);
        self
    }

    pub(crate) fn frameless(mut self) -> Self {
        self.frameless = true;
        self
    }

    pub(crate) fn char_limit(mut self, limit: usize) -> Self {
        self.char_limit = Some(limit);
        self
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(crate) fn id_salt(mut self, salt: &'a str) -> Self {
        self.id_salt = Some(salt);
        self
    }

    fn build(self) -> (TextEdit<'a>, Option<&'a str>, Option<Id>, bool) {
        let mut edit = TextEdit::singleline(self.text).password(self.password);
        if let Some(id) = self.id {
            edit = edit.id(id);
        }
        if let Some(hint) = self.hint {
            edit = edit.hint_text(hint);
        }
        if let Some(width) = self.width {
            edit = edit.desired_width(width);
        }
        if let Some(min_size) = self.min_size {
            edit = edit.min_size(min_size);
        }
        if let Some(margin) = self.margin {
            edit = edit.margin(margin);
        }
        if let Some(font) = self.font {
            edit = edit.font(font);
        }
        if let Some(align) = self.align {
            edit = edit.align(align);
        }
        if self.frameless {
            edit = edit.frame(Frame::NONE);
        }
        if let Some(limit) = self.char_limit {
            edit = edit.char_limit(limit);
        }
        if let Some(id) = self.id_salt {
            edit = edit.id_salt(id);
        }
        (edit, self.label, self.labelled_by, self.enabled)
    }

    fn finish(response: Response, label: Option<&str>, labelled_by: Option<Id>) -> Response {
        let response = if let Some(label) = label {
            response.accessible_name(label)
        } else {
            response
        };
        if let Some(id) = labelled_by {
            response.labelled_by(id)
        } else {
            response
        }
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let (edit, label, labelled_by, enabled) = self.build();
        let response = ui.add_enabled(enabled, edit);
        Self::finish(response, label, labelled_by)
    }

    pub(crate) fn show_in(self, ui: &mut Ui, rect: Rect) -> Response {
        let (edit, label, labelled_by, enabled) = self.build();
        let response = if enabled {
            ui.put(rect, edit)
        } else {
            ui.add_enabled_ui(false, |ui| ui.put(rect, edit)).inner
        };
        Self::finish(response, label, labelled_by)
    }
}

/// A read-only selectable multiline monospace text view (e.g. conflict review).
pub(crate) fn readonly_textarea(ui: &mut Ui, text: &str, label: &str) -> Response {
    ui.add(
        TextEdit::multiline(&mut &*text)
            .align(Align2::LEFT_TOP)
            .desired_width(f32::INFINITY)
            .font(egui::TextStyle::Monospace),
    )
    .accessible_name(label)
}

/// A styled multiline textarea wrapping `egui::TextEdit::multiline`.
pub(crate) struct Textarea<'a> {
    text: &'a mut String,
    id: Option<Id>,
    label: Option<&'a str>,
    align: Option<Align2>,
    lock_focus: Option<bool>,
    rows: usize,
    width: f32,
}

impl<'a> Textarea<'a> {
    pub(crate) fn new(text: &'a mut String) -> Self {
        Self {
            text,
            id: None,
            label: None,
            align: None,
            lock_focus: None,
            rows: 3,
            width: f32::INFINITY,
        }
    }

    pub(crate) fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    pub(crate) fn align(mut self, align: Align2) -> Self {
        self.align = Some(align);
        self
    }

    pub(crate) fn lock_focus(mut self, lock_focus: bool) -> Self {
        self.lock_focus = Some(lock_focus);
        self
    }

    pub(crate) fn accessible_name(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub(crate) fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let mut edit = TextEdit::multiline(self.text)
            .desired_rows(self.rows)
            .desired_width(self.width);
        if let Some(id) = self.id {
            edit = edit.id(id);
        }
        if let Some(align) = self.align {
            edit = edit.align(align);
        }
        if let Some(lock_focus) = self.lock_focus {
            edit = edit.lock_focus(lock_focus);
        }
        let response = ui.add(edit);
        if let Some(label) = self.label {
            response.accessible_name(label)
        } else {
            response
        }
    }
}

/// A search input with full available width by default.
pub(crate) struct SearchInput<'a> {
    text: &'a mut String,
    hint: &'a str,
    label: Option<&'a str>,
    width: f32,
}

impl<'a> SearchInput<'a> {
    pub(crate) fn new(text: &'a mut String, hint: &'a str) -> Self {
        Self {
            text,
            hint,
            label: None,
            width: f32::INFINITY,
        }
    }

    pub(crate) fn accessible_name(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        Input::new(self.text)
            .hint(self.hint)
            .accessible_name(self.label.unwrap_or(self.hint))
            .width(self.width)
            .show(ui)
    }
}
