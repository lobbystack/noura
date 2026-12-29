//! Creating a workspace with a chosen list of plugins.

use local_core::{WorkspaceEngine, durability_probe};

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn a_new_folder_gets_exactly_the_plugins_in_one_durable_write() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let parent = parent.path().canonicalize().unwrap();
    let root = parent.join("Été 🌱");
    let chosen = ids(&["tasks", "chat", "tasks"]);
    let (engine, synced) = durability_probe::record(|| {
        WorkspaceEngine::create_new_folder(&root, app_data.path(), &chosen).unwrap()
    });
    assert_eq!(engine.manifest().enabled_plugins, ["chat", "tasks"]);
    assert!(
        synced.contains(&parent),
        "the new folder's name: {synced:?}"
    );
    let settings = root.join(".noura");
    let writes = synced.iter().filter(|path| **path == settings).count();
    assert_eq!(writes, 1, "{synced:?}");
    drop(engine);
    let engine = WorkspaceEngine::open_with_app_data(&root, app_data.path()).unwrap();
    assert_eq!(engine.manifest().enabled_plugins, ["chat", "tasks"]);
}

#[test]
fn a_plain_folder_can_start_with_no_plugin() {
    let app_data = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let engine = WorkspaceEngine::set_up(root.path(), app_data.path(), &[]).unwrap();
    assert!(engine.manifest().enabled_plugins.is_empty());
}

#[test]
fn a_taken_name_or_a_missing_place_creates_nothing() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let taken = parent.path().join("Taken");
    std::fs::create_dir(&taken).unwrap();
    let gone = parent.path().join("Gone/New");
    let refused = WorkspaceEngine::create_new_folder(&taken, app_data.path(), &[]);
    assert_eq!(refused.err().unwrap().code, "folder_exists");
    assert!(WorkspaceEngine::create_new_folder(&gone, app_data.path(), &[]).is_err());
    assert_eq!(std::fs::read_dir(&taken).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 1);
}
