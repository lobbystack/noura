//! Modal dialogs, headers, footers, and the Settings sheet container.

use editor_egui::node_bounds::set_bounds;
use egui::{Align2, Color32, Frame, Id, Rect, Response, Ui, UiBuilder, Vec2, accesskit::Role};

use crate::{
    common::NodeBounds,
    kit::button::Button,
    theme::{
        SPACE_0, SPACE_4, SPACE_8, SPACE_24, SPACE_48, TITLE_SIZE, Weight, font, margin,
        modal_frame,
    },
    toasts,
};

/// The dim behind a dialog.
pub(crate) const BACKDROP: Color32 = Color32::from_black_alpha(77);

/// Standard dialog width presets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DialogSize {
    /// 380 px confirmation dialogs.
    Sm,
    /// 440 px standard dialogs and forms.
    Default,
    /// 480 px rich option dialogs.
    Lg,
    /// Large Settings sheet (`1040 x 740`, inset 24 px from window edges).
    Sheet,
    /// Explicit width for special layouts.
    Custom(f32),
    /// Let the dialog contents control their own width dynamically.
    Auto,
}

impl DialogSize {
    pub(crate) fn width(self, ctx: &egui::Context) -> f32 {
        let max = match self {
            Self::Sm => 380.0,
            Self::Default => 440.0,
            Self::Lg => 480.0,
            Self::Sheet => 1040.0,
            Self::Custom(width) => width,
            Self::Auto => 440.0,
        };
        let min = match self {
            Self::Sheet => 320.0,
            Self::Lg => 300.0,
            _ => max.min(300.0),
        };
        max.min(ctx.content_rect().width() - SPACE_48).max(min)
    }

    pub(crate) fn sheet_size(ctx: &egui::Context) -> Vec2 {
        let width = Self::Sheet.width(ctx);
        let available_h = toasts::height_for_dialog(ctx, width);
        let height = 740.0_f32.min(available_h - SPACE_48).max(240.0);
        egui::vec2(width, height)
    }
}

/// A dialog's frame: Noura's modal container with 24 px inner padding.
pub(crate) fn dialog_frame(ctx: &egui::Context) -> Frame {
    modal_frame(ctx).inner_margin(margin(SPACE_24))
}

/// Whether a click on `modal`'s backdrop or Escape asked it to close.
pub(crate) fn clicked_outside<T>(modal: &egui::ModalResponse<T>) -> bool {
    modal.backdrop_response.clicked() || modal.response.should_close()
}

/// A centered dialog with standard backdrop and modal frame.
pub(crate) struct Dialog<'a> {
    id: Id,
    label: Option<&'a str>,
    role: Role,
    size: DialogSize,
    frame: Option<Frame>,
    anchor: Option<(Align2, Vec2)>,
    keep_escape: bool,
}

impl<'a> Dialog<'a> {
    pub(crate) fn new(id: Id) -> Self {
        Self {
            id,
            label: None,
            role: Role::Dialog,
            size: DialogSize::Default,
            frame: None,
            anchor: None,
            keep_escape: false,
        }
    }

    pub(crate) fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub(crate) fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    pub(crate) fn size(mut self, size: DialogSize) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn frame(mut self, frame: Frame) -> Self {
        self.frame = Some(frame);
        self
    }

    pub(crate) fn anchor(mut self, align: Align2, offset: Vec2) -> Self {
        self.anchor = Some((align, offset));
        self
    }

    /// Prevent Escape from also closing a parent sheet (e.g. Settings).
    pub(crate) fn keep_escape(mut self) -> Self {
        self.keep_escape = true;
        self
    }

    pub(crate) fn show<R>(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> egui::ModalResponse<R> {
        let frame = self.frame.unwrap_or_else(|| {
            if self.size == DialogSize::Sheet {
                modal_frame(ctx)
            } else {
                dialog_frame(ctx)
            }
        });
        let mut modal = BoundedModal::new(self.id, frame, BACKDROP);
        if let Some((align, offset)) = self.anchor {
            modal = modal.anchor(align, offset);
        }
        let modal = modal.show(ctx, |ui| {
            let mut builder = UiBuilder::new().accessibility_role(self.role);
            if let Some(label) = self.label {
                builder = builder.accessibility_label(label);
            }
            ui.bounded_scope(builder, |ui| {
                if !matches!(self.size, DialogSize::Sheet | DialogSize::Auto) {
                    ui.set_width(self.size.width(ui.ctx()));
                }
                add(ui)
            })
            .inner
        });
        if self.keep_escape {
            crate::escape::keep(ctx, modal.response.layer_id);
        }
        modal
    }
}

/// A dialog's header: title and optional description.
pub(crate) struct DialogHeader<'a> {
    title: &'a str,
    description: Option<&'a str>,
}

impl<'a> DialogHeader<'a> {
    pub(crate) fn new(title: &'a str) -> Self {
        Self {
            title,
            description: None,
        }
    }

    pub(crate) fn description(mut self, text: &'a str) -> Self {
        self.description = Some(text);
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) {
        dialog_title(ui, self.title);
        if let Some(text) = self.description {
            ui.add_space(SPACE_4);
            super::description(ui, text);
        }
    }
}

/// A dialog's title: 16 px semibold.
pub(crate) fn dialog_title(ui: &mut Ui, text: &str) -> Response {
    ui.label(egui::RichText::new(text).font(font(ui.ctx(), TITLE_SIZE, Weight::Semibold)))
}

/// Dialog footer: 24 px below content, right-aligned buttons 8 px apart.
pub(crate) struct DialogFooter;

impl DialogFooter {
    pub(crate) fn show(ui: &mut Ui, buttons: Vec<Button<'_>>) -> Vec<Response> {
        dialog_footer(ui, buttons)
    }
}

/// Dialog footer helper matching the existing left-to-right keyboard order.
pub(crate) fn dialog_footer(ui: &mut Ui, buttons: Vec<Button<'_>>) -> Vec<Response> {
    ui.add_space((SPACE_24 - ui.spacing().item_spacing.y).max(SPACE_0));
    // kit-ok: dialog footer right-aligned button bar
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let widths: f32 = buttons.iter().map(|button| button.measure(ui)).sum();
        let gaps = SPACE_8 * buttons.len().saturating_sub(1) as f32;
        ui.add_space((ui.available_width() - widths - gaps - SPACE_8).max(SPACE_0));
        buttons.into_iter().map(|button| button.show(ui)).collect()
    })
    .inner
}

/// Centered dialog in the standard modal frame.
pub(crate) fn dialog(ctx: &egui::Context, id: Id) -> BoundedModal {
    BoundedModal::new(id, dialog_frame(ctx), BACKDROP)
}

/// An egui modal that keeps the ID it was made with, so its AccessKit node
/// gets the frame's bounds on screen without the backdrop.
pub(crate) struct BoundedModal {
    modal: egui::Modal,
    id: Id,
    frame: Frame,
    centered: bool,
}

impl BoundedModal {
    /// A modal with `id`, drawn in `frame` and centered over `backdrop`.
    pub(crate) fn new(id: Id, frame: Frame, backdrop: Color32) -> Self {
        let modal = egui::Modal::new(id).frame(frame).backdrop_color(backdrop);
        Self {
            modal,
            id,
            frame,
            centered: true,
        }
    }

    /// Place the modal at `offset` from `align` rather than centered.
    pub(crate) fn anchor(self, align: Align2, offset: Vec2) -> Self {
        let area = egui::Modal::default_area(self.id).anchor(align, offset);
        Self {
            modal: self.modal.area(area),
            centered: false,
            ..self
        }
    }

    /// Show the modal, bounding its AccessKit node and clearing corner toasts.
    pub(crate) fn show<R>(
        mut self,
        ctx: &egui::Context,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::ModalResponse<R> {
        let window = ctx.content_rect();
        if self.centered
            && let Some(last) = ctx.memory(|memory| memory.area_rect(self.id))
        {
            let middle = Rect::from_center_size(window.center(), last.size());
            let offset = toasts::clear_of_cards(ctx, middle).min - middle.min;
            self = self.anchor(Align2::CENTER_CENTER, offset);
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "the one call that bounds the modal's node"
        )]
        let shown = self.modal.show(ctx, |ui| {
            let inner = add_contents(ui);
            (inner, ui.min_rect())
        });
        let (inner, content) = shown.inner;
        let drawn = self.frame.widget_rect(content);
        set_bounds(ctx, self.id, drawn);
        if drawn.size() != window.size() {
            toasts::dialog_drew(ctx, drawn);
        }
        egui::ModalResponse {
            response: shown.response,
            backdrop_response: shown.backdrop_response,
            inner,
            is_top_modal: shown.is_top_modal,
            any_popup_open: shown.any_popup_open,
        }
    }
}
