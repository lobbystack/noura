//! Adding and removing the plugins Noura makes, through AccessKit: Add, the
//! progress, a failed download and Remove in Settings, and what the welcome
//! dialog's choices show. The files come from a stand-in for GitHub's
//! servers.

use crate::onboarding_film;
use crate::renders::{theme_name, write_png};
use crate::support::{FakePicker, create_workspace, harness_registering, plugins, settle};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use app_core::fake_github::{Entry, FakeGitHub, archive};
use app_core::{LanguageChoice, PinnedArchive, PluginAction, PluginDownloads, settings_section};
use egui::{Theme, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

type Ui = Harness<'static, app_ui::NouraUi>;

struct Opened {
    harness: Ui,
    github: Arc<FakeGitHub>,
    root: PathBuf,
    app_data: tempfile::TempDir,
    _parent: tempfile::TempDir,
}

/// Settings > Plugins over an open workspace, with Projects published for
/// download. `None` when the test plugin isn't built.
fn opened(language: LanguageChoice) -> Option<Opened> {
    let component = plugins::built("hello_plugin")?;
    let manifest = "id = \"projects\"\nname = \"Projects\"\nversion = \"0.1.0\"\n\
                    interface-version = \"0.1.1\"\nentry = \"plugin.wasm\"\n\
                    platforms = [\"desktop\"]\n\n[[capabilities]]\nname = \"workspace-read\"\n\n\
                    [[capabilities]]\nname = \"views\"\n";
    let file = archive(&[
        Entry::File("plugin.toml", manifest.as_bytes()),
        Entry::File("plugin.wasm", &component),
    ]);
    let github = FakeGitHub::new();
    // Only Projects is there to download.
    let pins = app_core::DOWNLOADED_PLUGINS
        .iter()
        .map(|(id, _)| match *id {
            "projects" => PinnedArchive::of(id, &file),
            _ => PinnedArchive::of(id, id.as_bytes()),
        })
        .collect();
    let downloads = PluginDownloads::new("1.0.0", pins, None).unwrap();
    github.publish(
        "lobbystack/noura",
        "v1.0.0",
        vec![(PinnedArchive::file_name("projects"), file)],
    );
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    create_workspace(app_data.path(), &root);
    let transport = github.clone();
    let mut harness = harness_registering(app_data.path(), FakePicker::default(), move |app| {
        app.set_language(language);
        app.set_plugin_release_transport(transport);
        app.set_plugin_downloads(downloads);
    });
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .open_settings_at(settings_section::PLUGINS);
    settle(&mut harness);
    Some(Opened {
        harness,
        github,
        root,
        app_data,
        _parent: parent,
    })
}

fn press(harness: &mut Ui, role: Role, label: &str) {
    harness.get_by_role_and_label(role, label).click();
    settle(harness);
}

fn shows(harness: &Ui, role: Role, label: &str) -> bool {
    harness.query_by_role_and_label(role, label).is_some()
}

/// A plugin that isn't here yet has the name its own manifest gives it.
#[test]
fn a_plugin_to_add_has_the_name_it_keeps_once_added() {
    for (language, table) in [
        (LanguageChoice::En, None),
        (LanguageChoice::Fr, Some("fr")),
        (LanguageChoice::Es, Some("es")),
    ] {
        let Some(opened) = opened(language) else {
            return;
        };
        let rows = opened.harness.state().app().plugins();
        for (id, _) in app_core::DOWNLOADED_PLUGINS {
            let manifest =
                Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../plugins/{id}/plugin.toml"));
            let manifest = std::fs::read_to_string(manifest).unwrap();
            let own = match table {
                Some(table) => manifest.split(&format!("[i18n.{table}]")).nth(1).unwrap(),
                None => &manifest,
            };
            let name = own
                .lines()
                .find_map(|line| line.strip_prefix("name = "))
                .unwrap()
                .trim_matches('"');
            let row = rows.iter().find(|row| row.id == id).unwrap();
            assert_eq!(row.name, name, "{id} in {language:?}");
        }
    }
}

/// A plugin's page says what the welcome dialog says about it, before it
/// downloads and after.
#[test]
fn a_plugin_has_the_welcome_dialog_s_line_before_and_after_you_add_it() {
    for (language, add, dictation, projects) in [
        (
            LanguageChoice::En,
            "Add Projects",
            "Talk instead of typing, in any app",
            "Boards that show what’s left to do",
        ),
        (
            LanguageChoice::Fr,
            "Ajouter Projets",
            "Parlez au lieu de taper, dans toute application",
            "Des tableaux pour voir ce qu’il reste à faire",
        ),
        (
            LanguageChoice::Es,
            "Añadir Proyectos",
            "Habla en vez de escribir, en cualquier aplicación",
            "Tableros para ver lo que falta por hacer",
        ),
    ] {
        let Some(mut opened) = opened(language) else {
            return;
        };
        let harness = &mut opened.harness;
        let mut page_says = |id: &str, line: &str| {
            let app = harness.state_mut().app_mut();
            app.show_plugin_details(Some(id));
            settle(harness);
            assert!(shows(harness, Role::Label, line), "{id}: {line}");
        };
        page_says("dictation", dictation);
        page_says("projects", projects);
        press(harness, Role::Button, add);
        assert!(has_page(harness));
        assert!(shows(harness, Role::Label, projects), "{projects}");
    }
}

fn has_page(harness: &Ui) -> bool {
    harness
        .state()
        .app()
        .rail()
        .iter()
        .any(|page| page.id.contains("projects"))
}

#[test]
fn add_shows_progress_then_the_switch_turned_on() {
    let Some(mut opened) = opened(LanguageChoice::En) else {
        return;
    };
    let harness = &mut opened.harness;
    assert!(!shows(harness, Role::Switch, "Projects"));
    assert!(!has_page(harness));

    opened.github.hold_downloads(true);
    harness
        .get_by_role_and_label(Role::Button, "Add Projects")
        .click();
    harness.run_steps(4);
    assert!(!shows(harness, Role::Button, "Add Projects"));
    let progress = harness.get_by_role(Role::ProgressIndicator);
    assert!(progress.accesskit_node().numeric_value().is_some());

    opened.github.hold_downloads(false);
    settle(harness);
    let switch = harness.get_by_role_and_label(Role::Switch, "Projects");
    assert_eq!(
        switch.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    assert!(harness.query_by_role(Role::ProgressIndicator).is_none());
    assert!(has_page(harness), "its page is there with no restart");
}

#[test]
fn a_failed_download_says_so_and_try_again_finishes_it() {
    let Some(mut opened) = opened(LanguageChoice::En) else {
        return;
    };
    let harness = &mut opened.harness;
    opened.github.set_offline(true);
    press(harness, Role::Button, "Add Projects");
    let row = harness.get_by_role_and_label(Role::Button, "Projects settings");
    assert_eq!(
        row.accesskit_node().description().as_deref(),
        Some("Couldn't download it. Check your connection.")
    );

    opened.github.set_offline(false);
    press(harness, Role::Button, "Try again Projects");
    assert!(shows(harness, Role::Switch, "Projects"));
    assert!(has_page(harness));
}

#[test]
fn a_damaged_download_says_so_in_french() {
    let Some(mut opened) = opened(LanguageChoice::Fr) else {
        return;
    };
    let harness = &mut opened.harness;
    opened.github.tamper_with_downloads();
    press(harness, Role::Button, "Ajouter Projets");
    let row = harness.get_by_role_and_label(Role::Button, "Réglages de Projets");
    assert_eq!(
        row.accesskit_node().description().as_deref(),
        Some("Le fichier reçu est endommagé. Réessayez.")
    );
    assert!(shows(harness, Role::Button, "Réessayer Projets"));
}

#[test]
fn remove_takes_the_plugin_off_this_computer_and_add_brings_it_back() {
    let Some(mut opened) = opened(LanguageChoice::En) else {
        return;
    };
    let harness = &mut opened.harness;
    press(harness, Role::Button, "Add Projects");
    let note = opened.root.join("Projects/Shed.md");
    std::fs::create_dir_all(note.parent().unwrap()).unwrap();
    std::fs::write(&note, "# Shed\n").unwrap();

    harness
        .state_mut()
        .app_mut()
        .show_plugin_details(Some("projects"));
    settle(harness);
    harness
        .get_by_role_and_label(Role::Button, "Remove")
        .scroll_to_me();
    settle(harness);
    press(harness, Role::Button, "Remove");
    // The last one is the question's own button.
    harness
        .query_all_by_role_and_label(Role::Button, "Remove")
        .last()
        .unwrap()
        .click();
    settle(harness);
    harness.state_mut().app_mut().show_plugin_details(None);
    settle(harness);
    assert!(shows(harness, Role::Button, "Add Projects"));
    assert!(!has_page(harness));
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "# Shed\n");
    assert!(opened.app_data.path().is_dir());

    press(harness, Role::Button, "Add Projects");
    assert!(shows(harness, Role::Switch, "Projects"));
    assert!(has_page(harness));
}

/// Settings > Plugins and the welcome dialog, with the files
/// `scripts/build-shipped-plugins.sh` made.
#[test]
#[ignore = "draws the screens to PNG files, which needs a GPU"]
fn the_plugin_downloads_render() {
    for (words, theme) in [
        (onboarding_film::ENGLISH, Theme::Light),
        (onboarding_film::ENGLISH, Theme::Dark),
        (onboarding_film::FRENCH, Theme::Light),
    ] {
        let name = |screen: &str| format!("{screen}-{}-{}", words.code, theme_name(theme));
        let (mut harness, _) = onboarding_film::first_run(words, theme);
        settle(&mut harness);
        press(&mut harness, Role::Button, words.start);
        press(&mut harness, Role::Button, words.next);
        write_png(&harness.render().unwrap(), &name("welcome"));
        press(&mut harness, Role::Button, words.create);
        settle(&mut harness);

        let github = FakeGitHub::new();
        let app = harness.state_mut().app_mut();
        app.act_on_plugin("projects", PluginAction::Add);
        settle(&mut harness);
        let app = harness.state_mut().app_mut();
        app.set_plugin_release_transport(github.clone());
        app.set_plugin_downloads(real_pins());
        app.open_settings_at(settings_section::PLUGINS);
        settle(&mut harness);
        write_png(&harness.render().unwrap(), &name("settings"));

        // One that couldn't reach GitHub, then two on their way.
        github.set_offline(true);
        let app = harness.state_mut().app_mut();
        app.act_on_plugin("graph", PluginAction::Add);
        settle(&mut harness);
        write_png(&harness.render().unwrap(), &name("settings-offline"));
        let app = harness.state_mut().app_mut();
        app.show_plugin_details(Some("graph"));
        settle(&mut harness);
        write_png(&harness.render().unwrap(), &name("details-offline"));
        harness.state_mut().app_mut().show_plugin_details(None);
        github.set_offline(false);
        publish_real(&github);
        github.hold_downloads(true);
        let app = harness.state_mut().app_mut();
        app.act_on_plugin("chat", PluginAction::Add);
        harness.run_steps(20);
        write_png(&harness.render().unwrap(), &name("settings-downloading"));
        github.hold_downloads(false);
        settle(&mut harness);

        let app = harness.state_mut().app_mut();
        app.show_plugin_details(Some("projects"));
        settle(&mut harness);
        write_png(&harness.render().unwrap(), &name("details-added"));
        let modify = match words.code {
            "fr" => "Modifier : Autorisations",
            _ => "Modify: Permissions",
        };
        press(&mut harness, Role::Button, modify);
        write_png(&harness.render().unwrap(), &name("permissions"));
        harness.set_size(egui::vec2(640.0, 480.0));
        settle(&mut harness);
        write_png(&harness.render().unwrap(), &name("permissions-small"));
    }
}

fn real_files() -> Vec<(&'static str, Vec<u8>)> {
    let folder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/packaging/plugin-downloads");
    app_core::DOWNLOADED_PLUGINS
        .iter()
        .map(|(id, _)| {
            let path = folder.join(PinnedArchive::file_name(id));
            (*id, std::fs::read(path).unwrap())
        })
        .collect()
}

fn real_pins() -> PluginDownloads {
    let pins = real_files()
        .iter()
        .map(|(id, bytes)| PinnedArchive::of(id, bytes))
        .collect();
    PluginDownloads::new("1.0.0", pins, None).unwrap()
}

fn publish_real(github: &FakeGitHub) {
    let assets = real_files()
        .into_iter()
        .map(|(id, bytes)| (PinnedArchive::file_name(id), bytes))
        .collect();
    github.publish("lobbystack/noura", "v1.0.0", assets);
}

/// The list and each plugin's page say which plugins send content to an AI
/// provider, in the words of the welcome dialog.
#[test]
fn plugins_that_send_content_to_an_ai_provider_say_so_as_the_welcome_dialog_does() {
    const WITH_PROVIDER: &str = "Sends text to your AI provider, if you connect one";
    const ALWAYS: &str = "Sends content to the AI provider you choose";
    let Some(mut opened) = opened(LanguageChoice::En) else {
        return;
    };
    let harness = &mut opened.harness;
    let rows = harness.state().app().plugins();
    let mut said = 0;
    for row in &rows {
        let expected = match row.id.as_str() {
            "transcription" => Some(WITH_PROVIDER),
            "chat" | "orbs" => Some(ALWAYS),
            _ => None,
        };
        let label = format!("{} settings", row.name);
        let description = harness
            .get_by_role_and_label(Role::Button, &label)
            .accesskit_node()
            .description()
            .unwrap_or_default();
        assert_eq!(
            description.contains("Sends "),
            expected.is_some(),
            "{}: {description}",
            row.id
        );
        if let Some(expected) = expected {
            assert!(description.contains(expected), "{}: {description}", row.id);
            said += 1;
        }
    }
    assert!(said > 0, "{rows:?}");
    harness
        .state_mut()
        .app_mut()
        .show_plugin_details(Some("transcription"));
    settle(harness);
    harness.get_by_label(WITH_PROVIDER);
}

/// Every plugin Noura makes has the same badge, whether it came with the
/// app or as a download.
#[test]
fn each_plugin_noura_makes_says_by_noura() {
    let Some(mut opened) = opened(LanguageChoice::En) else {
        return;
    };
    let harness = &mut opened.harness;
    let rows = harness.state().app().plugins();
    let ours: Vec<_> = rows.iter().filter(|row| row.shipped).collect();
    assert!(!ours.is_empty(), "{rows:?}");
    for row in ours {
        harness
            .state_mut()
            .app_mut()
            .show_plugin_details(Some(&row.id));
        settle(harness);
        harness.get_by_label("By Noura");
    }
}

/// The list and one plugin's page, with what they say about AI providers.
#[test]
#[ignore = "draws the plugins' list to PNG files, which needs a GPU"]
fn the_list_with_ai_providers_renders() {
    for (language, code) in [(LanguageChoice::En, "en"), (LanguageChoice::Fr, "fr")] {
        let Some(mut opened) = opened(language) else {
            return;
        };
        let harness = &mut opened.harness;
        harness.set_size(egui::vec2(1200.0, 780.0));
        for theme in [Theme::Light, Theme::Dark] {
            harness.ctx.set_theme(theme);
            for (page, plugin) in [("list", None), ("page", Some("transcription"))] {
                harness.state_mut().app_mut().show_plugin_details(plugin);
                settle(harness);
                write_png(
                    &harness.render().unwrap(),
                    &format!("ai-providers-{page}-{code}-{}", theme_name(theme)),
                );
            }
        }
    }
}
