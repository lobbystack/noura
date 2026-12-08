//! Look at a scene from `support::scenes` without running the app.
//!
//! `snap` draws the scene `NOURA_SCENE` in a 1200 by 780 window and writes
//! its picture to the PNG file `NOURA_SNAP` and its AccessKit tree to the
//! text file `NOURA_TREE`, each when set. `NOURA_THEME=dark` draws it
//! dark. The picture needs a GPU or a software Vulkan driver; the tree
//! alone doesn't.
//!
//! ```text
//! NOURA_SCENE=tasks-page NOURA_SNAP=/tmp/tasks.png NOURA_TREE=/tmp/tasks.txt \
//!   cargo test -p app-ui --test it scenes::snap -- --ignored
//! cargo test -p app-ui --test it scenes::list -- --ignored --nocapture
//! ```

use crate::support::{
    plugins,
    scenes::{self, Draw, Scene},
    tree, unplaced,
};
use egui::Theme;

#[test]
#[ignore = "draws the scene NOURA_SCENE to NOURA_SNAP and NOURA_TREE"]
fn snap() {
    let name =
        std::env::var("NOURA_SCENE").expect("name a scene in NOURA_SCENE; scenes::list lists them");
    let snap = std::env::var_os("NOURA_SNAP");
    let tree_file = std::env::var_os("NOURA_TREE");
    let theme = match std::env::var("NOURA_THEME").as_deref() {
        Ok("dark") => Theme::Dark,
        _ => Theme::Light,
    };
    let how = Draw::Window {
        theme,
        gpu: snap.is_some(),
    };
    let Some(Scene { mut harness, .. }) = scenes::draw(&name, how) else {
        panic!("{name} needs plugins; build them with crates/plugin-sdk/build-plugins.sh");
    };
    if let Some(path) = snap {
        let image = harness.render().expect("the window renders");
        image.save(&path).unwrap();
        eprintln!("drew {name} to {}", path.display());
    }
    if let Some(path) = tree_file {
        std::fs::write(&path, tree(&harness)).unwrap();
        eprintln!("wrote {name}'s tree to {}", path.display());
    }
}

#[test]
#[ignore = "prints the scenes' names"]
fn list() {
    for (name, shows) in scenes::names() {
        println!("{name}: {shows}");
    }
}

/// Each scene builds and settles as the tests draw it, so `snap` can draw
/// it too, names every control it shows, and places every node a screen
/// reader would name or move to. A scene whose plugins aren't built is
/// skipped with a note on stderr, unless `NOURA_REQUIRE_PLUGINS=1`, as in
/// CI, makes it fail.
#[test]
fn every_scene_builds_names_and_places_its_nodes() {
    let mut unplaced_nodes = Vec::new();
    let mut skipped = Vec::new();
    for (name, _) in scenes::names() {
        let Some(scene) = scenes::build(name) else {
            skipped.push(name);
            continue;
        };
        assert_eq!(
            scene.harness.unnamed_widgets(),
            Vec::<String>::new(),
            "{name}"
        );
        for node in unplaced(&scene.harness) {
            unplaced_nodes.push(format!("{name}: {node}"));
        }
    }
    assert_eq!(unplaced_nodes, Vec::<String>::new());
    if !skipped.is_empty() {
        let message = format!(
            "skipped the scenes {skipped:?}, whose plugins aren't built; run crates/plugin-sdk/build-plugins.sh"
        );
        assert!(!plugins::required(), "{message}");
        eprintln!("{message}");
    }
}
