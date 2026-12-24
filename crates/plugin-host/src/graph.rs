//! The most a graph holds, on its way to a plugin and back.

use std::collections::HashSet;

use crate::Picture;

/// The most dots a graph draws, and the most files `links` lists.
pub const MAX_DOTS: usize = 50_000;

/// The most lines between them.
pub const MAX_LINES: usize = 200_000;

/// The most kinds of dot, each a switch in the legend.
pub const MAX_KINDS: usize = 32;

/// The most bytes a dot's ID, label or path takes.
const MAX_TEXT: usize = 4_096;

/// A file in the workspace's link graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedFile {
    /// Its path, or for a missing file, the path the link writes.
    pub path: String,
    pub object_id: Option<String>,
    pub object_type: Option<String>,
    /// A link names it, but the workspace has no such file.
    pub missing: bool,
}

/// The workspace's files and the links between them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkGraph {
    pub files: Vec<LinkedFile>,
    /// Pairs of places in `files`, each pair once.
    pub links: Vec<(u32, u32)>,
    /// The workspace holds more than is here.
    pub cut: bool,
}

impl LinkGraph {
    /// Keep at most `files` files, those with the most links and then the
    /// first ones, and at most `links` of the links between them.
    pub fn limit(&mut self, files: usize, links: usize) {
        if self.files.len() > files {
            let mut degrees = vec![0u32; self.files.len()];
            for (from, to) in &self.links {
                degrees[*from as usize] += 1;
                degrees[*to as usize] += 1;
            }
            let mut kept: Vec<usize> = (0..self.files.len()).collect();
            kept.sort_by_key(|file| std::cmp::Reverse(degrees[*file]));
            kept.truncate(files);
            kept.sort_unstable();
            let mut places = vec![None; self.files.len()];
            for (place, file) in kept.into_iter().enumerate() {
                places[file] = Some(place as u32);
            }
            let mut old = places.iter();
            self.files
                .retain(|_| old.next().is_some_and(Option::is_some));
            self.links = self
                .links
                .iter()
                .filter_map(|(from, to)| Some((places[*from as usize]?, places[*to as usize]?)))
                .collect();
            self.cut = true;
        }
        if self.links.len() > links {
            self.links.truncate(links);
            self.cut = true;
        }
    }
}

impl Default for Picture {
    /// A graph with nothing in it.
    fn default() -> Self {
        Self {
            kinds: Vec::new(),
            dots: Vec::new(),
            lines: Vec::new(),
        }
    }
}

/// Fails, saying why, when `picture` is too large to draw or doesn't hold
/// together.
pub(crate) fn check_picture(picture: &Picture) -> Result<(), String> {
    for (what, count, most) in [
        ("kinds", picture.kinds.len(), MAX_KINDS),
        ("dots", picture.dots.len(), MAX_DOTS),
        ("lines", picture.lines.len(), MAX_LINES),
    ] {
        if count > most {
            return Err(format!(
                "The graph has {count} {what}, and Noura draws at most {most}."
            ));
        }
    }
    let long = |text: &str| text.len() > MAX_TEXT;
    let mut seen = HashSet::new();
    for kind in &picture.kinds {
        if kind.id.is_empty() || kind.label.trim().is_empty() {
            return Err("A kind of dot in the graph has no ID or no label.".to_owned());
        }
        if long(&kind.id) || long(&kind.label) {
            return Err("A kind of dot in the graph has too long a name.".to_owned());
        }
        if !seen.insert(kind.id.as_str()) {
            return Err(format!("The graph has two kinds with the ID {}.", kind.id));
        }
    }
    let mut seen = HashSet::with_capacity(picture.dots.len());
    for dot in &picture.dots {
        if dot.id.is_empty() {
            return Err("A dot in the graph has no ID.".to_owned());
        }
        if long(&dot.id) || long(&dot.label) || dot.path.as_deref().is_some_and(long) {
            return Err("A dot in the graph has too long a name.".to_owned());
        }
        if dot.kind as usize >= picture.kinds.len() {
            return Err(format!(
                "The dot {} is of a kind the graph doesn't have.",
                dot.id
            ));
        }
        if !seen.insert(dot.id.as_str()) {
            return Err(format!("The graph has two dots with the ID {}.", dot.id));
        }
    }
    let count = picture.dots.len() as u32;
    if picture
        .lines
        .iter()
        .any(|(from, to)| *from >= count || *to >= count)
    {
        return Err("A line in the graph leads to a dot it doesn't have.".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dot, DotKind};

    fn file(path: &str) -> LinkedFile {
        LinkedFile {
            path: path.to_owned(),
            object_id: None,
            object_type: None,
            missing: false,
        }
    }

    #[test]
    fn a_large_link_graph_keeps_its_most_linked_files() {
        let mut graph = LinkGraph {
            files: ["a", "b", "c", "d"].map(file).to_vec(),
            links: vec![(1, 3), (2, 3), (0, 1)],
            cut: false,
        };
        let whole = graph.clone();
        graph.limit(4, 3);
        assert_eq!(graph, whole);

        graph.limit(2, 3);
        assert!(graph.cut);
        let kept: Vec<&str> = graph.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(kept, ["b", "d"]);
        assert_eq!(graph.links, [(0, 1)]);

        let mut graph = whole;
        graph.limit(4, 1);
        assert!(graph.cut);
        assert_eq!((graph.files.len(), graph.links.len()), (4, 1));
    }

    fn picture(dots: usize, lines: Vec<(u32, u32)>) -> Picture {
        Picture {
            kinds: vec![DotKind {
                id: "note".to_owned(),
                label: "Notes".to_owned(),
                color: None,
                shown: true,
            }],
            dots: (0..dots)
                .map(|dot| Dot {
                    id: dot.to_string(),
                    label: String::new(),
                    kind: 0,
                    path: None,
                    faint: false,
                })
                .collect(),
            lines,
        }
    }

    #[test]
    fn a_picture_past_its_limits_or_that_leads_nowhere_is_refused() {
        assert_eq!(check_picture(&picture(MAX_DOTS, vec![(0, 1)])), Ok(()));
        let refused = |picture: Picture| check_picture(&picture).unwrap_err();
        assert_eq!(
            refused(picture(MAX_DOTS + 1, Vec::new())),
            "The graph has 50001 dots, and Noura draws at most 50000."
        );
        assert!(refused(picture(2, vec![(0, 1); MAX_LINES + 1])).contains("200001 lines"));
        assert!(refused(picture(2, vec![(0, 2)])).contains("leads to a dot"));
        let mut twice = picture(2, Vec::new());
        twice.dots[1].id = "0".to_owned();
        assert!(refused(twice).contains("two dots"));
        let mut kindless = picture(1, Vec::new());
        kindless.dots[0].kind = 1;
        assert!(refused(kindless).contains("of a kind"));
        let mut long = picture(1, Vec::new());
        long.dots[0].label = "x".repeat(MAX_TEXT + 1);
        assert!(refused(long).contains("too long"));
    }
}
