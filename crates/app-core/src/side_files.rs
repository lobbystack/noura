//! The side panel's file list: the workspace's files as rows, with the
//! side panel's own open folders, or a flat list of the files whose name or
//! path holds a filter. The rows build again only when the listing, the
//! filter or the open folders change, not each frame.

use std::collections::BTreeSet;

use crate::{EntryKind, FileTree};

/// One row of the side panel's file list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideFileRow {
    /// The name the tree shows: Markdown files appear without `.md`.
    pub name: String,
    pub relative_path: String,
    pub kind: EntryKind,
    /// How deep the row sits: 0 for top-level rows and for every row of a
    /// filtered list.
    pub depth: usize,
    /// Whether a folder shows its contents.
    pub expanded: bool,
    /// Whether the file is a PDF.
    pub pdf: bool,
}

#[derive(Default)]
pub(crate) struct SideFiles {
    filter: String,
    /// The folders open in the side panel, apart from the sidebar's.
    expanded: BTreeSet<String>,
    rows: Vec<SideFileRow>,
    /// The listing the rows were built from, once built.
    built: Option<Option<u64>>,
    /// The filter or the open folders changed since the rows were built.
    stale: bool,
}

impl SideFiles {
    pub(crate) fn filter(&self) -> &str {
        &self.filter
    }

    pub(crate) fn set_filter(&mut self, filter: &str) {
        if self.filter != filter {
            filter.clone_into(&mut self.filter);
            self.stale = true;
        }
    }

    pub(crate) fn toggle(&mut self, folder: &str) {
        if !self.expanded.remove(folder) {
            self.expanded.insert(folder.to_owned());
        }
        self.stale = true;
    }

    /// The rows for `tree`, built again when it's another listing or the
    /// filter or open folders changed.
    pub(crate) fn rows(&mut self, tree: Option<&FileTree>) -> &[SideFileRow] {
        let listing = tree.map(FileTree::id);
        if self.stale || self.built != Some(listing) {
            self.rows.clear();
            if let Some(tree) = tree {
                let query = self.filter.trim().to_lowercase();
                if query.is_empty() {
                    walk(tree, "", 0, &self.expanded, &mut self.rows);
                } else {
                    walk_filtered(tree, "", &query, &mut self.rows);
                }
            }
            self.built = Some(listing);
            self.stale = false;
        }
        &self.rows
    }
}

fn row(child: crate::TreeRow, depth: usize, expanded: bool) -> SideFileRow {
    let pdf = child.relative_path.to_lowercase().ends_with(".pdf");
    SideFileRow {
        name: child.name,
        relative_path: child.relative_path,
        kind: child.kind,
        depth,
        expanded,
        pdf,
    }
}

fn walk(
    tree: &FileTree,
    folder: &str,
    depth: usize,
    expanded: &BTreeSet<String>,
    out: &mut Vec<SideFileRow>,
) {
    for child in tree.children(folder).unwrap_or_default() {
        let open = child.kind == EntryKind::Folder && expanded.contains(&child.relative_path);
        let path = child.relative_path.clone();
        out.push(row(child, depth, open));
        if open {
            walk(tree, &path, depth + 1, expanded, out);
        }
    }
}

fn walk_filtered(tree: &FileTree, folder: &str, query: &str, out: &mut Vec<SideFileRow>) {
    for child in tree.children(folder).unwrap_or_default() {
        if child.kind == EntryKind::Folder {
            let path = child.relative_path.clone();
            walk_filtered(tree, &path, query, out);
        } else if child.name.to_lowercase().contains(query)
            || child.relative_path.to_lowercase().contains(query)
        {
            out.push(row(child, 0, false));
        }
    }
}
