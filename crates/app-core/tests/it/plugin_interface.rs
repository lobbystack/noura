//! Plugins built against an earlier plugin interface keep working without a
//! rebuild. Each version's `pins.wasm` was built with the SDK of a Noura
//! that shipped it and never changes.

use std::path::{Path, PathBuf};

use app_core::{App, PickerMark, PluginAction, PluginEvent, PluginPlace, ViewKind};

use crate::support::{Fixture, plugins, settle};

const PAGE: &str = "plugin:pins:pins";

fn built_against(interface: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../plugin-host/tests/fixtures")
        .join(format!("interface-{interface}"))
}

fn page(app: &App) -> Vec<String> {
    plugins::texts(app, PAGE).expect("the page draws")
}

/// There's a plugin of each earlier interface, and it works in this Noura.
#[test]
fn a_plugin_built_for_an_earlier_noura_works_and_updates() {
    let (_, earlier) = plugin_host::INTERFACE_VERSIONS.split_last().unwrap();
    assert_eq!(earlier, ["0.1.0", "0.1.1"]);
    for interface in earlier {
        works_and_updates(interface);
    }
}

/// A picker drawn before plugins could ask for dots keeps its flags.
#[test]
fn a_picker_of_a_plugin_built_for_0_1_1_keeps_its_flags() {
    let folder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin-host/tests/fixtures/picker-0.1.1");
    let component = std::fs::read(folder.join("urgency.wasm")).unwrap();
    let manifest = std::fs::read_to_string(folder.join("plugin.toml")).unwrap();
    assert!(manifest.contains("interface-version = \"0.1.1\""));
    let folder = plugins::PluginFolder::new(&manifest, "urgency.wasm", &component);
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "urgency");
    let frame = app.plugin_frame();
    let view = frame
        .page("plugin:urgency:urgency")
        .expect("the page shows")
        .as_ref()
        .expect("the page draws");
    let ViewKind::Picker { options, mark, .. } = &view.root().children[0].kind else {
        panic!("not a picker: {:?}", view.root());
    };
    assert!(options.iter().all(|option| option.color.is_some()));
    assert_eq!(*mark, PickerMark::Flag);
}

/// The plugin built against `interface` installs, draws, saves, answers its
/// tool, and takes an update to a build of its interface or the newest.
fn works_and_updates(interface: &str) {
    let folder = built_against(interface);
    let component = std::fs::read(folder.join("pins.wasm")).unwrap();
    let manifest = std::fs::read_to_string(folder.join("plugin.toml")).unwrap();
    let names = format!("interface-version = \"{interface}\"");
    assert!(manifest.contains(&names));
    let folder = plugins::PluginFolder::new(&manifest, "pins.wasm", &component);
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();

    plugins::install_and_enable(&mut app, folder.path(), "pins");
    assert_eq!(page(&app), ["Pins: 0", "Reads: true"]);

    let place = PluginPlace::Page(PAGE.to_owned());
    app.send_plugin_event(&place, &PluginEvent::Pressed("add".to_owned()));
    plugins::wait_until(&mut app, "the page's pin shows", |app| {
        page(app)[0] == "Pins: 1"
    });
    assert_eq!(
        app.call_plugin_tool("pins", "add", "{}").unwrap(),
        "Pins/From a tool.md"
    );
    plugins::wait_until(&mut app, "the tool's pin shows", |app| {
        page(app)[0] == "Pins: 2"
    });
    assert!(fixture.root.join("Pins/From the page.md").is_file());

    // An update still built against the earlier interface.
    let version = |app: &App| {
        app.plugins()
            .into_iter()
            .find(|row| row.id == "pins")
            .and_then(|row| row.version)
    };
    let next = manifest.replace("version = \"1.0.0\"", "version = \"1.1.0\"");
    folder.replace_build(&component, &next);
    plugins::wait_until(&mut app, "the update runs", |app| {
        version(app).as_deref() == Some("1.1.0") && plugins::texts(app, PAGE).is_ok()
    });
    assert_eq!(page(&app), ["Pins: 2", "Reads: true"]);

    // And one built against the interface Noura has now.
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let newest = plugin_host::INTERFACE_VERSIONS.last().unwrap();
    let next = next
        .replace("1.1.0", "2.0.0")
        .replace(&names, &format!("interface-version = \"{newest}\""));
    folder.replace_build(&hello, &next);
    plugins::wait_until(&mut app, "the rebuilt plugin runs", |app| {
        version(app).as_deref() == Some("2.0.0") && plugins::texts(app, "plugin:pins:hello").is_ok()
    });
    assert!(app.act_on_plugin("pins", PluginAction::SetEnabled(false)));
    settle(&mut app);
}
