//! Plugins built against an earlier plugin interface keep working without a
//! rebuild. `pins.wasm` was built with Noura 0.7.1's SDK and never changes.

use std::path::{Path, PathBuf};

use app_core::{App, PluginAction, PluginEvent, PluginPlace};

use crate::support::{Fixture, plugins, settle};

const PAGE: &str = "plugin:pins:pins";

fn first_interface() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin-host/tests/fixtures/interface-0.1.0")
}

fn page(app: &App) -> Vec<String> {
    plugins::texts(app, PAGE).expect("the page draws")
}

/// The plugin of Noura 0.7.1 installs, draws, saves, answers its tool, and
/// takes an update to a build of either interface.
#[test]
fn a_plugin_built_for_0_7_1_works_and_updates() {
    let component = std::fs::read(first_interface().join("pins.wasm")).unwrap();
    let manifest = std::fs::read_to_string(first_interface().join("plugin.toml")).unwrap();
    assert!(manifest.contains("interface-version = \"0.1.0\""));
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

    // An update still built against 0.1.0.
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
    let next = next.replace("1.1.0", "2.0.0").replace(
        "interface-version = \"0.1.0\"",
        &format!("interface-version = \"{newest}\""),
    );
    folder.replace_build(&hello, &next);
    plugins::wait_until(&mut app, "the rebuilt plugin runs", |app| {
        version(app).as_deref() == Some("2.0.0") && plugins::texts(app, "plugin:pins:hello").is_ok()
    });
    assert!(app.act_on_plugin("pins", PluginAction::SetEnabled(false)));
    settle(&mut app);
}
