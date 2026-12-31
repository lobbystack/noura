//! The access menu in a composer, drawn as a conversation draws it.

use app_core::{AccessLevel, CapabilityChoice, HostKind, ViewKind, ViewNode};
use egui::{Color32, Key, Rect, accesskit::Role, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

use super::super::grouped_picker::tests::{Shown, chat, harness, leaf, picker};
use crate::theme::{Palette, ROW_HEIGHT};

const ORB: &str = "orb_00000000000000000000000000";

/// Chat's message box: the access menu, then the model.
fn view() -> ViewNode {
    let access = leaf(
        "access",
        ViewKind::Host(HostKind::OrbCapabilities(ORB.into())),
    );
    chat("", access, vec![picker("agent/opus", Some("high"))])
}

fn set(shown: &mut Shown, choice: CapabilityChoice) {
    shown.app.choose_orb_capability(ORB, &choice).unwrap();
}

fn level(harness: &Harness<'_, Shown>) -> String {
    harness
        .get_by_role_and_label(Role::ComboBox, "Access")
        .value()
        .expect("the level")
}

fn button(harness: &Harness<'_, Shown>, name: &str) -> Rect {
    harness.get_by_role_and_label(Role::ComboBox, name).rect()
}

fn is_open(harness: &Harness<'_, Shown>) -> bool {
    harness
        .query_by_role_and_label(Role::MenuItemRadio, "Auto")
        .is_some()
}

fn open(harness: &mut Harness<'_, Shown>) {
    harness
        .get_by_role_and_label(Role::ComboBox, "Access")
        .click();
    harness.run();
    assert!(is_open(harness), "the menu opens");
}

fn pick(harness: &mut Harness<'_, Shown>, level: &str) {
    open(harness);
    harness
        .get_by_role_and_label(Role::MenuItemRadio, level)
        .click();
    harness.run();
}

/// What the default Orb holds: Ask before changes, then Full access.
fn stored(harness: &Harness<'_, Shown>) -> (bool, bool) {
    let now = harness.state().app.orb_capabilities(ORB).unwrap();
    (now.ask_before_changes, now.full_access)
}

/// The colors `text` is drawn in.
fn colors(harness: &Harness<'_, Shown>, text: &str) -> Vec<Color32> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some(shape.fallback_color),
            _ => None,
        })
        .collect()
}

#[test]
fn the_button_and_the_check_show_the_level_the_orb_has() {
    for (ask, full, name) in [
        (false, false, "Auto"),
        (true, false, "Ask first"),
        (false, true, "Full access"),
        // Full access decides over Ask before changes.
        (true, true, "Full access"),
    ] {
        let (_data, mut harness) = harness(view(), vec2(900.0, 600.0));
        set(harness.state_mut(), CapabilityChoice::AskBeforeChanges(ask));
        set(harness.state_mut(), CapabilityChoice::FullAccess(full));
        harness.run();
        assert_eq!(level(&harness), name);
        open(&mut harness);
        let checked: Vec<String> = ["Ask first", "Auto", "Full access"]
            .into_iter()
            .filter(|name| {
                harness
                    .get_by_role_and_label(Role::MenuItemRadio, name)
                    .accesskit_node()
                    .toggled()
                    == Some(egui::accesskit::Toggled::True)
            })
            .map(str::to_owned)
            .collect();
        assert_eq!(checked, [name]);
        // It opens above its button, and comes first in the row.
        let auto = harness
            .get_by_role_and_label(Role::MenuItemRadio, "Auto")
            .rect();
        assert!(auto.bottom() < button(&harness, "Access").top());
        assert!(button(&harness, "Access").right() < button(&harness, "Model").left());
        assert_eq!(button(&harness, "Access").height(), ROW_HEIGHT);
    }
}

#[test]
fn each_level_sets_both_switches_and_tells_the_plugin_nothing() {
    let (_data, mut harness) = harness(view(), vec2(900.0, 600.0));
    harness.run();
    for (level, expected) in [
        ("Ask first", (true, false)),
        // Full access leaves Ask before changes as it was.
        ("Full access", (true, true)),
        ("Auto", (false, false)),
        ("Full access", (false, true)),
        ("Ask first", (true, false)),
    ] {
        pick(&mut harness, level);
        assert_eq!(stored(&harness), expected, "{level}");
        assert_eq!(self::level(&harness), level);
        assert!(!is_open(&harness), "a pick closes the menu");
    }
    assert!(harness.state().events.is_empty());
}

#[test]
fn every_level_looks_the_same_in_light_and_dark() {
    let (_data, mut harness) = harness(view(), vec2(900.0, 600.0));
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        harness.ctx.set_theme(theme);
        for (level, name) in [
            (AccessLevel::Auto, "Auto"),
            (AccessLevel::Ask, "Ask first"),
            (AccessLevel::Full, "Full access"),
        ] {
            set(harness.state_mut(), CapabilityChoice::Access(level));
            harness.run();
            let palette = Palette::of(&harness.ctx);
            assert_eq!(
                colors(&harness, name),
                [palette.muted_foreground],
                "{name} in {theme:?}"
            );
        }
        // The open menu names each level in the same color too.
        open(&mut harness);
        let palette = Palette::of(&harness.ctx);
        for name in ["Ask first", "Auto", "Full access"] {
            assert!(colors(&harness, name).contains(&palette.foreground));
            assert!(!colors(&harness, name).contains(&palette.destructive));
        }
        harness.key_press(Key::Escape);
        harness.run();
    }
}

#[test]
fn the_row_gives_up_the_provider_then_the_effort_then_the_model_then_the_level() {
    let (_data, mut harness) = harness(view(), vec2(900.0, 600.0));
    let mut stages: Vec<(bool, bool, bool, bool)> = Vec::new();
    for width in (240..=900).rev().step_by(4) {
        let width = width as f32;
        harness.set_size(vec2(width, 600.0));
        harness.run();
        let shows = |text: &str| !colors(&harness, text).is_empty();
        let stage = (
            shows("Claude Agent"),
            shows("High"),
            shows("Claude Opus 5.6"),
            shows("Auto"),
        );
        if stages.last() != Some(&stage) {
            stages.push(stage);
        }
        // Send and the model keep to one row, inside the box.
        let send = harness.get_by_role_and_label(Role::Button, "Send").rect();
        let (access, model) = (button(&harness, "Access"), button(&harness, "Model"));
        assert!(access.right() <= model.left(), "at {width}");
        assert!(model.right() <= send.left(), "at {width}");
        assert!(send.right() <= width, "at {width}");
        assert!((send.center().y - access.center().y).abs() < 1.0);
        // Its name stays whole for screen readers.
        assert_eq!(level(&harness), "Auto");
    }
    // A cut name still holds its whole text, so its stage shows as width.
    assert_eq!(
        stages,
        [
            (true, true, true, true),
            (false, true, true, true),
            (false, false, true, true),
            (false, false, true, false),
        ]
    );
}

#[test]
fn the_model_shortens_before_the_level_does() {
    let (_data, mut harness) = harness(view(), vec2(900.0, 600.0));
    let mut whole = 0.0_f32;
    let mut shortest = f32::INFINITY;
    for width in (240..=900).rev().step_by(4) {
        harness.set_size(vec2(width as f32, 600.0));
        harness.run();
        if colors(&harness, "High").is_empty() && !colors(&harness, "Auto").is_empty() {
            whole = whole.max(button(&harness, "Model").width());
            shortest = shortest.min(button(&harness, "Model").width());
        }
    }
    assert!(shortest < whole - 16.0, "{shortest} {whole}");
}

#[test]
fn a_level_that_cant_be_saved_says_why_in_the_open_menu() {
    let (data, mut harness) = harness(view(), vec2(900.0, 600.0));
    harness.run();
    // A folder where the setting's file goes, so no save replaces it.
    let file = data.path().join("ai/default-orb.json");
    std::fs::create_dir_all(file.join("held")).unwrap();
    pick(&mut harness, "Full access");
    assert!(is_open(&harness), "the menu stays open");
    assert_eq!(stored(&harness), (false, false));
    assert_eq!(level(&harness), "Auto");
    let why = "Noura couldn't save this setting. Try again.";
    let says = |harness: &Harness<'_, Shown>| !colors(harness, why).is_empty();
    assert!(says(&harness));

    std::fs::remove_dir_all(&file).unwrap();
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "Full access")
        .click();
    harness.run();
    assert!(!is_open(&harness) && !says(&harness));
    assert_eq!(stored(&harness), (false, true));
}

#[test]
fn the_keyboard_opens_the_menu_and_goes_back_where_it_was() {
    let (_data, mut harness) = harness(view(), vec2(900.0, 600.0));
    harness.run();
    // From the message box, a pick gives the keyboard back to it.
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Ask anything")
        .focus();
    harness.run();
    pick(&mut harness, "Ask first");
    assert!(
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Ask anything")
            .is_focused()
    );
    // From the button, the menu starts on the level in use.
    harness
        .get_by_role_and_label(Role::ComboBox, "Access")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::MenuItemRadio, "Ask first")
            .is_focused()
    );
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(level(&harness), "Auto");
    assert!(
        harness
            .get_by_role_and_label(Role::ComboBox, "Access")
            .is_focused()
    );
}

#[test]
fn the_menu_speaks_the_apps_language() {
    use app_core::LanguageChoice;
    for (language, access, level, line) in [
        (
            LanguageChoice::Fr,
            "Accès",
            "Accès complet",
            "Agit sans demander, même hors de l'espace de travail.",
        ),
        (
            LanguageChoice::Es,
            "Acceso",
            "Acceso total",
            "Actúa sin preguntar, también fuera del espacio de trabajo.",
        ),
    ] {
        let (_data, mut harness) = harness(view(), vec2(900.0, 600.0));
        harness.state_mut().app.set_language(language);
        harness.run();
        harness
            .get_by_role_and_label(Role::ComboBox, access)
            .click();
        harness.run();
        let row = harness.get_by_role_and_label(Role::MenuItemRadio, level);
        assert_eq!(row.accesskit_node().description().as_deref(), Some(line));
    }
}

#[test]
fn a_click_in_the_message_box_closes_the_menu_and_types_there() {
    let (_data, mut harness) = harness(view(), vec2(900.0, 600.0));
    open(&mut harness);
    // Beside the menu, in the message box.
    let text = harness
        .get_by_role_and_label(Role::MultilineTextInput, "Ask anything")
        .rect();
    let at = egui::pos2(text.right() - 20.0, text.center().y);
    harness.hover_at(at);
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.run();
    assert!(!is_open(&harness), "a click outside closes the menu");
    harness.event(egui::Event::Text("Plant beans".into()));
    harness.run();
    let text = harness.get_by_role_and_label(Role::MultilineTextInput, "Ask anything");
    assert!(text.is_focused(), "the click took the keyboard there");
    assert_eq!(text.value().as_deref(), Some("Plant beans"));
}

#[test]
fn the_browser_toggle_switches_on_and_off_in_each_language() {
    use app_core::LanguageChoice;
    for (language, access, browser) in [
        (LanguageChoice::En, "Access", "Browser"),
        (LanguageChoice::Fr, "Accès", "Navigateur"),
        (LanguageChoice::Es, "Acceso", "Navegador"),
    ] {
        let (_data, mut ui) = harness(view(), vec2(900.0, 600.0));
        ui.state_mut().app.set_language(language);
        ui.run();
        assert!(!ui.state().app.orb_capabilities(ORB).unwrap().browser);
        ui.get_by_role_and_label(Role::ComboBox, access).click();
        ui.run();
        let row = ui.get_by_role_and_label(Role::MenuItemCheckBox, browser);
        assert_eq!(
            row.accesskit_node().toggled(),
            Some(egui::accesskit::Toggled::False),
            "{language:?}"
        );
        row.click();
        ui.run();
        assert!(
            ui.state().app.orb_capabilities(ORB).unwrap().browser,
            "{language:?}"
        );
        // Toggling Browser keeps the menu open.
        let row = ui.get_by_role_and_label(Role::MenuItemCheckBox, browser);
        assert_eq!(
            row.accesskit_node().toggled(),
            Some(egui::accesskit::Toggled::True),
            "{language:?}"
        );
        row.click();
        ui.run();
        assert!(
            !ui.state().app.orb_capabilities(ORB).unwrap().browser,
            "{language:?}"
        );
        assert!(ui.state().events.is_empty());
    }
}
