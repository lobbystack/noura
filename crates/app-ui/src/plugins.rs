//! Settings' Plugins section and the install dialog.
//!
//! The section adds a plugin Noura makes that isn't inside the app with one
//! press, which downloads it and turns it on. It installs a plugin from a folder or from the address of a
//! release on GitHub, and lists each plugin installed on this device or
//! turned on in the workspace, with its version, where it came from, and
//! a row that opens its permissions ([`permissions`]). A plugin from GitHub checks for a
//! newer release from its row. The install dialog lists every capability
//! a plugin declares before any of its code runs, including each tool
//! that would run without asking, and warns that nobody reviewed a plugin
//! from GitHub; its keyboard starts on Cancel.

mod permissions;

use crate::theme::{
    HAIRLINE, SPACE_0, SPACE_4, SPACE_6, SPACE_8, SPACE_12, SPACE_16, SPACE_24, SPACE_32,
    control_sm_radius, margin, margin_xy, pill,
};
use app_core::i18n::Lang;
use app_core::{
    App, CapabilityLine, DownloadProblem, Grant, PluginAction, PluginDownload, PluginRow,
    PluginSource, UpdateCheck,
};
use egui::{
    Align, Frame, Id, Key, Layout, RichText, Sense, Spinner, Stroke, TextEdit, Ui, UiBuilder,
    WidgetInfo, accesskit::Role, pos2, vec2,
};

/// What the install dialog says about a plugin from GitHub.
fn unreviewed(lang: Lang) -> &'static str {
    lang.pick(
        "Nobody reviewed this plugin. Install it only if you trust its author.",
        "Personne n'a vérifié cette extension. Installez-la seulement si vous faites confiance à son auteur.",
        "Nadie ha revisado este complemento. Instálalo solo si confías en su autor.",
    )
}

use crate::{
    common::{Btn, NodeBounds, Size, Variant, description, muted, section_card},
    dialogs::{Dialogs, Purpose},
    icons,
    theme::{
        BODY_SIZE, ICON, ICON_SMALL, LARGE_TITLE_SIZE, Palette, SUPPORTING_SIZE, Weight, font,
    },
};

/// What the install dialog remembers between frames.
#[derive(Default)]
pub(crate) struct InstallView {
    /// The dialog showed last frame.
    open: bool,
    /// The dialog showed a plugin downloading, compiling or installing
    /// last frame.
    waiting: bool,
}

/// The width of the bar that shows how much of a plugin arrived.
const PROGRESS_WIDTH: f32 = 64.0;

/// What a plugin's row and page show at their end.
enum TurnOn {
    /// It's here: on or off.
    Switch,
    /// It downloads when you press this.
    Button(&'static str),
    /// This share of it arrived, or none while Noura compiles or installs
    /// it, which has no share to show.
    Progress(Option<f32>),
}

impl TurnOn {
    fn of(row: &PluginRow, lang: Lang) -> Self {
        // A newer build of one that's here arrives unseen.
        match &row.download {
            Some(download) if !row.installed => match download {
                PluginDownload::Idle => Self::Button(lang.pick("Add", "Ajouter", "Añadir")),
                PluginDownload::Failed(_) => {
                    Self::Button(lang.pick("Try again", "Réessayer", "Reintentar"))
                }
                PluginDownload::Running { received, total } => {
                    Self::Progress(Some(*received as f32 / (*total).max(1) as f32))
                }
            },
            _ if row.preparing => Self::Progress(None),
            _ => Self::Switch,
        }
    }

    fn button(text: &str) -> Btn<'_> {
        Btn::new(text).size(Size::Sm)
    }

    fn width(&self, ui: &Ui) -> f32 {
        match self {
            Self::Switch => crate::common::SWITCH.x,
            Self::Button(text) => Self::button(text).measure(ui),
            Self::Progress(_) => PROGRESS_WIDTH,
        }
    }

    /// Draw it, and return what you asked for.
    fn show(&self, ui: &mut Ui, row: &PluginRow, workspace_open: bool) -> Option<PluginAction> {
        match self {
            Self::Switch => {
                let mut enabled = row.enabled;
                crate::common::switch(ui, &mut enabled, &row.name, workspace_open);
                (enabled != row.enabled).then_some(PluginAction::SetEnabled(enabled))
            }
            Self::Button(text) => {
                let response = Self::button(text).enabled(workspace_open).show(ui);
                let label = format!("{text} {}", row.name);
                ui.ctx()
                    .accesskit_node_builder(response.id, |node| node.set_label(label));
                response.clicked().then_some(PluginAction::Add)
            }
            Self::Progress(share) => {
                let palette = Palette::of(ui.ctx());
                let (bar, response) =
                    ui.allocate_exact_size(vec2(PROGRESS_WIDTH, 3.0), Sense::hover());
                response
                    .widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, &row.name));
                ui.painter().rect_filled(bar, 1.5, palette.border);
                let (start, end) = match share {
                    Some(share) => {
                        let share = share.clamp(0.0, 1.0);
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_numeric_value(f64::from(share * 100.0).round());
                            node.set_min_numeric_value(0.0);
                            node.set_max_numeric_value(100.0);
                        });
                        (0.0, share)
                    }
                    None if crate::theme::prefers_reduced_motion(ui.ctx()) => (0.3, 0.7),
                    // A short bar goes from one end to the other and in
                    // again.
                    None => {
                        let time = ui.input(|input| input.time);
                        let at = (time / 1.2).fract() as f32 * 1.4;
                        ((at - 0.4).max(0.0), at.min(1.0))
                    }
                };
                let done = egui::Rect::from_min_max(
                    pos2(bar.left() + bar.width() * start, bar.top()),
                    pos2(bar.left() + bar.width() * end, bar.bottom()),
                );
                ui.painter().rect_filled(done, 1.5, palette.primary);
                // It moves on outside any frame.
                let next = if share.is_some() { 100 } else { 33 };
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(next));
                None
            }
        }
    }
}

/// Why a plugin that isn't here didn't arrive.
fn download_problem(row: &PluginRow, lang: Lang) -> Option<&'static str> {
    let Some(PluginDownload::Failed(problem)) = &row.download else {
        return None;
    };
    (!row.installed).then(|| match problem {
        DownloadProblem::Unreachable => lang.pick(
            "Couldn't download it. Check your connection.",
            "Téléchargement impossible. Vérifiez votre connexion.",
            "No se pudo descargar. Comprueba tu conexión.",
        ),
        DownloadProblem::WrongFile => lang.pick(
            "The download was damaged. Try again.",
            "Le fichier reçu est endommagé. Réessayez.",
            "El archivo llegó dañado. Inténtalo de nuevo.",
        ),
        DownloadProblem::NotSaved => lang.pick(
            "Couldn't save it. Check your disk space.",
            "Enregistrement impossible. Vérifiez l'espace disque.",
            "No se pudo guardar. Comprueba el espacio en disco.",
        ),
    })
}

/// The line under a plugin's name: what it does, or else its version.
fn plugin_summary(row: &PluginRow, lang: Lang) -> String {
    let id = row.id.rsplit(':').next().unwrap_or(&row.id);
    match (
        crate::onboarding::offer_of(id)
            .filter(|_| row.shipped)
            .map(|offer| offer.line(lang)),
        &row.version,
    ) {
        (Some(text), _) => text.to_owned(),
        (None, Some(version)) => match lang {
            Lang::En | Lang::Fr => format!("Version {version}"),
            Lang::Es => format!("Versión {version}"),
        },
        (None, None) => lang
            .pick(
                "Not installed on this computer",
                "Non installée sur cet ordinateur",
                "No instalado en este equipo",
            )
            .to_owned(),
    }
}

/// The line that says a plugin sends your content to an AI provider, when
/// one of Noura's does.
fn plugin_sends(row: &PluginRow, lang: Lang) -> Option<&'static str> {
    let offer = crate::onboarding::offer_of(&row.id).filter(|_| row.shipped)?;
    offer.sends_line(lang)
}

/// The icon a plugin shows: the welcome dialog's, the one its manifest
/// names, or a puzzle piece.
fn plugin_icon(row: &PluginRow) -> icons::Icon {
    crate::onboarding::offer_of(&row.id)
        .map(|offer| offer.icon)
        .or_else(|| row.icon.map(icons::of_manifest))
        .unwrap_or(icons::PUZZLE_PIECE)
}

/// What plugin details pages keep between frames: what plugin settings
/// views draw with, AI providers, Connected tools, Web search, Speech
/// models, and the AI plugin's Orbs settings.
pub(crate) struct PluginPages<'a> {
    pub(crate) pass: crate::plugin_view::Pass<'a>,
    pub(crate) ai: &'a mut crate::ai::AiSettingsView,
    pub(crate) web: &'a mut crate::web_search::WebSettingsView,
    pub(crate) tools: &'a mut crate::connected_tools::ConnectedToolsView,
    pub(crate) speech: &'a mut crate::speech::SpeechSettingsView,
    pub(crate) orbs: &'a mut crate::orbs_settings::OrbsSettingsView,
}

/// The Plugins section's content: the list of plugins with their
/// switches, or one plugin's details, then the ways to install another.
/// `address` holds what you typed in the release address field. Each
/// plugin's details page holds its own settings, Speech or AI settings
/// when it uses them, and its permissions.
pub(crate) fn section(
    ui: &mut Ui,
    app: &mut App,
    dialogs: &mut Dialogs,
    address: &mut String,
    pages: &mut PluginPages<'_>,
) {
    let rows = app.plugins();
    let workspace_open = app.workspace().is_some();
    let details = app
        .settings()
        .and_then(|settings| settings.plugin_details.clone());
    if let Some(row) = details.and_then(|id| rows.iter().find(|row| row.id == id)) {
        details_page(ui, app, row, workspace_open, pages);
        return;
    }
    let lang = app.lang();
    if !workspace_open {
        description(
            ui,
            lang.pick(
                "Open a workspace first.",
                "Ouvrez d'abord un espace de travail.",
                "Abre primero un espacio de trabajo.",
            ),
        );
        ui.add_space(SPACE_16);
    }
    if rows.is_empty() {
        description(
            ui,
            lang.pick(
                "No plugins installed",
                "Aucune extension installée",
                "No hay complementos instalados",
            ),
        );
    }
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new().accessibility_role(Role::List);
    let mut open = None;
    if !rows.is_empty() {
        section_card(ui.ctx()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.bounded_scope(builder, |ui| {
                ui.spacing_mut().item_spacing.y = SPACE_0;
                for (index, row) in rows.iter().enumerate() {
                    if index > 0 {
                        let y = ui.cursor().top();
                        ui.painter().hline(
                            ui.max_rect().x_range(),
                            y,
                            Stroke::new(HAIRLINE, palette.border),
                        );
                    }
                    let builder = UiBuilder::new().accessibility_role(Role::ListItem);
                    ui.push_id(("plugin-row", &row.id), |ui| {
                        ui.bounded_scope(builder, |ui| {
                            if list_row(ui, app, row, workspace_open) {
                                open = Some(row.id.clone());
                            }
                        });
                    });
                }
            });
        });
    }
    if let Some(id) = open {
        app.show_plugin_details(Some(&id));
    }
    ui.add_space(SPACE_32);
    install_groups(ui, app, dialogs, address);
}

/// One plugin in the list: its icon, name and what it does, which open
/// its details, and its switch. Returns whether you opened the details.
fn list_row(ui: &mut Ui, app: &mut App, row: &PluginRow, workspace_open: bool) -> bool {
    let palette = Palette::of(ui.ctx());
    let mut action = None;
    let mut open = false;
    // SPACE_4 inset keeps hover fills concentric (6 px inside 10 px card) and focus halos unclipped.
    Frame::new()
        .inner_margin(margin_xy(SPACE_4, SPACE_4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_16;
                let lang = app.lang();
                let turn_on = TurnOn::of(row, lang);
                let end = turn_on.width(ui);
                let width = (ui.available_width() - end - SPACE_16 - SPACE_8).max(0.0);
                // The name and the summary end 8 points before the chevron, cut
                // short when the row is narrower than they are.
                let room = (width - 36.0 - 8.0 - 16.0 - 8.0).max(0.0);
                let line = |text: String, font: egui::FontId| {
                    egui::WidgetText::from(text).into_galley(
                        ui,
                        Some(egui::TextWrapMode::Truncate),
                        room,
                        font,
                    )
                };
                let name = line(row.name.clone(), font(ui.ctx(), BODY_SIZE, Weight::Medium));
                let problem = download_problem(row, lang);
                let waits = (!row.update.is_empty() && !row.preparing).then(|| {
                    lang.pick(
                        "New version needs your approval",
                        "Nouvelle version à approuver",
                        "Nueva versión por aprobar",
                    )
                });
                let summary = line(
                    problem
                        .or(waits)
                        .map_or_else(|| plugin_summary(row, lang), str::to_owned),
                    egui::FontId::proportional(BODY_SIZE),
                );
                // Where your content goes is never cut short.
                let sends = plugin_sends(row, lang).map(|text| {
                    egui::WidgetText::from(egui::RichText::new(text).line_height(Some(20.0)))
                        .into_galley(
                            ui,
                            Some(egui::TextWrapMode::Wrap),
                            room,
                            egui::FontId::proportional(BODY_SIZE),
                        )
                });
                let height = 60.0 + sends.as_ref().map_or(0.0, |sends| sends.size().y);
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
                let label = match lang {
                    Lang::En => format!("{} settings", row.name),
                    Lang::Fr => format!("Réglages de {}", row.name),
                    Lang::Es => format!("Ajustes de {}", row.name),
                };
                response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, &label));
                let said: Vec<&str> = [problem.or(waits), plugin_sends(row, lang)]
                    .into_iter()
                    .flatten()
                    .collect();
                if !said.is_empty() {
                    ui.ctx().accesskit_node_builder(response.id, |node| {
                        node.set_description(said.join(". "));
                    });
                }
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter();
                    let corner = control_sm_radius();
                    if response.is_pointer_button_down_on() {
                        painter.rect_filled(
                            rect,
                            corner,
                            crate::common::mix(palette.control_hover, palette.foreground, 0.04),
                        );
                    } else if response.hovered() {
                        painter.rect_filled(rect, corner, palette.control_hover);
                    }
                    let icon = egui::Rect::from_center_size(
                        egui::pos2(rect.left() + 18.0, rect.center().y),
                        egui::vec2(ICON, ICON),
                    );
                    icons::paint(
                        painter,
                        plugin_icon(row),
                        icon,
                        if row.enabled {
                            palette.foreground
                        } else {
                            palette.muted_foreground
                        },
                        false,
                    );
                    let left = rect.left() + 36.0 + 8.0;
                    let text_top = rect.top() + SPACE_8;
                    painter.galley(egui::pos2(left, text_top), name, palette.foreground);
                    painter.galley(
                        egui::pos2(left, text_top + 24.0),
                        summary,
                        if problem.is_some() {
                            palette.destructive
                        } else if waits.is_some() {
                            palette.brand
                        } else {
                            palette.muted_foreground
                        },
                    );
                    if let Some(sends) = sends {
                        painter.galley(
                            egui::pos2(left, text_top + 44.0),
                            sends,
                            palette.muted_foreground,
                        );
                    }
                    let caret = egui::Rect::from_center_size(
                        egui::pos2(rect.right() - 8.0, rect.center().y),
                        egui::vec2(ICON_SMALL, ICON_SMALL),
                    );
                    icons::paint(
                        painter,
                        icons::CARET_RIGHT,
                        caret,
                        palette.muted_foreground,
                        false,
                    );
                    if response.has_focus() {
                        crate::common::focus_ring(painter, rect, corner, &palette);
                    }
                }
                open = response.clicked();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(SPACE_8);
                    action = turn_on.show(ui, row, workspace_open);
                });
            });
        });
    if let Some(action) = action {
        app.act_on_plugin(&row.id, action);
    }
    open
}

/// One plugin's page: back to the list, its name with its switch, its own
/// settings (and Speech / AI settings when it uses them), then its
/// permissions and details.
fn details_page(
    ui: &mut Ui,
    app: &mut App,
    row: &PluginRow,
    workspace_open: bool,
    pages: &mut PluginPages<'_>,
) {
    let lang = app.lang();
    let palette = Palette::of(ui.ctx());
    let mut back = false;
    ui.horizontal(|ui| {
        let response = Btn::new(lang.pick("Plugins", "Extensions", "Complementos"))
            .icon(icons::BACK)
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .show(ui);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_label(lang.pick(
                "Back to plugins",
                "Retour aux extensions",
                "Volver a complementos",
            ));
        });
        back = response.clicked();
    });
    if back {
        app.show_plugin_details(None);
        return;
    }
    ui.add_space(SPACE_12);
    let mut action = None;
    let turn_on = TurnOn::of(row, lang);
    crate::common::centered_row(ui, 44.0, |ui| {
        ui.spacing_mut().item_spacing.x = SPACE_16;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
        let icon = egui::Rect::from_center_size(rect.center(), egui::vec2(ICON, ICON));
        icons::paint(
            ui.painter(),
            plugin_icon(row),
            icon,
            palette.foreground,
            false,
        );
        let width = (ui.available_width() - turn_on.width(ui) - SPACE_16).max(0.0);
        crate::common::row_text(ui, width, |ui| {
            ui.spacing_mut().item_spacing.y = SPACE_4;
            // The name's line is as tall as the name, with no room over it.
            ui.spacing_mut().interact_size.y = SPACE_0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                ui.label(crate::theme::text(
                    ui.ctx(),
                    &row.name,
                    LARGE_TITLE_SIZE,
                    Weight::Semibold,
                ));
                if row.download.is_some() || row.shipped {
                    status_badge(ui, lang.pick("By Noura", "Par Noura", "De Noura"), true);
                } else if row.built_by_ai {
                    status_badge(
                        ui,
                        lang.pick("Built by AI", "Créée par l'IA", "Creado por la IA"),
                        false,
                    );
                } else if row.release.is_some() {
                    status_badge(ui, "GitHub", false);
                } else if row.folder.is_some() {
                    status_badge(ui, lang.pick("Local", "Locale", "Local"), false);
                }
            });
            // Its version is at the end of the page.
            if row.shipped || row.version.is_none() {
                description(ui, &plugin_summary(row, lang));
            }
            if let Some(sends) = plugin_sends(row, lang) {
                description(ui, sends);
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            action = turn_on.show(ui, row, workspace_open);
        });
    });
    if let Some(action) = action {
        app.act_on_plugin(&row.id, action);
    }
    if let Some(problem) = download_problem(row, lang) {
        ui.add_space(SPACE_12);
        alert(ui, problem);
    }
    ui.add_space(SPACE_24);
    ui.separator();
    ui.add_space(SPACE_24);

    if row.enabled && row.uses_speech() {
        crate::speech::first_model(ui, app, pages.speech);
    }

    // The keys of its shortcuts, then the plugin's own Settings page, when
    // enabled and declared.
    let plugin_section = format!("plugin-settings:{}", row.id);
    let declared = pages.pass.frame.settings(&plugin_section).is_some();
    let shortcuts = crate::speech::has_shortcuts(app, &row.id);
    if row.enabled && (declared || shortcuts) {
        section_card(ui.ctx())
            .inner_margin(margin(SPACE_16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                crate::speech::shortcut_rows(ui, app, pages.speech, &row.id);
                if declared {
                    if shortcuts {
                        crate::speech::divider(ui);
                    }
                    crate::plugin_view::show_settings(ui, app, pages.pass, &plugin_section);
                }
            });
        ui.add_space(SPACE_24);
    }

    // Speech models live on each plugin that uses speech, once it's on.
    if row.enabled && row.uses_speech() {
        crate::speech::settings(ui, app, pages.speech);
        ui.add_space(SPACE_24);
    }

    // Each plugin that declares the `ai` capability holds the shared AI
    // provider and web search settings, with Connected tools between them on
    // Chat and Orbs. Only Orbs adds Keep running, Runners, Skills,
    // Suggestions, and Stop all Orbs.
    if row.uses_ai() {
        crate::ai::settings(ui, app, pages.ai);
        if [app_core::CHAT_PLUGIN, app_core::ORBS_PLUGIN].contains(&row.id.as_str()) {
            ui.add_space(crate::ai::SECTION_GAP);
            crate::connected_tools::settings(ui, app, pages.tools);
            ui.add_space(crate::ai::SECTION_GAP);
        } else {
            ui.add_space(SPACE_16);
        }
        crate::web_search::settings(ui, app, pages.web);
        if row.id == app_core::ORBS_PLUGIN {
            ui.add_space(crate::ai::SECTION_GAP);
            crate::orbs_settings::section(ui, app, pages.orbs);
        }
        ui.add_space(SPACE_24);
    }
    plugin(ui, app, row);
}

/// Installing from a folder and from a release on GitHub.
fn install_groups(ui: &mut Ui, app: &mut App, dialogs: &mut Dialogs, address: &mut String) {
    let lang = app.lang();
    let mut pick = false;
    group(
        ui,
        lang.pick(
            "Install from a folder",
            "Installer depuis un dossier",
            "Instalar desde una carpeta",
        ),
        |ui| {
            description(
                ui,
                lang.pick(
                    "Choose a folder with plugin.toml. Noura reloads new builds.",
                    "Choisissez un dossier contenant plugin.toml. Noura recharge les nouvelles versions.",
                    "Elige una carpeta con plugin.toml. Noura recarga las compilaciones nuevas.",
                ),
            );
            pick = Btn::new(lang.pick(
                "Install from folder\u{2026}",
                "Installer depuis un dossier\u{2026}",
                "Instalar desde carpeta\u{2026}",
            ))
            .show(ui)
            .clicked();
        },
    );
    if pick {
        let title = lang.pick(
            "Choose a plugin folder",
            "Choisir un dossier d'extension",
            "Elegir una carpeta de complemento",
        );
        dialogs.ask(ui.ctx(), Purpose::InstallPlugin, title);
    }
    let mut download = false;
    group(
        ui,
        lang.pick(
            "Install from GitHub",
            "Installer depuis GitHub",
            "Instalar desde GitHub",
        ),
        |ui| {
            description(
                ui,
                lang.pick(
                    "Review requested permissions before installing.",
                    "Vérifiez les autorisations demandées avant l'installation.",
                    "Revisa los permisos solicitados antes de instalar.",
                ),
            );
            let typed = !address.trim().is_empty();
            ui.horizontal(|ui| {
                let button = Btn::new(lang.pick(
                    "Install from GitHub\u{2026}",
                    "Installer depuis GitHub\u{2026}",
                    "Instalar desde GitHub\u{2026}",
                ))
                .enabled(typed);
                let field = ui
                    .add(
                        TextEdit::singleline(address)
                            .hint_text("https://github.com/owner/plugin/releases/tag/v1.0.0")
                            .desired_width(button.room_before(ui)),
                    )
                    .accessible_name(lang.pick(
                        "Release address",
                        "Adresse de la version",
                        "Dirección de la versión",
                    ));
                download =
                    typed && field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                download |= button.show(ui).clicked();
            });
        },
    );
    if download {
        app.review_plugin(PluginSource::Release(address.to_owned()));
    }
}

/// The end of a plugin's page: what's wrong with it, a newer version, then
/// a card with its permissions, its version and source, and Remove.
fn plugin(ui: &mut Ui, app: &mut App, row: &PluginRow) {
    let lang = app.lang();
    let mut action = None;
    let waits = !row.installed && !matches!(row.download, None | Some(PluginDownload::Idle));
    let removable = row.installed || waits;
    let remove = lang.pick("Remove", "Retirer", "Quitar");
    let mut remove_button = None;
    let confirm_id = ui.make_persistent_id(("plugin-uninstall-confirm", &row.id));
    let was_confirming = ui.data(|data| data.get_temp::<bool>(confirm_id).unwrap_or(false));
    let mut confirm_uninstall = was_confirming;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(&row.name);
    ui.push_id(("plugin-row", &row.id), |ui| {
        ui.bounded_scope(builder, |ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                if let Some(problem) = &row.problem {
                    alert(ui, problem);
                    ui.add_space(SPACE_12);
                }
                if row.failed {
                    if Btn::new(lang.pick("Try again", "Réessayer", "Reintentar"))
                        .show(ui)
                        .clicked()
                    {
                        action = Some(PluginAction::Restart);
                    }
                    ui.add_space(SPACE_16);
                }
                if let Some(update) = release_update(ui, row, lang) {
                    action = Some(update);
                }
                let permissions = permissions::any(row);
                if !permissions && !removable {
                    return;
                }
                section_card(ui.ctx()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = SPACE_0;
                    if permissions {
                        permissions::row(ui, app, row);
                    }
                    if permissions && removable {
                        ui.painter().hline(
                            ui.max_rect().x_range(),
                            ui.cursor().top(),
                            Stroke::new(HAIRLINE, Palette::of(ui.ctx()).border),
                        );
                    }
                    if !removable {
                        return;
                    }
                    let check = (row.installed && row.release.is_some()).then(|| {
                        Btn::new(lang.pick(
                            "Check for updates",
                            "Rechercher des mises à jour",
                            "Buscar actualizaciones",
                        ))
                        .size(Size::Sm)
                        .enabled(row.update_check != Some(UpdateCheck::Checking))
                    });
                    let button = Btn::new(remove)
                        .variant(Variant::Destructive)
                        .size(Size::Sm);
                    let end = button.measure(ui)
                        + check
                            .as_ref()
                            .map_or(0.0, |check| check.measure(ui) + SPACE_8);
                    card_row(
                        ui,
                        end,
                        |ui| version_and_source(ui, row, lang),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_8;
                            let response = button.show(ui);
                            confirm_uninstall |= response.clicked();
                            take_focus_back(&response);
                            remove_button = Some(response);
                            if check.is_some_and(|check| check.show(ui).clicked()) {
                                action = Some(PluginAction::CheckForUpdate);
                            }
                        },
                    );
                });
            });
        });
    });
    if confirm_uninstall {
        let modal = crate::common::dialog(ui.ctx(), Id::unique(("plugin-uninstall", &row.id)))
            .show(ui.ctx(), |ui| {
                let name = &row.name;
                let a11y = format!("{remove} {name}");
                let title = match lang {
                    Lang::En => format!("{remove} {name}?"),
                    Lang::Fr => format!("{remove} {name} ?"),
                    Lang::Es => format!("¿{remove} {name}?"),
                };
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Dialog)
                    .accessibility_label(a11y);
                ui.bounded_scope(builder, |ui| {
                    ui.set_width(380.0);
                    crate::common::dialog_title(ui, &title);
                    description(
                        ui,
                        if row.built_by_ai {
                            // This computer has the only copy, so it goes
                            // from the workspace too.
                            lang.pick(
                                "Removes the plugin from this workspace. The files it wrote stay.",
                                "Retire l'extension de cet espace. Les fichiers qu'elle a écrits restent.",
                                "Quita el complemento de este espacio. Los archivos que escribió se conservan.",
                            )
                        } else if row.download.is_some() {
                            lang.pick(
                                "Your files stay, and you can add it again.",
                                "Vos fichiers restent, et vous pourrez l'ajouter de nouveau.",
                                "Tus archivos se conservan y puedes volver a añadirlo.",
                            )
                        } else {
                            lang.pick(
                                "Removes the plugin and its permissions from this computer. Workspace settings stay.",
                                "Supprime l'extension et ses autorisations de cet ordinateur. Les réglages de l'espace restent.",
                                "Elimina el complemento y sus permisos de este equipo. Los ajustes del espacio se conservan.",
                            )
                        },
                    );
                    let pressed = crate::common::dialog_footer(
                        ui,
                        vec![
                            Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                            Btn::new(remove)
                                .variant(Variant::Destructive),
                        ],
                    );
                    if !was_confirming {
                        pressed[0].request_focus();
                    }
                    if pressed[1].clicked() {
                        action = Some(PluginAction::Uninstall);
                        confirm_uninstall = false;
                    }
                    if pressed[0].clicked() {
                        confirm_uninstall = false;
                    }
                });
            });
        crate::escape::keep(ui.ctx(), modal.response.layer_id);
        if modal.should_close() {
            confirm_uninstall = false;
        }
    }
    if confirm_uninstall {
        ui.data_mut(|data| data.insert_temp(confirm_id, true));
    } else {
        ui.data_mut(|data| data.remove::<bool>(confirm_id));
        if let Some(button) = remove_button.filter(|_| was_confirming) {
            give_focus_back(&button);
        }
    }
    if let Some(action) = action {
        app.act_on_plugin(&row.id, action);
    }
}

/// Give the keyboard back to `button`, whose dialog closes this frame. The
/// dialog keeps it until the frame ends, so the button takes it in the
/// next one, in [`take_focus_back`].
fn give_focus_back(button: &egui::Response) {
    let key = button.id.with("focus-back");
    button.ctx.data_mut(|data| data.insert_temp(key, true));
    button.ctx.request_repaint();
}

/// Focus `button` when its dialog closed in the last frame.
fn take_focus_back(button: &egui::Response) {
    let key = button.id.with("focus-back");
    if button
        .ctx
        .data_mut(|data| data.remove_temp::<bool>(key))
        .is_some()
    {
        button.request_focus();
    }
}

/// A plugin's version, and where one Noura doesn't make came from.
fn version_and_source(ui: &mut Ui, row: &PluginRow, lang: Lang) {
    if let Some(version) = &row.version {
        ui.label(match lang {
            Lang::En | Lang::Fr => format!("Version {version}"),
            Lang::Es => format!("Versión {version}"),
        });
    } else {
        muted(
            ui,
            lang.pick(
                "Not installed yet",
                "Pas encore installée",
                "Aún no instalado",
            ),
        );
    }
    let source = match (&row.release, &row.folder) {
        _ if row.shipped || row.built_by_ai => return,
        (Some(release), _) => {
            muted(
                ui,
                lang.pick(
                    "From GitHub, not reviewed",
                    "Depuis GitHub, non vérifiée",
                    "De GitHub, sin revisar",
                ),
            );
            release
        }
        (None, Some(folder)) => folder,
        (None, None) => return,
    };
    let ink = Palette::of(ui.ctx()).muted_foreground;
    ui.add(
        egui::Label::new(RichText::new(source).color(ink))
            .selectable(true)
            .wrap(),
    );
}

/// A row of the card at the end of a plugin's page: `text`, then `control`
/// at the row's end, `end` wide.
fn card_row<R>(
    ui: &mut Ui,
    end: f32,
    text: impl FnOnce(&mut Ui),
    control: impl FnOnce(&mut Ui) -> R,
) -> R {
    Frame::new()
        .inner_margin(margin_xy(SPACE_16, SPACE_12))
        .show(ui, |ui| text_and_control(ui, end, text, control))
        .inner
}

/// Text that wraps, then a control `end` wide at the end of its row, both
/// in the row's middle.
pub(crate) fn text_and_control<R>(
    ui: &mut Ui,
    end: f32,
    text: impl FnOnce(&mut Ui),
    control: impl FnOnce(&mut Ui) -> R,
) -> R {
    crate::common::centered_row(ui, 28.0, |ui| {
        ui.spacing_mut().item_spacing.x = SPACE_16;
        let width = (ui.available_width() - end - SPACE_16).max(0.0);
        crate::common::row_text(ui, width, |ui| {
            ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
            text(ui);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control)
            .inner
    })
}

/// The label that declines a plugin update, naming the version kept when
/// the plugin reports it.
fn keep_version_label(row: &PluginRow, lang: Lang) -> String {
    match (&row.version, lang) {
        (Some(version), Lang::En) => format!("Keep version {version}"),
        (Some(version), Lang::Fr) => format!("Garder la version {version}"),
        (Some(version), Lang::Es) => format!("Conservar la versión {version}"),
        (None, _) => lang
            .pick("Keep current", "Garder l'actuelle", "Conservar actual")
            .to_owned(),
    }
}

/// Where checking GitHub for a newer release of `row`'s plugin stands, and
/// a newer release that asks for nothing more. One that asks for more
/// waits in the permissions dialog. Returns what you pressed.
fn release_update(ui: &mut Ui, row: &PluginRow, lang: Lang) -> Option<PluginAction> {
    match &row.update_check {
        Some(UpdateCheck::Checking) => {
            ui.horizontal(|ui| {
                ui.add(Spinner::new());
                description(
                    ui,
                    lang.pick(
                        "Checking for updates\u{2026}",
                        "Recherche de mises à jour\u{2026}",
                        "Buscando actualizaciones\u{2026}",
                    ),
                );
            });
            ui.add_space(SPACE_8);
        }
        Some(UpdateCheck::Newest(_)) => {
            description(ui, lang.pick("Up to date", "À jour", "Al día"));
            ui.add_space(SPACE_8);
        }
        Some(UpdateCheck::Failed(problem)) => {
            alert(ui, problem);
            ui.add_space(SPACE_8);
        }
        None => {}
    }
    let newer = row
        .newer
        .as_ref()
        .filter(|_| row.update.is_empty() && !row.preparing)?;
    let mut action = None;
    group(
        ui,
        lang.pick(
            "Update available",
            "Mise à jour disponible",
            "Actualización disponible",
        ),
        |ui| {
            let line = match lang {
                Lang::En => format!("Version {newer} is available."),
                Lang::Fr => format!("La version {newer} est disponible."),
                Lang::Es => format!("La versión {newer} está disponible."),
            };
            ui.label(line);
            let install = match lang {
                Lang::En => format!("Install version {newer}"),
                Lang::Fr => format!("Installer la version {newer}"),
                Lang::Es => format!("Instalar la versión {newer}"),
            };
            ui.horizontal(|ui| {
                if Btn::new(&install)
                    .variant(Variant::Default)
                    .size(Size::Sm)
                    .show(ui)
                    .clicked()
                {
                    action = Some(PluginAction::ApproveUpdate);
                }
                if Btn::new(&keep_version_label(row, lang))
                    .size(Size::Sm)
                    .show(ui)
                    .clicked()
                {
                    action = Some(PluginAction::DeclineUpdate);
                }
            });
        },
    );
    action
}

/// The install dialog, while it is open. Escape or Cancel closes it
/// without installing anything.
pub(crate) fn install_dialog(ui: &mut Ui, app: &mut App, view: &mut InstallView) {
    let lang = app.lang();
    let Some(install) = app.plugin_install().cloned() else {
        view.open = false;
        view.waiting = false;
        return;
    };
    let opened = !view.open;
    view.open = true;
    // The dialog's content changes once the plugin is read, so the
    // keyboard goes back to Cancel.
    let waiting = install.reading || install.installing;
    let changed = view.waiting != waiting;
    view.waiting = waiting;
    let mut cancel = false;
    let mut approve = false;
    let modal =
        crate::common::dialog(ui.ctx(), Id::unique("plugin-install")).show(ui.ctx(), |ui| {
            let builder = UiBuilder::new()
                .accessibility_role(Role::Dialog)
                .accessibility_label(lang.pick(
                    "Install plugin",
                    "Installer l'extension",
                    "Instalar complemento",
                ));
            ui.bounded_scope(builder, |ui| {
                ui.set_width(420.0);
                let title = match &install.problem {
                    Some(_) => lang
                        .pick(
                            "Couldn\u{2019}t install plugin",
                            "Impossible d'installer l'extension",
                            "No se pudo instalar el complemento",
                        )
                        .to_owned(),
                    None if install.installing => match lang {
                        Lang::En => format!("Installing {}\u{2026}", install.name),
                        Lang::Fr => format!("Installation de {}\u{2026}", install.name),
                        Lang::Es => format!("Instalando {}\u{2026}", install.name),
                    },
                    None if install.reading && !install.from_github => lang
                        .pick(
                            "Reading plugin\u{2026}",
                            "Lecture de l'extension\u{2026}",
                            "Leyendo el complemento\u{2026}",
                        )
                        .to_owned(),
                    None if install.reading => lang
                        .pick(
                            "Downloading plugin\u{2026}",
                            "Téléchargement de l'extension\u{2026}",
                            "Descargando complemento\u{2026}",
                        )
                        .to_owned(),
                    None => match lang {
                        Lang::En => format!("Install {}?", install.name),
                        Lang::Fr => format!("Installer {} ?", install.name),
                        Lang::Es => format!("¿Instalar {}?", install.name),
                    },
                };
                crate::common::dialog_title(ui, &title);
                if install.problem.is_none() && !waiting {
                    let version_line = match lang {
                        Lang::En | Lang::Fr => format!("Version {}", install.version),
                        Lang::Es => format!("Versión {}", install.version),
                    };
                    description(ui, &version_line);
                }
                ui.add(egui::Label::new(&install.source).selectable(true).wrap());
                ui.add_space(SPACE_8);
                match &install.problem {
                    Some(problem) => alert(ui, problem),
                    None if waiting => {
                        ui.add(Spinner::new());
                    }
                    None if install.from_github => {
                        warning(ui, unreviewed(lang));
                        ui.add_space(SPACE_8);
                        capability_list(ui, &install.capabilities, !install.from_github, lang);
                    }
                    None => capability_list(ui, &install.capabilities, !install.from_github, lang),
                }
                let label = if install.problem.is_some() {
                    lang.pick("Close", "Fermer", "Cerrar")
                } else {
                    lang.pick("Cancel", "Annuler", "Cancelar")
                };
                let mut buttons = vec![Btn::new(label)];
                if install.problem.is_none() && !waiting {
                    buttons.push(
                        Btn::new(lang.pick("Install", "Installer", "Instalar"))
                            .variant(Variant::Default),
                    );
                }
                let pressed = crate::common::dialog_footer(ui, buttons);
                if opened || changed {
                    pressed[0].request_focus();
                }
                cancel = pressed[0].clicked();
                approve = pressed.get(1).is_some_and(egui::Response::clicked);
            });
        });
    if approve {
        app.approve_plugin_install();
    } else if cancel || crate::common::clicked_outside(&modal) {
        app.cancel_plugin_install();
    }
}

/// What a plugin asks for, and that it gets nothing more.
fn capability_list(ui: &mut Ui, lines: &[CapabilityLine], names: bool, lang: Lang) {
    if lines.is_empty() {
        ui.label(lang.pick(
            "Requests no capabilities.",
            "Ne demande aucune autorisation.",
            "No solicita permisos.",
        ));
        return;
    }
    ui.label(lang.pick("It asks to:", "Elle demande à :", "Solicita:"));
    capabilities(ui, lines, names, lang);
    ui.add_space(SPACE_4);
    description(
        ui,
        lang.pick(
            "Only these capabilities are granted.",
            "Seules ces autorisations sont accordées.",
            "Solo se conceden estos permisos.",
        ),
    );
}

/// A caution in a frame of its own.
fn warning(ui: &mut Ui, text: &str) {
    crate::common::status_callout(ui.ctx(), true).show(ui, |ui| {
        ui.add(egui::Label::new(text).wrap());
    });
}

/// Each capability's description, with its manifest name quietly underneath
/// when `names` is set, for a plugin's author.
fn capabilities(ui: &mut Ui, lines: &[CapabilityLine], names: bool, lang: Lang) {
    let palette = Palette::of(ui.ctx());
    for (index, (description, name)) in review_lines(lines, lang).into_iter().enumerate() {
        if index > 0 {
            ui.add_space(SPACE_6); // half-step: between two lines of one review
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
            ui.add(
                egui::Label::new(
                    RichText::new(description)
                        .size(BODY_SIZE)
                        .color(palette.foreground),
                )
                .wrap(),
            );
            if names {
                ui.label(
                    RichText::new(name)
                        .size(SUPPORTING_SIZE)
                        .color(palette.muted_foreground),
                );
            }
        });
    }
}

/// What a review shows for `lines`: each line's description and name, with
/// the tools that would run without asking named together on one line,
/// where the first of them stands.
fn review_lines(lines: &[CapabilityLine], lang: Lang) -> Vec<(String, &str)> {
    let quiet: Vec<&str> = lines
        .iter()
        .filter_map(|line| match &line.grant {
            Grant::ReadOnly(tool) => Some(tool.as_str()),
            _ => None,
        })
        .collect();
    let mut shown = Vec::new();
    let mut named = false;
    for line in lines {
        match &line.grant {
            Grant::ReadOnly(_) if named => {}
            Grant::ReadOnly(_) => {
                named = true;
                let tools = quiet.join(", ");
                let text = match lang {
                    Lang::En => format!("Run without asking: {tools}."),
                    Lang::Fr => format!("Exécuter sans demander : {tools}."),
                    Lang::Es => format!("Ejecutar sin preguntar: {tools}."),
                };
                shown.push((text, line.name.as_str()));
            }
            _ => shown.push((
                lang.message(&line.description).into_owned(),
                line.name.as_str(),
            )),
        }
    }
    shown
}

/// A problem, read out by screen readers as it appears.
fn alert(ui: &mut Ui, text: &str) {
    crate::settings::alert_box(ui, text);
}

/// A titled group of controls.
fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    crate::settings::card_group(ui, title, add);
}

/// A compact pill badge using `brand_soft` when `accent` is true, or `muted`
/// for secondary tags.
pub(crate) fn status_badge(ui: &mut Ui, text: &str, accent: bool) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let (fill, ink) = if accent {
        (palette.brand_soft, palette.brand)
    } else {
        (palette.muted, palette.muted_foreground)
    };
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
        ink,
    );
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + SPACE_16, 20.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, pill(), fill);
        painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
    }
    response
}
