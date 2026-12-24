//! Settings' Plugins section and the install dialog.
//!
//! The section installs a plugin from a folder or from the address of a
//! release on GitHub, and lists each plugin installed on this device or
//! turned on in the workspace, with its version, where it came from, and
//! each capability, network host, command target and read-only tool you
//! approved, with a button to revoke it. A plugin from GitHub checks for a
//! newer release from its row. The install dialog lists every capability
//! a plugin declares before any of its code runs, including each tool
//! that would run without asking, and warns that nobody reviewed a plugin
//! from GitHub; its keyboard starts on Cancel.

use crate::theme::{
    HAIRLINE, SPACE_0, SPACE_4, SPACE_6, SPACE_8, SPACE_12, SPACE_16, SPACE_24, SPACE_32,
    control_sm_radius, margin, margin_xy, pill,
};
use app_core::i18n::Lang;
use app_core::{
    App, CapabilityLine, Grant, PluginAction, PluginPlatform, PluginRow, PluginSource, UpdateCheck,
};
use egui::{
    Align, Frame, Id, Key, Layout, RichText, Sense, Spinner, Stroke, TextEdit, Ui, UiBuilder,
    WidgetInfo, accesskit::Role, vec2,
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
    FolderPicker,
    common::{Btn, NodeBounds, Size, Variant, badge, description, muted, section_card},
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
    /// The dialog showed a release downloading last frame.
    downloading: bool,
}

/// What each plugin that ships with Noura does.
fn shipped_description(id: &str, lang: Lang) -> Option<&'static str> {
    Some(match id {
        "chat" => lang.pick(
            "Chats with your AI providers",
            "Discute avec vos fournisseurs d'IA",
            "Chatea con tus proveedores de IA",
        ),
        "orbs" => lang.pick(
            "Agents on schedules and events",
            "Agents selon des horaires et événements",
            "Agentes por horario y eventos",
        ),
        "tasks" => lang.pick(
            "Tasks and due dates",
            "Tâches et échéances",
            "Tareas y fechas de vencimiento",
        ),
        "projects" => lang.pick(
            "Project boards, task lists, and files",
            "Tableaux de projets, tâches et fichiers",
            "Tableros de proyectos, tareas y archivos",
        ),
        "calendar" => lang.pick(
            "Events and dated work",
            "Événements et travail planifié",
            "Eventos y trabajo con fecha",
        ),
        "graph" => lang.pick(
            "Your files and how they link",
            "Vos fichiers et leurs liens",
            "Tus archivos y sus enlaces",
        ),
        "dictation" => lang.pick(
            "Push-to-talk speech to text",
            "Dictée vocale en appuyant",
            "Dictado de voz al mantener pulsado",
        ),
        "transcription" => lang.pick(
            "Record and transcribe meetings",
            "Enregistrer et transcrire les réunions",
            "Grabar y transcribir reuniones",
        ),
        _ => return None,
    })
}

/// The line under a plugin's name: what it does, or else its version.
fn plugin_summary(row: &PluginRow, lang: Lang) -> String {
    let id = row.id.rsplit(':').next().unwrap_or(&row.id);
    match (
        row.shipped.then(|| shipped_description(id, lang)).flatten(),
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

/// The icon a plugin shows: its page's, the one its manifest names, or a
/// puzzle piece.
fn plugin_icon(row: &PluginRow) -> icons::Icon {
    icons::of_kind(app_core::PageKind::of_plugin(&row.id))
        .or_else(|| row.icon.map(icons::of_manifest))
        .unwrap_or(icons::PUZZLE_PIECE)
}

const PLATFORM_ICON_SIDE: f32 = 14.0;

/// The icon for one target platform.
fn platform_icon(platform: PluginPlatform) -> icons::Icon {
    match platform {
        PluginPlatform::Desktop => icons::DESKTOP,
        PluginPlatform::Mobile => icons::MOBILE,
        PluginPlatform::Web => icons::WEB,
    }
}

/// The short display name for one target platform.
fn platform_name(platform: PluginPlatform) -> &'static str {
    match platform {
        PluginPlatform::Desktop => "Desktop",
        PluginPlatform::Mobile => "Mobile",
        PluginPlatform::Web => "Web",
    }
}

/// Accessible description of the platforms a plugin supports.
fn platforms_label(platforms: &[PluginPlatform]) -> String {
    if platforms == [PluginPlatform::Desktop] {
        return "Desktop only".to_owned();
    }
    let names: Vec<&'static str> = platforms.iter().copied().map(platform_name).collect();
    format!("Available on {}", names.join(", "))
}

/// Width of the compact platform icon strip for `platforms`.
fn platform_strip_width(platforms: &[PluginPlatform]) -> f32 {
    if platforms.is_empty() {
        return 0.0;
    }
    let count = platforms.len() as f32;
    let gaps = platforms.len().saturating_sub(1) as f32;
    count * PLATFORM_ICON_SIDE + gaps * SPACE_4
}

/// Compact platform pills shown on a plugin's details header.
fn platform_badges(ui: &mut Ui, platforms: &[PluginPlatform]) {
    if platforms.is_empty() {
        return;
    }
    let palette = Palette::of(ui.ctx());
    let group_label = platforms_label(platforms);
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(&group_label);
    ui.bounded_scope(builder, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_6; // half-step: between compact platform pills
            let desktop_only = platforms == [PluginPlatform::Desktop];
            for &platform in platforms {
                let text = if desktop_only {
                    "Desktop only"
                } else {
                    platform_name(platform)
                };
                Frame::new()
                    .fill(palette.muted)
                    .stroke(Stroke::new(HAIRLINE, palette.border))
                    .corner_radius(control_sm_radius())
                    .inner_margin(margin_xy(SPACE_8, SPACE_4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_4;
                            let (icon_rect, icon_response) = ui.allocate_exact_size(
                                egui::vec2(PLATFORM_ICON_SIDE, PLATFORM_ICON_SIDE),
                                egui::Sense::hover(),
                            );
                            icon_response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    Role::Image,
                                    true,
                                    platform_name(platform),
                                )
                            });
                            icons::paint(
                                ui.painter(),
                                platform_icon(platform),
                                icon_rect,
                                palette.muted_foreground,
                                false,
                            );
                            ui.label(
                                RichText::new(text)
                                    .size(SUPPORTING_SIZE)
                                    .color(palette.muted_foreground),
                            );
                        });
                    });
            }
        });
    });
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
    picker: &mut dyn FolderPicker,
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
    install_groups(ui, app, picker, address);
}

/// One plugin in the list: its icon, name and what it does, which open
/// its details, and its switch. Returns whether you opened the details.
fn list_row(ui: &mut Ui, app: &mut App, row: &PluginRow, workspace_open: bool) -> bool {
    let palette = Palette::of(ui.ctx());
    let mut enabled = row.enabled;
    let mut open = false;
    // SPACE_4 inset keeps hover fills concentric (6 px inside 10 px card) and focus halos unclipped.
    Frame::new()
        .inner_margin(margin_xy(SPACE_4, SPACE_4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_16;
                let width = (ui.available_width() - 32.0 - SPACE_16 - SPACE_8).max(0.0);
                let badges_width = platform_strip_width(&row.platforms);
                let badges_reserved = if row.platforms.is_empty() {
                    0.0
                } else {
                    badges_width + SPACE_8
                };
                // The name ends 8 points before the chevron; the summary ends 8
                // points before the platform badges (or chevron when none).
                let name_room = (width - 36.0 - 8.0 - 16.0 - 8.0).max(0.0);
                let summary_room = (name_room - badges_reserved).max(0.0);
                let line = |text: String, font: egui::FontId, max_width: f32| {
                    egui::WidgetText::from(text).into_galley(
                        ui,
                        Some(egui::TextWrapMode::Truncate),
                        max_width,
                        font,
                    )
                };
                let lang = app.lang();
                let name = line(
                    row.name.clone(),
                    font(ui.ctx(), BODY_SIZE, Weight::Medium),
                    name_room,
                );
                let summary = line(
                    plugin_summary(row, lang),
                    egui::FontId::proportional(BODY_SIZE),
                    summary_room,
                );
                let summary_height = summary.size().y;
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(width, 60.0), egui::Sense::click());
                let label = match lang {
                    Lang::En => format!("{} settings", row.name),
                    Lang::Fr => format!("Réglages de {}", row.name),
                    Lang::Es => format!("Ajustes de {}", row.name),
                };
                response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, &label));
                let text_top = rect.top() + SPACE_8;
                let badge_top =
                    text_top + 24.0 + ((summary_height - PLATFORM_ICON_SIDE) / 2.0).max(0.0);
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
                    painter.galley(egui::pos2(left, text_top), name, palette.foreground);
                    painter.galley(
                        egui::pos2(left, text_top + 24.0),
                        summary,
                        palette.muted_foreground,
                    );
                    if !row.platforms.is_empty() {
                        let badges_left = rect.right() - 16.0 - SPACE_8 - badges_width;
                        for (index, &platform) in row.platforms.iter().enumerate() {
                            let x = badges_left + index as f32 * (PLATFORM_ICON_SIDE + SPACE_4);
                            let badge_rect = egui::Rect::from_min_size(
                                egui::pos2(x, badge_top),
                                egui::vec2(PLATFORM_ICON_SIDE, PLATFORM_ICON_SIDE),
                            );
                            icons::paint(
                                painter,
                                platform_icon(platform),
                                badge_rect,
                                palette.muted_foreground,
                                false,
                            );
                        }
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
                if !row.platforms.is_empty() {
                    let badges_left = rect.right() - 16.0 - SPACE_8 - badges_width;
                    let badges_rect = egui::Rect::from_min_size(
                        egui::pos2(badges_left, badge_top),
                        egui::vec2(badges_width, PLATFORM_ICON_SIDE),
                    );
                    let group_label = platforms_label(&row.platforms);
                    let builder = UiBuilder::new()
                        .id_salt(("plugin-platforms", &row.id))
                        .max_rect(badges_rect)
                        .accessibility_role(Role::Group)
                        .accessibility_label(&group_label);
                    let mut group_ui = ui.new_child(builder);
                    group_ui.set_node_bounds(badges_rect);
                    for (index, &platform) in row.platforms.iter().enumerate() {
                        let x = badges_left + index as f32 * (PLATFORM_ICON_SIDE + SPACE_4);
                        let badge_rect = egui::Rect::from_min_size(
                            egui::pos2(x, badges_rect.top()),
                            egui::vec2(PLATFORM_ICON_SIDE, PLATFORM_ICON_SIDE),
                        );
                        let icon_builder = UiBuilder::new()
                            .id_salt(("plugin-platform-icon", &row.id, index))
                            .max_rect(badge_rect)
                            .accessibility_role(Role::Image)
                            .accessibility_label(platform_name(platform));
                        group_ui.new_child(icon_builder).set_node_bounds(badge_rect);
                    }
                }
                open = response.clicked();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(SPACE_8);
                    crate::common::switch(ui, &mut enabled, &row.name, workspace_open);
                });
            });
        });
    if enabled != row.enabled {
        app.act_on_plugin(&row.id, PluginAction::SetEnabled(enabled));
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
    let mut enabled = row.enabled;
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
        let width = (ui.available_width() - 48.0).max(0.0);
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
                if row.shipped {
                    status_badge(ui, lang.pick("Built-in", "Intégrée", "Integrado"), true);
                } else if row.release.is_some() {
                    status_badge(ui, "GitHub", false);
                } else if row.folder.is_some() {
                    status_badge(ui, lang.pick("Local", "Locale", "Local"), false);
                }
            });
            ui.horizontal(|ui| {
                description(ui, &plugin_summary(row, lang));
                if row.built_by_ai {
                    badge(
                        ui,
                        lang.pick("Built by AI", "Créée par l'IA", "Creado por la IA"),
                    );
                }
            });
            platform_badges(ui, &row.platforms);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            crate::common::switch(ui, &mut enabled, &row.name, workspace_open);
        });
    });
    if enabled != row.enabled {
        app.act_on_plugin(&row.id, PluginAction::SetEnabled(enabled));
    }
    ui.add_space(SPACE_24);
    ui.separator();
    ui.add_space(SPACE_24);

    // The plugin's own Settings page, when enabled and declared.
    let plugin_section = format!("plugin-settings:{}", row.id);
    if row.enabled && pages.pass.frame.settings(&plugin_section).is_some() {
        section_card(ui.ctx())
            .inner_margin(margin(SPACE_16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                crate::plugin_view::show_settings(ui, app, pages.pass, &plugin_section);
            });
        ui.add_space(SPACE_24);
    }

    // Speech models and shortcuts live on each plugin that uses speech,
    // once it's on.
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
fn install_groups(ui: &mut Ui, app: &mut App, picker: &mut dyn FolderPicker, address: &mut String) {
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
    if pick
        && let Some(folder) = picker.pick_folder(lang.pick(
            "Choose a plugin folder",
            "Choisir un dossier d'extension",
            "Elegir una carpeta de complemento",
        ))
    {
        app.review_plugin(PluginSource::Folder(folder));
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

/// One plugin's details: its permissions in structured rows, then its
/// version, source, waiting updates, and Uninstall.
fn plugin(ui: &mut Ui, app: &mut App, row: &PluginRow) {
    let lang = app.lang();
    let mut action = None;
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
                if !row.approved.is_empty() {
                    group(
                        ui,
                        lang.pick("Permissions", "Autorisations", "Permisos"),
                        |ui| {
                            if let Some(grant) = grant_lines(
                                ui,
                                &row.approved,
                                lang.pick("Revoke", "Révoquer", "Revocar"),
                                lang,
                            ) {
                                action = Some(PluginAction::Revoke(grant));
                            }
                        },
                    );
                }
                if !row.revoked.is_empty() {
                    group(
                        ui,
                        lang.pick(
                            "Revoked permissions",
                            "Autorisations révoquées",
                            "Permisos revocados",
                        ),
                        |ui| {
                            if let Some(grant) = grant_lines(
                                ui,
                                &row.revoked,
                                lang.pick("Allow", "Autoriser", "Permitir"),
                                lang,
                            ) {
                                action = Some(PluginAction::Allow(grant));
                            }
                        },
                    );
                }
                if row.release.is_some() {
                    if let Some(update) = release_update(ui, row, lang) {
                        action = Some(update);
                    }
                } else if !row.update.is_empty() {
                    group(
                        ui,
                        lang.pick(
                            "Pending update",
                            "Mise à jour en attente",
                            "Actualización pendiente",
                        ),
                        |ui| {
                            capabilities(ui, &row.update, lang);
                            ui.horizontal(|ui| {
                                if Btn::new(lang.pick(
                                    "Allow and install",
                                    "Autoriser et installer",
                                    "Permitir e instalar",
                                ))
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
                }
                group(ui, lang.pick("Details", "Détails", "Detalles"), |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y =
                                crate::theme::spacing(ui.ctx()).gap_tight;
                            if let Some(version) = &row.version {
                                let line = match lang {
                                    Lang::En | Lang::Fr => format!("Version {version}"),
                                    Lang::Es => format!("Versión {version}"),
                                };
                                description(ui, &line);
                            }
                            if row.shipped {
                                muted(
                                    ui,
                                    lang.pick(
                                        "Ships with Noura",
                                        "Fournie avec Noura",
                                        "Incluido con Noura",
                                    ),
                                );
                            } else if let Some(release) = &row.release {
                                muted(
                                    ui,
                                    lang.pick(
                                        "From GitHub, not reviewed",
                                        "Depuis GitHub, non vérifiée",
                                        "De GitHub, sin revisar",
                                    ),
                                );
                                ui.add(egui::Label::new(release).selectable(true).wrap());
                            } else if let Some(folder) = &row.folder {
                                ui.add(egui::Label::new(folder).selectable(true).wrap());
                            }
                            if !row.installed {
                                muted(
                                    ui,
                                    lang.pick(
                                        "Enabled in this workspace, but not installed on this computer.",
                                        "Activée dans cet espace, mais non installée sur cet ordinateur.",
                                        "Activado en este espacio, pero no instalado en este equipo.",
                                    ),
                                );
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if row.installed
                                && Btn::new(lang.pick(
                                    "Uninstall",
                                    "Désinstaller",
                                    "Desinstalar",
                                ))
                                .variant(Variant::Destructive)
                                .size(Size::Sm)
                                .show(ui)
                                .clicked()
                            {
                                confirm_uninstall = true;
                            }
                            let checking = row.update_check == Some(UpdateCheck::Checking);
                            if row.installed
                                && row.release.is_some()
                                && Btn::new(lang.pick(
                                    "Check for updates",
                                    "Rechercher des mises à jour",
                                    "Buscar actualizaciones",
                                ))
                                .size(Size::Sm)
                                .enabled(!checking)
                                .show(ui)
                                .clicked()
                            {
                                action = Some(PluginAction::CheckForUpdate);
                            }
                        });
                    });
                });
            });
        });
    });
    if confirm_uninstall {
        let modal = crate::common::dialog(ui.ctx(), Id::unique(("plugin-uninstall", &row.id)))
            .show(ui.ctx(), |ui| {
                let name = &row.name;
                let a11y = match lang {
                    Lang::En => format!("Uninstall {name}"),
                    Lang::Fr => format!("Désinstaller {name}"),
                    Lang::Es => format!("Desinstalar {name}"),
                };
                let title = match lang {
                    Lang::En => format!("Uninstall {name}?"),
                    Lang::Fr => format!("Désinstaller {name} ?"),
                    Lang::Es => format!("¿Desinstalar {name}?"),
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
                            Btn::new(lang.pick("Uninstall", "Désinstaller", "Desinstalar"))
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
    }
    if let Some(action) = action {
        app.act_on_plugin(&row.id, action);
    }
}

/// Structured permission rows separated by hairlines: readable description and
/// quiet capability slug on the left, crisp right-aligned action button on the
/// right. Returns the grant whose button was pressed.
fn grant_lines(ui: &mut Ui, lines: &[CapabilityLine], verb: &str, lang: Lang) -> Option<Grant> {
    let palette = Palette::of(ui.ctx());
    let mut pressed = None;
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            ui.separator();
        }
        ui.push_id((&line.grant, verb), |ui| {
            let button = Btn::new(verb).variant(Variant::Outline).size(Size::Sm);
            let button_width = button.measure(ui) + 16.0;
            ui.horizontal(|ui| {
                let text_width = (ui.available_width() - button_width).max(120.0);
                ui.vertical(|ui| {
                    ui.set_width(text_width);
                    ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
                    ui.add(
                        egui::Label::new(
                            RichText::new(lang.message(&line.description))
                                .size(BODY_SIZE)
                                .color(palette.foreground),
                        )
                        .wrap(),
                    );
                    ui.label(
                        RichText::new(&line.name)
                            .size(SUPPORTING_SIZE)
                            .color(palette.muted_foreground),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let response = button.show(ui);
                    let label = format!("{verb}: {}", lang.message(&line.description));
                    ui.ctx().accesskit_node_builder(response.id, |node| {
                        node.set_label(label);
                    });
                    if response.clicked() {
                        pressed = Some(line.grant.clone());
                    }
                });
            });
        });
    }
    pressed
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
/// a newer release that waits, with only what it adds. Returns what you
/// pressed.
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
    let newer = row.newer.as_ref()?;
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
            let install = if row.update.is_empty() {
                match lang {
                    Lang::En => format!("Install version {newer}"),
                    Lang::Fr => format!("Installer la version {newer}"),
                    Lang::Es => format!("Instalar la versión {newer}"),
                }
            } else {
                capabilities(ui, &row.update, lang);
                lang.pick(
                    "Allow and install",
                    "Autoriser et installer",
                    "Permitir e instalar",
                )
                .to_owned()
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
        view.downloading = false;
        return;
    };
    let opened = !view.open;
    view.open = true;
    // The dialog's content changes once the download is in, so the
    // keyboard goes back to Cancel.
    let downloaded = view.downloading && !install.downloading;
    view.downloading = install.downloading;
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
                    None if install.downloading => lang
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
                if install.problem.is_none() && !install.downloading {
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
                    None if install.downloading => {
                        ui.add(Spinner::new());
                    }
                    None if install.from_github => {
                        warning(ui, unreviewed(lang));
                        ui.add_space(SPACE_8);
                        capability_list(ui, &install.capabilities, lang);
                    }
                    None => capability_list(ui, &install.capabilities, lang),
                }
                let label = if install.problem.is_some() {
                    lang.pick("Close", "Fermer", "Cerrar")
                } else {
                    lang.pick("Cancel", "Annuler", "Cancelar")
                };
                let mut buttons = vec![Btn::new(label)];
                if install.problem.is_none() && !install.downloading {
                    buttons.push(
                        Btn::new(lang.pick("Install", "Installer", "Instalar"))
                            .variant(Variant::Default),
                    );
                }
                let pressed = crate::common::dialog_footer(ui, buttons);
                if opened || downloaded {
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
fn capability_list(ui: &mut Ui, lines: &[CapabilityLine], lang: Lang) {
    if lines.is_empty() {
        ui.label(lang.pick(
            "Requests no capabilities.",
            "Ne demande aucune autorisation.",
            "No solicita permisos.",
        ));
        return;
    }
    ui.label(lang.pick("It asks to:", "Elle demande à :", "Solicita:"));
    capabilities(ui, lines, lang);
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

/// Each capability's description, with its manifest name quietly underneath.
fn capabilities(ui: &mut Ui, lines: &[CapabilityLine], lang: Lang) {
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
            ui.label(
                RichText::new(name)
                    .size(SUPPORTING_SIZE)
                    .color(palette.muted_foreground),
            );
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
