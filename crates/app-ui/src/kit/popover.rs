//! Popover menu container, rows, labels, and separators.

use egui::{
    Color32, CornerRadius, Frame, Id, Layout, PopupKind, Pos2, Rect, RectAlign, Response, RichText,
    Sense, Stroke, Ui, UiBuilder, WidgetInfo, accesskit::Role, pos2, vec2,
};

use crate::{
    common,
    icons::{self, Icon},
    kit::button::{Button, Size, Variant},
    theme::{
        BODY_SIZE, HAIRLINE, ICON, ICON_SMALL, MENU_ROW, Palette, ROW_HEIGHT, SPACE_0, SPACE_4,
        SPACE_6, SPACE_8, SPACE_12, SUPPORTING_SIZE, Weight, control_radius, control_sm_radius,
        font, popover_frame, radius,
    },
};

/// A menu's frame: Noura's popover container with 4 px around its items.
pub(crate) fn menu_frame(ctx: &egui::Context) -> Frame {
    popover_frame(ctx)
}

enum PopoverKind {
    Menu,
    ContextMenu,
    FromResponse,
    AtAnchor {
        id: Id,
        ctx: egui::Context,
        anchor: Rect,
        layer_id: egui::LayerId,
    },
    Tooltip,
}

/// Anchored popover menu using Noura's popover surface and spacing.
pub(crate) struct Popover<'a> {
    trigger: Option<&'a Response>,
    source: PopoverKind,
    id: Option<Id>,
    width: Option<f32>,
    min_width: Option<f32>,
    align: Option<RectAlign>,
    align_alternatives: Option<&'a [RectAlign]>,
    gap: Option<f32>,
    close_behavior: Option<egui::PopupCloseBehavior>,
    kind: Option<PopupKind>,
    layout: Option<Layout>,
    style: Option<fn(&mut egui::Style)>,
    at_position: Option<Pos2>,
    open_bool: Option<&'a mut bool>,
    open: Option<bool>,
    accessible_name: Option<String>,
}

impl<'a> Popover<'a> {
    pub(crate) fn menu(trigger: &'a Response) -> Self {
        Self {
            trigger: Some(trigger),
            source: PopoverKind::Menu,
            id: None,
            width: None,
            min_width: None,
            align: Some(RectAlign::BOTTOM_END),
            align_alternatives: None,
            gap: Some(SPACE_4),
            close_behavior: None,
            kind: None,
            layout: None,
            style: None,
            at_position: None,
            open_bool: None,
            open: None,
            accessible_name: None,
        }
    }

    pub(crate) fn context_menu(trigger: &'a Response) -> Self {
        Self {
            trigger: Some(trigger),
            source: PopoverKind::ContextMenu,
            id: None,
            width: None,
            min_width: None,
            align: None,
            align_alternatives: None,
            gap: None,
            close_behavior: None,
            kind: None,
            layout: None,
            style: None,
            at_position: None,
            open_bool: None,
            open: None,
            accessible_name: None,
        }
    }

    pub(crate) fn from_response(trigger: &'a Response) -> Self {
        Self {
            trigger: Some(trigger),
            source: PopoverKind::FromResponse,
            id: None,
            width: None,
            min_width: None,
            align: None,
            align_alternatives: None,
            gap: None,
            close_behavior: None,
            kind: None,
            layout: None,
            style: None,
            at_position: None,
            open_bool: None,
            open: None,
            accessible_name: None,
        }
    }

    pub(crate) fn at_anchor(
        id: Id,
        ctx: egui::Context,
        anchor: Rect,
        layer_id: egui::LayerId,
    ) -> Self {
        Self {
            trigger: None,
            source: PopoverKind::AtAnchor {
                id,
                ctx,
                anchor,
                layer_id,
            },
            id: None,
            width: None,
            min_width: None,
            align: None,
            align_alternatives: None,
            gap: None,
            close_behavior: None,
            kind: None,
            layout: None,
            style: None,
            at_position: None,
            open_bool: None,
            open: None,
            accessible_name: None,
        }
    }

    pub(crate) fn tooltip(trigger: &'a Response) -> Self {
        Self {
            trigger: Some(trigger),
            source: PopoverKind::Tooltip,
            id: None,
            width: None,
            min_width: None,
            align: None,
            align_alternatives: None,
            gap: None,
            close_behavior: None,
            kind: Some(PopupKind::Tooltip),
            layout: None,
            style: None,
            at_position: None,
            open_bool: None,
            open: None,
            accessible_name: None,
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

    pub(crate) fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = Some(min_width);
        self
    }

    pub(crate) fn align(mut self, align: RectAlign) -> Self {
        self.align = Some(align);
        self
    }

    pub(crate) fn align_alternatives(mut self, alternatives: &'a [RectAlign]) -> Self {
        self.align_alternatives = Some(alternatives);
        self
    }

    pub(crate) fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }

    pub(crate) fn close_behavior(mut self, behavior: egui::PopupCloseBehavior) -> Self {
        self.close_behavior = Some(behavior);
        self
    }

    pub(crate) fn kind(mut self, kind: PopupKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub(crate) fn layout(mut self, layout: Layout) -> Self {
        self.layout = Some(layout);
        self
    }

    pub(crate) fn style(mut self, style: fn(&mut egui::Style)) -> Self {
        self.style = Some(style);
        self
    }

    pub(crate) fn at_position(mut self, pos: Pos2) -> Self {
        self.at_position = Some(pos);
        self
    }

    pub(crate) fn open_bool(mut self, open: &'a mut bool) -> Self {
        self.open_bool = Some(open);
        self
    }

    pub(crate) fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub(crate) fn accessible_name(mut self, name: impl Into<String>) -> Self {
        self.accessible_name = Some(name.into());
        self
    }

    pub(crate) fn default_response_id(trigger: &Response) -> Id {
        egui::Popup::default_response_id(trigger)
    }

    pub(crate) fn is_open(ctx: &egui::Context, id: Id) -> bool {
        egui::Popup::is_id_open(ctx, id)
    }

    pub(crate) fn is_trigger_open(trigger: &Response) -> bool {
        egui::Popup::is_id_open(&trigger.ctx, egui::Popup::default_response_id(trigger))
    }

    pub(crate) fn close_id(ctx: &egui::Context, id: Id) {
        egui::Popup::close_id(ctx, id);
    }

    pub(crate) fn show<R>(self, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        self.show_response(add).map(|res| res.inner)
    }

    pub(crate) fn show_response<R>(
        self,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> Option<egui::InnerResponse<R>> {
        let is_tooltip = matches!(self.source, PopoverKind::Tooltip);
        let mut popup = match self.source {
            PopoverKind::Menu => {
                let trigger = self.trigger.expect("menu popover requires a trigger");
                egui::Popup::menu(trigger).frame(menu_frame(&trigger.ctx))
            }
            PopoverKind::ContextMenu => {
                let trigger = self
                    .trigger
                    .expect("context menu popover requires a trigger");
                egui::Popup::context_menu(trigger).frame(menu_frame(&trigger.ctx))
            }
            PopoverKind::FromResponse => {
                let trigger = self.trigger.expect("response popover requires a trigger");
                egui::Popup::from_response(trigger).frame(menu_frame(&trigger.ctx))
            }
            PopoverKind::AtAnchor {
                id,
                ctx,
                anchor,
                layer_id,
            } => {
                let frame = menu_frame(&ctx);
                egui::Popup::new(id, ctx, anchor, layer_id).frame(frame)
            }
            PopoverKind::Tooltip => {
                let trigger = self.trigger.expect("tooltip popover requires a trigger");
                egui::Popup::from_response(trigger)
            }
        };
        if let Some(align) = self.align {
            popup = popup.align(align);
        }
        if let Some(alternatives) = self.align_alternatives {
            popup = popup.align_alternatives(alternatives);
        }
        if let Some(gap) = self.gap {
            popup = popup.gap(gap);
        }
        if let Some(behavior) = self.close_behavior {
            popup = popup.close_behavior(behavior);
        }
        if let Some(kind) = self.kind {
            popup = popup.kind(kind);
        }
        if let Some(layout) = self.layout {
            popup = popup.layout(layout);
        }
        if let Some(style) = self.style {
            popup = popup.style(style);
        }
        if let Some(pos) = self.at_position {
            popup = popup.at_position(pos);
        }
        if let Some(open) = self.open_bool {
            popup = popup.open_bool(open);
        } else if let Some(open) = self.open {
            popup = popup.open(open);
        }
        if let Some(name) = self.accessible_name {
            popup = popup.accessible_name(name);
        }
        if let Some(id) = self.id {
            popup = popup.id(id);
        }
        if let Some(width) = self.width {
            popup = popup.width(width);
        }
        let inner_width = self.width.map(|width| (width - SPACE_8).max(120.0));
        let min_width = self.min_width;
        popup.show(|ui| {
            if !is_tooltip {
                if let Some(inner_width) = inner_width {
                    ui.set_width(inner_width);
                } else if let Some(min_width) = min_width {
                    ui.set_min_width(min_width);
                }
                ui.spacing_mut().item_spacing.y = SPACE_0;
            }
            add(ui)
        })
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
    shortcut: Option<&'a str>,
    checked: bool,
    enabled: bool,
    destructive: bool,
    role: Role,
}

impl<'a> MenuItem<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            leading: Leading::None,
            text,
            detail: None,
            shortcut: None,
            checked: false,
            enabled: true,
            destructive: false,
            role: Role::MenuItem,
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

    pub(crate) fn shortcut(mut self, shortcut: Option<&'a str>) -> Self {
        self.shortcut = shortcut;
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

    pub(crate) fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Estimated natural width for a row including padding, optional icon,
    /// label, and optional shortcut text.
    pub(crate) fn measure(&self, ui: &Ui) -> f32 {
        let roles = crate::theme::spacing(ui.ctx());
        let has_leading = !matches!(self.leading, Leading::None);
        let icon_room = if has_leading {
            ICON_SMALL + roles.gap_icon
        } else {
            SPACE_0
        };
        let title_font = font(
            ui.ctx(),
            BODY_SIZE,
            if self.detail.is_some() {
                Weight::Medium
            } else {
                Weight::Regular
            },
        );
        let title_w = ui
            .painter()
            .layout_no_wrap(self.text.to_owned(), title_font, Color32::PLACEHOLDER)
            .size()
            .x;
        let trail = if let Some(shortcut) = self.shortcut {
            SPACE_12
                + ui.painter()
                    .layout_no_wrap(
                        shortcut.to_owned(),
                        font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular),
                        Color32::PLACEHOLDER,
                    )
                    .size()
                    .x
        } else if self.checked {
            24.0
        } else {
            SPACE_0
        };
        roles.inset_row + icon_room + title_w + trail + roles.inset_row + SPACE_8
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        menu_row(
            ui,
            self.leading,
            self.text,
            self.detail,
            self.shortcut,
            self.checked,
            self.enabled,
            self.destructive,
            self.role,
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
    menu_row(
        ui,
        leading,
        text,
        detail,
        None,
        checked,
        enabled,
        false,
        Role::MenuItem,
        None,
    )
    .0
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
        None,
        false,
        enabled,
        false,
        Role::MenuItem,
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
    shortcut: Option<&str>,
    checked: bool,
    enabled: bool,
    destructive: bool,
    role: Role,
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
    let shortcut_galley = shortcut.map(|keys| {
        ui.painter().layout_no_wrap(
            keys.to_owned(),
            font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular),
            palette.muted_foreground,
        )
    });
    let text_width = match (&action, &shortcut_galley) {
        (Some(_), _) => {
            let trail = ICON_SMALL + ROW_HEIGHT / 2.0 + roles.gap_inline;
            width - roles.inset_row - if has_leading { icon_room } else { SPACE_0 } - trail
        }
        (None, Some(keys)) => {
            width
                - roles.inset_row * 2.0
                - if has_leading { icon_room } else { SPACE_0 }
                - keys.size().x
                - SPACE_12
        }
        (None, None) => width - 16.0 - if has_leading { icon_room } else { 0.0 } - 24.0,
    };
    let title = egui::WidgetText::from(RichText::new(text).font(title_font)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        text_width.max(0.0),
        egui::TextStyle::Body,
    );
    let description = detail;
    let detail = detail.map(|detail| {
        egui::WidgetText::from(RichText::new(detail).size(SUPPORTING_SIZE)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            text_width.max(0.0),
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
    response.widget_info(|| WidgetInfo::labeled(role, enabled, text));
    if let Some(detail) = description {
        ui.ctx().accesskit_node_builder(response.id, |builder| {
            builder.set_description(detail);
        });
    }
    if let Some(keys) = shortcut {
        let keys = keys.to_owned();
        ui.ctx().accesskit_node_builder(response.id, |builder| {
            builder.set_keyboard_shortcut(keys);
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
        if let Some(keys) = shortcut_galley {
            let at = pos2(
                rect.right() - roles.inset_row - keys.size().x,
                rect.center().y - keys.size().y / 2.0,
            );
            painter.galley(at, keys, fade(palette.muted_foreground));
        } else if checked {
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
