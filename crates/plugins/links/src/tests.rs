//! The page and its events against a host that answers from memory and
//! counts what the page asks.

use std::cell::{Cell, RefCell};

use plugin_sdk::{
    Error, Event, Node, NodeKind, Target, TextRange,
    workspace::{
        Backlink, IncomingLink, LinkPlace, MentioningFile, MentioningFiles, OutgoingLink, Snippet,
        UnlinkedMention,
    },
};

use super::{State, draw, handle};
use crate::host::Host;

/// A `link-mention` call: the source, the range, the revision and the target.
type Linked = (String, (u32, u32), String, String);

/// An `open-file` call: the path and the range.
type Opened = (String, Option<(u32, u32)>);

#[derive(Default)]
struct Fake {
    active: Option<String>,
    backlinks: Vec<Backlink>,
    outgoing: Vec<OutgoingLink>,
    unlinked: Vec<MentioningFile>,
    /// Whether the unlinked search read every file.
    partial: bool,
    /// What `link-mention` fails with, if it fails.
    link_error: RefCell<Option<Error>>,
    unlinked_calls: Cell<usize>,
    linked: RefCell<Vec<Linked>>,
    opened: RefCell<Vec<Opened>>,
}

impl Host for Fake {
    fn active_file(&self) -> Result<Option<String>, Error> {
        Ok(self.active.clone())
    }

    fn backlinks(&self, _path: &str) -> Result<Vec<Backlink>, Error> {
        Ok(self.backlinks.clone())
    }

    fn outgoing_links(&self, _path: &str) -> Result<Vec<OutgoingLink>, Error> {
        Ok(self.outgoing.clone())
    }

    fn unlinked_mentions(&self, _path: &str) -> Result<MentioningFiles, Error> {
        self.unlinked_calls.set(self.unlinked_calls.get() + 1);
        Ok(MentioningFiles {
            files: self.unlinked.clone(),
            complete: !self.partial,
        })
    }

    fn link_mention(
        &self,
        source: &str,
        range: TextRange,
        revision: &str,
        target: &str,
    ) -> Result<String, Error> {
        self.linked.borrow_mut().push((
            source.to_owned(),
            (range.start, range.end),
            revision.to_owned(),
            target.to_owned(),
        ));
        match self.link_error.borrow_mut().take() {
            Some(error) => Err(error),
            None => Ok("r2".to_owned()),
        }
    }

    fn open_file(&self, path: &str, range: Option<TextRange>) -> Result<(), Error> {
        self.opened
            .borrow_mut()
            .push((path.to_owned(), range.map(|range| (range.start, range.end))));
        Ok(())
    }
}

fn range(start: u32, end: u32) -> TextRange {
    TextRange { start, end }
}

fn snippet(before: &str, highlight: &str, after: &str) -> Option<Snippet> {
    Some(Snippet {
        before: before.into(),
        highlight: highlight.into(),
        after: after.into(),
    })
}

fn body_link(start: u32, end: u32, before: &str, after: &str) -> IncomingLink {
    IncomingLink {
        place: LinkPlace::Body,
        range: Some(range(start, end)),
        snippet: snippet(before, "[[Garden]]", after),
    }
}

fn backlink(path: &str, links: Vec<IncomingLink>) -> Backlink {
    Backlink {
        path: path.into(),
        title: crate::page::title_of(path),
        revision: format!("rev-{path}"),
        links,
    }
}

fn outgoing(target: &str, path: Option<&str>) -> OutgoingLink {
    OutgoingLink {
        target: target.into(),
        fragment: None,
        path: path.map(str::to_owned),
        title: path.map_or_else(|| target.to_owned(), crate::page::title_of),
        embed: false,
        place: LinkPlace::Body,
        range: Some(range(0, 1)),
    }
}

fn garden() -> Fake {
    Fake {
        active: Some("Garden.md".into()),
        backlinks: vec![
            backlink(
                "Notes/Plan.md",
                vec![
                    body_link(6, 16, "Plant ", " soon."),
                    IncomingLink {
                        place: LinkPlace::Property("project".into()),
                        range: None,
                        snippet: None,
                    },
                ],
            ),
            backlink("Diary.md", vec![body_link(4, 14, "The ", " grew.")]),
        ],
        outgoing: vec![
            outgoing("Compost", Some("Compost.md")),
            outgoing("Trellis", None),
            outgoing("compost", Some("Compost.md")),
            outgoing("trellis", None),
        ],
        unlinked: vec![MentioningFile {
            path: "Log.md".into(),
            title: "Log".into(),
            revision: "r1".into(),
            mentions: vec![
                UnlinkedMention {
                    range: range(9, 15),
                    text: "garden".into(),
                    snippet: snippet("Weeded the ", "garden", "."),
                },
                UnlinkedMention {
                    range: range(30, 36),
                    text: "Garden".into(),
                    snippet: None,
                },
            ],
        }],
        ..Fake::default()
    }
}

fn find<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    nodes.iter().find(|node| node.id == id)
}

fn exists(nodes: &[Node], id: &str) -> bool {
    find(nodes, id).is_some()
}

/// The label of the item, button or text node `id`, or a heading's text
/// and its detail.
fn label(nodes: &[Node], id: &str) -> String {
    match &find(nodes, id)
        .unwrap_or_else(|| panic!("no node {id}"))
        .kind
    {
        NodeKind::Item(item) => match &item.detail {
            Some(detail) => format!("{} | {detail}", item.label),
            None => item.label.clone(),
        },
        NodeKind::Button(label) | NodeKind::Text(label) => label.clone(),
        NodeKind::Heading(heading) => match &heading.detail {
            Some(detail) => format!("{} | {detail}", heading.text),
            None => heading.text.clone(),
        },
        NodeKind::Empty(empty) => empty.title.clone(),
        other => panic!("{id} is {other:?}"),
    }
}

/// The labels of the list `id`'s items, in order.
fn rows(nodes: &[Node], id: &str) -> Vec<String> {
    find(nodes, id)
        .unwrap_or_else(|| panic!("no list {id}"))
        .children
        .iter()
        .map(|&index| label(nodes, &nodes[index as usize].id))
        .collect()
}

fn activate(host: &Fake, state: &mut State, list: &str, item: &str) {
    let target = Target {
        node: list.into(),
        item: item.into(),
    };
    handle(host, state, &Event::Activated(target));
}

fn press(host: &Fake, state: &mut State, button: &str) {
    handle(host, state, &Event::Pressed(button.into()));
}

#[test]
fn with_no_file_open_the_page_says_so() {
    let host = Fake::default();
    let nodes = draw(&host, &mut State::new());
    assert_eq!(label(&nodes, "empty"), "No note open");
    assert_eq!(nodes.len(), 2);
}

#[test]
fn backlinks_list_each_linking_file_then_each_of_its_links() {
    let host = garden();
    let nodes = draw(&host, &mut State::new());

    assert_eq!(label(&nodes, "title"), "Garden");
    assert_eq!(label(&nodes, "backlinks"), "Backlinks | 2");
    assert_eq!(
        rows(&nodes, "backlink-0"),
        ["Plan | 2", "Plant [[Garden]] soon.", "project"]
    );
    assert_eq!(
        rows(&nodes, "backlink-1"),
        ["Diary | 1", "The [[Garden]] grew."]
    );
}

#[test]
fn opening_a_row_opens_its_file_at_the_link() {
    let host = garden();
    let mut state = State::new();
    draw(&host, &mut state);

    activate(&host, &mut state, "backlink-0", "backlink-0-0");
    // A link in a property has no place in the text.
    activate(&host, &mut state, "backlink-0", "backlink-0-1");
    // A file's title opens it at its first link.
    activate(&host, &mut state, "backlink-1", "backlink-1-file");

    assert_eq!(
        *host.opened.borrow(),
        [
            ("Notes/Plan.md".to_owned(), Some((6, 16))),
            ("Notes/Plan.md".to_owned(), None),
            ("Diary.md".to_owned(), Some((4, 14))),
        ]
    );
}

#[test]
fn only_an_opened_row_or_a_pressed_button_does_anything() {
    let host = garden();
    let mut state = State::new();
    draw(&host, &mut state);

    let target = Target {
        node: "backlink-0".into(),
        item: "backlink-0-0".into(),
    };
    handle(&host, &mut state, &Event::Selected(target));
    press(&host, &mut state, "backlink-0-0");
    activate(&host, &mut state, "unlinked", "unlinked-show");

    assert!(host.opened.borrow().is_empty());
    assert!(!state.unlinked_open);
}

#[test]
fn unlinked_mentions_stay_unread_until_you_show_them() {
    let host = garden();
    let mut state = State::new();
    let nodes = draw(&host, &mut state);
    draw(&host, &mut state);

    assert_eq!(host.unlinked_calls.get(), 0);
    assert_eq!(label(&nodes, "unlinked"), "Unlinked mentions");
    assert_eq!(label(&nodes, "unlinked-show"), "Show");
    assert!(!exists(&nodes, "unlinked-0"));

    press(&host, &mut state, "unlinked-show");
    let nodes = draw(&host, &mut state);

    assert_eq!(host.unlinked_calls.get(), 1);
    assert_eq!(label(&nodes, "unlinked"), "Unlinked mentions | 1");
    assert_eq!(label(&nodes, "unlinked-hide"), "Hide");
    assert_eq!(rows(&nodes, "unlinked-0"), ["Log | 2"]);
    assert_eq!(rows(&nodes, "unlinked-0-0"), ["Weeded the garden."]);
    // Without a snippet, the mention as written.
    assert_eq!(rows(&nodes, "unlinked-0-1"), ["Garden"]);
    assert_eq!(label(&nodes, "unlinked-0-0-link"), "Link");

    press(&host, &mut state, "unlinked-hide");
    draw(&host, &mut state);
    assert_eq!(host.unlinked_calls.get(), 1);
}

#[test]
fn link_turns_the_mention_into_a_link_with_the_revision_read() {
    let host = garden();
    let mut state = State::new();
    draw(&host, &mut state);
    press(&host, &mut state, "unlinked-show");
    draw(&host, &mut state);

    press(&host, &mut state, "unlinked-0-1-link");

    assert_eq!(
        *host.linked.borrow(),
        [(
            "Log.md".to_owned(),
            (30, 36),
            "r1".to_owned(),
            "Garden.md".to_owned()
        )]
    );
    assert_eq!(state.problem, None);
}

#[test]
fn a_link_that_fails_says_why_under_its_file_until_one_works() {
    let host = garden();
    let mut state = State::new();
    draw(&host, &mut state);
    press(&host, &mut state, "unlinked-show");
    draw(&host, &mut state);

    *host.link_error.borrow_mut() = Some(Error::RevisionConflict("Log.md".into()));
    press(&host, &mut state, "unlinked-0-0-link");
    let nodes = draw(&host, &mut state);
    assert_eq!(
        label(&nodes, "unlinked-0-problem"),
        "The note changed. Try again."
    );

    press(&host, &mut state, "unlinked-0-0-link");
    let nodes = draw(&host, &mut state);
    assert!(!exists(&nodes, "unlinked-0-problem"));
}

#[test]
fn a_failure_for_a_file_no_longer_listed_shows_under_the_heading() {
    let mut host = garden();
    let mut state = State::new();
    draw(&host, &mut state);
    press(&host, &mut state, "unlinked-show");
    draw(&host, &mut state);
    *host.link_error.borrow_mut() = Some(Error::CapabilityNotDeclared("link-mentions".into()));
    press(&host, &mut state, "unlinked-0-0-link");

    host.unlinked.clear();
    let nodes = draw(&host, &mut state);

    assert_eq!(
        label(&nodes, "unlinked-problem"),
        "Allow Links to change notes in Settings."
    );
    assert_eq!(label(&nodes, "unlinked-none"), "No unlinked mentions");
}

#[test]
fn a_search_that_stopped_early_says_so_under_the_mentions() {
    let mut host = garden();
    let mut state = State::new();
    draw(&host, &mut state);
    press(&host, &mut state, "unlinked-show");
    let nodes = draw(&host, &mut state);
    assert!(!exists(&nodes, "unlinked-partial"));

    host.partial = true;
    let nodes = draw(&host, &mut state);
    assert_eq!(
        label(&nodes, "unlinked-partial"),
        "Noura searched only some notes."
    );
    // Under the section's last row, before Outgoing links.
    let at = |id: &str| nodes.iter().position(|node| node.id == id).unwrap();
    assert!(at("unlinked-0-1-link") < at("unlinked-partial"));
    assert!(at("unlinked-partial") < at("outgoing"));

    // With nothing found, it says both.
    host.unlinked.clear();
    let nodes = draw(&host, &mut state);
    assert_eq!(label(&nodes, "unlinked-none"), "No unlinked mentions");
    assert!(exists(&nodes, "unlinked-partial"));
}

#[test]
fn outgoing_links_list_each_file_once_and_missing_ones_as_text() {
    let host = garden();
    let mut state = State::new();
    let nodes = draw(&host, &mut state);

    assert_eq!(label(&nodes, "outgoing"), "Outgoing links | 2");
    assert_eq!(rows(&nodes, "outgoing-list"), ["Compost"]);
    assert!(matches!(
        &find(&nodes, "outgoing-1").unwrap().kind,
        NodeKind::Text(text) if text == "Trellis"
    ));
    assert!(!exists(&nodes, "outgoing-3"));

    activate(&host, &mut state, "outgoing-list", "outgoing-0");
    activate(&host, &mut state, "outgoing-list", "outgoing-1");
    assert_eq!(*host.opened.borrow(), [("Compost.md".to_owned(), None)]);
}

#[test]
fn empty_sections_say_so() {
    let host = Fake {
        active: Some("Alone.md".into()),
        ..Fake::default()
    };
    let mut state = State::new();
    draw(&host, &mut state);
    press(&host, &mut state, "unlinked-show");
    let nodes = draw(&host, &mut state);

    assert_eq!(label(&nodes, "backlinks"), "Backlinks | 0");
    assert_eq!(label(&nodes, "backlinks-none"), "No backlinks");
    assert_eq!(label(&nodes, "unlinked-none"), "No unlinked mentions");
    assert_eq!(label(&nodes, "outgoing-none"), "No outgoing links");
}

#[test]
fn a_long_section_shows_all_once_you_ask_until_you_look_at_another_file() {
    let mut host = garden();
    host.backlinks = (0..40)
        .map(|index| backlink(&format!("Day {index}.md"), vec![body_link(0, 10, "", "")]))
        .collect();
    let mut state = State::new();

    let nodes = draw(&host, &mut state);
    // A title and one link each: 15 files in 30 rows.
    assert!(exists(&nodes, "backlink-14"));
    assert!(!exists(&nodes, "backlink-15"));
    assert_eq!(label(&nodes, "backlinks-all"), "Show all");

    press(&host, &mut state, "backlinks-all");
    let nodes = draw(&host, &mut state);
    assert!(exists(&nodes, "backlink-39"));
    assert!(!exists(&nodes, "backlinks-all"));

    host.active = Some("Notes/Plan.md".into());
    let nodes = draw(&host, &mut state);
    assert!(!exists(&nodes, "backlink-15"));
    assert_eq!(label(&nodes, "title"), "Plan");
}

#[test]
fn unlinked_mentions_close_again_when_you_look_at_another_file() {
    let mut host = garden();
    let mut state = State::new();
    draw(&host, &mut state);
    press(&host, &mut state, "unlinked-show");
    draw(&host, &mut state);
    assert_eq!(host.unlinked_calls.get(), 1);

    host.active = Some("Notes/Plan.md".into());
    let nodes = draw(&host, &mut state);
    draw(&host, &mut state);
    assert_eq!(label(&nodes, "unlinked-show"), "Show");
    assert!(!exists(&nodes, "unlinked-0"));

    // Back on Garden, they stay closed until you show them again.
    host.active = Some("Garden.md".into());
    let nodes = draw(&host, &mut state);
    assert_eq!(label(&nodes, "unlinked-show"), "Show");
    assert_eq!(host.unlinked_calls.get(), 1);
}
