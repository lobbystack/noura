//! Workspace files for the tests to start from.

use std::path::Path;

/// A note whose ID ends in `id`, holding `body`.
pub fn note(id: &str, body: &str) -> String {
    format!(
        "---\nid: note_01jbcdefghjkmnpqrstvwxyz0{id}\ntype: note\n\
         created: 2026-11-02T10:00:00Z\nupdated: 2026-11-20T16:30:00Z\n---\n{body}"
    )
}

/// A task whose ID ends in `id`, with `properties`, each a line of YAML
/// ending in a newline, holding `body`.
pub fn task(id: &str, properties: &str, body: &str) -> String {
    format!(
        "---\nid: task_01jbcdefghjkmnpqrstvwxyz0{id}\ntype: task\n{properties}\
         created: 2026-11-01T10:00:00Z\nupdated: 2026-11-01T10:00:00Z\n---\n{body}"
    )
}

/// An active project whose ID ends in `id`, holding `body`.
pub fn project(id: &str, body: &str) -> String {
    format!(
        "---\nid: project_01jbcdefghjkmnpqrstvwxyz0{id}\ntype: project\nstatus: active\n\
         created: 2026-10-01T10:00:00Z\nupdated: 2026-11-20T16:30:00Z\n---\n{body}"
    )
}

/// Write `text` to `path` inside `folder`, making the folders on the way.
pub fn write(folder: &Path, path: &str, text: &str) {
    let path = folder.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}
