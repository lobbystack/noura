//! Floating toast card primitive matching Noura's corner notice style.

use egui::{
    InnerResponse, RichText, Ui, UiBuilder,
    accesskit::{Live, Role},
};

use crate::{
    common::NodeBounds,
    theme::{BODY_SIZE, Palette, SPACE_4, SUPPORTING_SIZE, Weight, font, toast_frame},
};

/// Visual tone for a [`ToastCard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToastTone {
    Default,
    Destructive,
}

/// A floating corner notice card with title, optional message, and trailing
/// or bottom actions.
pub(crate) struct ToastCard<'a> {
    title: &'a str,
    message: Option<&'a str>,
    tone: ToastTone,
    role: Role,
    live: Live,
}

impl<'a> ToastCard<'a> {
    pub(crate) fn new(title: &'a str) -> Self {
        Self {
            title,
            message: None,
            tone: ToastTone::Default,
            role: Role::Status,
            live: Live::Polite,
        }
    }

    pub(crate) fn message(mut self, message: &'a str) -> Self {
        self.message = (!message.is_empty()).then_some(message);
        self
    }

    pub(crate) fn tone(mut self, tone: ToastTone) -> Self {
        self.tone = tone;
        if tone == ToastTone::Destructive {
            self.role = Role::Alert;
            self.live = Live::Assertive;
        }
        self
    }

    pub(crate) fn show<R>(
        self,
        ui: &mut Ui,
        add_actions: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        let palette = Palette::of(ui.ctx());
        let message_color = match self.tone {
            ToastTone::Default => palette.muted_foreground,
            ToastTone::Destructive => palette.destructive,
        };
        let builder = UiBuilder::new()
            .accessibility_role(self.role)
            .accessibility_label(self.title);
        ui.bounded_scope(builder, |ui| {
            ui.ctx().accesskit_node_builder(ui.scope_id(), |node| {
                node.set_live(self.live);
            });
            toast_frame(ui.ctx())
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = SPACE_4;
                    ui.label(
                        RichText::new(self.title)
                            .font(font(ui.ctx(), BODY_SIZE, Weight::Medium))
                            .color(palette.foreground),
                    );
                    if let Some(message) = self.message {
                        ui.add(
                            egui::Label::new(
                                RichText::new(message)
                                    .size(SUPPORTING_SIZE)
                                    .color(message_color),
                            )
                            .wrap(),
                        );
                    }
                    add_actions(ui)
                })
                .inner
        })
    }
}
