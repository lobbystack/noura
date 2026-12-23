//! Seam 1: Noura's note tools in AI chats. Every chat offers
//! `search`, `list` and `read` beside
//! the plugins' tools. They only read, so a call runs without the tool
//! prompt. Search goes through the index, a read stays inside the
//! workspace and off ignored files, and both cap what they hand the model.

use crate::support;
use std::sync::Arc;

#[cfg(any(target_os = "ios", target_os = "android"))]
use app_core::ActivityState;
use app_core::App;
use local_core::AiToolCall;
use serde_json::{Value, json};
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
};

/// The AI plugin on with the provider Local, in a workspace holding
/// `files`. The app comes first, so it closes before its folders go.
struct Chat {
    app: App,
    provider: Arc<FakeProvider>,
    id: String,
    _plugin: support::plugins::PluginFolder,
    fixture: Fixture,
}

impl Chat {
    fn with(files: &[(&str, &[u8])]) -> Option<Self> {
        Self::ignoring(files, &[])
    }

    /// As [`Chat::with`], with `ignored` on the workspace's Ignored files
    /// list.
    fn ignoring(files: &[(&str, &[u8])], ignored: &[&str]) -> Option<Self> {
        let fixture = Fixture::new(files);
        let mut app = fixture.app_with(FakeSystem::new());
        if !ignored.is_empty() {
            app.open_ignored_files();
            for pattern in ignored {
                assert!(app.add_ignored(pattern), "{pattern}");
            }
        }
        let provider = FakeProvider::new();
        let plugin = ai::with_ai(&mut app, &provider)?;
        let id = app
            .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
        support::settle(&mut app);
        Some(Self {
            app,
            provider,
            id,
            _plugin: plugin,
            fixture,
        })
    }

    /// Send `text` from the AI page and wait for the request to leave.
    fn send(&mut self, text: &str) {
        ai::send(&mut self.app, text, &self.id);
        self.wait_for_request(0);
    }

    fn wait_for_request(&mut self, index: usize) {
        let provider = self.provider.clone();
        ai::wait_until(&mut self.app, &format!("request {index} leaves"), |_| {
            provider.requests().len() > index
        });
    }

    /// End request `index` with `calls`, each a call ID, a tool and its
    /// input, and return each call's result once Noura wrote it, with no
    /// prompt along the way.
    fn run(&mut self, index: usize, calls: &[(&str, &str, Value)]) -> Vec<Value> {
        self.provider.call_tools(
            index,
            calls
                .iter()
                .map(|(call, name, arguments)| AiToolCall {
                    call_id: (*call).into(),
                    name: (*name).into(),
                    arguments: arguments.clone(),
                })
                .collect(),
        );
        let root = self.fixture.root.clone();
        let results = calls
            .iter()
            .map(|(call, _, _)| ai::tool_result(&mut self.app, &root, call))
            .collect();
        assert_eq!(self.app.ai_tool_prompt(), None, "a note tool never asks");
        results
    }

    /// The one result of a single call to `name` that ends request `index`.
    fn call(&mut self, index: usize, call: &str, name: &str, arguments: Value) -> Value {
        self.run(index, &[(call, name, arguments)]).remove(0)
    }
}

/// The paths a search or a listing found.
#[cfg(any(target_os = "ios", target_os = "android"))]
fn paths(answer: &Value, list: &str) -> Vec<String> {
    answer[list]
        .as_array()
        .unwrap_or_else(|| panic!("no {list}: {answer}"))
        .iter()
        .map(|entry| entry["path"].as_str().unwrap().to_owned())
        .collect()
}

fn error_code(answer: &Value) -> &str {
    answer["error"]["code"]
        .as_str()
        .unwrap_or_else(|| panic!("not an error: {answer}"))
}

#[cfg(any(target_os = "ios", target_os = "android"))]
#[test]
fn a_chat_searches_then_reads_a_note_without_asking_and_answers_from_it() {
    let Some(mut chat) = Chat::with(&[
        (
            "Meetings/Thursday review.md",
            b"# Thursday review\n\nWe decided to ship the website relaunch on May 4.\n",
        ),
        ("Ideas/Garden.md", b"Plant tomatoes in spring.\n"),
    ]) else {
        return;
    };
    chat.send("What did we decide in Thursday's review?");
    let offered = chat.provider.requests()[0].tools.clone();
    for tool in ai::NOTE_TOOLS {
        assert!(offered.contains(&tool.to_owned()), "{tool}: {offered:?}");
    }

    let found = chat.call(0, "call_1", "search", json!({ "query": "Thursday review" }));
    assert_eq!(paths(&found, "results"), ["Meetings/Thursday review.md"]);
    assert_eq!(found["results"][0]["title"], "Thursday review");
    assert_eq!(found["more"], false);

    chat.wait_for_request(1);
    let carried = chat.provider.requests()[1].messages.clone();
    assert!(
        carried[2].starts_with("tool: result call_1 {") && carried[2].contains("Thursday review"),
        "{carried:?}"
    );
    let read = chat.call(
        1,
        "call_2",
        "read",
        json!({ "path": "Meetings/Thursday review.md" }),
    );
    assert_eq!(
        read["body"],
        "# Thursday review\n\nWe decided to ship the website relaunch on May 4.\n"
    );
    assert_eq!(read["title"], "Thursday review");
    assert_eq!(read["truncated"], false);

    chat.wait_for_request(2);
    chat.provider
        .say(2, "You decided to ship the relaunch on May 4.");
    chat.provider.finish(2);
    ai::wait_until(&mut chat.app, "the answer shows", |app| {
        ai::lines(app).contains(&"md: You decided to ship the relaunch on May 4.".to_owned())
    });
    let rows = ai::activities(&chat.app);
    for title in ["Searched notes", "Read Meetings/Thursday review.md"] {
        assert!(
            rows.contains(&(title.to_owned(), ActivityState::Done)),
            "{title}: {rows:?}"
        );
    }
    // The tools only read: the note is as it was.
    assert_eq!(
        chat.fixture.read("Meetings/Thursday review.md"),
        b"# Thursday review\n\nWe decided to ship the website relaunch on May 4.\n"
    );
}

#[cfg(any(target_os = "ios", target_os = "android"))]
#[test]
fn search_finds_notes_by_their_text_and_leaves_out_ignored_files_and_chats() {
    let Some(mut chat) = Chat::ignoring(
        &[
            (
                "Ideas/Relaunch.md",
                b"The pelican logo goes on the new site.\n",
            ),
            ("Private/Diary.md", b"A pelican flew by today.\n"),
            ("Ideas/Garden.md", b"Plant tomatoes.\n"),
        ],
        &["Private/"],
    ) else {
        return;
    };
    // The chat's own message holds the word too, and stays out.
    chat.send("Where did I write about the pelican?");
    let found = chat.call(0, "call_1", "search", json!({ "query": "pelican" }));
    assert_eq!(paths(&found, "results"), ["Ideas/Relaunch.md"]);
    assert!(
        found["results"][0]["snippet"]
            .as_str()
            .unwrap()
            .contains("pelican"),
        "{found}"
    );

    chat.wait_for_request(1);
    let outside = chat.call(
        1,
        "call_2",
        "search",
        json!({ "query": "pelican", "folder": "../" }),
    );
    assert_eq!(error_code(&outside), "tool-failed", "{outside}");
}

#[cfg(any(target_os = "ios", target_os = "android"))]
#[test]
fn search_gives_at_most_twenty_hits_and_says_when_there_are_more() {
    let files: Vec<(String, Vec<u8>)> = (0..25)
        .map(|index| {
            (
                format!("Notes/Seed {index:02}.md"),
                b"Heirloom seeds keep well.\n".to_vec(),
            )
        })
        .collect();
    let borrowed: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let Some(mut chat) = Chat::with(&borrowed) else {
        return;
    };
    chat.send("Find my seed notes");
    let results = chat.run(
        0,
        &[
            ("call_1", "search", json!({ "query": "heirloom" })),
            (
                "call_2",
                "search",
                json!({ "query": "heirloom", "limit": 500 }),
            ),
        ],
    );
    assert_eq!(paths(&results[0], "results").len(), 10);
    assert_eq!(results[0]["more"], true);
    assert_eq!(paths(&results[1], "results").len(), 20);
    assert_eq!(results[1]["more"], true);
}

#[test]
fn read_returns_the_markdown_by_link_or_path_and_refuses_what_it_may_not_read() {
    let Some(mut chat) = Chat::ignoring(
        &[
            ("Projects/Website relaunch.md", b"Launch on May 4.\n"),
            ("Private/Keys.md", b"secret\n"),
            ("Notes/report.pdf", b"%PDF-1.4"),
        ],
        &["Private/"],
    ) else {
        return;
    };
    chat.send("Summarize my website relaunch note");
    let results = chat.run(
        0,
        &[
            ("by_link", "read", json!({ "link": "[[Website relaunch]]" })),
            (
                "by_path",
                "read",
                json!({ "path": "Projects/Website relaunch.md" }),
            ),
            ("up", "read", json!({ "path": "../Outside.md" })),
            (
                "deep_up",
                "read",
                json!({ "path": "Projects/../../Outside.md" }),
            ),
            ("absolute", "read", json!({ "path": "/etc/hosts.md" })),
            ("ignored", "read", json!({ "path": "Private/Keys.md" })),
            ("ignored_link", "read", json!({ "link": "Keys" })),
            (
                "manifest",
                "read",
                json!({ "path": ".noura/workspace.yaml" }),
            ),
            ("pdf", "read", json!({ "path": "Notes/report.pdf" })),
            ("missing", "read", json!({ "path": "Notes/Gone.md" })),
            ("nothing", "read", json!({})),
        ],
    );
    for read in &results[..2] {
        assert_eq!(read["body"], "Launch on May 4.\n", "{read}");
        assert_eq!(read["path"], "Projects/Website relaunch.md");
    }
    for refused in &results[2..] {
        assert!(
            matches!(error_code(refused), "tool-failed" | "tool-not-found"),
            "{refused}"
        );
        assert!(!refused.to_string().contains("secret"), "{refused}");
    }
    assert_eq!(error_code(&results[9]), "tool-not-found");
}

#[cfg(unix)]
#[test]
fn read_refuses_a_symlink_out_of_the_workspace() {
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("Secret.md"), "outside the workspace\n").unwrap();
    let Some(mut chat) = Chat::with(&[("Notes/Plan.md", b"Plan.\n")]) else {
        return;
    };
    std::os::unix::fs::symlink(outside.path(), chat.fixture.root.join("Linked")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("Secret.md"),
        chat.fixture.root.join("Notes/Secret.md"),
    )
    .unwrap();
    chat.send("Read the linked note");
    let results = chat.run(
        0,
        &[
            ("folder", "read", json!({ "path": "Linked/Secret.md" })),
            ("file", "read", json!({ "path": "Notes/Secret.md" })),
        ],
    );
    for refused in &results {
        assert_eq!(error_code(refused), "tool-failed", "{refused}");
        assert!(!refused.to_string().contains("outside the workspace"));
    }
}

#[test]
fn a_huge_note_reads_cut_with_a_marker() {
    let line = "Every bed needs compost before planting. ";
    let body = line.repeat(2_000);
    let Some(mut chat) = Chat::with(&[("Notes/Handbook.md", body.as_bytes())]) else {
        return;
    };
    chat.send("Summarize my handbook");
    let read = chat.call(0, "call_1", "read", json!({ "path": "Notes/Handbook.md" }));
    let shown = read["body"].as_str().unwrap();
    assert_eq!(read["truncated"], true);
    assert!(
        shown.ends_with("\n\n[Noura cut the rest.]"),
        "{}",
        &shown[shown.len() - 80..]
    );
    assert!(shown.chars().count() < 40_100, "{}", shown.chars().count());
    assert!(shown.starts_with(line));
}

#[cfg(any(target_os = "ios", target_os = "android"))]
#[test]
fn list_shows_a_folder_s_notes_and_folders_without_ignored_files_or_chats() {
    let Some(mut chat) = Chat::ignoring(
        &[
            ("Ideas/Garden.md", b"Plant tomatoes.\n"),
            ("Ideas/Later/Pond.md", b"Dig a pond.\n"),
            ("Ideas/sketch.png", b"png"),
            ("Private/Diary.md", b"Dear diary.\n"),
            ("Readme.md", b"Hello.\n"),
        ],
        &["Private/"],
    ) else {
        return;
    };
    chat.send("What notes do I have?");
    let results = chat.run(
        0,
        &[
            ("top", "list", json!({})),
            ("ideas", "list", json!({ "folder": "Ideas/" })),
            ("gone", "list", json!({ "folder": "Nowhere" })),
            ("hidden", "list", json!({ "folder": "Private" })),
        ],
    );
    let top = paths(&results[0], "entries");
    assert!(top.contains(&"Ideas".to_owned()), "{top:?}");
    assert!(top.contains(&"Readme.md".to_owned()), "{top:?}");
    assert!(
        !top.iter().any(|path| path.starts_with("Private")),
        "{top:?}"
    );
    assert!(!top.iter().any(|path| path.starts_with("Chats")), "{top:?}");
    let ideas = paths(&results[1], "entries");
    assert_eq!(ideas.len(), 2, "{ideas:?}");
    assert!(ideas.contains(&"Ideas/Garden.md".to_owned()), "{ideas:?}");
    assert!(ideas.contains(&"Ideas/Later".to_owned()), "{ideas:?}");
    assert_eq!(results[1]["more"], false);
    for missing in &results[2..] {
        assert_eq!(error_code(missing), "tool-failed", "{missing}");
    }
}

/// The Chat with `files`, and the results of reading each of `reads`.
fn reading(files: &[(&str, &[u8])], reads: &[Value]) -> Option<Vec<Value>> {
    let mut chat = Chat::with(files)?;
    chat.send("Read these");
    let names: Vec<String> = (0..reads.len())
        .map(|index| format!("call_{index}"))
        .collect();
    let calls: Vec<(&str, &str, Value)> = names
        .iter()
        .zip(reads)
        .map(|(name, read)| (name.as_str(), "read", read.clone()))
        .collect();
    Some(chat.run(0, &calls))
}

#[test]
fn read_gives_a_pdfs_text_by_page() {
    let paper = crate::pdf_viewer::numbered_pages(3);
    let Some(results) = reading(
        &[("Papers/soil.pdf", &paper)],
        &[
            json!({ "path": "Papers/soil.pdf" }),
            json!({ "link": "[[soil.pdf]]", "page": 3 }),
            json!({ "path": "Papers/soil.pdf", "page": 9 }),
        ],
    ) else {
        return;
    };
    assert_eq!(
        results[0],
        json!({
            "title": "soil",
            "path": "Papers/soil.pdf",
            "pages": 3,
            "body": "[Page 1]\nPage 1\n\n[Page 2]\nPage 2\n\n[Page 3]\nPage 3",
            "truncated": false,
        })
    );
    assert_eq!(results[1]["body"], "[Page 3]\nPage 3", "{}", results[1]);
    assert_eq!(
        results[2]["error"]["message"],
        "That PDF has 3 pages, so it has no page 9."
    );
}

#[test]
fn read_says_why_a_pdf_gives_no_text() {
    let locked = crate::pdf_viewer::pdf("locked.pdf");
    // Pages that draw no letters, as scans do.
    let words = String::from_utf8(crate::pdf_viewer::numbered_pages(2)).unwrap();
    let scan = words.replace(" Tj ET", " pp ET").into_bytes();
    let Some(results) = reading(
        &[
            ("locked.pdf", &locked),
            ("scan.pdf", &scan),
            ("broken.pdf", b"%PDF-1.4 and nothing else"),
        ],
        &[
            json!({ "path": "locked.pdf" }),
            json!({ "path": "scan.pdf" }),
            json!({ "path": "broken.pdf" }),
        ],
    ) else {
        return;
    };
    let said: Vec<&str> = results
        .iter()
        .map(|result| result["error"]["message"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        said,
        [
            "That PDF is locked with a password, so its text can't be read.",
            "Pages 1 to 2 of that PDF hold no text. They may be scans, which Noura can't read.",
            "Noura couldn't read that PDF. It may be damaged.",
        ],
        "{results:?}"
    );
}

#[test]
fn read_opens_a_photo_larger_than_a_provider_takes() {
    // 4.5 MB of noise, past the 3.75 MB a request carries.
    let mut seed = 7_u32;
    let photo = image::RgbImage::from_fn(1_250, 1_250, |_, _| {
        image::Rgb(std::array::from_fn(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        }))
    });
    let mut png = std::io::Cursor::new(Vec::new());
    photo.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let png = png.into_inner();
    assert!(png.len() > 3_750_000);
    let Some(results) = reading(
        &[("Photos/bed.png", &png), ("fake.png", b"no picture")],
        &[
            json!({ "path": "Photos/bed.png" }),
            json!({ "path": "fake.png" }),
        ],
    ) else {
        return;
    };
    assert_eq!(
        results[0]["image"]["media_type"], "image/jpeg",
        "{}",
        results[0]
    );
    assert_eq!(
        results[1]["error"]["message"],
        "That file holds no image Noura can open."
    );
}
