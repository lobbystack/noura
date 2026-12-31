//! Canonical `Role::ComboBox` select trigger, popover menu, and Settings rows.

use egui::{
    Align, Color32, Id, Layout, Rect, RectAlign, Response, ScrollArea, Ui, accesskit::HasPopup,
    accesskit::Role, pos2, vec2,
};

use crate::{
    common,
    icons::{self, Icon},
    kit::{
        button::{Button, Size, Variant},
        popover::{Popover, menu_item},
    },
    theme::{
        BODY_SIZE, ICON_SMALL, ICON_XS, Palette, ROW_HEIGHT, SPACE_0, SPACE_8, SPACE_16, Weight,
        font,
    },
};

/// Visual style of a [`Select`] trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectVariant {
    /// Borderless inline-row trigger (transparent at rest, subtle accent pill on hover/open).
    Ghost,
    /// Standalone bordered form picker beside inputs or buttons.
    Outline,
}

/// One choice in a [`Select`].
#[derive(Debug, Clone)]
pub(crate) struct SelectOption<'a, T> {
    pub(crate) value: T,
    pub(crate) label: &'a str,
    pub(crate) icon: Option<Icon>,
}

impl<'a, T> SelectOption<'a, T> {
    pub(crate) fn new(value: T, label: &'a str) -> Self {
        Self {
            value,
            label,
            icon: None,
        }
    }

    pub(crate) fn icon(mut self, icon: Option<Icon>) -> Self {
        self.icon = icon;
        self
    }
}

/// Canonical dropdown selector rendering `Role::ComboBox` with a Noura popover.
pub(crate) struct Select<'a, T> {
    label: &'a str,
    options: &'a [SelectOption<'a, T>],
    current: &'a T,
    variant: SelectVariant,
    align: RectAlign,
    width: Option<f32>,
    menu_width: Option<f32>,
    enabled: bool,
    id_salt: Option<Id>,
}

impl<'a, T: Clone + PartialEq> Select<'a, T> {
    pub(crate) fn new(label: &'a str, options: &'a [SelectOption<'a, T>], current: &'a T) -> Self {
        Self {
            label,
            options,
            current,
            variant: SelectVariant::Outline,
            align: RectAlign::BOTTOM_START,
            width: None,
            menu_width: None,
            enabled: true,
            id_salt: None,
        }
    }

    pub(crate) fn ghost(mut self) -> Self {
        self.variant = SelectVariant::Ghost;
        self.align = RectAlign::BOTTOM_END;
        self
    }

    pub(crate) fn outline(mut self) -> Self {
        self.variant = SelectVariant::Outline;
        self.align = RectAlign::BOTTOM_START;
        self
    }

    pub(crate) fn align(mut self, align: RectAlign) -> Self {
        self.align = align;
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub(crate) fn menu_width(mut self, width: f32) -> Self {
        self.menu_width = Some(width);
        self
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(crate) fn id(mut self, id: Id) -> Self {
        self.id_salt = Some(id);
        self
    }

    /// Show the select trigger and popover menu; returns the clicked option
    /// (including when re-selecting the active option so callers like Sound can
    /// preview it).
    pub(crate) fn show(self, ui: &mut Ui) -> Option<T> {
        let current_label = self
            .options
            .iter()
            .find(|option| &option.value == self.current)
            .or_else(|| self.options.first())
            .map_or("", |option| option.label);
        let label_font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
        let has_icon = self.options.iter().any(|option| option.icon.is_some());
        let widest = self
            .options
            .iter()
            .map(|option| {
                ui.painter()
                    .layout_no_wrap(
                        option.label.to_owned(),
                        label_font.clone(),
                        Color32::PLACEHOLDER,
                    )
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max);
        let icon_room = if has_icon {
            ICON_SMALL + crate::theme::spacing(ui.ctx()).gap_icon
        } else {
            0.0
        };
        let popup_width = self
            .menu_width
            .unwrap_or_else(|| (widest + icon_room + 44.0).ceil().clamp(180.0, 280.0) + SPACE_8);
        let popup_id = self
            .id_salt
            .unwrap_or_else(|| ui.make_persistent_id(("kit-select-popup", self.label)));
        let open = Popover::is_open(ui.ctx(), popup_id);
        let trigger = ui
            .add_enabled_ui(self.enabled, |ui| {
                let variant = match self.variant {
                    SelectVariant::Ghost => Variant::Ghost,
                    SelectVariant::Outline => Variant::Outline,
                };
                let mut button = Button::new(current_label).variant(variant).size(Size::Sm);
                if open && variant == Variant::Ghost {
                    button = button.fill(Palette::of(ui.ctx()).accent);
                }
                let width = self
                    .width
                    .unwrap_or_else(|| dropdown_width(ui, current_label))
                    .min(ui.available_width());
                let trigger = button.width(width).show(ui);
                let caret = Rect::from_center_size(
                    pos2(trigger.rect.right() - SPACE_16, trigger.rect.center().y),
                    vec2(ICON_XS, ICON_XS),
                );
                icons::paint(
                    ui.painter(),
                    icons::CARET_DOWN,
                    caret,
                    Palette::of(ui.ctx()).muted_foreground,
                    false,
                );
                ui.ctx().accesskit_node_builder(trigger.id, |node| {
                    node.set_role(Role::ComboBox);
                    node.set_label(self.label);
                    node.set_value(current_label);
                    node.set_has_popup(HasPopup::Listbox);
                });
                trigger
            })
            .inner;

        let mut picked = None;
        Popover::menu(&trigger)
            .id(popup_id)
            .width(popup_width)
            .align(self.align)
            .show(|ui| {
                let mut draw_items = |ui: &mut Ui| {
                    for option in self.options {
                        if menu_item(
                            ui,
                            option.icon,
                            option.label,
                            None,
                            &option.value == self.current,
                            self.enabled,
                        )
                        .clicked()
                        {
                            picked = Some(option.value.clone());
                            ui.close();
                        }
                    }
                };
                if self.options.len() > 8 {
                    ScrollArea::vertical()
                        .max_height(300.0)
                        .show(ui, draw_items);
                } else {
                    draw_items(ui);
                }
            });
        picked
    }
}

/// How wide [`dropdown_open`] or [`dropdown_outlined`] draws `choice`, so a
/// row can leave it room.
pub(crate) fn dropdown_width(ui: &Ui, choice: &str) -> f32 {
    Button::new(choice).size(Size::Sm).measure(ui) + SPACE_16
}

fn dropdown_with_variant(
    ui: &mut Ui,
    choice: &str,
    label: &str,
    variant: Variant,
    open: bool,
) -> Response {
    let palette = Palette::of(ui.ctx());
    let mut button = Button::new(choice).variant(variant).size(Size::Sm);
    if open && variant == Variant::Ghost {
        button = button.fill(palette.accent);
    }
    let width = dropdown_width(ui, choice).min(ui.available_width());
    let trigger = button.width(width).show(ui);
    let caret = Rect::from_center_size(
        pos2(trigger.rect.right() - SPACE_16, trigger.rect.center().y),
        vec2(ICON_XS, ICON_XS),
    );
    icons::paint(
        ui.painter(),
        icons::CARET_DOWN,
        caret,
        palette.muted_foreground,
        false,
    );
    ui.ctx().accesskit_node_builder(trigger.id, |node| {
        node.set_role(Role::ComboBox);
        node.set_label(label);
        node.set_value(choice);
        node.set_has_popup(HasPopup::Listbox);
    });
    trigger
}

/// Borderless ghost `Role::ComboBox` trigger for inline rows.
pub(crate) fn dropdown_open(ui: &mut Ui, choice: &str, label: &str, open: bool) -> Response {
    dropdown_with_variant(ui, choice, label, Variant::Ghost, open)
}

/// Outlined `Role::ComboBox` trigger for standalone form pickers.
pub(crate) fn dropdown_outlined(ui: &mut Ui, choice: &str, label: &str) -> Response {
    dropdown_with_variant(ui, choice, label, Variant::Outline, false)
}

/// A single-line Settings row with `label` on the left and a right-aligned
/// borderless ghost [`Select`] showing the active option.
pub(crate) fn setting_select<T: Clone + PartialEq>(
    ui: &mut Ui,
    label: &str,
    options: &[(T, &str, Option<Icon>)],
    current: &T,
) -> Option<T> {
    let mapped: Vec<SelectOption<'_, T>> = options
        .iter()
        .map(|(value, text, icon)| SelectOption::new(value.clone(), text).icon(*icon))
        .collect();
    let popup_id = ui.make_persistent_id(("setting-dropdown-popup", label));
    let mut picked = None;
    common::centered_row(ui, ROW_HEIGHT, |ui| {
        super::row_label(ui, label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            picked = Select::new(label, &mapped, current)
                .ghost()
                .id(popup_id)
                .show(ui);
        });
    });
    picked
}

/// A single-line Settings row with `label` on the left and a right-aligned
/// borderless ghost value button ending in a right chevron that opens a dialog.
pub(crate) fn chevron_row(ui: &mut Ui, label: &str, value: &str) -> Response {
    common::centered_row(ui, ROW_HEIGHT, |ui| {
        super::row_label(ui, label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let button = Button::new(value).variant(Variant::Ghost).size(Size::Sm);
            let width = dropdown_width(ui, value).min(ui.available_width());
            let response = button.width(width).show(ui);
            let caret = Rect::from_center_size(
                pos2(response.rect.right() - SPACE_16, response.rect.center().y),
                vec2(ICON_XS, ICON_XS),
            );
            icons::paint(
                ui.painter(),
                icons::CARET_RIGHT,
                caret,
                Palette::of(ui.ctx()).muted_foreground,
                false,
            );
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_role(Role::Button);
                node.set_label(label);
                node.set_value(value);
                node.set_has_popup(HasPopup::Dialog);
            });
            response
        })
        .inner
    })
}
