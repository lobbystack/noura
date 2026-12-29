//! What each file of the workspace is in the graph: its name, its kind and
//! that kind's color.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use plugin_sdk::{
    Color,
    graph::{Dot, Kind, Picture},
    links::{LinkGraph, LinkedFile},
};

use crate::words::Words;

/// Files that hold no object and aren't notes, such as images, and the
/// files of every type past the [`MOST_TYPES`] with the most.
pub(crate) const OTHER_FILES: &str = "other-files";

/// What a link names and nobody created.
pub(crate) const NOT_CREATED: &str = "not-created";

/// The legend's switch for files with no links, which are of other kinds.
pub(crate) const NO_LINKS: &str = "no-links";

/// The most object types the legend names.
const MOST_TYPES: usize = 8;

/// Each kind's color: the one Calendar gives the same kind, and Noura's
/// own for notes. Noura draws them calmer in a graph.
fn color(kind: &str) -> Option<Color> {
    match kind {
        "note" => None,
        "task" => Some(Color::Orange),
        "project" => Some(Color::Green),
        "event" => Some(Color::Blue),
        "transcription" => Some(Color::Purple),
        OTHER_FILES | NOT_CREATED | NO_LINKS => Some(Color::Gray),
        // Every other type shares one, and the legend's switches tell them
        // apart.
        _ => Some(Color::Yellow),
    }
}

fn kind_of(file: &LinkedFile) -> &str {
    if file.missing {
        return NOT_CREATED;
    }
    match file.object_type.as_deref() {
        // A type can't take a name the legend keeps for something else.
        Some(OTHER_FILES | NOT_CREATED | NO_LINKS) => OTHER_FILES,
        Some(object_type) if !object_type.is_empty() => object_type,
        _ if is_markdown(&file.path) => "note",
        _ => OTHER_FILES,
    }
}

fn is_markdown(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ending)| ending.eq_ignore_ascii_case("md"))
}

/// A file's name, without its ending when it's a note.
fn name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    if is_markdown(name) && name.len() > 3 {
        &name[..name.len() - 3]
    } else {
        name
    }
}

/// The graph's picture, without the kinds in `hidden`.
pub(crate) fn picture(graph: LinkGraph, hidden: &BTreeSet<String>, words: Words) -> Picture {
    let mut linked = vec![false; graph.files.len()];
    for (from, to) in &graph.links {
        linked[*from as usize] = true;
        linked[*to as usize] = true;
    }

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for file in &graph.files {
        *counts.entry(kind_of(file)).or_default() += 1;
    }
    let mut types: Vec<(&str, usize)> = counts
        .iter()
        .map(|(kind, count)| (*kind, *count))
        .filter(|(kind, _)| ![OTHER_FILES, NOT_CREATED].contains(kind))
        .collect();
    types.sort_by_key(|(kind, count)| (std::cmp::Reverse(*count), *kind));
    let others = types.len() > MOST_TYPES || counts.contains_key(OTHER_FILES);
    types.truncate(MOST_TYPES);
    let mut kinds: Vec<&str> = types.into_iter().map(|(kind, _)| kind).collect();
    if others {
        kinds.push(OTHER_FILES);
    }
    if counts.contains_key(NOT_CREATED) {
        kinds.push(NOT_CREATED);
    }
    let places: HashMap<&str, u32> = kinds
        .iter()
        .enumerate()
        .map(|(place, kind)| (*kind, place as u32))
        .collect();
    // The switch means nothing while every file has links, or none does.
    let some_alone = linked.contains(&false) && linked.contains(&true);
    let kinds = kinds
        .iter()
        .copied()
        .chain(some_alone.then_some(NO_LINKS))
        .map(|kind| Kind {
            id: kind.to_owned(),
            label: words.kind(kind),
            color: color(kind),
            shown: !hidden.contains(kind),
        })
        .collect();

    // Two files that share a name show their folders too.
    let mut names: HashMap<&str, usize> = HashMap::new();
    for file in &graph.files {
        *names.entry(name(&file.path)).or_default() += 1;
    }
    let without_alone = some_alone && hidden.contains(NO_LINKS);
    let mut at = vec![None; graph.files.len()];
    let mut taken: HashSet<&str> = HashSet::new();
    let mut dots: Vec<Dot> = Vec::with_capacity(graph.files.len());
    for (index, file) in graph.files.iter().enumerate() {
        if without_alone && !linked[index] {
            continue;
        }
        // A copy made in another app holds the same stable ID.
        let id = match file.id.as_deref() {
            Some(id) if taken.insert(id) => id,
            _ => file.path.as_str(),
        };
        let short = name(&file.path);
        let label = match file.path.rsplit_once('/') {
            Some((folder, _)) if names[short] > 1 => {
                format!("{}/{short}", folder.rsplit('/').next().unwrap_or(folder))
            }
            _ => short.to_owned(),
        };
        let kind = kind_of(file);
        at[index] = Some(dots.len() as u32);
        dots.push(Dot {
            id: id.to_owned(),
            label,
            kind: places
                .get(kind)
                .or_else(|| places.get(OTHER_FILES))
                .copied()
                .unwrap_or_default(),
            path: Some(file.path.clone()),
            faint: file.missing,
        });
    }
    let lines = graph
        .links
        .iter()
        .filter_map(|(from, to)| Some((at[*from as usize]?, at[*to as usize]?)))
        .collect();
    Picture { kinds, dots, lines }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plugin_sdk::locale::Lang;

    fn file(path: &str, object_type: Option<&str>) -> LinkedFile {
        LinkedFile {
            path: path.to_owned(),
            id: object_type.map(|kind| format!("{kind}_{path}")),
            object_type: object_type.map(str::to_owned),
            missing: false,
        }
    }

    fn graph(files: Vec<LinkedFile>, links: Vec<(u32, u32)>) -> LinkGraph {
        LinkGraph {
            files,
            links,
            cut: false,
        }
    }

    fn drawn(graph: LinkGraph, hidden: &[&str]) -> Picture {
        let hidden = hidden.iter().map(|kind| (*kind).to_owned()).collect();
        picture(graph, &hidden, Words(Lang::En))
    }

    fn labels(picture: &Picture) -> Vec<&str> {
        picture.dots.iter().map(|dot| dot.label.as_str()).collect()
    }

    fn kinds(picture: &Picture) -> Vec<&str> {
        picture
            .kinds
            .iter()
            .map(|kind| kind.label.as_str())
            .collect()
    }

    #[test]
    fn each_file_is_a_dot_of_its_kind() {
        let mut missing = file("Later", None);
        missing.missing = true;
        let picture = drawn(
            graph(
                vec![
                    file("Garden.md", None),
                    file("Notes/Soil.md", Some("note")),
                    file("Tasks/Water.md", Some("task")),
                    file("map.png", None),
                    missing,
                ],
                vec![(0, 1), (0, 3), (0, 4)],
            ),
            &[],
        );
        assert_eq!(
            labels(&picture),
            ["Garden", "Soil", "Water", "map.png", "Later"]
        );
        assert_eq!(
            kinds(&picture),
            [
                "Notes",
                "Tasks",
                "Other files",
                "Not created yet",
                "No links"
            ]
        );
        let kind: Vec<u32> = picture.dots.iter().map(|dot| dot.kind).collect();
        assert_eq!(kind, [0, 0, 1, 2, 3]);
        assert!(picture.dots[4].faint);
        assert_eq!(picture.dots[4].path.as_deref(), Some("Later"));
        assert_eq!(picture.lines, [(0, 1), (0, 3), (0, 4)]);
    }

    #[test]
    fn hiding_the_files_without_links_leaves_the_lines_right() {
        let files = vec![
            file("Alone.md", None),
            file("A.md", None),
            file("B.md", None),
        ];
        let picture = drawn(graph(files.clone(), vec![(1, 2)]), &[NO_LINKS]);
        assert_eq!(labels(&picture), ["A", "B"]);
        assert_eq!(picture.lines, [(0, 1)]);
        assert!(!picture.kinds[1].shown);

        // Where nothing links, there would be nothing left.
        let picture = drawn(graph(files, Vec::new()), &[NO_LINKS]);
        assert_eq!(picture.dots.len(), 3);
        assert_eq!(kinds(&picture), ["Notes"]);
    }

    #[test]
    fn a_hidden_kind_keeps_its_dots_for_its_switch() {
        let files = vec![file("A.md", None), file("T.md", Some("task"))];
        let picture = drawn(graph(files, vec![(0, 1)]), &["task"]);
        assert_eq!(picture.dots.len(), 2);
        assert_eq!(
            picture
                .kinds
                .iter()
                .map(|kind| kind.shown)
                .collect::<Vec<_>>(),
            [true, false]
        );
    }

    #[test]
    fn files_that_share_a_name_or_an_id_stay_apart() {
        let mut copy = file("Copies/Plan.md", Some("note"));
        copy.id = Some("note_1".to_owned());
        let mut plan = file("Work/Plan.md", Some("note"));
        plan.id = Some("note_1".to_owned());
        let picture = drawn(
            graph(vec![plan, copy, file("計画.md", None)], Vec::new()),
            &[],
        );
        assert_eq!(labels(&picture), ["Work/Plan", "Copies/Plan", "計画"]);
        let ids: HashSet<&str> = picture.dots.iter().map(|dot| dot.id.as_str()).collect();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn the_legend_names_few_types_and_gathers_the_rest() {
        let mut files: Vec<LinkedFile> = (0..12)
            .flat_map(|kind| {
                let object_type = format!("type-{kind:02}");
                (0..=12 - kind)
                    .map(move |copy| file(&format!("{kind}-{copy}.md"), Some(&object_type)))
            })
            .collect();
        files.push(file("odd.md", Some(NO_LINKS)));
        let picture = drawn(graph(files, vec![(0, 1)]), &[]);
        assert_eq!(picture.kinds.len(), MOST_TYPES + 2);
        assert_eq!(picture.kinds[MOST_TYPES].id, OTHER_FILES);
        assert_eq!(picture.dots.last().unwrap().kind as usize, MOST_TYPES);
        let ids: HashSet<&str> = picture.kinds.iter().map(|kind| kind.id.as_str()).collect();
        assert_eq!(ids.len(), picture.kinds.len());
    }

    #[test]
    fn a_name_keeps_everything_but_a_notes_ending() {
        assert_eq!(name("a/b/Sketch.MD"), "Sketch");
        assert_eq!(name("v1.2.md"), "v1.2");
        assert_eq!(name(".md"), ".md");
        assert_eq!(name("a/photo.jpeg"), "photo.jpeg");
    }
}
