//! Plugin folders around the Rust plugins that
//! `crates/plugin-sdk/build-plugins.sh` builds.
//!
//! Without the built plugins the tests that need them pass with a note on
//! stderr. CI sets `NOURA_REQUIRE_PLUGINS=1`, which turns a missing plugin
//! into a failure.

use app_core::{App, PluginAction, PluginSource};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The hello plugin's manifest, as `crates/plugins/hello` ships it.
pub const HELLO_MANIFEST: &str = include_str!("../../../../plugins/hello/plugin.toml");

/// The component built for the crate whose library is `name`, such as
/// `hello_plugin`, or `None` when it isn't built and CI doesn't require
/// it.
pub fn built(name: &str) -> Option<Vec<u8>> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("../../target"));
    let path = target_dir.join(format!("wasm32-wasip2/debug/{name}.wasm"));
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => {
            let message = format!(
                "the plugin {name} isn't built at {} ({error}); run crates/plugin-sdk/build-plugins.sh",
                path.display()
            );
            if required() {
                panic!("{message}");
            }
            eprintln!("skipping a plugin test: {message}");
            None
        }
    }
}

/// Whether a missing plugin fails the test, as CI asks with
/// `NOURA_REQUIRE_PLUGINS=1`.
pub fn required() -> bool {
    std::env::var_os("NOURA_REQUIRE_PLUGINS").is_some_and(|value| value == "1")
}

/// A plugin folder holding `manifest` as `plugin.toml` and `component` at
/// `entry`, inside `parent`.
pub fn folder(parent: &Path, manifest: &str, entry: &str, component: &[u8]) -> PathBuf {
    let folder = parent.join("plugin");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
    std::fs::write(folder.join(entry), component).unwrap();
    folder
}

/// A manifest for the probe test plugin with the capabilities it needs.
pub fn probe_manifest() -> String {
    probe_manifest_with(&[])
}

/// [`probe_manifest`] with more capabilities, each as `[[capabilities]]`
/// writes it, such as `name = "settings"`.
pub fn probe_manifest_with(more: &[&str]) -> String {
    let mut manifest =
        "id = \"probe\"\nname = \"Probe\"\nversion = \"0.1.0\"\ninterface-version = \"0.1.1\"\n\
         entry = \"plugin.wasm\"\nplatforms = [\"desktop\"]\n\n[[capabilities]]\n\
         name = \"workspace-read\"\n\n[[capabilities]]\nname = \"views\"\n"
            .to_owned();
    for capability in more {
        manifest.push_str(&format!("\n[[capabilities]]\n{capability}\n"));
    }
    manifest
}

/// A manifest for the kit test plugin, which adds pages to the rail.
pub fn kit_manifest() -> String {
    "id = \"kit\"\nname = \"Kit\"\nversion = \"0.1.0\"\ninterface-version = \"0.1.1\"\n\
     entry = \"plugin.wasm\"\nplatforms = [\"desktop\"]\n\n[[capabilities]]\nname = \"views\"\n"
        .to_owned()
}

/// Install the plugin in `folder` in the workspace that `app_data` opens
/// at launch, and turn it on there, before the harness starts.
pub fn install_and_enable(app_data: &Path, folder: &Path, id: &str) {
    install_turned(app_data, folder, id, true);
}

/// Install the plugin in `folder` in the workspace that `app_data` opens
/// at launch, on or off as `on` says, before the harness starts.
pub fn install_turned(app_data: &Path, folder: &Path, id: &str, on: bool) {
    let mut app = super::launched(app_data);
    app.review_plugin(PluginSource::Folder(folder.to_owned()));
    settle(&mut app);
    assert_eq!(app.plugin_install().unwrap().problem, None);
    assert!(app.approve_plugin_install());
    settle(&mut app);
    assert!(app.act_on_plugin(id, PluginAction::SetEnabled(on)));
    settle(&mut app);
}

/// Poll `app` until its plugins compiled, installed and answered.
pub fn settle(app: &mut App) {
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(120));
    app.poll();
    while app.is_plugin_work_pending() {
        assert!(Instant::now() < deadline, "the plugins never settled");
        std::thread::sleep(Duration::from_millis(5));
        app.poll();
    }
}

/// A plugin Noura ships: its ID, its manifest, and its crate's library
/// name, which names its built component.
#[derive(Clone, Copy)]
pub struct Shipped {
    pub id: &'static str,
    pub manifest: &'static str,
    pub library: &'static str,
}

pub const TASKS: Shipped = Shipped {
    id: "tasks",
    manifest: include_str!("../../../../plugins/tasks/plugin.toml"),
    library: "tasks_plugin",
};
pub const CALENDAR: Shipped = Shipped {
    id: "calendar",
    manifest: include_str!("../../../../plugins/calendar/plugin.toml"),
    library: "calendar_plugin",
};
pub const PROJECTS: Shipped = Shipped {
    id: "projects",
    manifest: include_str!("../../../../plugins/projects/plugin.toml"),
    library: "projects_plugin",
};
pub const CHAT: Shipped = Shipped {
    id: "chat",
    manifest: include_str!("../../../../plugins/chat/plugin.toml"),
    library: "chat_plugin",
};
pub const ORBS: Shipped = Shipped {
    id: "orbs",
    manifest: include_str!("../../../../plugins/orbs/plugin.toml"),
    library: "orbs_plugin",
};
pub const DICTATION: Shipped = Shipped {
    id: "dictation",
    manifest: include_str!("../../../../plugins/dictation/plugin.toml"),
    library: "dictation_plugin",
};
pub const GRAPH: Shipped = Shipped {
    id: "graph",
    manifest: include_str!("../../../../plugins/graph/plugin.toml"),
    library: "graph_plugin",
};
pub const TRANSCRIPTION: Shipped = Shipped {
    id: "transcription",
    manifest: include_str!("../../../../plugins/transcription/plugin.toml"),
    library: "transcription_plugin",
};

/// Install each of `shipped` from a folder in `parent`, and turn it on or
/// off as `on` says, in the workspace `app_data` opens at launch. `None`,
/// with none installed, when one of them isn't built.
pub fn install_shipped(
    app_data: &Path,
    parent: &Path,
    shipped: &[Shipped],
    on: bool,
) -> Option<()> {
    let components = shipped
        .iter()
        .map(|plugin| built(plugin.library))
        .collect::<Option<Vec<_>>>()?;
    for (plugin, component) in shipped.iter().zip(components) {
        let place = parent.join(format!("{}-plugin", plugin.id));
        let entry = format!("{}.wasm", plugin.library);
        let folder = folder(&place, plugin.manifest, &entry, &component);
        install_turned(app_data, &folder, plugin.id, on);
    }
    Some(())
}
