//! Seam 1: what each request carries besides the chat. Noura's prompt
//! comes first, with the body of the workspace's root AGENTS.md in its
//! project instructions when it has one, and a chat that no longer fits the
//! provider's context window gets a context summary that later requests
//! send in place of the messages it covers.

use crate::support;
use std::sync::Arc;

use app_core::App;
use local_core::AiToolCall;
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
    counting::{SUMMARY_PREFIX, SUMMARY_PROMPT},
    plugins,
};

/// A window that leaves 15,000 tokens for a request, half of it kept as
/// it is when Noura summarizes.
const WINDOW: u32 = 30_000;

/// A summary as a request carries it.
fn summarized(summary: &str) -> String {
    format!("user: {SUMMARY_PREFIX}\n{summary}")
}

/// The first words of Noura's prompt.
const INSTRUCTIONS: &str = "<identity>\nYou are Noura, ";

/// A workspace holding `files` with the AI plugin on and the provider
/// Local allowed, which reads `window` tokens at most. The app comes
/// first, so it closes before its folders go.
struct Chatting {
    app: App,
    provider: Arc<FakeProvider>,
    id: String,
    _plugin: plugins::PluginFolder,
    fixture: Fixture,
}

impl Chatting {
    fn new(files: &[(&str, &[u8])], window: Option<u32>) -> Option<Self> {
        Self::asking(files, window, "ollama", "llama3")
    }

    /// As [`Chatting::new`], with a provider of `kind` and `model`.
    fn asking(
        files: &[(&str, &[u8])],
        window: Option<u32>,
        kind: &str,
        model: &str,
    ) -> Option<Self> {
        let fixture = Fixture::new(files);
        let mut app = fixture.app_with(FakeSystem::new());
        let provider = FakeProvider::new();
        let plugin = ai::with_ai(&mut app, &provider)?;
        let mut input = ai::provider("Local", kind, model, None);
        input.context_window = window;
        let id = app.save_ai_provider(input).unwrap();
        support::settle(&mut app);
        Some(Self {
            app,
            provider,
            id,
            _plugin: plugin,
            fixture,
        })
    }

    fn chat_once(&mut self, text: &str, answer: &str) {
        let provider = self.provider.clone();
        ai::chat_once(&mut self.app, &provider, &self.id, text, answer);
    }
}

#[test]
fn each_run_sends_noura_s_prompt_with_the_workspace_s_agents_md() {
    let Some(mut chatting) = Chatting::new(
        &[("AGENTS.md", b"Keep tasks short.\nWrite in French.\n")],
        None,
    ) else {
        return;
    };

    chatting.chat_once("Plan the garden", "Plant garlic.");

    let system = chatting.provider.requests()[0].system.clone();
    assert_eq!(system.len(), 2, "{system:?}");
    assert!(system[0].starts_with(INSTRUCTIONS), "{system:?}");
    assert!(
        system[0].ends_with(
            "\n\n<project_instructions path=\"AGENTS.md\">\nKeep tasks short.\nWrite in \
             French.\n</project_instructions>"
        ),
        "{system:?}"
    );

    // Each run reads the file again.
    std::fs::write(chatting.fixture.root.join("AGENTS.md"), "Be brief.\n").unwrap();
    chatting.chat_once("And then?", "Water it.");
    let system = chatting.provider.requests()[1].system.clone();
    assert!(
        system[0].ends_with(
            "\n\n<project_instructions path=\"AGENTS.md\">\nBe brief.\n</project_instructions>"
        ),
        "{system:?}"
    );
}

#[test]
fn a_missing_or_unreadable_agents_md_leaves_noura_s_instructions_alone() {
    let Some(mut chatting) = Chatting::new(&[], None) else {
        return;
    };
    chatting.chat_once("Plan the garden", "Plant garlic.");
    let alone = chatting.provider.requests()[0].system.clone();
    assert_eq!(alone.len(), 2);
    assert!(alone[0].starts_with(INSTRUCTIONS));
    assert!(!alone[0].contains("<project_instructions"), "{alone:?}");

    // Bytes that aren't UTF-8 can't be read as Markdown.
    std::fs::write(chatting.fixture.root.join("AGENTS.md"), [0xff, 0xfe, 0x00]).unwrap();
    chatting.chat_once("And then?", "Water it.");
    assert_eq!(chatting.provider.requests()[1].system, alone);
}

#[test]
fn a_chat_that_outgrows_the_context_window_sends_a_summary_in_place_of_its_earlier_messages() {
    let Some(mut chatting) = Chatting::new(&[], Some(WINDOW)) else {
        return;
    };
    let first = "a".repeat(400);
    let answer = "b".repeat(40_000);
    chatting.chat_once(&first, &answer);
    assert_eq!(chatting.provider.requests().len(), 1, "the chat still fits");

    let long = "c".repeat(20_000);
    ai::send(&mut chatting.app, &long, &chatting.id);
    let provider = chatting.provider.clone();
    ai::wait_until(&mut chatting.app, "the summary is asked for", |_| {
        provider.requests().len() == 2
    });
    let asked = provider.requests()[1].clone();
    assert_eq!(asked.messages.len(), 3, "{:?}", asked.messages);
    assert_eq!(asked.messages[0], format!("user: {first}"));
    assert_eq!(asked.messages[1], format!("assistant: {answer}"));
    assert!(asked.messages[2].starts_with(&format!("user: {SUMMARY_PROMPT}")));
    assert!(asked.tools.is_empty());
    provider.say(1, "You asked about a, and I answered b.");
    provider.finish(1);

    ai::wait_until(&mut chatting.app, "the answer is asked for", |_| {
        provider.requests().len() == 3
    });
    let answering = provider.requests()[2].clone();
    // The prompt's messages, and no summary among them.
    let prompt = provider.requests()[0].system.len();
    assert_eq!(answering.system.len(), prompt);
    assert!(answering.system[0].starts_with(INSTRUCTIONS));
    assert_eq!(
        answering.messages,
        [
            summarized("You asked about a, and I answered b."),
            format!("user: {long}")
        ]
    );
    let files = ai::message_files(&chatting.fixture.root);
    let summary = files
        .iter()
        .find(|text| ai::frontmatter(text, "kind").as_deref() == Some("context-summary"))
        .expect("the summary is in the chat");
    let covered = files
        .iter()
        .find(|text| text.contains(&answer))
        .expect("the covered answer stays on disk");
    assert_eq!(
        ai::frontmatter(summary, "summarizes_through_message_id"),
        ai::frontmatter(covered, "id")
    );
    assert!(files.iter().any(|text| text.contains(&first)));
    provider.say(2, "Noted.");
    provider.finish(2);
    ai::wait_until(&mut chatting.app, "the answer shows", |app| {
        ai::lines(app).contains(&"md: Noted.".to_owned()) && ai::buttons(app).is_empty()
    });
    // The chat still shows what the summary covers, without a line for
    // the summary itself.
    let lines = ai::lines(&chatting.app);
    assert!(lines.contains(&format!("md: {answer}")), "{lines:?}");
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("You asked about a, and I answered b.")),
        "{lines:?}"
    );

    // Later requests keep the summary in place of what it covers.
    chatting.chat_once("d", "e");
    let later = provider.requests()[3].clone();
    assert_eq!(later.system.len(), prompt);
    assert_eq!(
        later.messages,
        [
            summarized("You asked about a, and I answered b."),
            format!("user: {long}"),
            "assistant: Noted.".to_owned(),
            "user: d".to_owned()
        ]
    );
}

/// A chat with a model Noura doesn't know whose server reports `reported`
/// tokens, after an answer of 40,000 characters: how many requests the next
/// message made before its answer, and how often Noura asked the server.
fn asked_after_a_long_answer(set: Option<u32>, reported: Option<u32>) -> Option<(usize, usize)> {
    let mut chatting = Chatting::new(&[], set)?;
    let provider = chatting.provider.clone();
    provider.window.lock().unwrap().0 = reported;
    chatting.chat_once("Plan the garden", &"b".repeat(40_000));
    assert_eq!(provider.window.lock().unwrap().1, 0, "a short chat fits");
    ai::send(&mut chatting.app, "And then?", &chatting.id);
    ai::wait_until(&mut chatting.app, "the next request", |_| {
        provider.requests().len() == 2
    });
    let next = provider.requests()[1].clone();
    let summary = next.messages.last().unwrap().contains(SUMMARY_PROMPT);
    let asked = provider.window.lock().unwrap().1;
    provider.say(1, "Water it.");
    provider.finish(1);
    if summary {
        ai::wait_until(&mut chatting.app, "the answer is asked for", |_| {
            provider.requests().len() == 3
        });
        provider.finish(2);
    }
    support::settle(&mut chatting.app);
    Some((usize::from(summary), asked))
}

#[test]
fn a_model_whose_server_says_it_holds_more_keeps_a_long_chat_whole() {
    let Some(whole) = asked_after_a_long_answer(None, Some(131_072)) else {
        return;
    };
    assert_eq!(whole, (0, 1), "the chat goes out as it is");
    // One that says nothing, or less, still gets a summary.
    assert_eq!(asked_after_a_long_answer(None, None), Some((1, 1)));
    assert_eq!(asked_after_a_long_answer(None, Some(4_096)), Some((1, 1)));
    // The window you set counts, whatever the server says.
    assert_eq!(
        asked_after_a_long_answer(Some(8_192), Some(131_072)),
        Some((1, 0))
    );
}

#[test]
fn a_tool_round_after_a_summary_asks_for_no_second_summary() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(FakeSystem::new());
    let provider = FakeProvider::new();
    let Some(probe) = plugins::folder_for(
        "probe_plugin",
        "echoer",
        &["name = \"views\"", "name = \"tools\""],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "echoer");
    let Some(_chat) = ai::with_ai(&mut app, &provider) else {
        return;
    };
    let mut input = ai::provider("Local", "ollama", "llama3", None);
    input.context_window = Some(WINDOW);
    let id = app.save_ai_provider(input).unwrap();
    app.set_ai_asks_before_changes(true).unwrap();
    support::settle(&mut app);
    ai::chat_once(
        &mut app,
        &provider,
        &id,
        &"a".repeat(400),
        &"b".repeat(40_000),
    );

    // A message that fits only once the earlier messages are summarized.
    let long = "c".repeat(20_000);
    ai::send(&mut app, &long, &id);
    ai::wait_until(&mut app, "the summary is asked for", |_| {
        provider.requests().len() == 2
    });
    provider.say(1, "You asked about a, and I answered b.");
    provider.finish(1);
    ai::wait_until(&mut app, "the answer is asked for", |_| {
        provider.requests().len() == 3
    });
    provider.call_tools(
        2,
        vec![AiToolCall {
            call_id: "call_1".into(),
            name: "write".into(),
            arguments: serde_json::json!({
                "path": "Notes/Hi.md",
                "content": "hi\n",
            }),
        }],
    );
    let prompt = ai::tool_prompt(&mut app);
    app.answer_ai_tool(&prompt, true);

    // The next request answers, with the summary it has.
    ai::wait_until(&mut app, "the next request leaves", |_| {
        provider.requests().len() == 4
    });
    let next = provider.requests()[3].clone();
    assert_eq!(
        next.messages[0],
        summarized("You asked about a, and I answered b.")
    );
    assert_eq!(next.messages[1], format!("user: {long}"));
    assert!(next.messages[2].starts_with("assistant: call call_1"));
    assert!(
        next.messages[3].starts_with("tool: result call_1"),
        "{:?}",
        next.messages
    );
    assert_eq!(
        next.tools,
        ai::chat_tools(&["echoer__echo", "echoer__widen"])
    );
    let summaries = ai::message_files(&fixture.root)
        .into_iter()
        .filter(|text| ai::frontmatter(text, "kind").as_deref() == Some("context-summary"))
        .count();
    assert_eq!(summaries, 1);
    drop(app);
    drop(probe);
}

/// A PNG of `side` by `side` pixels.
fn png(side: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(side, side)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

/// How a request's line shows the image `bytes` hold, sent as they are.
fn sent(bytes: &[u8]) -> String {
    format!("image image/png {} bytes", bytes.len().div_ceil(3) * 4)
}

/// A model that takes images.
const SEEING: (&str, &str) = ("anthropic", "claude-sonnet-5-5");

#[test]
fn a_message_carries_its_photo_and_the_paths_of_the_files_it_mentions() {
    let photo = png(8);
    let files: &[(&str, &[u8])] = &[
        ("Notes/Garden.md", b"The gate code is 4711.\n"),
        ("Papers/soil.pdf", b"%PDF-1.4"),
        ("Photos/bed.png", &photo),
    ];
    let said = "Does [[Garden|my garden]] suit ![[bed.png]]? See [[soil.pdf#page=2]], not \
                `[[Garden]]` or [[Nowhere]].";
    let mentioned =
        "[Files the person mentioned in this message: Notes/Garden.md, Papers/soil.pdf]";

    let Some(mut chatting) = Chatting::asking(files, None, SEEING.0, SEEING.1) else {
        return;
    };
    chatting.chat_once(said, "It does.");
    chatting.chat_once("Sure?", "Yes.");
    let requests = chatting.provider.requests();
    let first = format!("user: {said}\n\n{mentioned} | {}", sent(&photo));
    assert_eq!(requests[0].messages, std::slice::from_ref(&first));
    // The next run builds the same message again.
    assert_eq!(requests[1].messages[0], first);
    // What the chat keeps is what you wrote.
    let kept = ai::message_files(&chatting.fixture.root);
    assert!(
        kept.iter()
            .any(|text| text.ends_with(&format!("\n{said}\n")))
    );
    assert!(!kept.iter().any(|text| text.contains("Files the person")));

    // A model that takes no images hears that it misses one.
    let Some(mut chatting) = Chatting::new(files, None) else {
        return;
    };
    chatting.chat_once(said, "It does.");
    assert_eq!(
        chatting.provider.requests()[0].messages,
        [format!(
            "user: {said}\n\n{mentioned}\n\n[Images the person attached to this message: \
             Photos/bed.png. This model doesn't take images.]"
        )]
    );
}

#[test]
fn a_run_sends_the_same_photo_with_each_request() {
    let photo = png(8);
    let Some(mut chatting) = Chatting::asking(
        &[("bed.png", &photo), ("Garden.md", b"Beds.\n")],
        None,
        SEEING.0,
        SEEING.1,
    ) else {
        return;
    };
    let provider = chatting.provider.clone();
    ai::send(
        &mut chatting.app,
        "Compare ![[bed.png]] with [[Garden]]",
        &chatting.id,
    );
    ai::wait_until(&mut chatting.app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    // Another app replaces the photo while the run goes.
    std::fs::write(chatting.fixture.root.join("bed.png"), png(9)).unwrap();
    provider.call_tools(
        0,
        vec![AiToolCall {
            call_id: "call_1".into(),
            name: "read".into(),
            arguments: serde_json::json!({ "path": "Garden.md" }),
        }],
    );
    ai::wait_until(&mut chatting.app, "the next request leaves", |_| {
        provider.requests().len() == 2
    });
    let requests = provider.requests();
    assert!(requests[0].messages[0].ends_with(&sent(&photo)));
    assert_eq!(requests[0].messages[0], requests[1].messages[0]);
}

#[test]
fn a_message_sends_nothing_a_chat_may_not_read() {
    let photo = png(8);
    let Some(mut chatting) = Chatting::asking(
        &[
            ("Private/keys.png", &photo),
            ("Private/Keys.md", b"secret\n"),
            (".hidden/dot.png", &photo),
        ],
        None,
        SEEING.0,
        SEEING.1,
    ) else {
        return;
    };
    chatting.app.open_ignored_files();
    assert!(chatting.app.add_ignored("Private/"));
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("out.png"), &photo).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        outside.path().join("out.png"),
        chatting.fixture.root.join("linked.png"),
    )
    .unwrap();
    // A picture that would break the whole request goes as a path.
    std::fs::write(chatting.fixture.root.join("broken.png"), b"not a picture").unwrap();
    support::settle(&mut chatting.app);

    let said = format!(
        "![[Private/keys.png]] [[Private/Keys]] ![[keys.png]] ![[.hidden/dot.png]] \
         ![[linked.png]] ![[../../../../../out.png]] ![[{}]] ![[broken.png]]",
        outside.path().join("out.png").display()
    );
    chatting.chat_once(&said, "Nothing there.");
    assert_eq!(
        chatting.provider.requests()[0].messages,
        [format!(
            "user: {said}\n\n[Files the person mentioned in this message: broken.png]"
        )]
    );
}

#[test]
fn each_read_keeps_its_own_photo_when_the_model_repeats_a_call_id() {
    let (one, two) = (png(8), png(90));
    let Some(mut chatting) = Chatting::asking(
        &[("one.png", &one), ("two.png", &two)],
        None,
        SEEING.0,
        SEEING.1,
    ) else {
        return;
    };
    assert_ne!(sent(&one), sent(&two));
    let provider = chatting.provider.clone();
    ai::send(&mut chatting.app, "Compare my photos", &chatting.id);
    for (index, path) in ["one.png", "two.png"].into_iter().enumerate() {
        ai::wait_until(&mut chatting.app, "the request leaves", |_| {
            provider.requests().len() == index + 1
        });
        provider.call_tools(
            index,
            vec![AiToolCall {
                call_id: "call#read#0".into(),
                name: "read".into(),
                arguments: serde_json::json!({ "path": path }),
            }],
        );
    }
    ai::wait_until(&mut chatting.app, "the last request leaves", |_| {
        provider.requests().len() == 3
    });
    let shown: Vec<String> = provider.requests()[2]
        .messages
        .iter()
        .filter(|message| message.contains("image image/png"))
        .cloned()
        .collect();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(shown[0].ends_with(&sent(&one)), "{shown:?}");
    assert!(shown[1].ends_with(&sent(&two)), "{shown:?}");
}
