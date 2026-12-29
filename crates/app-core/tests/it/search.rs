//! Seam 1: full-text search over a real workspace folder. Every query is
//! plain text: each word must match, a partial word matches as a prefix,
//! and accents don't matter.

use crate::support;
use app_core::{SearchHit, SearchQuery, Workspace, WorkspaceService};
use support::Fixture;

fn open(fixture: &Fixture) -> Workspace {
    WorkspaceService::new(fixture.app_data.path())
        .open_folder(&fixture.root)
        .unwrap()
}

fn search(workspace: &Workspace, text: &str) -> Vec<SearchHit> {
    workspace
        .search(&SearchQuery {
            text: text.to_owned(),
            ..SearchQuery::default()
        })
        .unwrap()
}

/// The titles of the hits for `text`, sorted, for checks that don't care
/// about the order.
fn found(workspace: &Workspace, text: &str) -> Vec<String> {
    let mut titles: Vec<String> = search(workspace, text)
        .into_iter()
        .map(|hit| hit.title)
        .collect();
    titles.sort();
    titles
}

#[test]
fn search_finds_words_in_titles_file_names_properties_and_bodies() {
    let fixture = Fixture::new(&[
        ("Recipes/Risotto.md", b"Add the saffron last\n"),
        ("Café notes.md", b"Opening hours\n"),
        ("Groceries.md", b"# Weekly shopping\n\nMilk and bread\n"),
        (
            "Ideas.md",
            b"---\nstatus: brainstorming\n---\nA loose idea\n",
        ),
        (
            "Plan.md",
            "---\nid: note_01jbcdefghjkmnpqrstvwxyz0a\ntype: note\ncolor: turquoise\n\
             created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n---\n\nUn café noir\n"
                .as_bytes(),
        ),
    ]);
    let workspace = open(&fixture);

    // File names, a heading, a body, and properties with and without an ID.
    assert_eq!(found(&workspace, "groceries"), ["Groceries"]);
    assert_eq!(found(&workspace, "weekly"), ["Groceries"]);
    assert_eq!(found(&workspace, "bread"), ["Groceries"]);
    assert_eq!(found(&workspace, "turquoise"), ["Plan"]);
    assert_eq!(found(&workspace, "brainstorming"), ["Ideas"]);
    // Every word must match.
    assert_eq!(found(&workspace, "saffron last"), ["Risotto"]);
    assert!(found(&workspace, "saffron missing").is_empty());
    // A partial word matches as a prefix, but not from the middle.
    assert_eq!(found(&workspace, "saff"), ["Risotto"]);
    assert_eq!(found(&workspace, "brain"), ["Ideas"]);
    assert!(found(&workspace, "affron").is_empty());
    // Accents don't matter, either way round.
    assert_eq!(found(&workspace, "cafe"), ["Café notes", "Plan"]);
    assert_eq!(found(&workspace, "CAFÉ"), ["Café notes", "Plan"]);
    // Nothing typed finds nothing.
    assert!(found(&workspace, "   ").is_empty());
}

#[test]
fn a_match_in_the_title_ranks_above_a_match_in_the_body_alone() {
    let fixture = Fixture::new(&[
        // Short notes that say "saffron" again and again, which a ranking
        // by body text alone would put first.
        ("Paella.md", b"saffron saffron saffron\n"),
        ("Rice.md", b"Saffron rice, saffron broth\n"),
        (
            "Saffron.md",
            b"A spice from crocus flowers, picked by hand in the autumn and dried \
              slowly over a low fire before it reaches the market stalls.\n",
        ),
    ]);
    let workspace = open(&fixture);

    let titles: Vec<String> = search(&workspace, "saffron")
        .into_iter()
        .map(|hit| hit.title)
        .collect();
    assert_eq!(titles[0], "Saffron");
    assert_eq!(titles.len(), 3);
}

#[test]
fn a_heading_ranks_as_body_text_below_the_title() {
    let fixture = Fixture::new(&[
        // The title is the file name; a heading inside the file is
        // ordinary text.
        (
            "Paella.md",
            b"# Saffron rice\n\nA rice dish from crocus country, cooked by hand in the \
              autumn and served slowly.\n",
        ),
        (
            "Saffron.md",
            b"A spice from crocus flowers, picked by hand in the autumn and dried slowly.\n",
        ),
    ]);
    let workspace = open(&fixture);

    let hits = search(&workspace, "saffron");
    let titles: Vec<&str> = hits.iter().map(|hit| hit.title.as_str()).collect();
    assert_eq!(titles, ["Saffron", "Paella"]);
    // The heading is the text that matches, so the hit shows it.
    assert!(
        hits[1].snippet.contains("Saffron rice"),
        "{}",
        hits[1].snippet
    );
    assert!(!hits[1].snippet.contains('\u{2}'), "{:?}", hits[1].snippet);
}

#[test]
fn each_hit_shows_its_title_type_folder_and_the_matching_text() {
    let fixture = Fixture::new(&[
        (
            "Projects/Launch/Kickoff.md",
            b"---\nid: task_01jbcdefghjkmnpqrstvwxyz0a\ntype: task\nstatus: todo\n\
              created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n---\n\n\
              Book the room. Order saffron buns for the team. Send the agenda.\n",
        ),
        ("Buns.md", b"Plain buns, no saffron\n"),
    ]);
    let workspace = open(&fixture);

    let mut hits = search(&workspace, "saffron buns");
    hits.sort_by(|left, right| left.title.cmp(&right.title));
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].title, "Buns");
    assert_eq!(hits[0].object_type, None);
    assert_eq!(hits[0].folder, "");
    assert_eq!(hits[0].relative_path, "Buns.md");
    assert_eq!(hits[1].title, "Kickoff");
    assert_eq!(hits[1].object_type.as_deref(), Some("task"));
    assert_eq!(hits[1].folder, "Projects/Launch");
    assert_eq!(hits[1].relative_path, "Projects/Launch/Kickoff.md");
    assert!(
        hits[1].snippet.contains("Order saffron buns"),
        "{}",
        hits[1].snippet
    );
}

fn search_in(workspace: &Workspace, folder: &str) -> Vec<String> {
    let mut paths: Vec<String> = workspace
        .search(&SearchQuery {
            text: "saffron".to_owned(),
            folder: folder.to_owned(),
            ..SearchQuery::default()
        })
        .unwrap()
        .into_iter()
        .map(|hit| hit.relative_path)
        .collect();
    paths.sort();
    paths
}

#[test]
fn the_type_filter_offers_the_types_the_index_holds() {
    let fixture = Fixture::new(&[
        (
            "Work/Launch.md",
            b"---\nid: task_01jbcdefghjkmnpqrstvwxyz0a\ntype: task\n\
              created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n---\n\nLaunch day\n",
        ),
        (
            "Launch notes.md",
            b"---\nid: note_01jbcdefghjkmnpqrstvwxyz0b\ntype: note\n\
              created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n---\n\nLaunch plan\n",
        ),
        ("Launch draft.md", b"Launch ideas\n"),
    ]);
    let workspace = open(&fixture);

    assert_eq!(workspace.search_types().unwrap(), ["note", "task"]);
    let tasks: Vec<String> = workspace
        .search(&SearchQuery {
            text: "launch".to_owned(),
            object_type: Some("task".to_owned()),
            ..SearchQuery::default()
        })
        .unwrap()
        .into_iter()
        .map(|hit| hit.title)
        .collect();
    assert_eq!(tasks, ["Launch"]);
}

#[test]
fn the_folder_filter_returns_the_folder_and_its_subfolders_as_written() {
    let saffron = b"saffron\n".as_slice();
    let fixture = Fixture::new(&[
        ("Notes/a.md", saffron),
        ("Notes/Sub/b.md", saffron),
        ("Notes old/c.md", saffron),
        ("Notesy/d.md", saffron),
        ("under_score/e.md", saffron),
        ("underXscore/f.md", saffron),
        ("100%/g.md", saffron),
        ("100 and more/h.md", saffron),
        ("Top.md", saffron),
    ]);
    let workspace = open(&fixture);

    assert_eq!(
        search_in(&workspace, "Notes"),
        ["Notes/Sub/b.md", "Notes/a.md"]
    );
    assert_eq!(
        search_in(&workspace, "Notes/"),
        ["Notes/Sub/b.md", "Notes/a.md"]
    );
    assert_eq!(search_in(&workspace, "Notes/Sub"), ["Notes/Sub/b.md"]);
    assert_eq!(search_in(&workspace, "Notes old"), ["Notes old/c.md"]);
    // An underscore and a percent sign match only themselves.
    assert_eq!(search_in(&workspace, "under_score"), ["under_score/e.md"]);
    assert_eq!(search_in(&workspace, "100%"), ["100%/g.md"]);
    assert!(search_in(&workspace, "Missing").is_empty());
    assert_eq!(search_in(&workspace, "").len(), 9);
}

#[test]
fn a_folder_outside_the_workspace_is_refused() {
    let fixture = Fixture::new(&[("Notes/a.md", b"saffron\n")]);
    let workspace = open(&fixture);
    let absolute = fixture.root.join("Notes");

    for folder in [
        "/etc",
        absolute.to_str().unwrap(),
        "..",
        "../Garden/Notes",
        "Notes/../..",
        "Notes/../../Garden/Notes",
    ] {
        let error = workspace
            .search(&SearchQuery {
                text: "saffron".to_owned(),
                folder: folder.to_owned(),
                ..SearchQuery::default()
            })
            .unwrap_err();
        assert!(
            ["absolute_path", "unsafe_path"].contains(&error.code.as_str()),
            "{folder}: {error:?}"
        );
        assert!(!error.message.is_empty());
    }
}

#[test]
fn a_chat_its_messages_and_its_runs_show_the_chat_s_title() {
    let chat = "---\nid: chat_01jbcdefghjkmnpqrstvwxyz0a\ntype: chat\ntitle: Plan the relaunch\n\
                retention: permanent\nretention_days: null\n\
                created: 2026-09-02T12:00:00Z\nupdated: 2026-09-02T12:00:00Z\n---\n";
    let message = "---\nid: chat-message_01jbcdefghjkmnpqrstvwxyz0b\ntype: chat-message\n\
                   chat_id: chat_01jbcdefghjkmnpqrstvwxyz0a\nrun_id: run_1\nkind: user\n\
                   status: completed\ncontent_type: text/markdown\n\
                   created: 2026-09-02T12:01:00Z\nupdated: 2026-09-02T12:01:00Z\n---\n\
                   What is left before the launch?\n";
    // A run's record shows the chat's title too, or its own.
    let run = |id: &str, title: &str, log: &str| {
        format!(
            "---\nid: orb-run_01jbcdefghjkmnpqrstvwxyz{id}\ntype: orb-run\n\
             orb_id: orb_00000000000000000000000000\n\
             chat_id: chat_01jbcdefghjkmnpqrstvwxyz0a\ntitle: {title}\nstarted_by: you\n\
             status: succeeded\ncreated: 2026-09-02T12:01:00Z\n\
             updated: 2026-09-02T12:01:00Z\n---\n{log}\n"
        )
    };
    let untitled_run = run("0d", "null", "`read` the brochure");
    let titled_run = run("0e", "Compare the printers", "`read` the quotes");
    // A chat whose title is blank keeps its file's name.
    let untitled = "---\nid: chat_01jbcdefghjkmnpqrstvwxyz0c\ntype: chat\ntitle: ' '\n\
                    retention: permanent\nretention_days: null\n\
                    created: 2026-09-02T12:00:00Z\nupdated: 2026-09-02T12:00:00Z\n---\n";
    let fixture = Fixture::new(&[
        ("Chats/plan-the-relaunch--wxyz0a/chat.md", chat.as_bytes()),
        (
            "Chats/plan-the-relaunch--wxyz0a/messages/2026-09-02/\
             chat-message_01jbcdefghjkmnpqrstvwxyz0b.md",
            message.as_bytes(),
        ),
        ("Chats/untitled--wxyz0c/chat.md", untitled.as_bytes()),
        (
            "Chats/plan--wxyz0f/Runs/2026-09-02/orb-run_01jbcdefghjkmnpqrstvwxyz0d.md",
            untitled_run.as_bytes(),
        ),
        (
            "Chats/plan--wxyz0f/Runs/2026-09-02/orb-run_01jbcdefghjkmnpqrstvwxyz0e.md",
            titled_run.as_bytes(),
        ),
    ]);
    let workspace = open(&fixture);

    let shown = |text: &str| -> Vec<(String, String, Option<String>)> {
        let mut hits: Vec<_> = search(&workspace, text)
            .into_iter()
            .map(|hit| (hit.title, hit.folder, hit.object_type))
            .collect();
        hits.sort();
        hits
    };
    let chat = |kind: &str| {
        (
            "Plan the relaunch".to_owned(),
            "Chats".to_owned(),
            Some(kind.to_owned()),
        )
    };
    // The chat's folder names it, so its messages match too.
    assert_eq!(shown("relaunch"), [chat("chat"), chat("chat-message")]);
    assert_eq!(shown("before launch"), [chat("chat-message")]);
    assert_eq!(shown("brochure"), [chat("orb-run")]);
    assert_eq!(shown("quotes")[0].0, "Compare the printers");
    assert_eq!(
        shown("untitled"),
        [(
            "chat".to_owned(),
            "Chats".to_owned(),
            Some("chat".to_owned())
        )]
    );
}

#[test]
fn a_hit_s_matching_text_is_the_line_around_the_match() {
    let note = "# Website relaunch\n\n\
The new site goes live with the spring catalogue. This note keeps the plan, \
the open questions and what we decided in Thursday's review, so anyone joining \
can catch up in five minutes.\n\n\
## Goals\n\n\
- Cut the home page to one clear story and a single call to action\n\
- Load in under a second on a phone over 4G\n\
- Move the journal off the old CMS without breaking a single link\n\
- Give every catalogue photo real alt text\n\n\
## Timeline\n";
    let fixture = Fixture::new(&[("Design/Website relaunch.md", note.as_bytes())]);
    let workspace = open(&fixture);

    let snippet = |text: &str| search(&workspace, text)[0].snippet.clone();
    // The match's own line, without the lines around it.
    assert_eq!(
        snippet("journal"),
        "Move the journal off the old CMS without breaking a single link"
    );
    assert_eq!(snippet("phot"), "Give every catalogue photo real alt text");
    // A long line keeps the words around the match, with the match in
    // the middle.
    let long = snippet("questions");
    assert!(!long.contains('\n'), "{long:?}");
    let (before, after) = long.split_once("questions").expect("the match shows");
    let words = |text: &str| {
        text.split_whitespace()
            .filter(|word| *word != "\u{2026}")
            .count()
    };
    assert!(words(before).abs_diff(words(after)) <= 1, "{long:?}");
    assert!(
        long.starts_with('\u{2026}') && long.ends_with('\u{2026}'),
        "{long:?}"
    );
}
