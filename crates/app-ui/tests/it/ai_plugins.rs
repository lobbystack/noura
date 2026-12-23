//! A plugin the AI built, through AccessKit: the question before it
//! installs says what it wants and names no folder or tool, its page
//! opens from the rail once you allow it, and its page in Settings says
//! Built by AI. `the_question_and_the_badge_render` draws both to PNG
//! files, as `renders` does.

use crate::{
    approval_sheet::{Script, send, shown, wait_for_sheet, words},
    renders::{leave, save, save_part, theme_name},
    support::{
        self,
        plugins::{CHAT, ORBS, built},
        scenes::{Draw, Scene, Stage},
        set_up_provider, settle, wait_until,
    },
};
use app_core::{Platform, settings_section};
use egui::{Theme, accesskit::Role};
use egui_kittest::kittest::Queryable;
use std::sync::Arc;

const MANIFEST: &str = r#"id = "sun-times"
name = "Sun times"
version = "0.1.0"
interface-version = "0.1.0"
entry = "plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "workspace-read"

[[capabilities]]
name = "views"

[[capabilities]]
name = "network"
hosts = ["api.sunrise-sunset.org"]
"#;

const ASKED: &str = "Build a plugin that shows sunrise and sunset";
const QUESTION: &str = "Sun times wants to connect to api.sunrise-sunset.org";

/// A chat whose AI built the plugin Sun times and asks to install it, or
/// `None` when the plugins aren't built.
fn asking(how: Draw) -> Option<Scene> {
    let component = built("hello_plugin")?;
    let stage = Stage::workspace("Garden").platform(Platform::MacOs);
    stage.write("build/sun-times/plugin.toml", MANIFEST);
    std::fs::write(
        stage.folder().join("build/sun-times/plugin.wasm"),
        component,
    )
    .unwrap();
    stage.install(&[CHAT, ORBS], true)?;
    set_up_provider(stage.app_data());
    let stage = stage.on_launch(|app| {
        app.set_ai_client(Arc::new(Script::new(vec![(
            "install_plugin",
            serde_json::json!({ "folder": "build/sun-times" }),
        )])));
    });
    let mut scene = stage.draw(how);
    let harness = &mut scene.harness;
    harness
        .state_mut()
        .app_mut()
        .set_ai_suggestions(false)
        .unwrap();
    settle(harness);
    send(harness, ASKED);
    wait_for_sheet(harness, QUESTION);
    Some(scene)
}

/// Allow the install, and wait for the plugin's page in the rail.
fn allow(harness: &mut support::kit::Ui) {
    harness
        .get_by_role_and_label(Role::AlertDialog, QUESTION)
        .get_by_role_and_label(Role::Button, "Allow")
        .click();
    wait_until(harness, |harness| {
        harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .query_by_role_and_label(Role::Link, "Hello")
            .is_some()
    });
}

fn open_details(harness: &mut support::kit::Ui) {
    let app = harness.state_mut().app_mut();
    app.open_settings_at(settings_section::PLUGINS);
    settle(harness);
    harness
        .state_mut()
        .app_mut()
        .show_plugin_details(Some("sun-times"));
    settle(harness);
}

#[test]
fn you_allow_what_it_wants_then_find_its_page_and_its_badge() {
    let Some(mut scene) = asking(Draw::Window {
        theme: Theme::Light,
        gpu: false,
    }) else {
        return;
    };
    let harness = &mut scene.harness;
    let sheet = harness.get_by_role_and_label(Role::AlertDialog, QUESTION);
    let lines = shown(&sheet);
    assert_eq!(lines[0], QUESTION);
    assert!(lines[1].ends_with(ASKED), "{lines:?}");
    let all = words(&sheet);
    for raw in ["build/sun-times", "install_plugin", "wasm", "plugin.toml"] {
        assert!(!all.iter().any(|word| word.contains(raw)), "{all:?}");
    }
    // The answer counts for this build only.
    assert!(
        sheet
            .query_by_role_and_label(Role::Button, "More ways to allow")
            .is_none()
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    allow(harness);
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, "Hello")
        .click();
    settle(harness);

    open_details(harness);
    harness.get_by_label("Built by AI");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness
        .get_by_role_and_label(Role::Button, "Uninstall")
        .click();
    settle(harness);
    let dialog = harness.get_by_role_and_label(Role::Dialog, "Uninstall Sun times");
    assert!(
        shown(&dialog).contains(
            &"Removes the plugin from this workspace. The files it wrote stay.".to_owned()
        )
    );
    dialog
        .get_by_role_and_label(Role::Button, "Uninstall")
        .click();
    settle(harness);
    let pages = harness.get_by_role_and_label(Role::Navigation, "Pages");
    assert!(pages.query_by_role_and_label(Role::Link, "Hello").is_none());
}

#[test]
#[ignore = "draws the question and the badge to PNG files, which needs a GPU"]
fn the_question_and_the_badge_render() {
    for theme in [Theme::Light, Theme::Dark] {
        let Some(mut scene) = asking(Draw::Window { theme, gpu: true }) else {
            return;
        };
        let harness = &mut scene.harness;
        leave(harness);
        let sheet = harness
            .get_by_role_and_label(Role::AlertDialog, QUESTION)
            .rect()
            .expand(40.0);
        save_part(
            harness,
            &format!("ai-plugin-question-{}", theme_name(theme)),
            sheet,
        );
        allow(harness);
        settle(harness);
        leave(harness);
        save(harness, "ai-plugin-installed", theme);
        open_details(harness);
        leave(harness);
        save(harness, "ai-plugin-badge", theme);
    }
}
