//! Settings > Speech: a search and two filters over one table of models,
//! On this computer then For your languages, each row with its mark, name,
//! grades, speed, size and delete. A plugin's page starts with the keys of
//! its shortcuts ([`shortcut_rows`]). `app-core` sorts, filters and grades
//! the rows; this file only draws them.

use app_core::i18n::Lang;
use app_core::{
    App, DictationSound, FirstSpeechModel, Platform, SPEECH_LANGUAGES, ShortcutStatus,
    SpeechModelFilter, SpeechModelRow, SpeechModelSection, SpeechModelsPage, SpeechShortcut,
    speech_language_name,
};
use egui::{
    Align, Color32, Event, Frame, Key, Layout, Modifiers, RichText, Sense, Stroke, TextEdit, Ui,
    UiBuilder, WidgetInfo, accesskit::Role, vec2,
};

use crate::theme::{
    HAIRLINE, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24, control_sm_radius, margin_xy, pill,
};
use crate::{
    ai::alert,
    common::{self, Btn, NodeBounds, Size, Variant, field_label, focus_ring, muted, section_card},
    icons::{self, Icon},
    plugins::status_badge,
    theme::{BODY_SIZE, ICON_SMALL, Palette, SUPPORTING_SIZE, Weight, font},
};

/// What the Speech section remembers between frames.
#[derive(Default)]
pub(crate) struct SpeechSettingsView {
    /// Why the last change didn't go in.
    problem: Option<String>,
    /// Why the last keys recorded for a shortcut didn't go in, by
    /// `<plugin>/<shortcut>`.
    shortcut_problem: Option<(String, String)>,
    /// The search and the filters over the models.
    filter: SpeechModelFilter,
    /// The models page last built, with the speech version, filter and
    /// language it was built for.
    page: Option<ModelsPage>,
    /// The installed model the delete confirmation names, by ID and name.
    confirm_delete: Option<(String, String)>,
}

/// A built models page and what it was built for.
struct ModelsPage {
    version: u64,
    filter: SpeechModelFilter,
    language: Option<String>,
    page: SpeechModelsPage,
    /// The model to download first, while this computer has none.
    first: Option<FirstSpeechModel>,
}

impl ModelsPage {
    fn downloading(&self) -> bool {
        self.page
            .sections
            .iter()
            .flat_map(|(_, rows)| rows)
            .any(|row| row.downloading.is_some())
            || self
                .first
                .as_ref()
                .is_some_and(|first| first.downloading.is_some())
    }
}

/// The models page for `filter`, built again only when the speech
/// version, the filter or the language changed, or while a download
/// moves on, which changes no version.
fn models_page(app: &App, cached: Option<ModelsPage>, filter: &SpeechModelFilter) -> ModelsPage {
    let version = app.speech_version();
    let language = app.speech_language();
    match cached {
        Some(page)
            if page.version == version
                && page.filter == *filter
                && page.language == language
                && !page.downloading() =>
        {
            page
        }
        _ => ModelsPage {
            version,
            filter: filter.clone(),
            language,
            page: app.speech_models(filter),
            first: app.first_speech_model(),
        },
    }
}

const ROW_HEIGHT: f32 = 56.0;
const MARK: f32 = 28.0;
const GRADE: f32 = 30.0;
const SPEED: f32 = 40.0;
const SIZE: f32 = 64.0;
const ACTION: f32 = 28.0;
const GAP: f32 = SPACE_8;
/// From each end of the table to its first and its last column.
const EDGE: f32 = SPACE_4;
/// The least room a model's name needs beside every column.
const NAME: f32 = 200.0;

/// The widths of the columns that hold words, which their titles can
/// outgrow in another language.
#[derive(Debug, Clone, Copy)]
struct Columns {
    /// `None` in a table too narrow for it and the names.
    speed: Option<f32>,
    size: f32,
}

impl Columns {
    /// The columns of a table `width` wide with `grades` languages.
    fn new(ui: &Ui, lang: Lang, width: f32, grades: usize) -> Self {
        let wide = |text: &str, least: f32| {
            let font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
            let title = ui
                .painter()
                .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
            title.size().x.ceil().max(least)
        };
        let all = Self {
            speed: Some(wide(speed_title(lang), SPEED)),
            size: wide(size_title(lang), SIZE),
        };
        if all.name(width, grades) >= NAME {
            return all;
        }
        Self { speed: None, ..all }
    }

    /// Whether the table is too narrow to show everything.
    fn narrow(self) -> bool {
        self.speed.is_none()
    }

    /// The room for a model's name in a table `width` wide.
    fn name(self, width: f32, grades: usize) -> f32 {
        (width - EDGE - MARK - 2.0 * GAP - self.after_name(grades)).max(0.0)
    }

    /// The room the columns after a model's name take, with `grades`
    /// languages, to the table's end.
    fn after_name(self, grades: usize) -> f32 {
        let speed = self.speed.map_or(0.0, |speed| speed + GAP);
        grades as f32 * (GRADE + GAP) + speed + self.size + GAP + ACTION + EDGE
    }
}

fn speed_title(lang: Lang) -> &'static str {
    lang.pick("Speed", "Vitesse", "Velocidad")
}

fn size_title(lang: Lang) -> &'static str {
    lang.pick("Size", "Taille", "Tamaño")
}

fn size(bytes: u64, lang: Lang) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 1000.0 {
        app_core::format_in!(lang, "{:.1} GB", "{:.1} Go", "{:.1} GB", mb / 1000.0)
    } else {
        app_core::format_in!(lang, "{mb:.0} MB", "{mb:.0} Mo", "{mb:.0} MB")
    }
}

/// How a screen reader names `bars` of speed out of four.
fn speed_name(bars: u8, lang: Lang) -> &'static str {
    match bars {
        0 => lang.pick("Very slow", "Très lent", "Muy lento"),
        1 => lang.pick("Slow", "Lent", "Lento"),
        2 => lang.pick("Moderate", "Modéré", "Moderado"),
        3 => lang.pick("Fast", "Rapide", "Rápido"),
        _ => lang.pick("Very fast", "Très rapide", "Muy rápido"),
    }
}

enum Action {
    Select(String),
    Download(String),
    Cancel(String),
    Delete { id: String, name: String },
}

/// A box of `size` that reads as `role` named `label` with `value`, or
/// as just `value` when `label` is `None`.
fn read_as(
    ui: &mut Ui,
    size: egui::Vec2,
    role: Role,
    label: Option<&str>,
    value: String,
) -> egui::Response {
    let (_, response) = ui.allocate_exact_size(size, Sense::hover());
    // It says where the box is; the rest is set below.
    response.widget_info(|| WidgetInfo::new(role));
    let label = label.map(str::to_owned);
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(role);
        if let Some(label) = label {
            node.set_label(label);
        }
        node.set_value(value);
    });
    response
}

/// A grade chip: filled for an A, toned for a B, outlined below.
fn grade_chip(ui: &mut Ui, language: &str, grade: Option<&str>, lang: Lang) {
    let palette = Palette::of(ui.ctx());
    let name = lang.message(speech_language_name(language));
    let read = match grade {
        Some(grade) => format!("{name} {grade}"),
        None => match lang {
            Lang::En => format!("No {name}"),
            Lang::Fr => format!("Sans {name}"),
            Lang::Es => format!("Sin {name}"),
        },
    };
    let response = read_as(ui, vec2(GRADE, 22.0), Role::Label, None, read);
    if !ui.is_rect_visible(response.rect) {
        return;
    }
    let painter = ui.painter();
    let rect = response.rect;
    let (fill, stroke, text) = match grade {
        Some("A") => (palette.primary, None, palette.primary_foreground),
        Some("B") => (palette.muted, Some(palette.border), palette.foreground),
        Some(_) => (
            Color32::TRANSPARENT,
            Some(palette.border),
            palette.muted_foreground,
        ),
        None => (Color32::TRANSPARENT, None, palette.muted_foreground),
    };
    painter.rect(
        rect,
        control_sm_radius(),
        fill,
        stroke.map_or(Stroke::NONE, |color| Stroke::new(HAIRLINE, color)),
        egui::StrokeKind::Inside,
    );
    let galley = painter.layout_no_wrap(
        grade.unwrap_or("–").to_owned(),
        font(ui.ctx(), BODY_SIZE, Weight::Medium),
        text,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, text);
}

/// Four bars, filled up to the model's speed.
fn speed_meter(ui: &mut Ui, speed: Option<u8>, width: f32, lang: Lang) {
    let palette = Palette::of(ui.ctx());
    let value = speed.map_or(
        lang.pick("Not measured", "Non mesurée", "Sin medir"),
        |bars| speed_name(bars, lang),
    );
    let response = read_as(
        ui,
        vec2(width, 22.0),
        Role::Meter,
        Some(speed_title(lang)),
        value.to_owned(),
    );
    if !ui.is_rect_visible(response.rect) {
        return;
    }
    let painter = ui.painter();
    let bottom = response.rect.center().y + 7.0;
    let left = response.rect.center().x - (4.0 * 4.0 + 3.0 * 2.0) / 2.0;
    for (index, height) in [5.0, 8.0, 11.0, 14.0].into_iter().enumerate() {
        let x = left + index as f32 * 6.0;
        let bar =
            egui::Rect::from_min_max(egui::pos2(x, bottom - height), egui::pos2(x + 4.0, bottom));
        let color = if speed.is_some_and(|speed| (index as u8) < speed) {
            palette.muted_foreground
        } else {
            palette.border
        };
        painter.rect_filled(bar, 1.0, color);
    }
}

/// A small icon that reads as `label`, with `label` on hover.
fn tag(ui: &mut Ui, icon: Icon, label: &str) {
    let palette = Palette::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ICON_SMALL, ICON_SMALL), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, label));
    icons::paint(ui.painter(), icon, rect, palette.muted_foreground, false);
    response.on_hover_text(label);
}

/// The radio of a downloaded model, checked for the one in use.
fn radio(ui: &mut Ui, row: &SpeechModelRow) -> bool {
    let palette = Palette::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(MARK, MARK), Sense::click());
    let selected = row.selected;
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, &row.name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let pressed = response.is_pointer_button_down_on();
        let circle = egui::Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
        let circle = if pressed { circle.shrink(0.5) } else { circle };
        if selected {
            let fill = if pressed {
                palette.primary.gamma_multiply(0.78)
            } else {
                palette.primary
            };
            painter.circle_filled(circle.center(), circle.width() / 2.0, fill);
            let check = circle.shrink(4.0);
            icons::paint(
                painter,
                icons::CHECK,
                check,
                palette.primary_foreground,
                false,
            );
        } else {
            let color = if pressed {
                palette.foreground
            } else if response.hovered() {
                palette.muted_foreground
            } else {
                palette.input
            };
            painter.circle_stroke(
                circle.center(),
                (circle.width() - 1.0) / 2.0,
                Stroke::new(1.5, color),
            );
        }
        if response.has_focus() {
            focus_ring(painter, circle, pill(), &palette);
        }
    }
    response.clicked() && !selected
}

/// One model's row.
fn model_row(
    ui: &mut Ui,
    row: &SpeechModelRow,
    languages: &[String],
    lang: Lang,
    action: &mut Option<Action>,
) {
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(&row.name)
        .sense(if row.downloaded {
            Sense::click()
        } else {
            Sense::hover()
        });
    let background = ui.painter().add(egui::Shape::Noop);
    let response = ui
        .bounded_scope(builder, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ROW_HEIGHT);
            ui.spacing_mut().item_spacing.x = GAP;
            let columns = Columns::new(ui, lang, ui.available_width(), languages.len());
            let room = columns.name(ui.available_width(), languages.len());
            // A narrow table says it under the name, which needs the line.
            let badge = row.recommended && !columns.narrow();
            ui.horizontal_centered(|ui| {
                ui.add_space(EDGE);
                match (row.downloaded, row.downloading) {
                    (_, Some(_)) => {
                        let (mark, _) = ui.allocate_exact_size(vec2(MARK, MARK), Sense::hover());
                        let place = egui::Rect::from_center_size(
                            mark.center(),
                            vec2(ICON_SMALL, ICON_SMALL),
                        );
                        ui.new_child(UiBuilder::new().max_rect(place))
                            .add(egui::Spinner::new().size(ICON_SMALL));
                    }
                    (true, None) => {
                        if radio(ui, row) {
                            *action = Some(Action::Select(row.id.clone()));
                        }
                    }
                    (false, None) => {
                        let name = &row.name;
                        let label = match lang {
                            Lang::En => format!("Download {name}"),
                            Lang::Fr => format!("Télécharger {name}"),
                            Lang::Es => format!("Descargar {name}"),
                        };
                        if Btn::icon_only(icons::DOWNLOAD, &label)
                            .size(Size::Sm)
                            .show(ui)
                            .on_hover_text(lang.pick("Download", "Télécharger", "Descargar"))
                            .clicked()
                        {
                            *action = Some(Action::Download(row.id.clone()));
                        }
                    }
                }
                ui.allocate_ui_with_layout(
                    vec2(room, ROW_HEIGHT),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        common::row_text(ui, room, |ui| {
                            ui.spacing_mut().item_spacing.y =
                                crate::theme::spacing(ui.ctx()).gap_tight;
                            ui.spacing_mut().interact_size.y = 18.0;
                            ui.horizontal(|ui| {
                                let gap = crate::theme::spacing(ui.ctx()).gap_icon;
                                ui.spacing_mut().item_spacing.x = gap;
                                let mut extras = 0.0;
                                let recommended_label =
                                    lang.pick("Recommended", "Recommandé", "Recomendado");
                                if badge {
                                    let badge_text = ui.painter().layout_no_wrap(
                                        recommended_label.to_owned(),
                                        font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
                                        palette.brand,
                                    );
                                    extras += badge_text.size().x + SPACE_16 + gap;
                                }
                                if row.streaming {
                                    extras += ICON_SMALL + gap;
                                }
                                if row.translation {
                                    extras += ICON_SMALL + gap;
                                }
                                let name_max = (ui.available_width() - extras).max(0.0);
                                let name =
                                    egui::WidgetText::from(RichText::new(&row.name).font(font(
                                        ui.ctx(),
                                        BODY_SIZE,
                                        Weight::Medium,
                                    )))
                                    .into_galley(
                                        ui,
                                        Some(egui::TextWrapMode::Truncate),
                                        name_max,
                                        egui::TextStyle::Body,
                                    );
                                ui.label(name);
                                if badge {
                                    status_badge(ui, recommended_label, true);
                                }
                                if row.streaming {
                                    tag(
                                        ui,
                                        icons::BROADCAST,
                                        lang.pick(
                                            "Live preview",
                                            "Aperçu en direct",
                                            "Vista en directo",
                                        ),
                                    );
                                }
                                if row.translation {
                                    tag(
                                        ui,
                                        icons::TRANSLATE,
                                        lang.pick("Translates", "Traduit", "Traduce"),
                                    );
                                }
                            });
                            let (line, color) = match (row.downloading, &row.problem) {
                                (Some(progress), _) => (
                                    progress_line(progress, row.size, lang),
                                    palette.muted_foreground,
                                ),
                                (None, Some(problem)) => {
                                    (lang.message(problem).into_owned(), palette.destructive)
                                }
                                (None, None) if row.recommended && !badge => (
                                    lang.pick("Recommended", "Recommandé", "Recomendado")
                                        .to_owned(),
                                    palette.brand,
                                ),
                                (None, None) => (
                                    lang.message(&row.description).into_owned(),
                                    palette.muted_foreground,
                                ),
                            };
                            if !line.is_empty() {
                                let label = ui.add(
                                    egui::Label::new(
                                        RichText::new(&line).size(SUPPORTING_SIZE).color(color),
                                    )
                                    .truncate(),
                                );
                                if row.problem.is_some() && row.downloading.is_none() {
                                    ui.ctx().accesskit_node_builder(label.id, |node| {
                                        node.set_role(Role::Alert);
                                    });
                                }
                            }
                            if let Some(progress) = row.downloading {
                                progress_bar(ui, progress);
                            }
                        });
                    },
                );
                for (language, grade) in languages.iter().zip(&row.grades) {
                    grade_chip(ui, language, *grade, lang);
                }
                if let Some(width) = columns.speed {
                    speed_meter(ui, row.speed, width, lang);
                }
                let size_text = size(row.size, lang);
                ui.allocate_ui_with_layout(
                    vec2(columns.size, ROW_HEIGHT),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.set_width(columns.size);
                        muted(ui, &size_text);
                    },
                );
                ui.allocate_ui(vec2(ACTION, ACTION), |ui| {
                    match (row.downloaded, row.downloading) {
                        (_, Some(_)) => {
                            let name = &row.name;
                            let label = match lang {
                                Lang::En => format!("Cancel {name}"),
                                Lang::Fr => format!("Annuler {name}"),
                                Lang::Es => format!("Cancelar {name}"),
                            };
                            if Btn::icon_only(icons::CLOSE, &label)
                                .size(Size::Sm)
                                .show(ui)
                                .on_hover_text(lang.pick("Cancel", "Annuler", "Cancelar"))
                                .clicked()
                            {
                                *action = Some(Action::Cancel(row.id.clone()));
                            }
                        }
                        (true, None) => {
                            let name = &row.name;
                            let label = match lang {
                                Lang::En => format!("Delete {name}"),
                                Lang::Fr => format!("Supprimer {name}"),
                                Lang::Es => format!("Eliminar {name}"),
                            };
                            if Btn::icon_only(icons::TRASH, &label)
                                .size(Size::Sm)
                                .show(ui)
                                .on_hover_text(lang.pick("Delete", "Supprimer", "Eliminar"))
                                .clicked()
                            {
                                *action = Some(Action::Delete {
                                    id: row.id.clone(),
                                    name: row.name.clone(),
                                });
                            }
                        }
                        (false, None) => {
                            ui.allocate_exact_size(vec2(ACTION, ACTION), Sense::hover());
                        }
                    }
                });
            });
        })
        .response;
    if row.downloaded && !row.selected && response.clicked() && action.is_none() {
        *action = Some(Action::Select(row.id.clone()));
    }
    let fill = if row.selected {
        palette.brand_soft
    } else if row.downloaded && response.is_pointer_button_down_on() {
        common::mix(palette.control_hover, palette.foreground, 0.04)
    } else if row.downloaded && response.hovered() {
        palette.control_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().set(
        background,
        egui::Shape::rect_filled(response.rect, control_sm_radius(), fill),
    );
    if row.downloaded && response.has_focus() {
        focus_ring(ui.painter(), response.rect, control_sm_radius(), &palette);
    }
}

/// A section's name, with the column titles across from it on the first.
/// Each title sits over its column as the values do: in the middle over
/// the grades and the speed, at the end over the sizes.
fn section_head(ui: &mut Ui, title: &str, languages: Option<&[String]>, lang: Lang) {
    let palette = Palette::of(ui.ctx());
    let head = |text: &str| {
        RichText::new(text)
            .size(SUPPORTING_SIZE)
            .color(palette.muted_foreground)
    };
    let row = ui
        .horizontal(|ui| {
            ui.set_height(28.0);
            ui.set_width(ui.available_width());
            ui.add_space(EDGE + MARK + GAP);
            ui.label(head(title));
        })
        .response
        .rect;
    let Some(languages) = languages else {
        return;
    };
    let columns = Columns::new(ui, lang, row.width(), languages.len());
    let mut titles: Vec<(String, f32, Align, Option<String>)> = languages
        .iter()
        .map(|code| {
            let name = crate::common::message(ui.ctx(), speech_language_name(code)).into_owned();
            (code.to_uppercase(), GRADE, Align::Center, Some(name))
        })
        .collect();
    if let Some(width) = columns.speed {
        titles.push((speed_title(lang).to_owned(), width, Align::Center, None));
    }
    titles.push((size_title(lang).to_owned(), columns.size, Align::Max, None));
    let mut left = row.right() - columns.after_name(languages.len());
    for (text, width, align, hover) in titles {
        let column =
            egui::Rect::from_min_size(egui::pos2(left, row.top()), vec2(width, row.height()));
        left += width + GAP;
        let galley = egui::WidgetText::from(head(&text)).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Small,
        );
        let place =
            egui::Align2([align, Align::Center]).align_size_within_rect(galley.size(), column);
        let mut place = ui.new_child(UiBuilder::new().max_rect(place));
        let title = place.label(galley);
        if let Some(name) = hover {
            title.on_hover_text(name);
        }
    }
}

/// The search field and the two filters.
fn search_bar(ui: &mut Ui, filter: &mut SpeechModelFilter, lang: Lang) {
    Frame::new()
        .inner_margin(margin_xy(SPACE_12, SPACE_8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(28.0);
                ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_inline;
                let options = [
                    (
                        0usize,
                        lang.pick("Live preview", "Aperçu en direct", "Vista en directo"),
                        Some(icons::BROADCAST),
                    ),
                    (
                        1usize,
                        lang.pick("Translates", "Traduit", "Traduce"),
                        Some(icons::TRANSLATE),
                    ),
                ];
                let filters = common::segmented_toggles_width(ui, &options);
                let search =
                    (ui.available_width() - filters - ui.spacing().item_spacing.x).max(80.0);
                let hint = lang.pick("Search models", "Rechercher des modèles", "Buscar modelos");
                ui.add(
                    TextEdit::singleline(&mut filter.search)
                        .hint_text(hint)
                        .desired_width(search),
                )
                .accessible_name(hint);
                let mut states = [filter.live_preview, filter.translates];
                if common::segmented_toggles(ui, &options, &mut states) {
                    filter.live_preview = states[0];
                    filter.translates = states[1];
                }
            });
        });
}

/// The title and, when `show_language` holds, the language the grades are for.
fn title_row(
    ui: &mut Ui,
    app: &mut App,
    show_language: bool,
) -> Option<Result<(), app_core::AppError>> {
    let lang = app.lang();
    if !show_language {
        ui.horizontal(|ui| {
            common::settings_heading(ui, lang.pick("Models", "Modèles", "Modelos"));
        });
        return None;
    }
    let language = app.speech_languages().swap_remove(0);
    let mut chosen = None;
    ui.horizontal(|ui| {
        common::settings_heading(ui, lang.pick("Models", "Modèles", "Modelos"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let current = lang.message(speech_language_name(&language));
            let trigger =
                common::dropdown_outlined(ui, &current, lang.pick("Language", "Langue", "Idioma"));
            egui::Popup::menu(&trigger)
                .frame(common::menu_frame(ui.ctx()))
                .align(egui::RectAlign::BOTTOM_END)
                .gap(SPACE_4)
                .width(180.0)
                .show(|ui| {
                    ui.set_width(172.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    egui::ScrollArea::vertical()
                        .max_height(300.0)
                        .show(ui, |ui| {
                            for (code, name) in SPEECH_LANGUAGES {
                                let on = code == language;
                                let name = lang.message(name);
                                if common::menu_item(ui, None, &name, None, on, true).clicked() {
                                    chosen = Some(code);
                                    ui.close();
                                }
                            }
                        });
                });
        });
    });
    chosen.map(|code| app.set_speech_language(Some(code)))
}

/// How much of a download arrived, as its size counts it.
fn progress_line((received, total): (u64, u64), bytes: u64, lang: Lang) -> String {
    let percent = (received * 100).checked_div(total).unwrap_or(0);
    let of = size(bytes, lang);
    match lang {
        Lang::En => format!("Downloading {percent}% of {of}"),
        Lang::Fr => format!("Téléchargement {percent} % sur {of}"),
        Lang::Es => format!("Descargando {percent} % de {of}"),
    }
}

/// A bar filled as far as a download came.
fn progress_bar(ui: &mut Ui, (received, total): (u64, u64)) {
    let palette = Palette::of(ui.ctx());
    let share = received as f32 / total.max(1) as f32;
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::hover());
    ui.painter().rect_filled(bar, 1.5, palette.border);
    let done = egui::Rect::from_min_size(
        bar.min,
        vec2(bar.width() * share.clamp(0.0, 1.0), bar.height()),
    );
    ui.painter().rect_filled(done, 1.5, palette.primary);
}

/// The first thing on the page of a plugin that uses speech while this
/// computer has no model: the recommended one with its size, Download, and
/// the progress in their place. It goes once a model is here.
pub(crate) fn first_model(ui: &mut Ui, app: &mut App, view: &mut SpeechSettingsView) {
    let lang = app.lang();
    let built = models_page(app, view.page.take(), &view.filter);
    let first = built.first.clone();
    view.page = Some(built);
    let Some(first) = first else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let mut changed = None;
    let title = lang.pick(
        "Download a speech model",
        "Téléchargez un modèle vocal",
        "Descarga un modelo de voz",
    );
    let top = ui.cursor().min;
    crate::settings::card_group(ui, title, |ui| {
        let downloading = first.downloading;
        let button = if downloading.is_some() {
            Btn::new(lang.pick("Cancel", "Annuler", "Cancelar"))
        } else if first.problem.is_some() {
            Btn::new(lang.pick("Try again", "Réessayer", "Reintentar")).variant(Variant::Default)
        } else {
            Btn::new(lang.pick("Download", "Télécharger", "Descargar")).variant(Variant::Default)
        };
        let end = button.measure(ui);
        let pressed = crate::plugins::text_and_control(
            ui,
            end,
            |ui| {
                ui.label(RichText::new(&first.name).font(font(
                    ui.ctx(),
                    BODY_SIZE,
                    Weight::Medium,
                )));
                let line = match downloading {
                    Some(progress) => progress_line(progress, first.size, lang),
                    None => {
                        let mut parts: Vec<String> = first
                            .languages
                            .iter()
                            .map(|code| lang.message(speech_language_name(code)).into_owned())
                            .collect();
                        parts.push(size(first.size, lang));
                        parts.join(" · ")
                    }
                };
                ui.label(RichText::new(line).color(palette.muted_foreground));
            },
            |ui| button.show(ui).clicked(),
        );
        if let Some(progress) = downloading {
            progress_bar(ui, progress);
        } else if let Some(problem) = view.problem.as_ref().or(first.problem.as_ref()) {
            alert(ui, problem);
        }
        if pressed && downloading.is_some() {
            app.cancel_speech_download(&first.id);
            changed = Some(Ok(()));
        } else if pressed {
            changed = Some(app.download_speech_model(&first.id));
        }
    });
    if app.take_to_speech_models() {
        let step = egui::Rect::from_min_max(
            top,
            egui::pos2(ui.max_rect().right(), ui.min_rect().bottom()),
        );
        ui.scroll_to_rect(step, None);
    }
    if let Some(changed) = changed {
        view.problem = changed.err().map(|error| error.message);
        // The change shows now, and a download's progress from the next
        // frame on.
        view.page = None;
        ui.ctx().request_repaint();
    }
}

/// The speech models: in use, on this computer and to download.
pub(crate) fn settings(ui: &mut Ui, app: &mut App, view: &mut SpeechSettingsView) {
    models_settings(ui, app, view, true);
}

/// The speech models section, optionally showing the language picker in
/// its header when the enclosing page does not have a `Language` row.
pub(crate) fn models_settings(
    ui: &mut Ui,
    app: &mut App,
    view: &mut SpeechSettingsView,
    show_language: bool,
) {
    let lang = app.lang();
    let palette = Palette::of(ui.ctx());
    if app.take_to_speech_models() {
        let top = egui::Rect::from_min_size(ui.cursor().min, vec2(1.0, SPACE_24));
        ui.scroll_to_rect(top, Some(Align::TOP));
    }
    // The step at the top of the page says it while there is no model.
    let first = view.page.as_ref().is_some_and(|page| page.first.is_some());
    if let Some(problem) = view.problem.as_ref().filter(|_| !first) {
        alert(ui, problem);
    }
    let mut action = None;
    let mut changed = title_row(ui, app, show_language);
    ui.add_space(SPACE_12);

    let built = models_page(app, view.page.take(), &view.filter);
    // A download moves on outside any frame and changes no version.
    if built.downloading() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }
    let page = &built.page;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(lang.pick("Models", "Modèles", "Modelos"));
    ui.bounded_scope(builder, |ui| {
        section_card(ui.ctx()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            search_bar(ui, &mut view.filter, lang);
            ui.painter().hline(
                ui.max_rect().x_range(),
                ui.cursor().top(),
                Stroke::new(HAIRLINE, palette.border),
            );
            Frame::new()
                .inner_margin(margin_xy(SPACE_4, SPACE_8))
                .show(ui, |ui| {
                    if page.sections.is_empty() {
                        ui.add_space(SPACE_8);
                        ui.horizontal(|ui| {
                            ui.add_space(EDGE + MARK + GAP);
                            muted(
                                ui,
                                lang.pick(
                                    "No models match",
                                    "Aucun modèle ne correspond",
                                    "Ningún modelo coincide",
                                ),
                            );
                        });
                        ui.add_space(SPACE_8);
                    }
                    for (index, (section, rows)) in page.sections.iter().enumerate() {
                        if index > 0 {
                            ui.add_space(SPACE_12);
                        }
                        let title = section.title_in(lang);
                        let group = UiBuilder::new()
                            .accessibility_role(Role::Group)
                            .accessibility_label(title);
                        ui.bounded_scope(group, |ui| {
                            let languages = (index == 0).then_some(page.languages.as_slice());
                            section_head(ui, title, languages, lang);
                            if rows.is_empty() && *section == SpeechModelSection::OnThisComputer {
                                ui.horizontal(|ui| {
                                    ui.set_height(ROW_HEIGHT * 0.75);
                                    ui.add_space(EDGE + MARK + GAP);
                                    muted(
                                        ui,
                                        lang.pick(
                                            "No models yet",
                                            "Aucun modèle",
                                            "Sin modelos todavía",
                                        ),
                                    );
                                });
                            }
                            for row in rows {
                                model_row(ui, row, &page.languages, lang, &mut action);
                            }
                        });
                    }
                });
        });
    });
    ui.add_space(SPACE_24);
    view.page = Some(built);

    if let Some(action) = action {
        match action {
            Action::Select(id) => changed = Some(app.select_speech_model(&id)),
            Action::Download(id) => changed = Some(app.download_speech_model(&id)),
            Action::Cancel(id) => {
                app.cancel_speech_download(&id);
                changed = Some(Ok(()));
            }
            Action::Delete { id, name } => view.confirm_delete = Some((id, name)),
        }
    }
    if let Some((id, name)) = view.confirm_delete.clone() {
        let open_flag = egui::Id::unique("speech-delete-model-open");
        let was_open = ui.data(|data| data.get_temp::<bool>(open_flag).unwrap_or(false));
        let modal = crate::common::dialog(ui.ctx(), egui::Id::unique("speech-delete-model")).show(
            ui.ctx(),
            |ui| {
                let a11y = match lang {
                    Lang::En => format!("Delete {name}"),
                    Lang::Fr => format!("Supprimer {name}"),
                    Lang::Es => format!("Eliminar {name}"),
                };
                let title = match lang {
                    Lang::En => format!("Delete {name}?"),
                    Lang::Fr => format!("Supprimer {name} ?"),
                    Lang::Es => format!("¿Eliminar {name}?"),
                };
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Dialog)
                    .accessibility_label(a11y);
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(380.0);
                    crate::common::dialog_title(ui, &title);
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                            Btn::new(lang.pick("Delete", "Supprimer", "Eliminar"))
                                .variant(Variant::Destructive),
                        ],
                    );
                    if !was_open {
                        pressed[0].request_focus();
                    }
                    if pressed[1].clicked() {
                        changed = Some(app.delete_speech_model(&id));
                        view.confirm_delete = None;
                    }
                    if pressed[0].clicked() {
                        view.confirm_delete = None;
                    }
                });
            },
        );
        crate::escape::keep(ui.ctx(), modal.response.layer_id);
        if modal.should_close() {
            view.confirm_delete = None;
        }
        if view.confirm_delete.is_some() {
            ui.data_mut(|data| data.insert_temp(open_flag, true));
        } else {
            ui.data_mut(|data| data.remove::<bool>(open_flag));
        }
    } else {
        ui.data_mut(|data| data.remove::<bool>(egui::Id::unique("speech-delete-model-open")));
    }
    if let Some(changed) = changed {
        view.problem = changed.err().map(|error| error.message);
    }
}

/// Whether `plugin` has a shortcut that works in any app.
pub(crate) fn has_shortcuts(app: &App, plugin: &str) -> bool {
    app.speech_shortcuts()
        .iter()
        .any(|shortcut| shortcut.plugin == plugin)
}

/// The rows of `plugin`'s shortcuts at the top of its page: each one's
/// keys, Change keys, which records new ones in place, and Reset once they
/// differ from the plugin's. One whose keys the system refused says so. A
/// plugin's only shortcut needs no name.
pub(crate) fn shortcut_rows(
    ui: &mut Ui,
    app: &mut App,
    view: &mut SpeechSettingsView,
    plugin: &str,
) {
    let mut shortcuts = app.speech_shortcuts();
    shortcuts.retain(|shortcut| shortcut.plugin == plugin);
    let only = shortcuts.len() == 1;
    for (index, shortcut) in shortcuts.iter().enumerate() {
        if index > 0 {
            common::settings_divider(ui);
        }
        let key = format!("{}/{}", shortcut.plugin, shortcut.id);
        let title = if only {
            app.lang().pick("Shortcut", "Raccourci", "Atajo")
        } else {
            &shortcut.title
        };
        let builder = UiBuilder::new()
            .accessibility_role(Role::Group)
            .accessibility_label(title);
        ui.push_id(("shortcut", &key), |ui| {
            common::settings_row(ui, |ui| {
                ui.bounded_scope(builder, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = SPACE_8;
                        shortcut_row(ui, app, view, shortcut, title, &key);
                    });
                });
            });
        });
    }
}

/// The speech language selector (`Default` or one of [`SPEECH_LANGUAGES`])
/// as a single-line row inside Dictation's settings card.
pub(crate) fn language_row(ui: &mut Ui, app: &mut App, view: &mut SpeechSettingsView) {
    let lang = app.lang();
    let title = lang.pick("Language", "Langue", "Idioma");
    let default_label = lang.pick("Default", "Par défaut", "Predeterminado");
    let current = app.speech_language();
    let current_label = current
        .as_deref()
        .map(|code| lang.message(speech_language_name(code)).into_owned())
        .unwrap_or_else(|| default_label.to_owned());
    let mut chosen: Option<Option<&'static str>> = None;
    common::centered_row(ui, crate::theme::ROW_HEIGHT, |ui| {
        field_label(ui, title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let popup_id = ui.make_persistent_id("speech-language-popup");
            let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
            let trigger = common::dropdown_open(ui, &current_label, title, open);
            egui::Popup::menu(&trigger)
                .id(popup_id)
                .frame(common::menu_frame(ui.ctx()))
                .align(egui::RectAlign::BOTTOM_END)
                .gap(SPACE_4)
                .width(200.0)
                .show(|ui| {
                    ui.set_width(192.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if common::menu_item(ui, None, default_label, None, current.is_none(), true)
                        .clicked()
                    {
                        chosen = Some(None);
                        ui.close();
                    }
                    common::menu_separator(ui);
                    egui::ScrollArea::vertical()
                        .max_height(300.0)
                        .show(ui, |ui| {
                            for (code, name) in SPEECH_LANGUAGES {
                                let on = current.as_deref() == Some(code);
                                let name = lang.message(name);
                                if common::menu_item(ui, None, &name, None, on, true).clicked() {
                                    chosen = Some(Some(code));
                                    ui.close();
                                }
                            }
                        });
                });
        });
    });
    if let Some(language) = chosen {
        match app.set_speech_language(language) {
            Ok(()) => view.problem = None,
            Err(error) => view.problem = Some(error.message),
        }
    }
}

/// The dictation sound selector (`Glass`, `Felt`, `Hum`, `Off`) on
/// Dictation's page in Settings. Choosing a voice plays a short preview;
/// choosing `Off` plays nothing.
pub(crate) fn sound_row(ui: &mut Ui, app: &mut App, view: &mut SpeechSettingsView) {
    let lang = app.lang();
    let title = lang.pick("Sound", "Son", "Sonido");
    let current = app.dictation_sound();
    let options = [
        (
            DictationSound::Glass,
            lang.pick("Glass", "Verre", "Cristal"),
            None,
        ),
        (
            DictationSound::Felt,
            lang.pick("Felt", "Feutre", "Fieltro"),
            None,
        ),
        (
            DictationSound::Hum,
            lang.pick("Hum", "Murmure", "Murmullo"),
            None,
        ),
        (
            DictationSound::Off,
            lang.pick("Off", "Désactivé", "Desactivado"),
            None,
        ),
    ];
    if let Some(chosen) = common::setting_dropdown(ui, title, &options, &current) {
        if chosen != current {
            if let Err(error) = app.set_dictation_sound(chosen) {
                view.problem = Some(error.message);
            } else {
                view.problem = None;
            }
        } else if let Some(voice) = current.voice() {
            app.preview_dictation_sound(voice);
        }
    }
}

/// One shortcut: `title`, then its keys and Change keys, and a line under
/// them when the keys don't work.
fn shortcut_row(
    ui: &mut Ui,
    app: &mut App,
    view: &mut SpeechSettingsView,
    shortcut: &SpeechShortcut,
    title: &str,
    key: &str,
) {
    let lang = app.lang();
    let keys = app.keys_label(&shortcut.keys);
    let recording =
        app.recording_shortcut().as_ref() == Some(&(shortcut.plugin.clone(), shortcut.id.clone()));
    let shown = if recording {
        lang.pick("Press keys", "Appuyez sur des touches", "Pulsa las teclas")
    } else {
        keys.as_str()
    };
    let change = Btn::new(if recording {
        lang.pick("Cancel", "Annuler", "Cancelar")
    } else {
        lang.pick("Change keys", "Modifier les touches", "Cambiar teclas")
    })
    .size(Size::Sm);
    let restore = (!recording && shortcut.keys != shortcut.declared).then(|| {
        Btn::new(lang.pick("Reset", "Réinitialiser", "Restablecer"))
            .variant(Variant::Ghost)
            .size(Size::Sm)
    });
    // Where one row can't hold it all, the buttons go under the keys.
    let text_width = |text: &str| {
        let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
        let line = ui
            .painter()
            .layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER);
        line.size().x + SPACE_16
    };
    let needed = text_width(title)
        + text_width(shown)
        + change.measure(ui)
        + SPACE_8
        + restore
            .as_ref()
            .map_or(0.0, |button| button.measure(ui) + SPACE_8);
    let one_row = needed <= ui.available_width();
    let mut record = false;
    let mut reset = false;
    let mut outside = false;
    let mut buttons = Some(|ui: &mut Ui| {
        let response = change.show(ui);
        record = response.clicked();
        outside = recording && !response.hovered() && ui.input(|input| input.pointer.any_pressed());
        reset = restore.is_some_and(|button| button.show(ui).clicked());
    });
    common::centered_row(ui, crate::theme::ROW_HEIGHT, |ui| {
        field_label(ui, title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            if one_row && let Some(buttons) = buttons.take() {
                buttons(ui);
            }
            shown_keys(ui, shown, recording);
        });
    });
    if let Some(buttons) = buttons.take() {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                buttons(ui);
            });
        });
    }
    if shortcut.status == ShortcutStatus::Refused {
        alert(
            ui,
            lang.pick(
                "These keys didn\u{2019}t register. Choose others.",
                "Ces touches n'ont pas pu être enregistrées. Choisissez-en d'autres.",
                "Estas teclas no se pudieron registrar. Elige otras.",
            ),
        );
    }
    if let Some((problem_key, problem)) = &view.shortcut_problem
        && problem_key == key
    {
        alert(ui, problem);
    }

    if reset {
        clear_bare_modifier_state(ui);
        let reset = app.set_shortcut_keys(&shortcut.plugin, &shortcut.id, None);
        view.shortcut_problem = reset.err().map(|error| (key.to_owned(), error.message));
        return;
    }
    if record {
        clear_bare_modifier_state(ui);
        if recording {
            app.stop_recording_shortcut();
        } else {
            view.shortcut_problem = None;
            app.record_shortcut(&shortcut.plugin, &shortcut.id);
        }
        return;
    }
    if !recording {
        clear_bare_modifier_state(ui);
        return;
    }
    if outside {
        clear_bare_modifier_state(ui);
        app.stop_recording_shortcut();
        return;
    }
    let platform = app.platform();
    match take_recorded_keys(ui, platform) {
        None => {}
        Some(Recorded::Cancel) => {
            clear_bare_modifier_state(ui);
            app.stop_recording_shortcut();
        }
        Some(Recorded::Keys(keys)) => {
            clear_bare_modifier_state(ui);
            let saved = app.set_shortcut_keys(&shortcut.plugin, &shortcut.id, Some(&keys));
            app.stop_recording_shortcut();
            view.shortcut_problem = saved.err().map(|error| (key.to_owned(), error.message));
        }
    }
}

/// A shortcut's keys, or what to do while it records new ones, which a
/// screen reader reads out.
fn shown_keys(ui: &mut Ui, text: &str, recording: bool) {
    let palette = Palette::of(ui.ctx());
    let (fill, ink) = if recording {
        (palette.brand_soft, palette.brand)
    } else {
        (palette.muted, palette.foreground)
    };
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(ui.ctx(), BODY_SIZE, Weight::Medium),
        ink,
    );
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + SPACE_16, 24.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    if recording {
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_live(egui::accesskit::Live::Polite);
        });
    }
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, control_sm_radius(), fill);
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, ink);
    }
}

/// What a key press while recording a shortcut stands for.
#[derive(Debug, PartialEq, Eq)]
enum Recorded {
    /// Escape alone: keep the keys the shortcut had.
    Cancel,
    /// The keys pressed, as manifests write them, such as `Alt+Space`.
    Keys(String),
}

#[derive(Clone, Copy, Default)]
struct BareModifierState {
    candidate: Option<&'static str>,
    chorded: bool,
}

fn bare_modifier_id() -> egui::Id {
    egui::Id::unique("shortcut-recorder-bare-modifier")
}

fn clear_bare_modifier_state(ui: &mut Ui) {
    ui.data_mut(|data| data.remove::<BareModifierState>(bare_modifier_id()));
}

/// Take this frame's key presses out of `ui`'s input, so nothing else
/// runs them, and return what the first one stands for. A lone modifier
/// pressed and released without another key or modifier records that bare
/// modifier (for example `Alt` / `⌥`).
fn take_recorded_keys(ui: &mut Ui, platform: Platform) -> Option<Recorded> {
    let mut recorded = None;
    let mut saw_key_down = false;
    ui.input_mut(|input| {
        input.events.retain(|event| match event {
            Event::Key {
                key,
                physical_key,
                pressed: true,
                modifiers,
                ..
            } => {
                saw_key_down = true;
                if recorded.is_none() {
                    recorded = recorded_keys(*key, *physical_key, *modifiers, platform);
                }
                false
            }
            Event::Key { .. } | Event::Text(_) => false,
            _ => true,
        });
    });
    let id = bare_modifier_id();
    let mut state = ui.data(|data| data.get_temp::<BareModifierState>(id).unwrap_or_default());
    if saw_key_down {
        state.candidate = None;
        state.chorded = true;
        ui.data_mut(|data| data.insert_temp(id, state));
        return recorded;
    }
    let modifiers = ui.input(|input| input.modifiers);
    if let Some(bare) = update_bare_modifier(&mut state, modifiers, platform) {
        ui.data_mut(|data| data.remove::<BareModifierState>(id));
        return Some(Recorded::Keys(bare.to_owned()));
    }
    ui.data_mut(|data| data.insert_temp(id, state));
    recorded
}

/// Advance the bare-modifier recorder state for `modifiers` on `platform`.
/// Returns the canonical modifier name once a lone modifier is released.
fn update_bare_modifier(
    state: &mut BareModifierState,
    modifiers: Modifiers,
    platform: Platform,
) -> Option<&'static str> {
    let mac = platform == Platform::MacOs;
    let (cmd, ctrl) = if mac {
        (modifiers.mac_cmd || modifiers.command, modifiers.ctrl)
    } else {
        (modifiers.mac_cmd, modifiers.ctrl || modifiers.command)
    };
    let count = usize::from(ctrl)
        + usize::from(modifiers.alt)
        + usize::from(modifiers.shift)
        + usize::from(cmd);
    let single = match (ctrl, modifiers.alt, modifiers.shift, cmd) {
        (true, false, false, false) => Some("Ctrl"),
        (false, true, false, false) => Some("Alt"),
        (false, false, true, false) => Some("Shift"),
        (false, false, false, true) => Some("Cmd"),
        _ => None,
    };
    if count > 1 {
        state.chorded = true;
        state.candidate = None;
        None
    } else if count == 1 {
        if !state.chorded {
            state.candidate = single;
        }
        None
    } else {
        let recorded = if state.chorded {
            None
        } else {
            state.candidate.take()
        };
        state.chorded = false;
        state.candidate = None;
        recorded
    }
}

/// A key press as the keys a shortcut takes on `platform`, or `None` for
/// a key no shortcut ends in. Letters and digits count where they sit on
/// a US keyboard, as the system's shortcuts do.
fn recorded_keys(
    key: Key,
    physical: Option<Key>,
    modifiers: Modifiers,
    platform: Platform,
) -> Option<Recorded> {
    let placed = physical.filter(|physical| {
        let name = physical.name();
        name.len() == 1 && name.chars().all(|ch| ch.is_ascii_alphanumeric())
    });
    let key = placed.unwrap_or(key);
    let mac = platform == Platform::MacOs;
    let (cmd, ctrl) = if mac {
        (modifiers.mac_cmd || modifiers.command, modifiers.ctrl)
    } else {
        (modifiers.mac_cmd, modifiers.ctrl || modifiers.command)
    };
    if key == Key::Escape && !(cmd || ctrl || modifiers.alt || modifiers.shift) {
        return Some(Recorded::Cancel);
    }
    let name = match key {
        Key::ArrowUp => "Up",
        Key::ArrowDown => "Down",
        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        key => key.name(),
    };
    let named = matches!(
        name,
        "Space"
            | "Enter"
            | "Tab"
            | "Escape"
            | "Backspace"
            | "Delete"
            | "Up"
            | "Down"
            | "Left"
            | "Right"
            | "Home"
            | "End"
            | "PageUp"
            | "PageDown"
    );
    let single = name.len() == 1 && name.chars().all(|ch| ch.is_ascii_alphanumeric());
    let function = name
        .strip_prefix('F')
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (1..=24).contains(&number));
    if !(named || single || function) {
        return None;
    }
    let mut keys = String::new();
    for (held, modifier) in [
        (ctrl, "Ctrl"),
        (modifiers.alt, "Alt"),
        (modifiers.shift, "Shift"),
        (cmd, "Cmd"),
    ] {
        if held {
            keys.push_str(modifier);
            keys.push('+');
        }
    }
    if single {
        keys.push_str(&name.to_ascii_uppercase());
    } else {
        keys.push_str(name);
    }
    Some(Recorded::Keys(keys))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorded_press_reads_as_the_keys_a_shortcut_takes() {
        let keys =
            |key, physical, modifiers, platform| recorded_keys(key, physical, modifiers, platform);
        let option_shift = Modifiers::ALT | Modifiers::SHIFT;
        assert_eq!(
            keys(Key::D, None, option_shift, Platform::MacOs),
            Some(Recorded::Keys("Alt+Shift+D".into()))
        );
        // Command on macOS, Ctrl elsewhere, as egui reports them.
        assert_eq!(
            keys(
                Key::Space,
                None,
                Modifiers::MAC_CMD | Modifiers::COMMAND,
                Platform::MacOs
            ),
            Some(Recorded::Keys("Cmd+Space".into()))
        );
        assert_eq!(
            keys(
                Key::Space,
                None,
                Modifiers::CTRL | Modifiers::COMMAND,
                Platform::Windows
            ),
            Some(Recorded::Keys("Ctrl+Space".into()))
        );
        assert_eq!(
            keys(Key::Space, None, Modifiers::CTRL, Platform::MacOs),
            Some(Recorded::Keys("Ctrl+Space".into()))
        );
        // The letter where it sits on a US keyboard.
        assert_eq!(
            keys(Key::Z, Some(Key::Y), Modifiers::ALT, Platform::MacOs),
            Some(Recorded::Keys("Alt+Y".into()))
        );
        assert_eq!(
            keys(Key::ArrowUp, None, Modifiers::CTRL, Platform::Linux),
            Some(Recorded::Keys("Ctrl+Up".into()))
        );
        assert_eq!(
            keys(Key::F5, None, Modifiers::NONE, Platform::MacOs),
            Some(Recorded::Keys("F5".into()))
        );
        assert_eq!(
            keys(Key::Escape, None, Modifiers::NONE, Platform::MacOs),
            Some(Recorded::Cancel)
        );
        assert_eq!(
            keys(Key::Comma, None, Modifiers::ALT, Platform::MacOs),
            None
        );
    }

    #[test]
    fn recording_a_lone_modifier_saves_it_and_chords_do_not() {
        let mut state = BareModifierState::default();
        assert_eq!(
            update_bare_modifier(&mut state, Modifiers::ALT, Platform::MacOs),
            None
        );
        assert_eq!(
            update_bare_modifier(&mut state, Modifiers::NONE, Platform::MacOs),
            Some("Alt")
        );

        let mut chorded = BareModifierState::default();
        assert_eq!(
            update_bare_modifier(&mut chorded, Modifiers::ALT, Platform::MacOs),
            None
        );
        assert_eq!(
            update_bare_modifier(
                &mut chorded,
                Modifiers::ALT | Modifiers::SHIFT,
                Platform::MacOs
            ),
            None
        );
        assert_eq!(
            update_bare_modifier(&mut chorded, Modifiers::ALT, Platform::MacOs),
            None
        );
        assert_eq!(
            update_bare_modifier(&mut chorded, Modifiers::NONE, Platform::MacOs),
            None
        );
    }
}
