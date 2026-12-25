//! Settings: a large sheet with `app-core`'s sections under their groups
//! on the left, a search field above them, and the chosen section on the
//! right. Escape or the close button closes it.

use app_core::{
    ABOUT_LINKS, App, Appearance, EditorFont, FILES_PAGE, LICENSE, LanguageChoice, LineWidth,
    McpTest, NewNoteLocation, NoticeKind, Settings, TextSize, VERSION, about_link_title_in,
    section_title_in, settings_section,
};
use egui::{
    CornerRadius, Frame, Id, Margin, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui,
    UiBuilder, accesskit::Role, pos2, vec2,
};

use crate::theme::{
    HAIRLINE, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24, margin, margin_xy, modal_frame,
    modal_radius,
};
use crate::{
    FolderPicker,
    common::{self, BoundedModal, Btn, NodeBounds, Size, Variant, description, field_label},
    icons::{self, Icon},
    plugin_view::Pass,
    theme::{BODY_SIZE, Palette, SUPPORTING_SIZE, Weight, font},
};

/// The sheet's largest size; it keeps 24 px from each window edge.
const MAX_WIDTH: f32 = 1040.0;
const MAX_HEIGHT: f32 = 740.0;
/// The width of the section list, and in a sheet narrower than [`ROOMY`],
/// where the section needs the room more.
const NAV_WIDTH: f32 = 240.0;
const NAV_NARROW: f32 = 220.0;
const ROOMY: f32 = 760.0;
/// The widest a section's contents run.
const CONTENT_WIDTH: f32 = 680.0;

/// What Settings remembers between frames.
#[derive(Default)]
pub(crate) struct SettingsView {
    /// Settings was open last frame.
    open: bool,
    /// The widget that had the keyboard before Settings opened.
    return_focus: Option<Id>,
    /// What the Sync account section remembers.
    account: crate::account::AccountView,
    /// The AI providers section.
    ai: crate::ai::AiSettingsView,
    /// The Web search section.
    web: crate::web_search::WebSettingsView,
    /// The Connected tools section.
    tools: crate::connected_tools::ConnectedToolsView,
    /// The Speech section.
    speech: crate::speech::SpeechSettingsView,
    /// The release address being typed in Plugins.
    release_address: String,
    /// The Members section.
    members: crate::members::MembersView,
    /// The Ignored files section.
    ignored: crate::ignored_files::IgnoredFilesView,
    /// The AI plugin page's Skills list and Stop all Orbs.
    orbs: crate::orbs_settings::OrbsSettingsView,
}

/// The icon a section shows in the list: the kernel's sections have the
/// legacy app's, and a plugin's own page a puzzle piece.
fn section_icon(id: &str) -> Icon {
    match id {
        settings_section::GENERAL => icons::SETTINGS,
        settings_section::INTERFACE => icons::INTERFACE,
        settings_section::EDITOR => icons::TEXT_AA,
        settings_section::SHORTCUTS => icons::KEYBOARD,
        settings_section::SPEECH => icons::BROADCAST,
        settings_section::SYNC_ACCOUNT => icons::USER_CIRCLE,
        settings_section::WORKSPACE => icons::FOLDER_SIMPLE,
        settings_section::AI => icons::AI,
        settings_section::AI_TOOLS => icons::PLUGS_CONNECTED,
        settings_section::SYNC => icons::ARROWS_CLOCKWISE,
        settings_section::ABOUT => icons::INFO,
        _ => icons::PUZZLE_PIECE,
    }
}

/// Draw Settings while it is open, with plugin pages from `pass`. Once it
/// closes, the keyboard goes back where it was, or to the rail's Settings
/// button when nothing had it.
pub(crate) fn show(
    ui: &mut Ui,
    app: &mut App,
    pass: Pass,
    view: &mut SettingsView,
    picker: &mut dyn FolderPicker,
    spelling: bool,
) {
    let Some(settings) = app.settings().cloned() else {
        if view.open {
            let focus = view
                .return_focus
                .take()
                .unwrap_or_else(crate::rail::settings_button_id);
            ui.ctx().memory_mut(|memory| memory.request_focus(focus));
        }
        *view = SettingsView::default();
        return;
    };
    let opened = !view.open;
    if opened {
        view.open = true;
        view.return_focus = ui.ctx().memory(|memory| memory.focused());
    }
    let palette = Palette::of(ui.ctx());
    let mut close = false;
    let screen = ui.ctx().content_rect().size();
    let size = vec2(
        MAX_WIDTH.min(screen.x - 48.0).max(320.0),
        MAX_HEIGHT.min(screen.y - 48.0).max(240.0),
    );
    let lang = app.lang();
    let frame = modal_frame(ui.ctx());
    let id = Id::unique("settings");
    let modal = BoundedModal::new(id, frame, common::BACKDROP).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::Dialog)
            .accessibility_label(lang.pick("Settings", "Réglages", "Ajustes"));
        ui.bounded_scope(builder, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let nav_width = if rect.width() < ROOMY {
                NAV_NARROW
            } else {
                NAV_WIDTH
            };
            let nav_rect = Rect::from_min_size(rect.min, vec2(nav_width, rect.height()));
            let content_rect = Rect::from_min_max(pos2(nav_rect.right(), rect.top()), rect.max);
            // The list's side of the sheet, with its own fill and a
            // border on its right.
            let corner = modal_radius().nw;
            ui.painter().rect_filled(
                nav_rect,
                CornerRadius {
                    nw: corner,
                    sw: corner,
                    ne: 0,
                    se: 0,
                },
                palette.sidebar,
            );
            ui.painter().vline(
                nav_rect.right(),
                nav_rect.y_range(),
                Stroke::new(HAIRLINE, palette.sidebar_border),
            );
            let mut nav_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(nav_rect.shrink(16.0))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            nav(&mut nav_ui, app, &settings, opened);
            let mut content_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            ScrollArea::vertical()
                .id_salt(("settings-content", &settings.section))
                .auto_shrink(false)
                .show(&mut content_ui, |ui| {
                    let width = (ui.available_width() - 80.0).clamp(0.0, CONTENT_WIDTH);
                    let side = ((ui.available_width() - width) / 2.0).clamp(40.0, i8::MAX as f32);
                    // The section's title shares the baseline of the
                    // sheet's own title across the sidebar.
                    Frame::new()
                        .inner_margin(Margin {
                            left: side as i8,
                            right: side as i8,
                            top: 24,
                            bottom: 40,
                        })
                        .show(ui, |ui| {
                            ui.set_width(width);
                            content(ui, app, pass, &settings, view, picker, spelling);
                        });
                });
            // The close button sits over the sheet's top right corner.
            let close_rect = Rect::from_min_size(
                pos2(rect.right() - 16.0 - 28.0, rect.top() + 16.0),
                vec2(28.0, 28.0),
            );
            let mut close_ui = ui.new_child(UiBuilder::new().max_rect(close_rect));
            close = Btn::icon_only(icons::CLOSE, lang.pick("Close", "Fermer", "Cerrar"))
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .show(&mut close_ui)
                .clicked();
        });
    });
    if close || crate::common::clicked_outside(&modal) {
        app.close_settings();
    }
}

/// The sheet's title, Search settings and the section list: each group's
/// title, then its sections.
fn nav(ui: &mut Ui, app: &mut App, settings: &Settings, opened: bool) {
    let lang = app.lang();
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(SPACE_4);
    ui.horizontal(|ui| {
        ui.set_height(24.0);
        ui.add_space(SPACE_8);
        ui.label(
            RichText::new(lang.pick("Settings", "Réglages", "Ajustes")).font(font(
                ui.ctx(),
                BODY_SIZE,
                Weight::Semibold,
            )),
        );
    });
    ui.add_space(SPACE_16);
    let mut query = settings.query.clone();
    let search_label = lang.pick(
        "Search settings",
        "Rechercher dans les réglages",
        "Buscar ajustes",
    );
    let search_hint = lang.pick(
        "Search settings\u{2026}",
        "Rechercher\u{2026}",
        "Buscar ajustes\u{2026}",
    );
    let search = ui
        .add(
            TextEdit::singleline(&mut query)
                .hint_text(search_hint)
                .desired_width(width),
        )
        .accessible_name(search_label);
    if search.changed() {
        app.set_settings_query(&query);
    }
    ui.add_space(SPACE_24);
    let mut chosen = None;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Navigation)
        .accessibility_label(lang.pick(
            "Settings sections",
            "Sections des réglages",
            "Secciones de ajustes",
        ));
    ScrollArea::vertical()
        .id_salt("settings-sections")
        .auto_shrink(false)
        .show(ui, |ui| {
            // Inset keeps 3 px focus halos inside the scroll clip rect.
            Frame::new().inner_margin(margin(SPACE_4)).show(ui, |ui| {
                let width = ui.available_width();
                ui.bounded_scope(builder, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let groups = app.matching_settings_sections();
                    if groups.is_empty() {
                        let builder = UiBuilder::new().accessibility_role(Role::Status);
                        ui.bounded_scope(builder, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(SPACE_8);
                                ui.label(
                                    RichText::new(lang.pick(
                                        "No settings found",
                                        "Aucun réglage trouvé",
                                        "No se encontraron ajustes",
                                    ))
                                    .size(BODY_SIZE)
                                    .color(palette.muted_foreground),
                                );
                            });
                        });
                    }
                    for (index, (group, sections)) in groups.into_iter().enumerate() {
                        if index > 0 {
                            ui.add_space(SPACE_24);
                        }
                        let group_title = group.title_in(lang);
                        let builder = UiBuilder::new()
                            .accessibility_role(Role::Group)
                            .accessibility_label(group_title);
                        ui.bounded_scope(builder, |ui| {
                            ui.horizontal(|ui| {
                                ui.set_height(16.0);
                                ui.add_space(SPACE_8);
                                ui.label(
                                    RichText::new(group_title)
                                        .size(SUPPORTING_SIZE)
                                        .color(palette.muted_foreground),
                                );
                            });
                            ui.add_space(SPACE_8);
                            for (index, section) in sections.into_iter().enumerate() {
                                if index > 0 {
                                    ui.add_space(SPACE_4);
                                }
                                let selected = section.id == settings.section;
                                let section_title =
                                    section_title_in(&section.id, lang).unwrap_or(&section.title);
                                let mut btn = Btn::new(section_title)
                                    .icon(section_icon(&section.id))
                                    .variant(Variant::Ghost)
                                    .size(Size::Sm)
                                    .current(selected)
                                    .width(width);
                                if selected {
                                    btn = btn.fill(palette.sidebar_accent);
                                }
                                let response = btn.show(ui);
                                if selected && opened {
                                    response.request_focus();
                                }
                                if response.clicked() {
                                    chosen = Some(section.id.clone());
                                }
                            }
                        });
                    }
                });
            });
        });
    if let Some(id) = chosen {
        app.select_settings_section(&id);
    }
}

/// A titled group of Settings controls inside a `10px` elevated `section_card`
/// with `16px` inner padding, preserving `Role::Group` and the section title.
pub(crate) fn card_group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(title);
    ui.bounded_scope(builder, |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
        field_label(ui, title);
        common::section_card(ui.ctx())
            .inner_margin(margin(SPACE_16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_12;
                add(ui);
            });
    });
    ui.add_space(SPACE_24);
}

/// An inline error banner with destructive tint and `control_sm_radius()`,
/// announcing `text` as an alert.
pub(crate) fn alert_box(ui: &mut Ui, text: &str) {
    let text = common::message(ui.ctx(), text);
    let text = text.as_ref();
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::Alert)
        .accessibility_label(text);
    ui.bounded_scope(builder, |ui| {
        common::status_callout(ui.ctx(), true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text).color(palette.destructive)).wrap());
        });
    });
}

/// The chosen section's title, its description, its notice and its
/// controls.
fn content(
    ui: &mut Ui,
    app: &mut App,
    pass: Pass,
    settings: &Settings,
    view: &mut SettingsView,
    picker: &mut dyn FolderPicker,
    spelling: bool,
) {
    let lang = app.lang();
    let title = section_title_in(&settings.section, lang)
        .map(str::to_owned)
        .or_else(|| {
            app.settings_sections()
                .into_iter()
                .flat_map(|(_, sections)| sections)
                .find(|section| section.id == settings.section)
                .map(|section| section.title.clone())
        })
        .unwrap_or_default();
    let plugin_details_shown = settings.section == settings_section::PLUGINS
        && settings
            .plugin_details
            .as_deref()
            .is_some_and(|id| app.plugins().iter().any(|row| row.id == id));
    ui.spacing_mut().item_spacing.y = SPACE_8;
    if !plugin_details_shown {
        ui.label(crate::theme::text(
            ui.ctx(),
            title,
            crate::theme::LARGE_TITLE_SIZE,
            Weight::Semibold,
        ));
        ui.add_space(SPACE_24);
    }
    notice(ui, settings);
    if settings.section != settings_section::SYNC {
        view.members.refreshed = false;
    }
    match settings.section.as_str() {
        settings_section::GENERAL => general(ui, app, settings),
        settings_section::INTERFACE => interface(ui, app),
        settings_section::EDITOR => editor(ui, app, spelling),
        settings_section::SHORTCUTS => crate::shortcuts::page(ui, app),
        settings_section::SPEECH => crate::speech::settings(ui, app, &mut view.speech),
        settings_section::WORKSPACE => workspace(ui, app, view),
        settings_section::PLUGINS => {
            let mut pages = crate::plugins::PluginPages {
                pass,
                ai: &mut view.ai,
                web: &mut view.web,
                tools: &mut view.tools,
                speech: &mut view.speech,
                orbs: &mut view.orbs,
            };
            crate::plugins::section(ui, app, picker, &mut view.release_address, &mut pages);
        }
        settings_section::SYNC_ACCOUNT => {
            crate::account::section(ui, app, &mut view.account, picker)
        }
        settings_section::SYNC => sync_section(ui, app, view),
        settings_section::ABOUT => about(ui, app),
        settings_section::AI_TOOLS => ai_tools(ui, app),
        id if app.is_plugin_settings(id) => crate::plugin_view::show_settings(ui, app, pass, id),
        // Sections that later areas register draw themselves later.
        _ => {}
    }
}

/// What the last action in Settings did.
fn notice(ui: &mut Ui, settings: &Settings) {
    let Some(notice) = &settings.notice else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let (role, color) = match notice.kind {
        NoticeKind::Problem => (Role::Alert, palette.destructive),
        NoticeKind::Done | NoticeKind::Waiting => (Role::Status, palette.foreground),
    };
    let builder = UiBuilder::new().accessibility_role(role);
    let frame = common::status_callout(ui.ctx(), matches!(notice.kind, NoticeKind::Problem))
        .inner_margin(margin_xy(SPACE_16, SPACE_12));
    ui.bounded_scope(builder, |ui| {
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(&notice.title)
                    .font(font(ui.ctx(), BODY_SIZE, Weight::Medium))
                    .color(color),
            );
            if !notice.message.is_empty() {
                description(ui, &notice.message);
            }
        });
    });
    ui.add_space(SPACE_16);
}

/// A titled group of controls inside a card or page.
fn field(ui: &mut Ui, title: &str, role: Role, add: impl FnOnce(&mut Ui)) {
    let builder = UiBuilder::new()
        .accessibility_role(role)
        .accessibility_label(title);
    ui.bounded_scope(builder, |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
        field_label(ui, title);
        add(ui);
    });
}

/// A field with its label and optional detail on the left and a switch on
/// the right, such as Open at login.
fn switch_field(
    ui: &mut Ui,
    title: &str,
    detail: Option<&str>,
    on: &mut bool,
    enabled: bool,
    problem: Option<&str>,
) -> bool {
    let mut changed = false;
    common::centered_row(ui, 20.0, |ui| {
        let width = (ui.available_width() - 32.0 - 16.0).max(0.0);
        common::row_text(ui, width, |ui| {
            ui.spacing_mut().item_spacing.y = SPACE_4;
            field_label(ui, title);
            if let Some(detail) = detail {
                description(ui, detail);
            }
            if let Some(problem) = problem {
                let palette = Palette::of(ui.ctx());
                let builder = UiBuilder::new().accessibility_role(Role::Alert);
                ui.bounded_scope(builder, |ui| {
                    ui.label(
                        RichText::new(common::message(ui.ctx(), problem))
                            .color(palette.destructive),
                    );
                });
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = common::switch(ui, on, title, enabled).changed();
        });
    });
    changed
}

fn general(ui: &mut Ui, app: &mut App, settings: &Settings) {
    let lang = app.lang();
    let preferences = *app.preferences();
    let mut appearance = preferences.appearance;
    let appearance_title = lang.pick("Appearance", "Apparence", "Apariencia");
    card_group(ui, appearance_title, |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::RadioGroup)
            .accessibility_label(appearance_title);
        ui.bounded_scope(builder, |ui| {
            let options: Vec<_> = Appearance::ALL
                .into_iter()
                .map(|choice| {
                    let icon = match choice {
                        Appearance::Light => icons::SUN,
                        Appearance::Dark => icons::MOON,
                        Appearance::MatchSystem => icons::DESKTOP,
                    };
                    (choice, choice.title_in(lang), Some(icon))
                })
                .collect();
            common::segmented_with_icons(ui, &options, &mut appearance);
        });
    });
    if appearance != preferences.appearance {
        app.set_appearance(appearance);
    }

    let current_language = app.language_choice();
    let language_title = lang.pick("Language", "Langue", "Idioma");
    let mut chosen_language = None;
    card_group(ui, language_title, |ui| {
        ui.horizontal(|ui| {
            field_label(ui, language_title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let current_label = current_language.title_in(lang);
                let trigger = Btn::new(current_label)
                    .variant(Variant::Outline)
                    .size(Size::Sm)
                    .show(ui);
                ui.ctx().accesskit_node_builder(trigger.id, |node| {
                    node.set_role(Role::ComboBox);
                    node.set_label(language_title);
                    node.set_value(current_label);
                });
                egui::Popup::menu(&trigger)
                    .width(220.0)
                    .frame(common::menu_frame(ui.ctx()))
                    .align(egui::RectAlign::BOTTOM_END)
                    .gap(SPACE_4)
                    .show(|ui| {
                        ui.set_width(212.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for choice in LanguageChoice::ALL {
                            if common::menu_item(
                                ui,
                                None,
                                choice.title_in(lang),
                                None,
                                choice == current_language,
                                true,
                            )
                            .clicked()
                            {
                                chosen_language = Some(choice);
                                ui.close();
                            }
                        }
                    });
            });
        });
    });
    if let Some(choice) = chosen_language {
        app.set_language(choice);
    }

    let login = &settings.open_at_login;
    let mut enabled = login.enabled.unwrap_or(false);
    let mut login_changed = false;
    card_group(
        ui,
        lang.pick("Behavior", "Comportement", "Comportamiento"),
        |ui| {
            login_changed = switch_field(
                ui,
                lang.pick(
                    "Open at login",
                    "Ouvrir à la session",
                    "Abrir al iniciar sesión",
                ),
                None,
                &mut enabled,
                login.enabled.is_some(),
                login.problem.as_deref(),
            );
        },
    );
    if login_changed {
        app.set_open_at_login(enabled);
    }

    card_group(
        ui,
        lang.pick("Updates", "Mises à jour", "Actualizaciones"),
        |ui| {
            crate::updates::update_settings(ui, app);
        },
    );
}

fn switch_icon_row(ui: &mut Ui, icon: Icon, label: &str, on: &mut bool, enabled: bool) -> bool {
    let palette = Palette::of(ui.ctx());
    let mut changed = false;
    ui.horizontal(|ui| {
        let icon_rect = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover()).0;
        icons::paint(
            ui.painter(),
            icon,
            icon_rect,
            palette.muted_foreground,
            false,
        );
        ui.add_space(SPACE_4);
        field_label(ui, label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = common::switch(ui, on, label, enabled).changed();
        });
    });
    changed
}

fn interface(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let preferences = *app.preferences();
    let mut files = preferences.files_in_every_sidebar;
    let mut extensions = preferences.show_file_extensions;
    let mut files_changed = false;
    let mut extensions_changed = false;
    card_group(
        ui,
        lang.pick("Sidebar", "Barre latérale", "Barra lateral"),
        |ui| {
            files_changed = switch_field(
                ui,
                lang.pick(
                    "Files in plugin sidebars",
                    "Fichiers dans les barres d'extensions",
                    "Archivos en barras de complementos",
                ),
                None,
                &mut files,
                true,
                None,
            );
            ui.separator();
            extensions_changed = switch_field(
                ui,
                lang.pick(
                    "File extensions",
                    "Extensions de fichiers",
                    "Extensiones de archivo",
                ),
                None,
                &mut extensions,
                true,
                None,
            );
        },
    );
    if files_changed {
        app.set_files_in_every_sidebar(files);
    }
    if extensions_changed {
        app.set_show_file_extensions(extensions);
    }

    if app.workspace().is_none() {
        return;
    }

    let plugin_pages: Vec<(String, String)> = app
        .all_pages()
        .into_iter()
        .filter(|page| page.id != FILES_PAGE)
        .map(|page| (page.id.clone(), page.title.clone()))
        .collect();
    if !plugin_pages.is_empty() {
        let mut toggled = None;
        let mut reset_order = false;
        let has_custom_order = app.has_custom_rail_order();
        card_group(
            ui,
            lang.pick("Sidebar rail", "Barre d'icônes", "Barra de navegación"),
            |ui| {
                for (index, (id, title)) in plugin_pages.iter().enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    let mut visible = app.is_rail_page_visible(id);
                    if switch_icon_row(
                        ui,
                        crate::side_panel::page_icon(app, id),
                        title,
                        &mut visible,
                        true,
                    ) {
                        toggled = Some((id.clone(), visible));
                    }
                }
                if has_custom_order {
                    ui.separator();
                    reset_order = Btn::new(lang.pick(
                        "Reset order",
                        "Réinitialiser l'ordre",
                        "Restablecer orden",
                    ))
                    .variant(Variant::Outline)
                    .size(Size::Sm)
                    .show(ui)
                    .clicked();
                }
            },
        );
        if let Some((id, visible)) = toggled {
            app.set_rail_page_visible(&id, visible);
        }
        if reset_order {
            app.reset_rail_order();
        }
    }

    let actions = app.all_create_actions();
    if !actions.is_empty() {
        let visible_count = actions
            .iter()
            .filter(|action| app.is_create_action_visible(&action.command_id))
            .count();
        let mut toggled = None;
        card_group(
            ui,
            lang.pick("New menu", "Menu Nouveau", "Menú Nuevo"),
            |ui| {
                for (index, action) in actions.iter().enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    let mut visible = app.is_create_action_visible(&action.command_id);
                    let enabled = !(visible && visible_count <= 1);
                    if switch_icon_row(
                        ui,
                        crate::workspace::create_action_icon(action.icon),
                        &action.label,
                        &mut visible,
                        enabled,
                    ) {
                        toggled = Some((action.command_id.clone(), visible));
                    }
                }
            },
        );
        if let Some((command_id, visible)) = toggled {
            app.set_create_action_visible(&command_id, visible);
        }
    }
}

/// The Editor section. `spelling` says whether the system has a spell
/// checker to turn on.
fn editor(ui: &mut Ui, app: &mut App, spelling: bool) {
    let lang = app.lang();
    let current = *app.preferences();
    let mut editor_font = current.editor_font;
    let mut text_size = current.text_size;
    let mut line_width = current.line_width;
    let mut spell_check = current.spell_check;
    let mut spelling_changed = false;

    card_group(
        ui,
        lang.pick("Typography", "Typographie", "Tipografía"),
        |ui| {
            field(
                ui,
                lang.pick("Font", "Police", "Fuente"),
                Role::RadioGroup,
                |ui| {
                    let options: Vec<_> = EditorFont::ALL
                        .into_iter()
                        .map(|choice| (choice, choice.title_in(lang)))
                        .collect();
                    common::segmented(ui, &options, &mut editor_font);
                },
            );
            ui.separator();
            field(
                ui,
                lang.pick("Text size", "Taille du texte", "Tamaño del texto"),
                Role::RadioGroup,
                |ui| {
                    let options: Vec<_> = TextSize::ALL
                        .into_iter()
                        .map(|choice| (choice, choice.title_in(lang)))
                        .collect();
                    common::segmented(ui, &options, &mut text_size);
                },
            );
            ui.separator();
            field(
                ui,
                lang.pick("Line width", "Largeur des lignes", "Ancho de línea"),
                Role::RadioGroup,
                |ui| {
                    let options: Vec<_> = LineWidth::ALL
                        .into_iter()
                        .map(|choice| (choice, choice.title_in(lang)))
                        .collect();
                    common::segmented(ui, &options, &mut line_width);
                },
            );
        },
    );

    if editor_font != current.editor_font {
        app.set_editor_font(editor_font);
    }
    if text_size != current.text_size {
        app.set_text_size(text_size);
    }
    if line_width != current.line_width {
        app.set_line_width(line_width);
    }

    if spelling {
        card_group(ui, lang.pick("Writing", "Rédaction", "Escritura"), |ui| {
            spelling_changed = switch_field(
                ui,
                lang.pick(
                    "Check spelling",
                    "Vérifier l'orthographe",
                    "Revisar ortografía",
                ),
                None,
                &mut spell_check,
                true,
                None,
            );
        });
        if spelling_changed {
            app.set_spell_check(spell_check);
        }
    }
}

/// The empty state for a section that needs an open workspace.
fn no_workspace(ui: &mut Ui, lang: app_core::i18n::Lang) {
    common::empty_state(
        ui,
        None,
        lang.pick(
            "No workspace open",
            "Aucun espace de travail ouvert",
            "Ningún espacio de trabajo abierto",
        ),
        Some(lang.pick(
            "Open a folder to manage workspace settings.",
            "Ouvrez un dossier pour gérer les réglages de l'espace.",
            "Abre una carpeta para configurar el espacio de trabajo.",
        )),
    );
}

/// The Workspace section: the folder location and the platform's reveal
/// action, followed by Ignored files so both live in one place.
fn workspace(ui: &mut Ui, app: &mut App, view: &mut SettingsView) {
    let lang = app.lang();
    let Some(workspace) = app.workspace() else {
        no_workspace(ui, lang);
        return;
    };
    let root = workspace.root().to_owned();
    let reveal_label = app.platform().reveal_label_in(lang);
    let palette = Palette::of(ui.ctx());
    let mut reveal = false;
    card_group(ui, lang.pick("Folder", "Dossier", "Carpeta"), |ui| {
        ui.add(
            egui::Label::new(
                RichText::new(&root)
                    .size(BODY_SIZE)
                    .color(palette.muted_foreground),
            )
            .selectable(true)
            .wrap(),
        );
        reveal = Btn::new(reveal_label)
            .icon(icons::FOLDER_OPEN)
            .show(ui)
            .clicked();
    });
    if reveal {
        app.reveal_workspace();
    }
    let current_location = app.new_note_location().clone();
    let folders = app.workspace_folders();
    let current_folder_label = lang.pick("Current folder", "Dossier actuel", "Carpeta actual");
    let root_label = lang.pick("Workspace root", "Racine de l'espace", "Raíz del espacio");
    let save_in_label = lang.pick("Save in", "Enregistrer dans", "Guardar en");
    let location_label = match &current_location {
        NewNoteLocation::CurrentFolder => current_folder_label.to_owned(),
        NewNoteLocation::WorkspaceRoot => root_label.to_owned(),
        NewNoteLocation::Folder(path) => path.clone(),
    };
    let mut chosen_location = None;
    card_group(
        ui,
        lang.pick("New notes", "Nouvelles notes", "Notas nuevas"),
        |ui| {
            ui.horizontal(|ui| {
                field_label(ui, save_in_label);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let trigger = Btn::new(&location_label)
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .show(ui);
                    ui.ctx().accesskit_node_builder(trigger.id, |node| {
                        node.set_role(Role::ComboBox);
                        node.set_label(save_in_label);
                        node.set_value(location_label.clone());
                    });
                    egui::Popup::menu(&trigger)
                        .width(240.0)
                        .frame(common::menu_frame(ui.ctx()))
                        .align(egui::RectAlign::BOTTOM_END)
                        .gap(SPACE_4)
                        .show(|ui| {
                            ui.set_width(232.0);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            if common::menu_item(
                                ui,
                                None,
                                current_folder_label,
                                None,
                                current_location == NewNoteLocation::CurrentFolder,
                                true,
                            )
                            .clicked()
                            {
                                chosen_location = Some(NewNoteLocation::CurrentFolder);
                                ui.close();
                            }
                            if common::menu_item(
                                ui,
                                None,
                                root_label,
                                None,
                                current_location == NewNoteLocation::WorkspaceRoot,
                                true,
                            )
                            .clicked()
                            {
                                chosen_location = Some(NewNoteLocation::WorkspaceRoot);
                                ui.close();
                            }
                            if !folders.is_empty() {
                                common::menu_separator(ui);
                                egui::ScrollArea::vertical()
                                    .max_height(300.0)
                                    .show(ui, |ui| {
                                        for folder in &folders {
                                            let selected = matches!(
                                                &current_location,
                                                NewNoteLocation::Folder(path) if path == folder
                                            );
                                            if common::menu_item(
                                                ui,
                                                Some(icons::FOLDER),
                                                folder,
                                                None,
                                                selected,
                                                true,
                                            )
                                            .clicked()
                                            {
                                                chosen_location =
                                                    Some(NewNoteLocation::Folder(folder.clone()));
                                                ui.close();
                                            }
                                        }
                                    });
                            }
                        });
                });
            });
        },
    );
    if let Some(location) = chosen_location {
        app.set_new_note_location(location);
    }
    card_group(
        ui,
        lang.pick("Ignored files", "Fichiers ignorés", "Archivos ignorados"),
        |ui| {
            description(
                ui,
                lang.pick(
                    "Uses .gitignore patterns.",
                    "Utilise les motifs .gitignore.",
                    "Usa patrones .gitignore.",
                ),
            );
            crate::ignored_files::page(ui, app, &mut view.ignored);
        },
    );
}

/// The Sync section: folder sync status & conflicts, followed by People &
/// sharing.
fn sync_section(ui: &mut Ui, app: &mut App, view: &mut SettingsView) {
    let lang = app.lang();
    crate::members::waiting(ui, app);
    crate::folder_sync::section(ui, app);
    crate::members::refresh_once(app, &mut view.members);
    // Until this workspace syncs there is nobody to show, and the section
    // above says how to start.
    if app.members().unavailable.is_none() {
        card_group(ui, lang.pick("People", "Membres", "Personas"), |ui| {
            crate::members::section(ui, app, &mut view.members);
        });
    }
}

/// The External tools section: the MCP configuration for the open workspace
/// with Copy and Test connection inside one clean card.
fn ai_tools(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let Some(setup) = app.mcp_setup() else {
        no_workspace(ui, lang);
        return;
    };
    let palette = Palette::of(ui.ctx());
    let mut copy = false;
    let mut test = false;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(lang.pick("Configuration", "Configuration", "Configuración"));
    ui.bounded_scope(builder, |ui| {
        common::section_card(ui.ctx())
            .inner_margin(margin(SPACE_16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_12;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 90.0).max(120.0));
                        ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
                        field_label(
                            ui,
                            lang.pick(
                                "MCP configuration",
                                "Configuration MCP",
                                "Configuración MCP",
                            ),
                        );
                        description(
                            ui,
                            lang.pick(
                                "Paste into your assistant\u{2019}s MCP settings.",
                                "Collez-la dans les réglages MCP de votre assistant.",
                                "Pégala en los ajustes MCP de tu asistente.",
                            ),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        copy = Btn::new(lang.pick("Copy", "Copier", "Copiar"))
                            .icon(icons::COPY)
                            .size(Size::Sm)
                            .enabled(setup.configuration.is_ok())
                            .show(ui)
                            .clicked();
                    });
                });
                match &setup.configuration {
                    Ok(configuration) => {
                        Frame::new()
                            .fill(palette.muted)
                            .stroke(Stroke::new(HAIRLINE, palette.border))
                            .corner_radius(crate::theme::control_radius())
                            .inner_margin(margin(SPACE_16))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(configuration)
                                            .monospace()
                                            .size(SUPPORTING_SIZE),
                                    )
                                    .selectable(true)
                                    .wrap(),
                                );
                            });
                    }
                    Err(problem) => {
                        let builder = UiBuilder::new().accessibility_role(Role::Alert);
                        ui.bounded_scope(builder, |ui| {
                            ui.label(
                                RichText::new(lang.message(problem)).color(palette.destructive),
                            );
                        });
                    }
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_12;
                    let testing = setup.test == McpTest::Testing;
                    let configured = setup.configuration.is_ok();
                    test = Btn::new(lang.pick(
                        "Test connection",
                        "Tester la connexion",
                        "Probar conexión",
                    ))
                    .size(Size::Sm)
                    .enabled(configured && !testing)
                    .show(ui)
                    .clicked();
                    let (role, text, color) = match &setup.test {
                        McpTest::NotRun => return,
                        McpTest::Testing => (
                            Role::Status,
                            lang.pick(
                                "Testing\u{2026}",
                                "Test en cours\u{2026}",
                                "Probando\u{2026}",
                            )
                            .to_owned(),
                            palette.muted_foreground,
                        ),
                        McpTest::Works(server) => (
                            Role::Status,
                            match lang {
                                app_core::i18n::Lang::En => format!("Connected to {server}."),
                                app_core::i18n::Lang::Fr => format!("Connecté à {server}."),
                                app_core::i18n::Lang::Es => format!("Conectado a {server}."),
                            },
                            palette.foreground,
                        ),
                        McpTest::Failed(reason) => (
                            Role::Alert,
                            match (lang, lang.message(reason)) {
                                (app_core::i18n::Lang::En, reason) => {
                                    format!("Connection failed. {reason}")
                                }
                                (app_core::i18n::Lang::Fr, reason) => {
                                    format!("Échec de la connexion. {reason}")
                                }
                                (app_core::i18n::Lang::Es, reason) => {
                                    format!("Falló la conexión. {reason}")
                                }
                            },
                            palette.destructive,
                        ),
                    };
                    let builder = UiBuilder::new().accessibility_role(role);
                    ui.bounded_scope(builder, |ui| {
                        ui.label(RichText::new(text).size(BODY_SIZE).color(color));
                    });
                });
            });
    });
    if copy {
        app.copy_mcp_configuration();
    }
    if test {
        app.test_mcp_connection();
    }
}

/// One row of the About list: a label on the left and its value on the right.
fn about_row(ui: &mut Ui, label: &str, value: impl FnOnce(&mut Ui)) {
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(label);
    ui.bounded_scope(builder, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 20.0;
            ui.label(RichText::new(label).size(BODY_SIZE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), value);
        });
    });
}

fn about(ui: &mut Ui, app: &mut App) {
    let palette = Palette::of(ui.ctx());
    let mut copy = false;
    let mut opened = None;
    let value = |text: String| {
        move |ui: &mut Ui| {
            ui.label(
                RichText::new(text)
                    .size(BODY_SIZE)
                    .color(palette.muted_foreground),
            );
        }
    };
    common::section_card(ui.ctx())
        .inner_margin(margin(SPACE_16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = SPACE_12;
            let lang = app.lang();
            about_row(
                ui,
                lang.pick("Version", "Version", "Versión"),
                value(VERSION.to_owned()),
            );
            ui.separator();
            about_row(
                ui,
                lang.pick("License", "Licence", "Licencia"),
                value(LICENSE.to_owned()),
            );
            ui.separator();
            about_row(
                ui,
                lang.pick("Diagnostics", "Diagnostic", "Diagnóstico"),
                |ui| {
                    copy = Btn::new(lang.pick(
                        "Copy diagnostics",
                        "Copier le diagnostic",
                        "Copiar diagnóstico",
                    ))
                    .size(Size::Sm)
                    .show(ui)
                    .clicked();
                },
            );
        });
    ui.add_space(SPACE_24);
    ui.spacing_mut().item_spacing.y = SPACE_8;
    let lang = app.lang();
    let builder = UiBuilder::new()
        .accessibility_role(Role::List)
        .accessibility_label(lang.pick("Links", "Liens", "Enlaces"));
    ui.bounded_scope(builder, |ui| {
        for link in &ABOUT_LINKS {
            let title = about_link_title_in(link.title, lang);
            if common::link_item(ui, title, link.email().unwrap_or(link.url)).clicked() {
                opened = Some(link);
            }
        }
    });
    if copy {
        app.copy_diagnostics();
    }
    if let Some(link) = opened {
        app.open_about_link(link);
    }
}
