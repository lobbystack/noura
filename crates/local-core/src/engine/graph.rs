//! Every file and the links between them, read from the index alone, for
//! a picture of the whole workspace.

use std::collections::{BTreeSet, HashMap};

use workspace_format::orb::{ORB_RUN_TYPE, ORB_TYPE};

use super::*;

/// A file in the workspace's link graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedFile {
    /// Its path, or the link's target as written for a file that doesn't
    /// exist.
    pub path: String,
    /// The stable ID of the object it holds.
    pub object_id: Option<String>,
    pub object_type: Option<String>,
    /// A link names it, but no such file exists.
    pub missing: bool,
}

/// The workspace's files and the links between them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkGraph {
    pub files: Vec<LinkedFile>,
    /// Pairs of indexes into `files`, the smaller first, each pair once.
    pub links: Vec<(u32, u32)>,
}

impl WorkspaceEngine {
    /// Every Markdown file, every other file that one links to, and the
    /// links between them. The files of chats and Orbs stay out.
    pub fn link_graph(&self) -> Result<LinkGraph> {
        let targets = self.link_targets()?;
        let index = self.index.lock().map_err(|_| lock_error("links_read"))?;
        let rows = index.graph_files()?;
        let links = index.graph_links()?;
        let relations = index.graph_relations()?;
        drop(index);
        let left_out = |path: &str, object_type: Option<&str>| {
            chats::in_chats_folder(path)
                || object_type.is_some_and(|object_type| {
                    [ORB_TYPE, ORB_RUN_TYPE].contains(&object_type)
                        || object_type.starts_with("chat")
                })
        };
        let mut graph = LinkGraph::default();
        let mut by_path: HashMap<String, u32> = HashMap::new();
        let mut by_id: HashMap<String, u32> = HashMap::new();
        let mut others: HashSet<String> = HashSet::new();
        for (path, markdown, object_id, object_type) in rows {
            if left_out(&path, object_type.as_deref()) {
                continue;
            }
            if !markdown {
                others.insert(path);
                continue;
            }
            let index = graph.files.len() as u32;
            by_path.insert(path.clone(), index);
            if let Some(id) = &object_id {
                by_id.insert(id.clone(), index);
            }
            graph.files.push(LinkedFile {
                path,
                object_id,
                object_type,
                missing: false,
            });
        }
        let mut pairs: BTreeSet<(u32, u32)> = BTreeSet::new();
        for (source, target) in links {
            let Some(from) = by_path.get(&source).copied() else {
                continue;
            };
            let resolved = targets
                .resolve(
                    &self.canonical_link_path(&source),
                    &self.canonical_link_target(&target),
                )
                .map(|found| self.local_link_path(&found))
                .or_else(|| self.attachment_at(&source, &target));
            let (path, missing) = match resolved {
                Some(path) if by_path.contains_key(&path) || others.contains(&path) => {
                    (path, false)
                }
                // It leads to a chat's or an Orb's file.
                Some(_) => continue,
                None if target.contains("://") => continue,
                None => (workspace_format::links::link_path(&target), true),
            };
            let to = *by_path.entry(path.clone()).or_insert_with(|| {
                graph.files.push(LinkedFile {
                    path,
                    object_id: None,
                    object_type: None,
                    missing,
                });
                graph.files.len() as u32 - 1
            });
            pairs.insert((from.min(to), from.max(to)));
        }
        for (source, target) in relations {
            if let (Some(from), Some(to)) = (by_path.get(&source), by_id.get(&target)) {
                pairs.insert((*from.min(to), *from.max(to)));
            }
        }
        graph.links = pairs.into_iter().filter(|(from, to)| from != to).collect();
        Ok(graph)
    }
}
