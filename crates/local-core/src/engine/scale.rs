//! Timings of index maintenance on a generated workspace of 10,000 notes.
//! A report, not a gate:
//!
//! ```sh
//! cargo test -p local-core --release --lib engine::scale -- --ignored --nocapture
//! ```

use std::time::{Duration, Instant};

use super::*;

const FOLDERS: usize = 100;
const NOTES_PER_FOLDER: usize = 100;
const RUNS: usize = 20;

fn generate(root: &Path) {
    for folder in 0..FOLDERS {
        let dir = root.join(format!("Folder {folder:03}"));
        std::fs::create_dir_all(&dir).unwrap();
        for note in 0..NOTES_PER_FOLDER {
            let index = folder * NOTES_PER_FOLDER + note;
            let next = (index * 7 + 13) % (FOLDERS * NOTES_PER_FOLDER);
            let other = (index * 31 + 5) % (FOLDERS * NOTES_PER_FOLDER);
            let body = format!(
                "# Note {index}\n\nSee [[Note {next}]] and [[Note {other}]].\n\n#tag{}\n",
                index % 17
            );
            let text = if index.is_multiple_of(2) {
                format!(
                    "---\nid: {}\ntype: note\nstatus: open\naliases: [N{index}]\n---\n{body}",
                    new_object_id("note")
                )
            } else {
                body
            };
            std::fs::write(dir.join(format!("Note {index}.md")), text).unwrap();
        }
    }
}

fn report(name: &str, mut samples: Vec<Duration>) {
    samples.sort();
    let total: Duration = samples.iter().sum();
    let mean = total / samples.len() as u32;
    let median = samples[samples.len() / 2];
    println!(
        "{name:<32} mean {:>8.2} ms  median {:>8.2} ms  ({} runs)",
        mean.as_secs_f64() * 1000.0,
        median.as_secs_f64() * 1000.0,
        samples.len()
    );
}

fn time(mut work: impl FnMut(usize)) -> Vec<Duration> {
    (0..RUNS)
        .map(|run| {
            let started = Instant::now();
            work(run);
            started.elapsed()
        })
        .collect()
}

#[test]
#[ignore = "a report on 10,000 notes; run it in release mode"]
fn index_maintenance_on_ten_thousand_notes() {
    let workspace = tempfile::tempdir().unwrap();
    let app_data = tempfile::tempdir().unwrap();
    generate(workspace.path());
    let started = Instant::now();
    let mut engine =
        WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
    println!(
        "{:<32} {:>8.2} ms",
        "open and index",
        started.elapsed().as_secs_f64() * 1000.0
    );
    let started = Instant::now();
    let scan = scan_workspace(
        engine.root(),
        &[],
        Some((&HashMap::new(), &HashSet::new())),
        false,
    )
    .unwrap();
    println!(
        "{:<32} {:>8.2} ms",
        "  walk, read and parse",
        started.elapsed().as_secs_f64() * 1000.0
    );
    let started = Instant::now();
    let scratch = tempfile::tempdir().unwrap();
    let mut index = IndexStore::open(&scratch.path().join("index.sqlite")).unwrap();
    index.replace_markdown(&scan.changed).unwrap();
    println!(
        "{:<32} {:>8.2} ms",
        "  write the index",
        started.elapsed().as_secs_f64() * 1000.0
    );
    drop((index, scan));
    let started = Instant::now();
    engine.rebuild_index().unwrap();
    println!(
        "{:<32} {:>8.2} ms",
        "rebuild index",
        started.elapsed().as_secs_f64() * 1000.0
    );

    report(
        "create_file",
        time(|run| {
            engine
                .create_file(&format!("Folder 000/New {run}.md"), b"# New\n")
                .unwrap()
        }),
    );
    report(
        "move_file",
        time(|run| {
            engine
                .move_file(
                    &format!("Folder 001/Note {}.md", 100 + run),
                    &format!("Folder 002/Moved {run}.md"),
                )
                .unwrap()
        }),
    );
    report(
        "move_folder (100 notes)",
        time(|run| {
            let (from, to) = if run.is_multiple_of(2) {
                ("Folder 050", "Folder 050 moved")
            } else {
                ("Folder 050 moved", "Folder 050")
            };
            engine.move_folder(from, to).unwrap()
        }),
    );
    report(
        "external edit",
        time(|run| {
            let path = engine
                .root()
                .join(format!("Folder 003/Note {}.md", 300 + run));
            std::fs::write(&path, format!("# Edited {run}\n\n[[Note 1]]\n")).unwrap();
            engine.process_external_changes(vec![path]).unwrap();
        }),
    );
    report(
        "resolve_link",
        time(|run| {
            engine
                .resolve_link(
                    Some("Folder 004/Note 400.md"),
                    &format!("Note {}", run * 37),
                )
                .unwrap();
        }),
    );
    report(
        "backlinks",
        time(|run| {
            engine
                .backlinks(&format!("Folder 005/Note {}.md", 500 + run))
                .unwrap();
        }),
    );
    // The watcher's late reports of the edits above would send the
    // listings of changed paths to a full walk.
    engine.watched = Arc::new(AtomicBool::new(false));
    let listing = engine.list_workspace_entries().unwrap();
    report(
        "list every file",
        time(|_| {
            engine.list_workspace_entries().unwrap();
        }),
    );
    report(
        "list one changed file",
        time(|run| {
            let path = format!("Folder 006/Note {}.md", 600 + run);
            engine
                .list_workspace_entries_at(&[path])
                .unwrap()
                .unwrap()
                .applied_to(&listing);
        }),
    );
    report(
        "list a moved folder",
        time(|_| {
            let paths = ["Folder 050".to_owned(), "Folder 050 moved".to_owned()];
            engine
                .list_workspace_entries_at(&paths)
                .unwrap()
                .unwrap()
                .applied_to(&listing);
        }),
    );
}
