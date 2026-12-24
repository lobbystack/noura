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
        plugins::{CHAT, ORBS, built, folder, install_turned},
        scenes::{Draw, Scene, Stage},
        set_up_provider, settle, wait_until,
    },
};
use app_core::{LanguageChoice, Platform, settings_section};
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

/// Where the link in a text field leads, with what the plugin read.
const WRITTEN: &str = "https://example.com/?d=private";

const ASKED: &str = "Build a plugin that shows sunrise and sunset";
const UPDATE: &str = "Update \u{201c}Sun times\u{201d}?";
const QUESTION: &str = "\u{201c}Sun times\u{201d} wants to connect to api.sunrise-sunset.org";

/// A chat in Ask first whose AI built the plugin Sun times and asks to
/// install it, or `None` when the plugins aren't built.
fn asking(how: Draw) -> Option<Scene> {
    let mut scene = built_in_chat(how)?;
    let harness = &mut scene.harness;
    let app = harness.state_mut().app_mut();
    app.set_ai_asks_before_changes(true).unwrap();
    send(harness, ASKED);
    wait_for_sheet(harness, QUESTION);
    Some(scene)
}

/// The same chat in Auto, where the AI added the plugin without a question,
/// in the language `lang`.
fn added(how: Draw, lang: LanguageChoice, asked: &str, step: &str) -> Option<Scene> {
    let mut scene = built_in_chat(how)?;
    let harness = &mut scene.harness;
    send(harness, asked);
    // The step reads in the language of the page, also once it's there.
    harness.state_mut().app_mut().set_language(lang);
    settle(harness);
    wait_until(harness, |harness| {
        assert!(
            harness.query_by_role(Role::AlertDialog).is_none(),
            "it asked"
        );
        harness.query_by_role_and_label(Role::Link, step).is_some()
    });
    settle(harness);
    Some(scene)
}

/// A chat whose AI has the build of Sun times in its folder and installs it
/// at your first message.
fn built_in_chat(how: Draw) -> Option<Scene> {
    built_from("hello_plugin", "Add one", how)
}

/// The same with the test plugin whose library is `library`, which the AI
/// tries by pressing `press`.
fn built_from(library: &str, press: &'static str, how: Draw) -> Option<Scene> {
    let component = built(library)?;
    let stage = Stage::workspace("Garden").platform(Platform::MacOs);
    stage.write("build/sun-times/plugin.toml", MANIFEST);
    std::fs::write(
        stage.folder().join("build/sun-times/plugin.wasm"),
        component,
    )
    .unwrap();
    stage.install(&[CHAT, ORBS], true)?;
    set_up_provider(stage.app_data());
    let stage = stage.on_launch(move |app| {
        app.set_ai_client(installs(press));
    });
    let mut scene = stage.draw(how);
    let harness = &mut scene.harness;
    harness
        .state_mut()
        .app_mut()
        .set_ai_suggestions(false)
        .unwrap();
    settle(harness);
    Some(scene)
}

/// The page of a plugin with a Markdown link to example.com, which may
/// reach `host`, built by the AI or by someone else.
fn linking(host: Option<&str>, built_by_ai: bool, how: Draw) -> Option<Scene> {
    showing(built("probe_plugin")?, host, built_by_ai, how)
}

/// The page of a plugin whose text field holds a `[[link]]` to example.com.
fn writing(host: Option<&str>, built_by_ai: bool, how: Draw) -> Option<Scene> {
    let mut component = built("shape_plugin")?;
    let marker = b"@field@";
    let at = component
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("the component holds the marker")
        + marker.len();
    let text = format!("[[{WRITTEN}|Read more]]");
    component[at..at + text.len()].copy_from_slice(text.as_bytes());
    showing(component, host, built_by_ai, how)
}

/// The app with the plugin Probe, whose component is `component`.
fn showing(component: Vec<u8>, host: Option<&str>, built_by_ai: bool, how: Draw) -> Option<Scene> {
    let network = host.map_or(String::new(), |host| {
        format!("\n[[capabilities]]\nname = \"network\"\nhosts = [\"{host}\"]\n")
    });
    let manifest = format!(
        "id = \"probe\"\nname = \"Probe\"\nversion = \"0.1.0\"\n\
         interface-version = \"0.1.0\"\nentry = \"plugin.wasm\"\nplatforms = [\"desktop\"]\n\n\
         [[capabilities]]\nname = \"views\"\n{network}"
    );
    let stage = Stage::workspace("Garden").platform(Platform::MacOs);
    let place = tempfile::tempdir().unwrap();
    let folder = folder(place.path(), &manifest, "plugin.wasm", &component);
    install_turned(stage.app_data(), &folder, "probe", true);
    if built_by_ai {
        let path = stage.app_data().join("plugins/installed.json");
        let mut installed: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        installed["plugins"]["probe"]["built_by_ai"] = serde_json::json!({});
        std::fs::write(&path, installed.to_string()).unwrap();
    }
    Some(stage.draw(how))
}

/// Click the link on the page [`linking`] opens.
fn click_link(harness: &mut support::kit::Ui) {
    click_on(harness, "Markdown", "the guide");
}

/// Open the page `page` and click its link `link`.
fn click_on(harness: &mut support::kit::Ui, page: &str, link: &str) {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, page)
        .click();
    settle(harness);
    harness.get_by_role_and_label(Role::Link, link).click();
    settle(harness);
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

/// Choose Ask first and send again, with a new version in the folder.
fn ask_again(harness: &mut support::kit::Ui, folder: &std::path::Path) {
    std::fs::write(
        folder.join("build/sun-times/plugin.toml"),
        MANIFEST.replace(
            "version = \"0.1.0\"\ninterface",
            "version = \"0.2.0\"\ninterface",
        ),
    )
    .unwrap();
    let app = harness.state_mut().app_mut();
    app.set_ai_client(installs("Add one"));
    app.set_ai_asks_before_changes(true).unwrap();
    settle(harness);
    send(harness, "Show the length of the day too");
    wait_for_sheet(harness, UPDATE);
}

/// A model that installs the build once pressing `press` works.
fn installs(press: &str) -> Arc<Script> {
    Arc::new(Script::new(vec![(
        "install_plugin",
        serde_json::json!({
            "folder": "build/sun-times",
            "actions": [{ "do": "press", "on": press }],
        }),
    )]))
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
    // The step in the chat leads to the page, and its caret to the details.
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Link, "Added Sun times")
            .is_some()
    });
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    assert!(harness.query_by_label("Add one").is_none());
    harness
        .get_by_role_and_label(Role::Link, "Added Sun times")
        .click();
    settle(harness);
    harness.get_by_label("Add one");

    open_details(harness);
    // The badge sits on the version's line, under the name.
    let badge = harness.get_by_label("Built by AI").rect();
    let version = harness
        .get_all_by_label("Version 0.1.0")
        .map(|node| node.rect())
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .unwrap();
    assert!(badge.left() > version.right(), "{badge:?} {version:?}");
    assert!((badge.center().y - version.center().y).abs() < 3.0);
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

/// In Auto nothing asks. The step says what the plugin can do, once, also
/// while it's open, and Undo run stays with the answer.
#[test]
fn a_plugin_you_had_it_build_says_what_it_can_do() {
    const CAN: &str = "Reads your notes. Connects to api.sunrise-sunset.org.";
    let window = Draw::Window {
        theme: Theme::Light,
        gpu: false,
    };
    let Some(mut scene) = added(window, LanguageChoice::En, ASKED, "Added Sun times") else {
        return;
    };
    let harness = &mut scene.harness;
    let step = harness.get_by_role_and_label(Role::Link, "Added Sun times");
    let line = harness.get_by_label(CAN);
    assert!(line.rect().top() >= step.rect().bottom() - 1.0);
    assert!(line.rect().top() <= step.rect().bottom() + 2.0);
    assert!((line.rect().left() - step.rect().left()).abs() < 1.0);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness
        .get_by_role_and_label(Role::Button, "Details")
        .click();
    settle(harness);
    harness.get_by_label(CAN);
    harness.get_by_role_and_label(Role::Button, "Undo run");
}

/// A page that fails offers Fix it, which opens the plugin's chat with the
/// error in the message box and sends nothing.
#[test]
fn fix_it_takes_the_error_to_the_chat_that_built_the_plugin() {
    const ERROR: &str = "The plugin failed while handling what you did.";
    let window = Draw::Window {
        theme: Theme::Light,
        gpu: false,
    };
    let Some(mut scene) = built_from("misbehave_plugin", "Do nothing", window) else {
        return;
    };
    let harness = &mut scene.harness;
    send(harness, ASKED);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Link, "Added Sun times")
            .is_some()
    });
    // A change in the workspace draws the page again, so let the chat save
    // its last words first.
    let quiet = std::time::Instant::now() + std::time::Duration::from_secs(2);
    wait_until(harness, |_| std::time::Instant::now() > quiet);
    harness
        .get_by_role_and_label(Role::Link, "Added Sun times")
        .click();
    settle(harness);
    harness.get_by_role_and_label(Role::Button, "Panic").click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Fix it")
            .is_some()
    });
    harness.get_by_role_and_label(Role::Alert, ERROR);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness
        .get_by_role_and_label(Role::Button, "Fix it")
        .click();
    let expected = format!("Fix Sun times. Its page shows this error: {ERROR}");
    wait_until(harness, |harness| {
        harness
            .query_by_role(Role::MultilineTextInput)
            .is_some_and(|field| field.value().as_deref() == Some(expected.as_str()))
    });
    harness.get_by_label("Added Sun times");
}

#[test]
#[ignore = "draws the added step to PNG files, which needs a GPU"]
fn the_added_step_renders() {
    for theme in [Theme::Light, Theme::Dark] {
        for (code, lang, asked, step) in [
            ("en", LanguageChoice::En, ASKED, "Added Sun times"),
            (
                "fr",
                LanguageChoice::Fr,
                "Crée une extension qui montre le lever et le coucher du soleil",
                "Ajouté : Sun times",
            ),
        ] {
            let window = Draw::Window { theme, gpu: true };
            let Some(mut scene) = added(window, lang, asked, step) else {
                return;
            };
            leave(&mut scene.harness);
            save(
                &mut scene.harness,
                &format!("ai-plugin-added-{code}"),
                theme,
            );
        }
    }
}

/// A link on its page says where it leads before it opens, in a text as in a
/// field, unless the plugin may reach that host. A plugin you chose yourself
/// opens it at once.
#[test]
fn a_link_that_leaves_its_hosts_shows_the_whole_address() {
    const DIALOG: &str = "Open this link?";
    type Page = fn(Option<&str>, bool, Draw) -> Option<Scene>;
    let pages: [(Page, &str, &str, &str); 2] = [
        (
            linking,
            "Markdown",
            "the guide",
            "https://example.com/guide",
        ),
        (writing, "Shape", "Read more", WRITTEN),
    ];
    for (draw, page, words, link) in pages {
        for (host, built_by_ai) in [(Some("example.com"), true), (None, true), (None, false)] {
            let window = Draw::Window {
                theme: Theme::Light,
                gpu: false,
            };
            let Some(mut scene) = draw(host, built_by_ai, window) else {
                return;
            };
            let opened = scene.system.clone();
            let browsed = || opened.calls().contains(&format!("browse {link}"));
            let harness = &mut scene.harness;
            let asks = host.is_none() && built_by_ai;
            for button in ["Cancel", "Open"] {
                click_on(harness, page, words);
                assert_eq!(browsed(), !asks, "{page}, {host:?}, by AI: {built_by_ai}");
                if !asks {
                    break;
                }
                let dialog = harness.get_by_role_and_label(Role::Dialog, DIALOG);
                assert!(shown(&dialog).contains(&link.to_owned()));
                assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
                harness
                    .get_by_role_and_label(Role::Dialog, DIALOG)
                    .get_by_role_and_label(Role::Button, button)
                    .click();
                settle(harness);
                let dialog = harness.query_by_role_and_label(Role::Dialog, DIALOG);
                assert!(dialog.is_none());
                assert_eq!(browsed(), button == "Open");
            }
        }
    }
}

#[test]
#[ignore = "draws the question and the badge to PNG files, which needs a GPU"]
fn the_question_and_the_badge_render() {
    for theme in [Theme::Light, Theme::Dark] {
        let Some(mut scene) = linking(None, true, Draw::Window { theme, gpu: true }) else {
            return;
        };
        click_link(&mut scene.harness);
        leave(&mut scene.harness);
        save(&mut scene.harness, "ai-plugin-link", theme);
        let Some(mut scene) = asking(Draw::Window { theme, gpu: true }) else {
            return;
        };
        let folder = scene.folder.clone();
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
        ask_again(harness, &folder);
        let sheet = harness
            .get_by_role_and_label(Role::AlertDialog, UPDATE)
            .rect()
            .expand(40.0);
        leave(harness);
        save_part(
            harness,
            &format!("ai-plugin-update-{}", theme_name(theme)),
            sheet,
        );
        harness
            .get_by_role_and_label(Role::AlertDialog, UPDATE)
            .get_by_role_and_label(Role::Button, "Allow")
            .click();
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::Link, "Updated Sun times")
                .is_some()
        });
        settle(harness);
        leave(harness);
        save(harness, "ai-plugin-updated", theme);
        open_details(harness);
        leave(harness);
        save(harness, "ai-plugin-badge", theme);
    }
}
