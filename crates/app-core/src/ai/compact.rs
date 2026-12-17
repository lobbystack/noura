//! Compaction: when a run's next request no longer fits its model's
//! context window, the older part of the chat becomes one summary and the
//! newest messages stay as they are. It runs before any request, in the
//! middle of a turn too, as Codex and Pi do.
//!
//! - **When**: the request would hold more than the window minus a reserve
//!   of [`RESERVE`] tokens for the answer, half the window for a window
//!   under 32,000 tokens.
//! - **What stays**: the instructions, and the newest messages up to
//!   [`KEEP`] tokens, or half of what fits for a small window. The cut
//!   falls before one of your messages or one of the model's answers, so
//!   an answer's tool calls stay with their results.
//! - **Prompt**: Codex's compaction prompt, and its summary prefix at the
//!   start of each summary (`openai/codex` at `3960d8f5`, Apache-2.0; see
//!   `docs/provenance/codex.md`).
//! - **Files**: the summary is a context-summary message that names the last
//!   message it covers. Every original message stays in the chat's files.

use local_core::{AiContentPart, AiTransportMessage, ChatMessage, ChatMessageKind};

use super::history;

/// Codex's prompt that asks for a summary, after the messages it covers.
pub(super) const SUMMARIZATION_PROMPT: &str = include_str!("compact/prompt.md");

/// Codex's words before each summary, which tell the model it continues
/// another model's work.
pub(super) const SUMMARY_PREFIX: &str = include_str!("compact/summary_prefix.md");

/// The tokens a request leaves free for the answer, as Pi reserves.
pub(super) const RESERVE: u64 = 16_384;

/// The tokens of newest messages a summary leaves as they are, as Codex
/// and Pi keep.
pub(super) const KEEP: u64 = 20_000;

/// The most summaries one request writes before it goes as it is.
pub(super) const MAX_PASSES: usize = 8;

/// Characters per token, as [`history::estimate`] counts them.
const CHARS_PER_TOKEN: u64 = 4;

/// Tokens counted for each message beyond its text.
const TOKENS_PER_MESSAGE: u64 = 4;

/// The most tokens a request may hold for a model that reads `window`
/// tokens.
pub(super) fn limit(window: u32) -> u64 {
    let window = u64::from(window);
    let reserve = if window < 32_000 { window / 2 } else { RESERVE };
    window - reserve
}

/// The tokens of newest messages a summary keeps, for requests of at most
/// `limit` tokens.
pub(super) fn keep(limit: u64) -> u64 {
    KEEP.min(limit / 2)
}

/// The size of the tools a request offers, in tokens.
pub(super) fn tool_tokens(tools: &[local_core::AiToolDefinition]) -> u64 {
    let characters: usize = tools
        .iter()
        .map(|tool| {
            tool.name.chars().count()
                + tool
                    .description
                    .as_ref()
                    .map_or(0, |text| text.chars().count())
                + tool.input_schema.to_string().chars().count()
        })
        .sum();
    (characters as u64).div_ceil(CHARS_PER_TOKEN)
}

/// The text a summary message holds: Codex's prefix, then the summary.
pub(super) fn summary_text(summary: &str) -> String {
    format!("{SUMMARY_PREFIX}\n{}", summary.trim())
}

/// A summary the chat needs.
#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    /// The last message the summary covers, which it names.
    pub(super) through: String,
    /// The request that asks for it.
    pub(super) request: Vec<AiTransportMessage>,
}

/// The summary that lets the next request fit in `limit` tokens: of the
/// messages after the newest summary, up to the newest that hold about
/// `keep` tokens. None when nothing is left to cover, as when the newest
/// answer alone is that long.
pub(super) fn plan(
    prompt: &[AiTransportMessage],
    messages: &[ChatMessage],
    limit: u64,
    keep: u64,
) -> Option<Plan> {
    // Your last message goes with every request: when it alone doesn't
    // fit, no summary helps.
    let last_mine = messages
        .iter()
        .rposition(|message| message.kind == ChatMessageKind::User)
        .map(|index| &messages[index]);
    if last_mine.is_some_and(|message| message_tokens(message) >= limit) {
        return None;
    }
    let (summary, rest) = history::summarized(messages);
    // A cut falls before one of your messages or one of the model's
    // answers: never between an answer's calls and their results.
    let cuts: Vec<usize> = (1..rest.len())
        .filter(|index| {
            matches!(
                rest[*index].kind,
                ChatMessageKind::User | ChatMessageKind::Assistant
            )
        })
        .collect();
    let mut tail = vec![0u64; rest.len() + 1];
    for index in (0..rest.len()).rev() {
        tail[index] = tail[index + 1] + message_tokens(&rest[index]);
    }
    // The oldest cut that keeps at most `keep` tokens, or the newest.
    let cut = cuts
        .iter()
        .copied()
        .find(|cut| tail[*cut] <= keep)
        .or_else(|| cuts.last().copied())?;
    // The summary request must fit too: cover less when it doesn't, and
    // cut long messages when even that is too long.
    let asking = history::estimate(&[history::text("user", SUMMARIZATION_PROMPT)], None);
    let budget = limit.saturating_sub(asking);
    let part = usize::try_from(limit * CHARS_PER_TOKEN / 4).unwrap_or(usize::MAX);
    let fits = |end: usize, part: Option<usize>| {
        let request = summary_request(prompt, summary, &rest[..end], part);
        (history::estimate(&request, None) <= budget).then_some(request)
    };
    let (end, request) = cuts
        .iter()
        .copied()
        .filter(|end| *end <= cut)
        .rev()
        .find_map(|end| {
            fits(end, None)
                .or_else(|| fits(end, Some(part)))
                .map(|request| (end, request))
        })?;
    // Nothing a provider reads, as only empty or failed messages, or only
    // your last message, which the next request carries anyway.
    let last_mine = last_mine.map(|message| message.id.as_str());
    let shrinks = rest[..end].iter().any(|message| {
        Some(message.id.as_str()) != last_mine && message.kind != ChatMessageKind::ContextSummary
    });
    if !shrinks || request.len() <= 2 + usize::from(summary.is_some()) {
        return None;
    }
    Some(Plan {
        through: rest[end - 1].id.clone(),
        request,
    })
}

/// The request for a summary of `covered`, after the prompt and the
/// summary before them, each part cut to `part` characters when given.
fn summary_request(
    prompt: &[AiTransportMessage],
    summary: Option<&str>,
    covered: &[ChatMessage],
    part: Option<usize>,
) -> Vec<AiTransportMessage> {
    let mut request = prompt.to_vec();
    if let Some(summary) = summary {
        request.push(history::summary_message(summary));
    }
    let mut conversation = history::conversation(covered, "", None);
    if let Some(part) = part {
        for message in &mut conversation {
            for content in &mut message.content {
                match content {
                    AiContentPart::Text { text } => cut(text, part),
                    AiContentPart::ToolResult { content, .. } => cut(content, part),
                    _ => {}
                }
            }
        }
    }
    request.extend(conversation);
    request.push(history::text("user", SUMMARIZATION_PROMPT));
    request
}

/// Cut `text` to `limit` characters, saying so.
fn cut(text: &mut String, limit: usize) {
    if text.chars().count() > limit {
        *text = text.chars().take(limit).collect::<String>() + "\n[cut]";
    }
}

/// The size of `message` in tokens, as a request would carry it.
fn message_tokens(message: &ChatMessage) -> u64 {
    (message.content.chars().count() as u64).div_ceil(CHARS_PER_TOKEN) + TOKENS_PER_MESSAGE
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use local_core::ChatMessageStatus;

    use super::*;

    fn message(id: &str, kind: ChatMessageKind, content: &str) -> ChatMessage {
        let tool = matches!(
            kind,
            ChatMessageKind::ToolCall | ChatMessageKind::ToolResult
        );
        ChatMessage {
            id: id.to_owned(),
            chat_id: "chat_1".to_owned(),
            run_id: "run_1".to_owned(),
            kind,
            status: ChatMessageStatus::Completed,
            content_type: "text/markdown".to_owned(),
            content: content.to_owned(),
            relative_path: format!("chats/c/messages/{id}.md"),
            revision: String::new(),
            created: String::new(),
            updated: String::new(),
            provider_id: None,
            model_id: None,
            tool_call_id: tool.then(|| format!("call_{}", &id[1..])),
            tool_name: tool.then(|| "noura__read".to_owned()),
            error_code: None,
            summarizes_through_message_id: None,
            epoch: None,
            properties: BTreeMap::new(),
        }
    }

    /// Your message, then `rounds` answers that each read a page of
    /// `size` characters.
    fn turn(rounds: usize, size: usize) -> Vec<ChatMessage> {
        let mut messages = vec![message("u0", ChatMessageKind::User, "Read them all.")];
        for round in 0..rounds {
            messages.push(message(
                &format!("a{round}"),
                ChatMessageKind::Assistant,
                "",
            ));
            messages.push(message(
                &format!("c{round}"),
                ChatMessageKind::ToolCall,
                "{}",
            ));
            messages.push(message(
                &format!("r{round}"),
                ChatMessageKind::ToolResult,
                &"x".repeat(size),
            ));
        }
        messages
    }

    #[test]
    fn a_small_window_reserves_half_and_keeps_half_of_the_rest() {
        assert_eq!(limit(1_000_000), 1_000_000 - RESERVE);
        assert_eq!(limit(32_000), 32_000 - RESERVE);
        assert_eq!(limit(8_192), 4_096);
        assert_eq!(keep(limit(1_000_000)), KEEP);
        assert_eq!(keep(limit(32_000)), (32_000 - RESERVE) / 2);
    }

    #[test]
    fn a_summary_covers_the_older_part_of_the_turn() {
        // Ten reads of about 1,000 tokens each, with 3,000 to keep.
        let messages = turn(10, 4_000);
        let plan = plan(
            &[history::text("system", "Be kind.")],
            &messages,
            100_000,
            3_000,
        )
        .unwrap();
        // The newest two answers, with their calls and results, stay.
        assert_eq!(plan.through, "r7");
        assert_eq!(
            plan.request.last(),
            Some(&history::text("user", SUMMARIZATION_PROMPT))
        );
        assert!(
            plan.request
                .contains(&history::text("user", "Read them all."))
        );
    }

    #[test]
    fn a_summary_request_that_doesnt_fit_covers_less() {
        let messages = turn(10, 4_000);
        // Only about four reads fit in one summary request.
        let plan = plan(
            &[history::text("system", "Be kind.")],
            &messages,
            5_000,
            1_000,
        )
        .unwrap();
        assert!(history::estimate(&plan.request, None) <= 5_000);
        assert_eq!(plan.through, "r3");
    }

    #[test]
    fn one_answer_too_long_for_a_summary_request_is_cut() {
        let messages = turn(3, 80_000);
        let plan = plan(
            &[history::text("system", "Be kind.")],
            &messages,
            5_000,
            1_000,
        )
        .unwrap();
        // Two reads, each cut to a quarter of the request.
        assert_eq!(plan.through, "r1");
        assert!(history::estimate(&plan.request, None) <= 5_000);
    }

    #[test]
    fn nothing_to_cover_makes_no_summary() {
        let messages = turn(0, 0);
        assert_eq!(
            plan(
                &[history::text("system", "Be kind.")],
                &messages,
                5_000,
                1_000
            ),
            None
        );
        // Your last message alone: the next request carries it anyway.
        let mut messages = turn(0, 0);
        messages.push(message("a0", ChatMessageKind::Assistant, ""));
        assert_eq!(
            plan(
                &[history::text("system", "Be kind.")],
                &messages,
                5_000,
                1_000
            ),
            None
        );
        // Your last message, too long for any request.
        let mut messages = turn(3, 4_000);
        messages[0].content = "x".repeat(40_000);
        assert_eq!(
            plan(
                &[history::text("system", "Be kind.")],
                &messages,
                5_000,
                1_000
            ),
            None
        );
    }

    #[test]
    fn the_prompt_and_prefix_are_codexs() {
        assert!(
            SUMMARIZATION_PROMPT.starts_with("You are performing a CONTEXT CHECKPOINT COMPACTION.")
        );
        assert!(SUMMARY_PREFIX.starts_with("Another language model started to solve this problem"));
        assert!(summary_text(" We read. ").starts_with(&format!("{SUMMARY_PREFIX}\nWe read.")));
    }
}
