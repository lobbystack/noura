//! What a provider request carries after the prompt ([`super::prompt`]):
//! a chat's messages, with a context summary in place of the messages it
//! covers, and the images tool results carry. Also the size of a request
//! in tokens, which decides when a chat needs a summary, and the request
//! that asks for one.

use local_core::{
    AiContentPart, AiTransportMessage, ChatMessage, ChatMessageKind, ChatMessageStatus,
};
use plugin_host::AiToolDefinition;

/// The heading of the summary that stands in for a chat's earlier
/// messages.
const SUMMARY_HEADING: &str = "## Summary of the earlier conversation";

/// What the request for a summary asks after the messages it covers.
const SUMMARY_REQUEST: &str = "Summarize our conversation so far, so that you can continue it \
from your summary alone. Keep the facts, the decisions, the open questions, and anything I asked \
you to remember. Answer with the summary only.";

/// Characters per token in the estimate of a request's size.
const CHARS_PER_TOKEN: usize = 4;

/// Tokens counted for each message beyond its text: its role and the
/// provider's framing.
const TOKENS_PER_MESSAGE: usize = 4;

/// The request for the answer `answering` of the run `run`: the
/// prompt's messages, then the chat's messages oldest first.
///
/// The newest context summary stands in for the messages up to the one it
/// names. After your last message, only the messages of `run` count, and
/// the tool calls and results of the runs before it, so a resumed run
/// answers that message again and knows what already ran. A tool call goes
/// only with its result, and a result only with its call: the same run,
/// call ID and tool name. Messages in progress, failed or interrupted
/// answers and empty messages stay out.
pub(super) fn request(
    prompt: &[AiTransportMessage],
    messages: &[ChatMessage],
    answering: &str,
    run: &str,
) -> Vec<AiTransportMessage> {
    let mut transport = prompt.to_vec();
    let (summary, rest) = summarized(messages);
    if let Some(summary) = summary {
        transport.push(text("system", &format!("{SUMMARY_HEADING}\n{summary}")));
    }
    transport.extend(conversation(rest, answering, Some(run)));
    transport
}

/// The messages a summary would cover: those before your last message,
/// after the newest summary. Returns the ID of the last of them, which the
/// summary names, and the request that asks for the summary. None when
/// nothing before your last message is left to summarize, as when a
/// summary written after that message covers them all already.
pub(super) fn summary_request(
    prompt: &[AiTransportMessage],
    messages: &[ChatMessage],
) -> Option<(String, Vec<AiTransportMessage>)> {
    let last_user = messages
        .iter()
        .rposition(|message| message.kind == ChatMessageKind::User)?;
    let through = messages[..last_user].last()?.id.clone();
    // The newest summary may come after your last message, as when an
    // earlier step of the same answer wrote it.
    let (summary, rest) = summarized(messages);
    let start = messages.len() - rest.len();
    let earlier = rest
        .get(..last_user.saturating_sub(start))
        .unwrap_or_default();
    let covered = conversation(earlier, "", None);
    if covered.is_empty() {
        return None;
    }
    let mut transport = prompt.to_vec();
    if let Some(summary) = summary {
        transport.push(text("system", &format!("{SUMMARY_HEADING}\n{summary}")));
    }
    transport.extend(covered);
    transport.push(text("user", SUMMARY_REQUEST));
    Some((through, transport))
}

/// The newest completed summary's text, and the messages after the one it
/// names. Without one, or when the message it names isn't in the chat,
/// every message.
fn summarized(messages: &[ChatMessage]) -> (Option<&str>, &[ChatMessage]) {
    let found = messages.iter().rev().find_map(|summary| {
        if summary.kind != ChatMessageKind::ContextSummary
            || summary.status != ChatMessageStatus::Completed
            || summary.content.trim().is_empty()
        {
            return None;
        }
        let through = summary.summarizes_through_message_id.as_deref()?;
        let index = messages.iter().position(|message| message.id == through)?;
        Some((summary.content.as_str(), index))
    });
    match found {
        Some((summary, index)) => (Some(summary), &messages[index + 1..]),
        None => (None, messages),
    }
}

/// `messages` as the provider reads them, by the rules [`request`] lists.
/// With `run`, only that run's messages count after your last message.
fn conversation(
    messages: &[ChatMessage],
    answering: &str,
    run: Option<&str>,
) -> Vec<AiTransportMessage> {
    let last_user = messages
        .iter()
        .rposition(|message| message.kind == ChatMessageKind::User);
    let counts = |index: usize, message: &ChatMessage| {
        message.id != answering
            && message.kind != ChatMessageKind::ContextSummary
            // The chat's record of the files the prompt already holds.
            && message.tool_name.as_deref() != Some(super::run::driver::INSTRUCTIONS_TOOL)
            && (run.is_none_or(|run| message.run_id == run)
                || last_user.is_none_or(|last| index <= last)
                || matches!(
                    message.kind,
                    ChatMessageKind::ToolCall | ChatMessageKind::ToolResult
                ))
    };
    let kept: Vec<&ChatMessage> = messages
        .iter()
        .enumerate()
        .filter(|(index, message)| counts(*index, message))
        .map(|(_, message)| message)
        .collect();
    let pairs = |kind: ChatMessageKind| -> Vec<(&str, &str, &str)> {
        kept.iter()
            .filter(|message| message.kind == kind)
            .filter_map(|message| pair_key(message))
            .collect()
    };
    let calls = pairs(ChatMessageKind::ToolCall);
    let results = pairs(ChatMessageKind::ToolResult);
    let mut transport: Vec<AiTransportMessage> = Vec::new();
    for message in kept {
        match message.kind {
            ChatMessageKind::User
                if message.status != ChatMessageStatus::Failed && !message.content.is_empty() =>
            {
                transport.push(text("user", &message.content));
            }
            ChatMessageKind::Assistant
                if matches!(
                    message.status,
                    ChatMessageStatus::Completed | ChatMessageStatus::Cancelled
                ) && !message.content.is_empty() =>
            {
                transport.push(text("assistant", &message.content));
            }
            ChatMessageKind::ToolCall => {
                let (Some(call_id), Some(name)) = (&message.tool_call_id, &message.tool_name)
                else {
                    continue;
                };
                if !pair_key(message).is_some_and(|key| results.contains(&key)) {
                    continue;
                }
                let arguments =
                    serde_json::from_str(&message.content).unwrap_or(serde_json::Value::Null);
                let part = AiContentPart::ToolCall {
                    call_id: call_id.clone(),
                    name: name.clone(),
                    arguments,
                };
                // A provider reads the calls of one answer as one assistant
                // message, after the answer's text.
                match transport.last_mut() {
                    Some(last) if last.role == "assistant" => last.content.push(part),
                    _ => transport.push(AiTransportMessage {
                        role: "assistant".to_owned(),
                        content: vec![part],
                    }),
                }
            }
            ChatMessageKind::ToolResult if !message.content.is_empty() => {
                let Some(call_id) = &message.tool_call_id else {
                    continue;
                };
                if !pair_key(message).is_some_and(|key| calls.contains(&key)) {
                    continue;
                }
                transport.push(AiTransportMessage {
                    role: "tool".to_owned(),
                    content: vec![AiContentPart::ToolResult {
                        call_id: call_id.clone(),
                        name: message.tool_name.clone(),
                        content: message.content.clone(),
                    }],
                });
            }
            _ => {}
        }
    }
    transport
}

/// The reasoning an answer came with, and the IDs of the tool calls it
/// asked for in that answer.
#[derive(Debug, Default, Clone)]
pub(super) struct Thoughts {
    pub(super) calls: Vec<String>,
    pub(super) parts: Vec<AiContentPart>,
}

/// Put each answer's reasoning back at the start of the assistant message
/// that holds its tool calls, where Anthropic expects its thinking
/// blocks. A message whose calls match no answer gets none.
pub(super) fn add_thoughts(request: &mut [AiTransportMessage], thoughts: &[Thoughts]) {
    for message in request
        .iter_mut()
        .filter(|message| message.role == "assistant")
    {
        let Some(first) = message.content.iter().find_map(|part| match part {
            AiContentPart::ToolCall { call_id, .. } => Some(call_id.clone()),
            _ => None,
        }) else {
            continue;
        };
        if let Some(found) = thoughts
            .iter()
            .find(|thoughts| thoughts.calls.contains(&first))
        {
            let rest = std::mem::take(&mut message.content);
            message.content = found.parts.iter().cloned().chain(rest).collect();
        }
    }
}

/// What pairs a tool call with its result: the run, the call ID and the
/// tool name.
fn pair_key(message: &ChatMessage) -> Option<(&str, &str, &str)> {
    Some((
        message.run_id.as_str(),
        message.tool_call_id.as_deref()?,
        message.tool_name.as_deref()?,
    ))
}

/// The size of `request` in characters, as [`estimate`] counts them.
pub(super) fn characters(request: &[AiTransportMessage]) -> usize {
    request
        .iter()
        .flat_map(|message| &message.content)
        .map(|part| match part {
            AiContentPart::Text { text } => text.chars().count(),
            AiContentPart::ToolCall {
                call_id,
                name,
                arguments,
            } => call_id.len() + name.len() + arguments.to_string().chars().count(),
            AiContentPart::ToolResult {
                call_id, content, ..
            } => call_id.len() + content.chars().count(),
            AiContentPart::Thought {
                signature, text, ..
            } => {
                signature.as_ref().map_or(0, String::len)
                    + text.as_ref().map_or(0, |text| text.chars().count())
            }
            AiContentPart::Image { .. } => IMAGE_CHARACTERS,
        })
        .sum()
}

/// What an image counts for in the estimate: about 1,600 tokens, what
/// Anthropic charges for an image of about 1,100 by 1,100 pixels.
const IMAGE_CHARACTERS: usize = 1_600 * CHARS_PER_TOKEN;

/// Put the images that tool results carry after the tool results of each
/// answer, in a user message of their own, since providers take images
/// only from you. `image_of` gives the image a result holds, by its call
/// ID, its tool's name and its content, as a media type and base64 bytes. A model that
/// doesn't take images, as `takes_images` says, gets a note instead.
pub(super) fn attach_images(
    request: Vec<AiTransportMessage>,
    image_of: impl Fn(&str, Option<&str>, &str) -> Option<(String, String)>,
    takes_images: bool,
) -> Vec<AiTransportMessage> {
    let mut attached = Vec::with_capacity(request.len());
    let mut images = Vec::new();
    for message in request {
        if message.role != "tool"
            && let Some(shown) =
                super::prompt::image_message(std::mem::take(&mut images), takes_images)
        {
            attached.push(shown);
        }
        if message.role == "tool" {
            for part in &message.content {
                if let AiContentPart::ToolResult {
                    call_id,
                    name,
                    content,
                } = part
                    && let Some(image) = image_of(call_id, name.as_deref(), content)
                {
                    images.push(image);
                }
            }
        }
        attached.push(message);
    }
    if let Some(shown) = super::prompt::image_message(images, takes_images) {
        attached.push(shown);
    }
    attached
}

/// The size of `request` in tokens. When the provider counted the tokens
/// of an earlier request of the chat, given as (tokens, characters), the
/// estimate starts from its count and adds what came since at four
/// characters a token. Otherwise it counts the whole request so.
pub(super) fn estimate(request: &[AiTransportMessage], counted: Option<(u64, usize)>) -> u64 {
    let characters = characters(request);
    let framing = (request.len() * TOKENS_PER_MESSAGE) as u64;
    match counted {
        Some((tokens, then)) if characters >= then => {
            tokens + ((characters - then).div_ceil(CHARS_PER_TOKEN)) as u64
        }
        _ => characters.div_ceil(CHARS_PER_TOKEN) as u64 + framing,
    }
}

/// The tools a plugin offers with a request, as a provider request carries
/// them. Their schemas are JSON already.
pub(super) fn tools(tools: &[AiToolDefinition]) -> Vec<local_core::AiToolDefinition> {
    tools
        .iter()
        .map(|tool| local_core::AiToolDefinition {
            name: tool.name.clone(),
            description: Some(tool.description.clone()).filter(|text| !text.trim().is_empty()),
            input_schema: serde_json::from_str(&tool.input_schema)
                .unwrap_or(serde_json::Value::Bool(true)),
        })
        .collect()
}

pub(super) fn text(role: &str, content: &str) -> AiTransportMessage {
    AiTransportMessage {
        role: role.to_owned(),
        content: vec![AiContentPart::Text {
            text: content.to_owned(),
        }],
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn message(id: &str, run: &str, kind: ChatMessageKind, content: &str) -> ChatMessage {
        let tool = matches!(
            kind,
            ChatMessageKind::ToolCall | ChatMessageKind::ToolResult
        );
        ChatMessage {
            id: id.to_owned(),
            chat_id: "chat_1".to_owned(),
            run_id: run.to_owned(),
            kind,
            status: ChatMessageStatus::Completed,
            content_type: if tool {
                "application/json"
            } else {
                "text/markdown"
            }
            .to_owned(),
            content: content.to_owned(),
            relative_path: format!("chats/c/messages/{id}.md"),
            revision: String::new(),
            created: String::new(),
            updated: String::new(),
            provider_id: None,
            model_id: None,
            tool_call_id: tool.then(|| format!("call_{id}")),
            tool_name: tool.then(|| "tasks__create".to_owned()),
            error_code: None,
            summarizes_through_message_id: None,
            properties: BTreeMap::new(),
        }
    }

    fn lines(transport: &[AiTransportMessage]) -> Vec<String> {
        transport
            .iter()
            .map(|message| {
                let parts: Vec<String> = message
                    .content
                    .iter()
                    .map(|part| match part {
                        AiContentPart::Text { text } => text.clone(),
                        AiContentPart::ToolCall { call_id, .. } => format!("call {call_id}"),
                        AiContentPart::ToolResult { call_id, .. } => format!("result {call_id}"),
                        AiContentPart::Thought { kind, .. } => format!("thought {kind}"),
                        AiContentPart::Image { media_type, .. } => format!("image {media_type}"),
                    })
                    .collect();
                format!("{}: {}", message.role, parts.join(" | "))
            })
            .collect()
    }

    #[test]
    fn reasoning_goes_back_at_the_start_of_the_answer_that_made_its_calls() {
        let call = |id: &str| AiContentPart::ToolCall {
            call_id: id.into(),
            name: "echo".into(),
            arguments: serde_json::json!({}),
        };
        let thought = AiContentPart::Thought {
            kind: "anthropic".into(),
            signature: Some("sig".into()),
            text: Some("why".into()),
            block: None,
            call_id: None,
        };
        let mut request = vec![
            text("user", "Echo"),
            AiTransportMessage {
                role: "assistant".into(),
                content: vec![
                    AiContentPart::Text {
                        text: "Sure.".into(),
                    },
                    call("call_1"),
                ],
            },
            AiTransportMessage {
                role: "assistant".into(),
                content: vec![call("call_9")],
            },
        ];
        add_thoughts(
            &mut request,
            &[Thoughts {
                calls: vec!["call_1".into()],
                parts: vec![thought],
            }],
        );
        assert_eq!(
            lines(&request),
            [
                "user: Echo",
                "assistant: thought anthropic | Sure. | call call_1",
                "assistant: call call_9",
            ]
        );
    }

    #[test]
    fn a_tool_call_goes_only_with_its_result() {
        let mut call = message("a", "run_1", ChatMessageKind::ToolCall, "{}");
        call.tool_call_id = Some("call_1".to_owned());
        let mut result = message("b", "run_1", ChatMessageKind::ToolResult, "{}");
        result.tool_call_id = Some("call_1".to_owned());
        let mut lonely = message("c", "run_1", ChatMessageKind::ToolCall, "{}");
        lonely.status = ChatMessageStatus::Interrupted;
        let messages = [
            message("u", "run_1", ChatMessageKind::User, "Plan"),
            call,
            result,
            lonely,
        ];

        assert_eq!(
            lines(&request(
                &[text("system", "Be kind.")],
                &messages,
                "",
                "run_1"
            )),
            [
                "system: Be kind.",
                "user: Plan",
                "assistant: call call_1",
                "tool: result call_1"
            ]
        );
    }

    #[test]
    fn a_resumed_run_answers_your_last_message_again() {
        let mut stopped = message("a", "run_1", ChatMessageKind::Assistant, "Part");
        stopped.status = ChatMessageStatus::Interrupted;
        let earlier = message("b", "run_1", ChatMessageKind::Assistant, "Done before");
        let messages = [
            message("u", "run_1", ChatMessageKind::User, "Plan"),
            earlier,
            stopped,
            message("n", "run_2", ChatMessageKind::Assistant, "Again"),
        ];

        assert_eq!(
            lines(&request(
                &[text("system", "Be kind.")],
                &messages,
                "",
                "run_2"
            )),
            ["system: Be kind.", "user: Plan", "assistant: Again"]
        );
    }

    #[test]
    fn a_resumed_run_knows_the_calls_that_ran_before_it() {
        let tool = |id: &str, run: &str, kind: ChatMessageKind, call: &str| {
            let mut message = message(id, run, kind, "{}");
            message.tool_call_id = Some(call.to_owned());
            message
        };
        let mut waiting = tool("c", "run_1", ChatMessageKind::ToolCall, "call_2");
        waiting.status = ChatMessageStatus::Interrupted;
        let mut stopped = message("e", "run_1", ChatMessageKind::Assistant, "Part");
        stopped.status = ChatMessageStatus::Interrupted;
        let messages = [
            message("u", "run_1", ChatMessageKind::User, "Plan"),
            tool("a", "run_1", ChatMessageKind::ToolCall, "call_1"),
            tool("b", "run_1", ChatMessageKind::ToolResult, "call_1"),
            waiting,
            // The same call ID and tool name, from another run.
            tool("d", "run_3", ChatMessageKind::ToolResult, "call_2"),
            stopped,
        ];

        assert_eq!(
            lines(&request(
                &[text("system", "Be kind.")],
                &messages,
                "",
                "run_2"
            )),
            [
                "system: Be kind.",
                "user: Plan",
                "assistant: call call_1",
                "tool: result call_1"
            ]
        );
    }

    #[test]
    fn a_summary_written_after_your_last_message_leaves_nothing_more_to_summarize() {
        let mut summary = message("s", "run_2", ChatMessageKind::ContextSummary, "We planned.");
        summary.summarizes_through_message_id = Some("a".to_owned());
        let mut call = message("c", "run_2", ChatMessageKind::ToolCall, "{}");
        call.tool_call_id = Some("call_1".to_owned());
        let mut result = message("r", "run_2", ChatMessageKind::ToolResult, "{}");
        result.tool_call_id = Some("call_1".to_owned());
        let mut messages = vec![
            message("u", "run_1", ChatMessageKind::User, "Plan"),
            message("a", "run_1", ChatMessageKind::Assistant, "Planned"),
            message("v", "run_2", ChatMessageKind::User, "Next"),
            summary,
            call,
            result,
        ];

        assert_eq!(
            summary_request(&[text("system", "Be kind.")], &messages),
            None
        );

        // Your next message leaves more to cover after the summary.
        messages.push(message("w", "run_2", ChatMessageKind::Assistant, "Done"));
        messages.push(message("x", "run_3", ChatMessageKind::User, "And then?"));
        let (through, asked) = summary_request(&[text("system", "Be kind.")], &messages).unwrap();
        assert_eq!(through, "w");
        assert_eq!(
            lines(&asked),
            [
                "system: Be kind.".to_owned(),
                "system: ## Summary of the earlier conversation\nWe planned.".to_owned(),
                "user: Next".to_owned(),
                "assistant: call call_1".to_owned(),
                "tool: result call_1".to_owned(),
                "assistant: Done".to_owned(),
                format!("user: {SUMMARY_REQUEST}"),
            ]
        );
    }

    #[test]
    fn a_summary_stands_in_for_the_messages_it_covers() {
        let mut summary = message("s", "run_2", ChatMessageKind::ContextSummary, "We planned.");
        summary.summarizes_through_message_id = Some("a".to_owned());
        let messages = [
            message("u", "run_1", ChatMessageKind::User, "Plan"),
            message("a", "run_1", ChatMessageKind::Assistant, "Planned"),
            summary,
            message("v", "run_2", ChatMessageKind::User, "Next"),
        ];

        assert_eq!(
            lines(&request(
                &[text("system", "Be kind.")],
                &messages,
                "",
                "run_2"
            )),
            [
                "system: Be kind.",
                "system: ## Summary of the earlier conversation\nWe planned.",
                "user: Next"
            ]
        );
        assert_eq!(
            summary_request(&[text("system", "Be kind.")], &messages),
            None
        );
    }

    #[test]
    fn a_summary_covers_what_comes_before_your_last_message() {
        let messages = [
            message("u", "run_1", ChatMessageKind::User, "Plan"),
            message("a", "run_1", ChatMessageKind::Assistant, "Planned"),
            message("v", "run_2", ChatMessageKind::User, "Next"),
        ];

        let (through, asked) = summary_request(&[text("system", "Be kind.")], &messages).unwrap();

        assert_eq!(through, "a");
        assert_eq!(
            lines(&asked),
            [
                "system: Be kind.".to_owned(),
                "user: Plan".to_owned(),
                "assistant: Planned".to_owned(),
                format!("user: {SUMMARY_REQUEST}"),
            ]
        );
        assert_eq!(
            summary_request(&[text("system", "Be kind.")], &messages[2..]),
            None,
            "nothing comes before the first message"
        );
    }

    #[test]
    fn images_follow_the_tool_results_of_their_answer() {
        let result = |call: &str| AiTransportMessage {
            role: "tool".into(),
            content: vec![AiContentPart::ToolResult {
                call_id: call.into(),
                name: Some("noura__read".into()),
                content: "{}".into(),
            }],
        };
        let request = vec![
            text("user", "Look"),
            result("call_1"),
            result("call_2"),
            text("assistant", "Seen."),
        ];
        let image_of = |call: &str, _: Option<&str>, _: &str| {
            (call == "call_2").then(|| ("image/png".to_owned(), "AAAA".to_owned()))
        };
        assert_eq!(
            lines(&attach_images(request.clone(), image_of, true)),
            [
                "user: Look",
                "tool: result call_1",
                "tool: result call_2",
                "user: image image/png",
                "assistant: Seen.",
            ]
        );
        assert_eq!(
            lines(&attach_images(request[..3].to_vec(), image_of, false))[3],
            "user: [1 image from the tool results above. This model doesn't take images.]"
        );
    }

    #[test]
    fn the_estimate_starts_from_the_providers_count() {
        let short = [text("user", &"a".repeat(40))];
        assert_eq!(estimate(&short, None), 10 + 4);
        let longer = [text("user", &"a".repeat(80))];
        assert_eq!(estimate(&longer, Some((100, 40))), 110);
        // A request that shrank, as after a summary, is counted afresh.
        assert_eq!(estimate(&short, Some((100, 80))), 14);
    }
}
