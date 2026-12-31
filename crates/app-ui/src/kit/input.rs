//! Single-line inputs, multiline textareas, search inputs, and labeled fields.

use egui::{Response, Stroke, TextEdit, Ui, accesskit::Invalid};

use crate::theme::{HAIRLINE, Palette, SPACE_4};

/// A styled single-line text input wrapping `egui::TextEdit::singleline`.
pub(crate) struct Input<'a> {
    text: &'a mut String,
    hint: Option<&'a str>,
    label: Option<&'a str>,
    password: bool,
    width: Option<f32>,
    char_limit: Option<usize>,
    enabled: bool,
    invalid: bool,
    id_salt: Option<&'a str>,
}

impl<'a> Input<'a> {
    pub(crate) fn new(text: &'a mut String) -> Self {
        Self {
            text,
            hint: None,
            label: None,
            password: false,
            width: None,
            char_limit: None,
            enabled: true,
            invalid: false,
            id_salt: None,
        }
    }

    pub(crate) fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    pub(crate) fn accessible_name(mut self, label: &'a str) -> Self {
        self.label = Some(label);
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

    pub(crate) fn char_limit(mut self, limit: usize) -> Self {
        self.char_limit = Some(limit);
        self
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(crate) fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub(crate) fn id_salt(mut self, salt: &'a str) -> Self {
        self.id_salt = Some(salt);
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let mut edit = TextEdit::singleline(self.text).password(self.password);
        if let Some(hint) = self.hint {
            edit = edit.hint_text(hint);
        }
        if let Some(width) = self.width {
            edit = edit.desired_width(width);
        }
        if let Some(limit) = self.char_limit {
            edit = edit.char_limit(limit);
        }
        if let Some(id) = self.id_salt {
            edit = edit.id_salt(id);
        }
        let invalid = self.invalid;
        let palette = Palette::of(ui.ctx());
        let response = ui
            .scope(|ui| {
                if invalid {
                    let widgets = &mut ui.visuals_mut().widgets;
                    widgets.inactive.bg_stroke = Stroke::new(HAIRLINE, palette.destructive);
                    widgets.hovered.bg_stroke = Stroke::new(HAIRLINE, palette.destructive);
                    widgets.active.bg_stroke = Stroke::new(HAIRLINE, palette.destructive);
                }
                ui.add_enabled(self.enabled, edit)
            })
            .inner;
        let response = if let Some(label) = self.label {
            response.accessible_name(label)
        } else {
            response
        };
        if invalid {
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_invalid(Invalid::True);
            });
        }
        response
    }
}

/// A styled multiline textarea wrapping `egui::TextEdit::multiline`.
pub(crate) struct Textarea<'a> {
    text: &'a mut String,
    hint: Option<&'a str>,
    label: Option<&'a str>,
    rows: usize,
    width: f32,
    enabled: bool,
    invalid: bool,
}

impl<'a> Textarea<'a> {
    pub(crate) fn new(text: &'a mut String) -> Self {
        Self {
            text,
            hint: None,
            label: None,
            rows: 3,
            width: f32::INFINITY,
            enabled: true,
            invalid: false,
        }
    }

    pub(crate) fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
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

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(crate) fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let mut edit = TextEdit::multiline(self.text)
            .desired_rows(self.rows)
            .desired_width(self.width);
        if let Some(hint) = self.hint {
            edit = edit.hint_text(hint);
        }
        let invalid = self.invalid;
        let palette = Palette::of(ui.ctx());
        let response = ui
            .scope(|ui| {
                if invalid {
                    let widgets = &mut ui.visuals_mut().widgets;
                    widgets.inactive.bg_stroke = Stroke::new(HAIRLINE, palette.destructive);
                    widgets.hovered.bg_stroke = Stroke::new(HAIRLINE, palette.destructive);
                    widgets.active.bg_stroke = Stroke::new(HAIRLINE, palette.destructive);
                }
                ui.add_enabled(self.enabled, edit)
            })
            .inner;
        let response = if let Some(label) = self.label {
            response.accessible_name(label)
        } else {
            response
        };
        if invalid {
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_invalid(Invalid::True);
            });
        }
        response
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

/// A labeled form field composing [`super::RowLabel`], control slot, optional
/// description, and optional inline error alert.
pub(crate) struct Field<'a> {
    label: &'a str,
    description: Option<&'a str>,
    error: Option<&'a str>,
}

impl<'a> Field<'a> {
    pub(crate) fn new(label: &'a str) -> Self {
        Self {
            label,
            description: None,
            error: None,
        }
    }

    pub(crate) fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    pub(crate) fn error(mut self, error: Option<&'a str>) -> Self {
        self.error = error;
        self
    }

    pub(crate) fn show<R>(self, ui: &mut Ui, add_control: impl FnOnce(&mut Ui, bool) -> R) -> R {
        let invalid = self.error.is_some();
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = SPACE_4;
            super::row_label(ui, self.label);
            let result = add_control(ui, invalid);
            if let Some(description) = self.description {
                super::description(ui, description);
            }
            if let Some(error) = self.error {
                super::alert(ui, error);
            }
            result
        })
        .inner
    }
}
