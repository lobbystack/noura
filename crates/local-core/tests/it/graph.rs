//! The graph of every file and link, read from the index.

use std::path::Path;

use local_core::{LinkGraph, WorkspaceEngine};
use tempfile::TempDir;
use workspace_format::{WORKSPACE_MANIFEST_PATH, WorkspaceManifest};

struct Fixture {
    root: TempDir,
    app_data: TempDir,
    engine: WorkspaceEngine,
}

impl Fixture {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        for (path, text) in files {
            write(root.path(), path, text);
        }
        let engine = WorkspaceEngine::create_with_app_data(root.path(), app_data.path()).unwrap();
        engine.reconcile().unwrap();
        Self {
            root,
            app_data,
            engine,
        }
    }

    fn graph(&self) -> LinkGraph {
        self.engine.reconcile().unwrap();
        self.engine.link_graph().unwrap()
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Each file's path, those that don't exist with a `?`.
fn files(graph: &LinkGraph) -> Vec<String> {
    let mut files: Vec<String> = graph
        .files
        .iter()
        .map(|file| format!("{}{}", file.path, if file.missing { "?" } else { "" }))
        .collect();
    files.sort();
    files
}

/// Each link as the paths of its two ends.
fn links(graph: &LinkGraph) -> Vec<String> {
    let path = |file: u32| graph.files[file as usize].path.as_str();
    let mut links: Vec<String> = graph
        .links
        .iter()
        .map(|(from, to)| {
            let mut ends = [path(*from), path(*to)];
            ends.sort_unstable();
            ends.join(" - ")
        })
        .collect();
    links.sort();
    links
}

#[test]
fn every_note_and_what_it_links_to_is_in_the_graph() {
    let fixture = Fixture::new(&[
        (
            "Garden.md",
            "[[Soil]], [[Soil|again]], [[Garden]], ![[map.png]] and [[Later]].\n",
        ),
        ("Notes/Soil.md", "Back to [[Garden]].\n"),
        ("Alone.md", "Nothing.\n"),
        ("map.png", "png"),
        ("unlinked.png", "png"),
        ("庭/計画.md", "[[Garden]]\n"),
        ("Website.md", "[Noura](https://noura.app)\n"),
    ]);
    let graph = fixture.graph();
    assert_eq!(
        files(&graph),
        [
            "Alone.md",
            "Garden.md",
            "Later?",
            "Notes/Soil.md",
            "Website.md",
            "map.png",
            "庭/計画.md",
        ]
    );
    // One line for two files however often they link, and none to itself.
    assert_eq!(
        links(&graph),
        [
            "Garden.md - Later",
            "Garden.md - Notes/Soil.md",
            "Garden.md - map.png",
            "Garden.md - 庭/計画.md",
        ]
    );
}

#[test]
fn existing_images_in_subfolders_resolve_instead_of_showing_as_missing() {
    let fixture = Fixture::new(&[
        (
            "Notes/Trip.md",
            "![[harbor.png]] and [[beacon.png]] and ![[missing.png]].\n",
        ),
        ("Attachments/harbor.png", "png"),
        ("Media/Beacon.png", "png"),
    ]);
    let graph = fixture.graph();
    assert_eq!(
        files(&graph),
        [
            "Attachments/harbor.png",
            "Media/Beacon.png",
            "Notes/Trip.md",
            "missing.png?",
        ]
    );
    assert_eq!(
        links(&graph),
        [
            "Attachments/harbor.png - Notes/Trip.md",
            "Media/Beacon.png - Notes/Trip.md",
            "Notes/Trip.md - missing.png",
        ]
    );
    let harbor = graph
        .files
        .iter()
        .find(|file| file.path == "Attachments/harbor.png")
        .expect("harbor.png is in the graph");
    assert!(!harbor.missing);
}

#[test]
fn properties_that_name_an_object_link_to_it() {
    let project = "project_01j00000000000000000000001";
    let task = "task_01j00000000000000000000002";
    let fixture = Fixture::new(&[
        (
            "Garden.md",
            &format!("---\nid: {project}\ntype: project\nstatus: active\n---\n"),
        ),
        (
            "Weed.md",
            &format!("---\nid: {task}\ntype: task\nstatus: todo\nproject: {project}\n---\n"),
        ),
    ]);
    let graph = fixture.graph();
    assert_eq!(links(&graph), ["Garden.md - Weed.md"]);
    let weed = graph.files.iter().find(|file| file.path == "Weed.md");
    let weed = weed.unwrap();
    assert_eq!(weed.object_id.as_deref(), Some(task));
    assert_eq!(weed.object_type.as_deref(), Some("task"));
}

#[test]
fn a_link_follows_a_rename_and_a_deletion_leaves_it_missing() {
    let fixture = Fixture::new(&[("Plan.md", "[[Soil]]\n"), ("Soil.md", "Dirt.\n")]);
    fixture.graph();
    fixture
        .engine
        .move_file("Soil.md", "Notes/Earth.md")
        .unwrap();
    assert_eq!(links(&fixture.graph()), ["Notes/Earth.md - Plan.md"]);

    std::fs::remove_file(fixture.root.path().join("Notes/Earth.md")).unwrap();
    let graph = fixture.graph();
    assert_eq!(files(&graph), ["Earth?", "Plan.md"]);
    assert_eq!(graph.links.len(), 1);

    // The index holds nothing the files don't.
    let index = fixture.engine.index_path().to_owned();
    let root = fixture.root.path().to_owned();
    let Fixture {
        root: _root,
        app_data,
        engine,
    } = fixture;
    drop(engine);
    std::fs::remove_file(index).unwrap();
    let engine = WorkspaceEngine::open_with_app_data(&root, app_data.path()).unwrap();
    engine.reconcile().unwrap();
    assert_eq!(files(&engine.link_graph().unwrap()), files(&graph));
}

#[test]
fn notes_that_share_a_name_stay_two_files() {
    let fixture = Fixture::new(&[
        ("Home/Plan.md", "Home.\n"),
        ("Work/Plan.md", "Work.\n"),
        ("Work/Index.md", "[[Work/Plan]]\n"),
        ("Home/Index.md", "[[Home/Plan]]\n"),
    ]);
    assert_eq!(
        links(&fixture.graph()),
        [
            "Home/Index.md - Home/Plan.md",
            "Work/Index.md - Work/Plan.md"
        ]
    );
}

#[test]
fn ignored_files_and_chats_stay_out() {
    let fixture = Fixture::new(&[("Seen.md", "Here.\n")]);
    let Fixture {
        root,
        app_data,
        engine,
    } = fixture;
    drop(engine);
    let manifest_path = root.path().join(WORKSPACE_MANIFEST_PATH);
    let mut manifest: WorkspaceManifest =
        serde_yaml_ng::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest.ignore = vec!["private/".into()];
    std::fs::write(&manifest_path, serde_yaml_ng::to_string(&manifest).unwrap()).unwrap();
    write(root.path(), "private/Secret.md", "[[Seen]]\n");
    write(root.path(), ".hidden/Draft.md", "[[Seen]]\n");
    write(root.path(), "Chats/Trip/Trip.md", "[[Seen]]\n");
    let engine = WorkspaceEngine::open_with_app_data(root.path(), app_data.path()).unwrap();
    engine.reconcile().unwrap();
    let graph = engine.link_graph().unwrap();
    assert_eq!(files(&graph), ["Seen.md"]);
    assert_eq!(links(&graph), [""; 0]);
}

#[cfg(unix)]
#[test]
fn symlinks_and_files_nobody_can_read_stay_out() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let outside = tempfile::tempdir().unwrap();
    write(outside.path(), "Outside.md", "[[Seen]]\n");
    let fixture = Fixture::new(&[("Seen.md", "Here.\n")]);
    let root = fixture.root.path();
    symlink(outside.path(), root.join("Linked")).unwrap();
    symlink(outside.path().join("Outside.md"), root.join("Shortcut.md")).unwrap();
    symlink(root.join("Seen.md"), root.join("Alias.md")).unwrap();
    write(root, "Locked.md", "[[Seen]]\n");
    let locked = root.join("Locked.md");
    std::fs::set_permissions(&locked, PermissionsExt::from_mode(0o000)).unwrap();
    // Root reads everything, as in some containers.
    let readable = std::fs::read(&locked).is_ok();
    let _ = fixture.engine.reconcile();
    let graph = fixture.engine.link_graph().unwrap();
    if !readable {
        assert_eq!(files(&graph), ["Seen.md"]);
    }
    assert!(!files(&graph).iter().any(|path| {
        path.contains("Outside") || path.contains("Shortcut") || path.contains("Alias")
    }));
}

/// `cargo test --release -p local-core --test it graph::a_large -- --ignored --nocapture`.
#[test]
#[ignore = "times the query, which means something only in a release build"]
fn a_large_graph_is_read_fast() {
    for count in [5_000, 20_000] {
        let files: Vec<(String, String)> = (0..count)
            .map(|file| {
                let to = |by: usize| (file * by + 7) % count;
                let text = format!("[[N{}]] [[N{}]] [[N{}]]\n", to(3), to(7), file / 10);
                (format!("F{}/N{file}.md", file % 40), text)
            })
            .collect();
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        let fixture = Fixture::new(&files);
        let start = std::time::Instant::now();
        let graph = fixture.engine.link_graph().unwrap();
        println!(
            "{count} files, {} links: {:?}",
            graph.links.len(),
            start.elapsed()
        );
        assert_eq!(graph.files.len(), count);
    }
}
