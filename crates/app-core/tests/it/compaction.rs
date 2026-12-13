//! Compaction (ADR 0010): a run whose next request no longer fits its
//! model's context window, minus 16,384 tokens for the answer, summarizes
//! the older part of its chat with Codex's prompt, in the middle of a turn
//! too, and keeps the newest messages as they are. The summary starts with
//! Codex's prefix and names the last message it covers; the messages it
//! covers stay in the chat's files.

use crate::support;
use std::sync::Arc;

use app_core::{AiOrbRunStatus, App};
use serde_json::json;
use support::{
    FakeSystem, Fixture, ai,
    counting::{Counting, SUMMARY_PREFIX},
    orbs::{self, MEETINGS},
};

/// The window of the model in these tests, in tokens.
const WINDOW: u32 = 32_000;

/// The most a request may hold for it.
const LIMIT: u64 = WINDOW as u64 - 16_384;

/// The note each read returns: about 3,500 tokens.
fn page() -> Vec<u8> {
    let line = "The tomatoes need stakes before the first storm of the season.\n";
    let mut page = b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r9a\ntype: note\n---\n".to_vec();
    page.extend(line.repeat(14_000 / line.len()).into_bytes());
    page
}

/// The Meetings Orb, which may read, in a workspace with the page, its
/// provider's window set to [`WINDOW`], after it read the page 30 times
/// in one turn and answered.
fn long_turn() -> (Fixture, App, Arc<Counting>) {
    let mut files = orbs::meetings(&["noura__read"], &[], "2026-11-01T10:00:00Z");
    files.push(("Notes/Page.md".to_owned(), page()));
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let fixture = Fixture::new(&files);
    let provider = Counting::new(30, "noura__read", json!({ "link": "Page" }));
    let mut app = fixture.app_with(FakeSystem::new());
    app.set_ai_client(provider.clone());
    let mut local = ai::provider("Local", "ollama", "llama3", None);
    local.context_window = Some(WINDOW);
    app.save_ai_provider(local).unwrap();

    app.send_to_orb(MEETINGS, "Read the page thirty times.")
        .unwrap();
    let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!(runs[0].status, AiOrbRunStatus::Succeeded, "{runs:?}");
    (fixture, app, provider)
}

#[test]
fn a_long_turn_compacts_mid_turn() {
    let (fixture, _app, provider) = long_turn();
    let seen = provider.seen();
    let answers = provider.answers();

    // Thirty reads and the answer, and the summaries between them.
    assert_eq!(answers.len(), 31);
    let summaries = seen.iter().filter(|seen| seen.summary).count();
    assert!(summaries >= 2, "{summaries} summaries");
    for (index, seen) in seen.iter().enumerate() {
        assert!(
            seen.tokens <= LIMIT,
            "request {index} holds {} tokens: {:?}",
            seen.tokens,
            seen.lines.first()
        );
    }
    // Every summary came within the turn: the thread holds one message
    // of yours.
    let mine = ai::message_files(&fixture.root)
        .into_iter()
        .filter(|text| ai::frontmatter(text, "kind").as_deref() == Some("user"))
        .count();
    assert_eq!(mine, 1);

    // The last request: your message, the newest summary, then the newest
    // messages as they are, within the 20,000 tokens a summary keeps.
    let last = answers.last().unwrap();
    let first = last
        .lines
        .iter()
        .position(|line| !line.starts_with("system: "))
        .unwrap();
    assert_eq!(last.lines[first], "user: Read the page thirty times.");
    let summary = last
        .lines
        .iter()
        .position(|line| line.starts_with(&format!("user: {SUMMARY_PREFIX}")))
        .unwrap_or_else(|| panic!("{:?}", last.lines));
    let kept = &last.lines[summary + 1..];
    let kept_tokens: usize = kept.iter().map(|line| line.len() / 4 + 4).sum();
    assert!(kept_tokens <= 20_000, "{kept_tokens}");
    assert!(
        kept.iter()
            .any(|line| line.starts_with("tool: result")
                && line.contains("The tomatoes need stakes")),
        "the newest read stays as it is: {kept:?}"
    );
}

#[test]
fn originals_stay_in_the_chat() {
    let (fixture, _app, _provider) = long_turn();
    let messages = ai::message_files(&fixture.root);
    let ids: Vec<String> = messages
        .iter()
        .filter_map(|text| ai::frontmatter(text, "id"))
        .collect();

    // Every read's result is in the thread's files, the summarized ones
    // too.
    let results = messages
        .iter()
        .filter(|text| ai::frontmatter(text, "kind").as_deref() == Some("tool-result"))
        .filter(|text| ai::body(text).contains("The tomatoes need stakes"))
        .count();
    assert_eq!(results, 30);

    // Each summary starts with Codex's prefix and names a message of the
    // thread as the last it covers.
    let summaries: Vec<&String> = messages
        .iter()
        .filter(|text| ai::frontmatter(text, "kind").as_deref() == Some("context-summary"))
        .collect();
    assert!(!summaries.is_empty());
    for summary in summaries {
        assert!(
            ai::body(summary).trim_start().starts_with(SUMMARY_PREFIX),
            "{summary}"
        );
        let through = ai::frontmatter(summary, "summarizes_through_message_id")
            .unwrap_or_else(|| panic!("{summary}"));
        assert!(ids.contains(&through), "{through} isn't in the thread");
    }
}
