//! Builds that Noura's AI wrote, whose files nobody chose: what the host
//! refuses to read, which object types a build may register, and how
//! command targets that share a call compare.

use std::path::Path;

use crate::support::plugins;
use plugin_host::{Capability, InstallErrorCode, MAX_BUILT_COMPONENT_BYTES, PluginHost, Services};

const VIEWS: &str = "name = \"views\"";
const TYPES: &str = "name = \"object-types\"";

fn commands(targets: &[&str]) -> Capability {
    Capability::Commands {
        targets: targets.iter().map(|&target| target.to_owned()).collect(),
    }
}

/// What the recipes plugin lists: its own type, and three it can't have.
const LISTED: [&str; 4] = ["recipe", "note", "chat", "chat-message"];

/// The recipes plugin in `folder`, which registers the type `recipe`.
fn recipes(folder: &Path, library: &Path) -> Option<PluginHost> {
    let component = plugins::built("recipes_plugin")?;
    std::fs::write(folder.join("plugin.wasm"), component).unwrap();
    std::fs::write(
        folder.join("plugin.toml"),
        plugins::manifest("recipes", "plugin.wasm", &[VIEWS, TYPES]),
    )
    .unwrap();
    Some(plugins::host(library))
}

/// A build's files are plain files in its folder. A link could lead to a
/// file of yours, and a pipe would never end.
#[cfg(unix)]
#[test]
fn a_build_of_links_and_pipes_is_refused_at_once() {
    use std::os::unix::fs::symlink;

    let (folder, library, elsewhere) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let folder = folder.path();
    let Some(host) = recipes(folder, library.path()) else {
        return;
    };
    host.inspect_built(folder).unwrap();
    for name in ["plugin.toml", "plugin.wasm"] {
        let path = folder.join(name);
        let kept = elsewhere.path().join(name);
        std::fs::rename(&path, &kept).unwrap();

        symlink(&kept, &path).unwrap();
        assert!(host.inspect_built(folder).is_err(), "{name} is a link");
        std::fs::remove_file(&path).unwrap();

        let made = std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .unwrap();
        assert!(made.success());
        let (sent, done) = std::sync::mpsc::channel();
        let (other, at) = (plugins::host(library.path()), folder.to_owned());
        std::thread::spawn(move || sent.send(other.inspect_built(&at).is_err()));
        let refused = done.recv_timeout(std::time::Duration::from_secs(20));
        assert_eq!(refused, Ok(true), "{name} is a pipe");
        std::fs::remove_file(&path).unwrap();

        std::fs::create_dir(&path).unwrap();
        assert!(host.inspect_built(folder).is_err(), "{name} is a folder");
        std::fs::remove_dir(&path).unwrap();
        std::fs::rename(&kept, &path).unwrap();
    }
}

/// A build takes a smaller component than a plugin you choose.
#[test]
fn a_build_that_is_too_large_is_refused_before_it_compiles() {
    let (folder, library) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let folder = folder.path();
    let Some(host) = recipes(folder, library.path()) else {
        return;
    };
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(folder.join("plugin.wasm"))
        .unwrap();
    file.set_len(MAX_BUILT_COMPONENT_BYTES + 1).unwrap();
    let error = host.inspect_built(folder).map(|_| ()).unwrap_err();
    assert_eq!(error.code, InstallErrorCode::NotAComponent);
    assert!(error.message.contains("larger than 16 MB"), "{error:?}");
    // One you choose reads on, and fails for what it holds.
    let error = host.inspect(folder).map(|_| ()).unwrap_err();
    assert!(!error.message.contains("larger"), "{error:?}");

    std::fs::write(folder.join("plugin.toml"), vec![b'#'; 2 << 20]).unwrap();
    assert!(host.inspect_built(folder).is_err());
}

/// A build lists its types with no permission and no service, and then
/// registers only those it listed.
#[test]
fn a_build_registers_only_the_types_it_listed() {
    let (folder, library) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let folder = folder.path();
    let Some(host) = recipes(folder, library.path()) else {
        return;
    };
    let candidate = host.inspect_built(folder).unwrap();
    assert_eq!(host.declared_types(&candidate).unwrap(), LISTED);
    host.install(&candidate).unwrap();
    let loaded = host.load("recipes").unwrap();
    assert_eq!(host.loaded_types(&loaded).unwrap(), LISTED);
    for (listed, registers) in [(vec!["recipe".to_owned()], true), (Vec::new(), false)] {
        let running = host.start(
            &loaded,
            &[Capability::ObjectTypes, Capability::Views],
            Services {
                only_types: Some(listed),
                types: plugin_host::ObjectTypes::new(),
                ..Services::default()
            },
        );
        let _ = running.register_object_types();
        assert_eq!(running.object_types() == ["recipe"], registers);
    }
}

/// `tasks` stands for every command of Tasks, so it covers `tasks/create`
/// and shares a call with it either way around.
#[test]
fn a_target_covers_the_commands_under_it() {
    assert!(Capability::targets_overlap("tasks", "tasks/create"));
    assert!(Capability::targets_overlap("tasks/create", "tasks"));
    assert!(Capability::targets_overlap("tasks/create", "tasks/create"));
    assert!(!Capability::targets_overlap("tasks/create", "tasks/list"));
    assert!(!Capability::targets_overlap("tasks", "tasks-extra/create"));

    let (all, one) = ([commands(&["tasks"])], [commands(&["tasks/create"])]);
    // Holding every command, one of them adds nothing.
    assert!(Capability::added(&all, &one).is_empty());
    assert_eq!(Capability::added(&one, &all), all);
    assert_eq!(Capability::granted(&one, &all), one);
}
