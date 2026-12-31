//! Popover menu container, rows, labels, and separators.

use egui::{
    Color32, CornerRadius, Frame, Id, Rect, RectAlign, Response, RichText, Sense, Stroke, Ui,
    UiBuilder, WidgetInfo, accesskit::Role, pos2, vec2,
};

use crate::{
    common,
    icons::{self, Icon},
    kit::button::{Button, Size, Variant},
    theme::{
        BODY_SIZE, HAIRLINE, ICON, ICON_SMALL, MENU_ROW, Palette, ROW_HEIGHT, SPACE_0, SPACE_4,
        SPACE_6, SPACE_8, SUPPORTING_SIZE, Weight, control_radius, control_sm_radius, font,
        popover_frame, radius,
    },
};

/// A menu's frame: Noura's popover container with 4 px around its items.
pub(crate) fn menu_frame(ctx: &egui::Context) -> Frame {
    popover_frame(ctx)
}

/// Anchored popover menu using Noura's popover surface and spacing.
pub(crate) struct Popover<'a> {
    trigger: &'a Response,
    id: Option<Id>,
    width: Option<f32>,
    align: RectAlign,
}

impl<'a> Popover<'a> {
    pub(crate) fn menu(trigger: &'a Response) -> Self {
        Self {
            trigger,
            id: None,
            width: None,
            align: RectAlign::BOTTOM_END,
        }
    }

    pub(crate) fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub(crate) fn align(mut self, align: RectAlign) -> Self {
        self.align = align;
        self
    }

    pub(crate) fn is_open(ctx: &egui::Context, id: Id) -> bool {
        egui::Popup::is_id_open(ctx, id)
    }

    pub(crate) fn is_trigger_open(trigger: &Response) -> bool {
        egui::Popup::is_id_open(&trigger.ctx, egui::Popup::default_response_id(trigger))
    }

    pub(crate) fn show<R>(self, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let mut popup = egui::Popup::menu(self.trigger)
            .frame(menu_frame(&self.trigger.ctx))
            .align(self.align)
            .gap(SPACE_4);
        if let Some(id) = self.id {
            popup = popup.id(id);
        }
        if let Some(width) = self.width {
            popup = popup.width(width);
        }
        let inner_width = self.width.map(|width| (width - SPACE_8).max(120.0));
        popup
            .show(|ui| {
                if let Some(inner_width) = inner_width {
                    ui.set_width(inner_width);
                }
                ui.spacing_mut().item_spacing.y = SPACE_0;
                add(ui)
            })
            .map(|res| res.inner)
    }
}

/// What a menu item shows before its text.
pub(crate) enum Leading<'a> {
    None,
    Icon(Icon),
    /// A workspace's square.
    Mark(&'a app_core::WorkspaceMark),
}

/// An icon-only button at a menu row's trailing end.
pub(crate) struct MenuAction<'a> {
    pub(crate) icon: Icon,
    pub(crate) label: &'a str,
    pub(crate) enabled: bool,
    /// The button stays filled while its menu is open.
    pub(crate) active: bool,
}

/// Builder for a single menu item row.
pub(crate) struct MenuItem<'a> {
    leading: Leading<'a>,
    text: &'a str,
    detail: Option<&'a str>,
    checked: bool,
    enabled: bool,
    destructive: bool,
}

impl<'a> MenuItem<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            leading: Leading::None,
            text,
            detail: None,
            checked: false,
            enabled: true,
            destructive: false,
        }
    }

    pub(crate) fn icon(mut self, icon: Option<Icon>) -> Self {
        self.leading = icon.map_or(Leading::None, Leading::Icon);
        self
    }

    pub(crate) fn detail(mut self, detail: Option<&'a str>) -> Self {
        self.detail = detail;
        self
    }

    pub(crate) fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(crate) fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        menu_row(
            ui,
            self.leading,
            self.text,
            self.detail,
            self.checked,
            self.enabled,
            self.destructive,
            None,
        )
        .0
    }
}

/// One item of a menu: optional icon, text with optional second line, and a
/// check when `checked`.
pub(crate) fn menu_item(
    ui: &mut Ui,
    icon: Option<Icon>,
    text: &str,
    detail: Option<&str>,
    checked: bool,
    enabled: bool,
) -> Response {
    MenuItem::new(text)
        .icon(icon)
        .detail(detail)
        .checked(checked)
        .enabled(enabled)
        .show(ui)
}

/// [`menu_item`] with a workspace's square or an icon before its text.
pub(crate) fn menu_item_with(
    ui: &mut Ui,
    leading: Leading<'_>,
    text: &str,
    detail: Option<&str>,
    checked: bool,
    enabled: bool,
) -> Response {
    menu_row(ui, leading, text, detail, checked, enabled, false, None).0
}

/// A menu item for a destructive action, drawn in the destructive color.
pub(crate) fn destructive_menu_item(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    MenuItem::new(text).enabled(enabled).destructive().show(ui)
}

/// [`menu_item_with`] with an icon-only button at its trailing end.
pub(crate) fn menu_item_with_action(
    ui: &mut Ui,
    leading: Leading<'_>,
    text: &str,
    detail: Option<&str>,
    enabled: bool,
    action: MenuAction<'_>,
) -> (Response, Response) {
    let (row, action) = menu_row(
        ui,
        leading,
        text,
        detail,
        false,
        enabled,
        false,
        Some(action),
    );
    (row, action.expect("the row drew its action"))
}

#[allow(clippy::too_many_arguments)]
fn menu_row(
    ui: &mut Ui,
    leading: Leading<'_>,
    text: &str,
    detail: Option<&str>,
    checked: bool,
    enabled: bool,
    destructive: bool,
    action: Option<MenuAction<'_>>,
) -> (Response, Option<Response>) {
    let palette = Palette::of(ui.ctx());
    let roles = crate::theme::spacing(ui.ctx());
    let icon_room = ICON_SMALL + roles.gap_icon;
    let has_leading = !matches!(leading, Leading::None);
    let enabled = enabled && ui.is_enabled();
    let width = ui.available_width();
    let title_font = font(
        ui.ctx(),
        BODY_SIZE,
        if detail.is_some() {
            Weight::Medium
        } else {
            Weight::Regular
        },
    );
    let text_width = match action {
        Some(_) => {
            let trail = ICON_SMALL + ROW_HEIGHT / 2.0 + roles.gap_inline;
            width - roles.inset_row - if has_leading { icon_room } else { SPACE_0 } - trail
        }
        None => width - 16.0 - if has_leading { icon_room } else { 0.0 } - 24.0,
    };
    let title = egui::WidgetText::from(RichText::new(text).font(title_font)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        text_width,
        egui::TextStyle::Body,
    );
    let description = detail;
    let detail = detail.map(|detail| {
        egui::WidgetText::from(RichText::new(detail).size(SUPPORTING_SIZE)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            text_width,
            egui::TextStyle::Small,
        )
    });
    let height = match &detail {
        Some(detail) => 12.0 + title.size().y + 2.0 + detail.size().y,
        None => MENU_ROW,
    };
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::MenuItem, enabled, text));
    if let Some(detail) = description {
        ui.ctx().accesskit_node_builder(response.id, |builder| {
            builder.set_description(detail);
        });
    }
    if checked {
        ui.ctx()
            .accesskit_node_builder(response.id, |builder| builder.set_selected(true));
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if enabled {
            if response.is_pointer_button_down_on() {
                painter.rect_filled(
                    rect,
                    control_radius(),
                    common::mix(palette.accent, palette.foreground, 0.05),
                );
            } else if response.hovered() || response.has_focus() {
                painter.rect_filled(rect, control_radius(), palette.accent);
            }
        }
        let fade = |color: Color32| {
            if enabled {
                color
            } else {
                color.gamma_multiply(0.5)
            }
        };
        let mut x = rect.left() + roles.inset_row;
        let square = Rect::from_min_size(
            pos2(
                x,
                rect.top()
                    + (if detail.is_some() {
                        8.0
                    } else {
                        height / 2.0 - 8.0
                    }),
            ),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        match leading {
            Leading::None => {}
            Leading::Icon(icon) => {
                icons::paint(painter, icon, square, fade(palette.muted_foreground), false);
            }
            Leading::Mark(mark) => paint_mark(painter, square, mark),
        }
        if has_leading {
            x += icon_room;
        }
        let title_ink = if destructive {
            palette.destructive
        } else {
            palette.foreground
        };
        match detail {
            Some(detail) => {
                let y = rect.top() + 6.0;
                let below = y + title.size().y + 2.0;
                painter.galley(pos2(x, y), title, fade(title_ink));
                painter.galley(pos2(x, below), detail, fade(palette.muted_foreground));
            }
            None => {
                let y = rect.center().y - title.size().y / 2.0;
                painter.galley(pos2(x, y), title, fade(title_ink));
            }
        }
        if checked {
            let square = Rect::from_center_size(
                pos2(rect.right() - 16.0, rect.center().y),
                vec2(ICON_SMALL, ICON_SMALL),
            );
            icons::paint(painter, icons::CHECK, square, palette.foreground, false);
        }
    }
    let action = action.map(|action| {
        let slot = Rect::from_center_size(
            pos2(rect.right() - ICON_SMALL, rect.center().y),
            vec2(ROW_HEIGHT, ROW_HEIGHT),
        );
        let mut slot_ui = ui.new_child(
            UiBuilder::new()
                .id_salt(("menu-action", action.label))
                .max_rect(slot),
        );
        let mut button = Button::icon_only(action.icon, action.label)
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .enabled(action.enabled);
        if action.active {
            let fill = if ui.visuals().dark_mode {
                palette.muted.gamma_multiply(0.5)
            } else {
                palette.muted
            };
            button = button.fill(fill);
        }
        button.show(&mut slot_ui)
    });
    (response, action)
}

/// Paint a workspace's square in `rect`.
pub(crate) fn paint_mark(painter: &egui::Painter, rect: Rect, mark: &app_core::WorkspaceMark) {
    let ctx = painter.ctx();
    let palette = Palette::of(ctx);
    let corner: CornerRadius = if rect.width() >= ICON {
        control_sm_radius()
    } else {
        radius(0.4)
    };
    painter.rect(
        rect,
        corner,
        palette.muted,
        Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
    let size = (rect.height() * 0.55).round();
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        &mark.initial,
        font(ctx, size, Weight::Semibold),
        palette.foreground,
    );
}

/// A label over a menu's items, in the muted color.
pub(crate) fn menu_label(ui: &mut Ui, text: &str) {
    let palette = Palette::of(ui.ctx());
    // kit-ok: menu section label horizontal inset
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 24.0;
        ui.add_space(SPACE_8);
        ui.label(
            RichText::new(text)
                .size(SUPPORTING_SIZE)
                .color(palette.muted_foreground),
        );
    });
}

/// A line between a menu's groups, edge to edge.
pub(crate) struct MenuSeparator;

impl MenuSeparator {
    pub(crate) fn show(self, ui: &mut Ui) {
        menu_separator(ui);
    }
}

/// A line between a menu's groups, edge to edge.
pub(crate) fn menu_separator(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    ui.add_space(SPACE_4);
    let rect = ui.max_rect().expand2(vec2(SPACE_4, SPACE_0));
    let y = ui.cursor().top();
    ui.painter()
        .hline(rect.x_range(), y, Stroke::new(HAIRLINE, palette.border));
    ui.add_space(SPACE_6); // half-step: a menu separator's space under its line
}
