//! Page and section headings, and what an empty page or section shows.

use app_core::{
    ButtonIcon, Choice, HeadingLevel, InputValue, PickerOption, PluginEvent, PluginIcon, ViewKind,
    ViewNode, i18n::Lang,
};
use egui::{Align, Layout, RichText, Sense, Ui, UiBuilder, accesskit::Role, text::LayoutJob, vec2};

use super::{
    Kit,
    menu::{Look, measure_button, purpose, styled_button, styled_button_with_width},
};
use crate::theme::{HAIRLINE, SPACE_4, SPACE_8, SPACE_16};
use crate::{
    common::NodeBounds,
    icons,
    theme::{
        BODY_SIZE, ICON_SMALL, LARGE_TITLE_SIZE, PERIOD_TITLE_SIZE, Palette, SUBHEADING_SIZE,
        SUPPORTING_SIZE, Weight, text as themed_text,
    },
};

/// The icon Noura draws for a plugin's `icon`.
pub(super) fn icon(icon: PluginIcon) -> icons::Icon {
    match icon {
        PluginIcon::Calendar => icons::CALENDAR,
        PluginIcon::Done => icons::DONE,
        PluginIcon::Folder => icons::FOLDER,
        PluginIcon::Note => icons::NOTE,
        PluginIcon::Tasks => icons::TASKS,
        PluginIcon::Person => icons::USER_CIRCLE,
    }
}

/// A page's or a section's title, with its buttons at its end. A page
/// heading is the page header: its 16 px semibold title, as a note's
/// header sets its name, with the detail under it, over a line. Its first
/// button, the page's primary action, sits at the far end. A period
/// heading is a page header too, its title large with the rest of it, the
/// detail, after it in regular weight, as a calendar names its month. A
/// section heading has its icon, its 14 px medium title and its detail
/// beside it.
pub(super) fn heading(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Heading {
        text,
        level,
        detail,
        icon: symbol,
    } = &node.kind
    else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let period = *level == HeadingLevel::Period;
    let page = period || *level == HeadingLevel::Page;
    if page {
        kit.page_heading = true;
        kit.page_period = period;
    }
    let label = match detail {
        Some(detail) if period => format!("{text} {detail}"),
        _ => text.clone(),
    };
    let builder = UiBuilder::new()
        .accessibility_role(Role::Heading)
        .accessibility_label(label);
    ui.bounded_scope(builder, |ui| {
        // A page header's row fits its title and the detail under it, so
        // every page's buttons sit at one height.
        let height = if page { 36.0 } else { 20.0 };
        ui.horizontal(|ui| {
            ui.set_min_height(height);
            ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_inline;
            if let Some(symbol) = symbol.filter(|_| !page) {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ICON_SMALL, ICON_SMALL), Sense::hover());
                icons::paint(
                    ui.painter(),
                    icon(symbol),
                    rect,
                    palette.muted_foreground,
                    false,
                );
            }
            // A heading in a popover is its title, as large as an
            // editable title. Every page header shares LARGE_TITLE_SIZE.
            let (size, weight, color) = if kit.in_popover {
                (SUBHEADING_SIZE, Weight::Semibold, palette.foreground)
            } else if period {
                (PERIOD_TITLE_SIZE, Weight::Semibold, palette.foreground)
            } else if page {
                (LARGE_TITLE_SIZE, Weight::Semibold, palette.foreground)
            } else if kit.side && *level == HeadingLevel::Section {
                (SUPPORTING_SIZE, Weight::Medium, palette.muted_foreground)
            } else {
                (BODY_SIZE, Weight::Medium, palette.foreground)
            };
            let title = themed_text(ui.ctx(), text, size, weight).color(color);
            if *level == HeadingLevel::Page {
                // Measure the title + optional detail so the trailing buttons
                // center vertically against the whole block.
                let title_font = crate::theme::font(ui.ctx(), size, weight);
                let detail_font = egui::FontId::proportional(SUPPORTING_SIZE);
                let block_height = ui.fonts_mut(|fonts| {
                    fonts.row_height(&title_font)
                        + if detail.is_some() {
                            fonts.row_height(&detail_font)
                        } else {
                            0.0
                        }
                });
                let row_height = height.max(block_height);
                ui.set_min_height(row_height);
                // The controls take their room first, from the end, and the
                // title and detail share what is left, cut short with an
                // ellipsis rather than running under the buttons.
                let row = egui::Rect::from_min_size(
                    ui.cursor().min,
                    vec2(ui.available_width(), row_height),
                );
                let mut end = ui.new_child(
                    UiBuilder::new()
                        .max_rect(row)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                let fold = fold(ui, node, row.width() - SPACE_16 - wanted(ui, &title));
                controls(&mut end, node, page, fold, kit);
                let room = (row.width() - end.min_rect().width() - SPACE_16).max(0.0);
                let top_pad = ((row_height - block_height) * 0.5).max(0.0);
                ui.scope(|ui| {
                    ui.set_width(room);
                    ui.set_max_width(room);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add_space(top_pad);
                        ui.add(egui::Label::new(title).truncate());
                        if let Some(detail) = detail {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(detail)
                                        .size(SUPPORTING_SIZE)
                                        .color(palette.muted_foreground),
                                )
                                .truncate(),
                            );
                        }
                    });
                });
                return;
            }
            match detail {
                // A period heading's detail is the rest of its title.
                Some(detail) if period => {
                    let job_of = |ui: &Ui, text: &str| {
                        let mut job = LayoutJob::default();
                        let parts = [
                            themed_text(ui.ctx(), text, size, weight),
                            themed_text(ui.ctx(), format!(" {detail}"), size, Weight::Regular),
                        ];
                        for part in parts {
                            part.color(color).append_to(
                                &mut job,
                                ui.style(),
                                egui::FontSelection::Default,
                                Align::Center,
                            );
                        }
                        job
                    };
                    let full_job = job_of(ui, text);
                    let row_width = ui.available_width();
                    let fold = fold(ui, node, row_width - SPACE_16 - wanted(ui, &full_job));
                    let controls_w = controls_width(ui, node, fold);
                    let room = row_width - controls_w - SPACE_16;
                    let short_job =
                        short_month(crate::common::lang(ui.ctx()), text).map(|s| job_of(ui, &s));
                    let fits_short = short_job.as_ref().is_some_and(|s| wanted(ui, s) <= room);
                    if wanted(ui, &full_job) > room && !fits_short {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = SPACE_8;
                            ui.add(egui::Label::new(full_job).wrap());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                controls(ui, node, page, fold, kit);
                            });
                        });
                        return;
                    }
                    let job = match short_job {
                        Some(short) if wanted(ui, &full_job) > room => short,
                        _ => full_job,
                    };
                    // The buttons take their room first, from the end, and
                    // the title shortens to fit what's left in a narrow
                    // window.
                    let row = egui::Rect::from_min_size(ui.cursor().min, vec2(row_width, height));
                    let mut end = ui.new_child(
                        UiBuilder::new()
                            .max_rect(row)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    controls(&mut end, node, page, fold, kit);
                    let room = row.width() - end.min_rect().width() - SPACE_16;
                    ui.scope(|ui| {
                        ui.set_max_width(room.max(0.0));
                        ui.add(egui::Label::new(job).truncate());
                    });
                    return;
                }
                Some(detail) => {
                    ui.label(title);
                    ui.label(
                        RichText::new(detail)
                            .size(SUPPORTING_SIZE)
                            .color(palette.muted_foreground),
                    );
                }
                None => {
                    ui.label(title);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                controls(ui, node, page, Fold::None, kit);
            });
        });
        if page {
            // The header's line runs the page's whole width. A column's
            // title, as the Inbox's, has none.
            let rect = ui.min_rect();
            let y = rect.bottom() + 12.0;
            let width = ui.max_rect().x_range().expand(24.0);
            if !kit.in_column {
                ui.painter()
                    .hline(width, y, egui::Stroke::new(HAIRLINE, palette.border));
            }
            // What follows starts at the line, as under the legacy header.
            let gap = y - ui.cursor().top();
            ui.add_space(gap.max(0.0));
        }
    });
}

/// `title` with the month it names shortened, as `Dec` for `December`, or
/// none when it names no month or its name is short already.
fn short_month(lang: Lang, title: &str) -> Option<String> {
    (1..=12).find_map(|month| {
        let (name, short) = (lang.month_name(month), lang.short_month_name(month));
        let lower = title.to_lowercase();
        let at = lower.find(&name.to_lowercase())?;
        let whole = title.get(at..at + name.len())?;
        let mut short = short.to_owned();
        if whole.starts_with(char::is_uppercase) {
            let first: String = short.chars().take(1).flat_map(char::to_uppercase).collect();
            short = first + short.chars().skip(1).collect::<String>().as_str();
        }
        (short.len() < name.len()).then(|| title.replacen(whole, &short, 1))
    })
}

/// What a page heading's controls give up so its title stays readable,
/// each step on top of the one before.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fold {
    None,
    /// The other buttons that create something move into the menu of the
    /// button for the rest, or show their plus alone when there is none.
    Buttons,
    /// A row of choices becomes a menu too.
    Choices,
    /// A picker whose option has a color, as a status has, shows its flag
    /// alone too.
    Flags,
    /// The primary action shows its plus alone too.
    Primary,
}

/// The most of a title that a page heading's controls make room for. A
/// longer one is cut short.
const TITLE_ROOM: f32 = 280.0;

/// How much room a page heading's `title` asks its controls to leave.
fn wanted(ui: &Ui, title: &(impl Into<egui::WidgetText> + Clone)) -> f32 {
    title
        .clone()
        .into()
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        )
        .size()
        .x
        .ceil()
        .min(TITLE_ROOM)
}

/// The least the controls of the page heading `node` fold to fit in `room`.
fn fold(ui: &Ui, node: &ViewNode, room: f32) -> Fold {
    [Fold::None, Fold::Buttons, Fold::Choices, Fold::Flags]
        .into_iter()
        .find(|fold| controls_width(ui, node, *fold) <= room)
        .unwrap_or(Fold::Primary)
}

/// How wide [`controls`] draws the controls of the page heading `node`.
fn controls_width(ui: &Ui, node: &ViewNode, fold: Fold) -> f32 {
    let widths: Vec<f32> = node
        .children
        .iter()
        .enumerate()
        .filter_map(|(index, child)| match &child.kind {
            ViewKind::Button { .. } if tucked(node, index, fold) => None,
            ViewKind::Button { label } => Some(super::menu::measure_heading_button(
                ui,
                child,
                label,
                look(true, index, fold),
            )),
            ViewKind::Input {
                label,
                value,
                choices,
            } if super::form::segmented(value, choices) => Some(if fold >= Fold::Choices {
                let (options, chosen) = as_picker(value, choices);
                super::edit::picker_width(ui, label, (&options, chosen), false)
            } else {
                super::form::segments_width(ui, choices)
            }),
            ViewKind::Picker {
                label,
                options,
                chosen,
            } => Some(super::edit::picker_width(
                ui,
                label,
                (options, chosen.as_deref()),
                fold >= Fold::Flags,
            )),
            _ => None,
        })
        .collect();
    let gaps = widths.len().saturating_sub(1) as f32 * SPACE_4;
    widths.iter().sum::<f32>() + gaps
}

/// Whether the page heading `node` keeps its button at `index` in the menu
/// of its More button: one that creates something, but not the primary
/// action. A bare plus there would read as one for what stands beside it.
fn tucked(node: &ViewNode, index: usize, fold: Fold) -> bool {
    fold >= Fold::Buttons
        && index > 0
        && node.children[index].children.is_empty()
        && matches!(
            &node.children[index].kind,
            ViewKind::Button { label }
                if purpose(&node.children[index], label) == ButtonIcon::Create
        )
        && node.children.iter().any(holds_the_rest)
}

/// Whether `node` is a More button with a menu.
fn holds_the_rest(node: &ViewNode) -> bool {
    matches!(&node.kind, ViewKind::Button { label } if purpose(node, label) == ButtonIcon::More)
        && matches!(
            node.children.first().map(|child| &child.kind),
            Some(ViewKind::Menu { .. })
        )
}

/// The More button `more` with the buttons `tucked` away first in its
/// menu.
fn with_tucked(more: &ViewNode, tucked: &[&ViewNode]) -> ViewNode {
    let mut more = more.clone();
    let items = tucked.iter().filter_map(|button| match &button.kind {
        ViewKind::Button { label } => Some(ViewNode {
            id: button.id.clone(),
            kind: ViewKind::MenuItem {
                label: label.clone(),
                enabled: true,
            },
            icon: None,
            children: Vec::new(),
        }),
        _ => None,
    });
    let separator = ViewNode {
        id: format!("{}-tucked", more.id),
        kind: ViewKind::Separator,
        icon: None,
        children: Vec::new(),
    };
    more.children[0]
        .children
        .splice(0..0, items.chain([separator]));
    more
}

/// How a heading's button at `index` looks.
fn look(page: bool, index: usize, fold: Fold) -> Look {
    match (page, index) {
        (true, 0) if fold >= Fold::Primary => Look::PrimaryShort,
        (true, 0) => Look::Primary,
        (true, _) if fold >= Fold::Buttons => Look::GhostShort,
        (true, _) => Look::Ghost,
        (false, _) => Look::Quiet,
    }
}

/// A choice input's options and its chosen one, as a picker takes them.
fn as_picker<'a>(
    value: &'a InputValue,
    choices: &[Choice],
) -> (Vec<PickerOption>, Option<&'a str>) {
    let options = choices
        .iter()
        .map(|choice| PickerOption {
            id: choice.id.clone(),
            label: choice.label.clone(),
            color: None,
        })
        .collect();
    let chosen = match value {
        InputValue::Choice(chosen) => chosen.as_deref(),
        _ => None,
    };
    (options, chosen)
}

/// A heading's buttons and choice inputs, laid out from the end of a
/// right-to-left `ui`.
fn controls(ui: &mut Ui, node: &ViewNode, page: bool, fold: Fold, kit: &mut Kit) {
    ui.spacing_mut().item_spacing.x = SPACE_4;
    // Right to left. A page's first button is its primary action, which
    // goes at the far end, after the filters and the navigation, as macOS
    // and GNOME put it; the others keep their order before it.
    let primary = page
        && matches!(
            node.children.first().map(|child| &child.kind),
            Some(ViewKind::Button { .. })
        );
    let rest = usize::from(primary)..node.children.len();
    let order = primary.then_some(0).into_iter().chain(rest.rev());
    let away: Vec<&ViewNode> = (0..node.children.len())
        .filter(|index| page && tucked(node, *index, fold))
        .map(|index| &node.children[index])
        .collect();
    for index in order {
        let child = &node.children[index];
        match &child.kind {
            ViewKind::Button { .. } if away.iter().any(|button| button.id == child.id) => {}
            ViewKind::Button { label } if !away.is_empty() && holds_the_rest(child) => {
                let more = with_tucked(child, &away);
                let before = kit.events.len();
                let rect = ui
                    .push_id(&child.id, |ui| {
                        styled_button(ui, &more, label, look(page, index, fold), kit);
                    })
                    .response
                    .rect;
                for button in &away {
                    kit.anchor(&button.id, rect, false);
                }
                // The plugin hears the press of the button it drew.
                for event in &mut kit.events[before..] {
                    if let PluginEvent::Chosen(id) = event
                        && away.iter().any(|button| button.id == *id)
                    {
                        *event = PluginEvent::Pressed(std::mem::take(id));
                    }
                }
            }
            ViewKind::Button { label } => {
                let look = look(page, index, fold);
                ui.push_id(&child.id, |ui| {
                    styled_button(ui, child, label, look, kit);
                });
            }
            ViewKind::Input {
                label,
                value,
                choices,
            } if fold >= Fold::Choices && super::form::segmented(value, choices) => {
                let (options, chosen) = as_picker(value, choices);
                ui.push_id(&child.id, |ui| {
                    super::edit::picker(ui, child, label, (&options, chosen), kit);
                });
            }
            ViewKind::Input { .. } => {
                ui.push_id(&child.id, |ui| super::form::input(ui, child, kit));
            }
            ViewKind::Picker {
                label,
                options,
                chosen,
            } => {
                ui.push_id(&child.id, |ui| {
                    let chosen = chosen.as_deref();
                    if fold >= Fold::Flags {
                        super::edit::picker_flag(ui, child, label, (options, chosen), kit);
                    } else {
                        super::edit::picker(ui, child, label, (options, chosen), kit);
                    }
                });
            }
            _ => {}
        }
    }
}

/// How much farther a section's title sits from the rows above it than
/// from its own, so each section reads as one group.
pub(super) const SECTION_GAP: f32 = SPACE_8;

/// Whether `node` is a section's title in a page or a panel.
pub(super) fn is_section(node: &ViewNode, kit: &Kit) -> bool {
    matches!(
        node.kind,
        ViewKind::Heading {
            level: HeadingLevel::Section,
            ..
        }
    ) && !kit.in_popover
}

/// What an empty page or section shows: its title, a line that says what
/// to do, and its buttons, centered. Multiple buttons stack vertically at
/// a uniform width with the first primary and the rest secondary.
pub(super) fn empty(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Empty {
        title,
        detail,
        icon: symbol,
    } = &node.kind
    else {
        return;
    };
    let buttons: Vec<(&ViewNode, &str)> = node
        .children
        .iter()
        .filter_map(|child| match &child.kind {
            ViewKind::Button { label } => Some((child, label.as_str())),
            _ => None,
        })
        .collect();
    // The title names it, so the group adds no name of its own.
    let builder = UiBuilder::new().accessibility_role(Role::Group);
    ui.bounded_scope(builder, |ui| {
        let controls = (!buttons.is_empty()).then_some(|ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = SPACE_8;
            let uniform = (buttons.len() > 1).then(|| {
                let widest = buttons
                    .iter()
                    .enumerate()
                    .map(|(index, (child, label))| {
                        let look = if index == 0 {
                            Look::Primary
                        } else {
                            Look::Secondary
                        };
                        measure_button(ui, child, label, look)
                    })
                    .fold(200.0_f32, f32::max);
                widest.min(ui.available_width().max(0.0))
            });
            for (index, (child, label)) in buttons.iter().enumerate() {
                let look = if index == 0 {
                    Look::Primary
                } else {
                    Look::Secondary
                };
                ui.push_id(&child.id, |ui| {
                    styled_button_with_width(ui, child, label, look, uniform, kit);
                });
            }
        });
        crate::common::empty_state_with(ui, symbol.map(icon), title, detail.as_deref(), controls);
    });
}
