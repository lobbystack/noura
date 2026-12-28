//! What a provider request carries after the prompt ([`super::prompt`]):
//! a chat's messages, with a context summary in place of the messages it
//! covers, and the images tool results carry. Also the size of a request
//! in tokens, which decides when a chat needs a summary
//! ([`super::compact`]).

use std::collections::HashSet;

use local_core::{
    AiContentPart, AiTransportMessage, ChatMessage, ChatMessageKind, ChatMessageStatus,
};
use plugin_host::AiToolDefinition;

/// Characters per token in the estimate of a request's size.
const CHARS_PER_TOKEN: usize = 4;

/// Tokens counted for each message beyond its text: its role and the
/// provider's framing.
const TOKENS_PER_MESSAGE: usize = 4;

/// The request for the answer `answering` of the run `run`: the
/// prompt's messages, then the chat's messages oldest first.
///
/// The newest context summary stands in for the messages up to the one it
/// names, as a message of yours. When it covers your last message, that
/// message goes before it as it is. After your last message, only the messages of `run` count, and
/// the tool calls and results of the runs before it, so a resumed run
/// answers that message again and knows what already ran. A tool call goes
/// only with its result, and a result only with its call: the same run,
/// call ID and tool name. The results of an answer's calls go right after
/// them, in the calls' order. An answer that failed or was interrupted goes
/// as far as it got when you wrote next, so the model goes on from there.
/// Otherwise it stays out, as messages in progress and empty ones do.
/// `yours` writes each message of yours, with the files it points at.
pub(super) fn request(
    prompt: &[AiTransportMessage],
    messages: &[ChatMessage],
    answering: &str,
    run: &str,
    yours: &dyn Fn(&ChatMessage) -> AiTransportMessage,
) -> Vec<AiTransportMessage> {
    let mut transport = prompt.to_vec();
    let (summary, rest) = summarized(messages);
    if let Some(summary) = summary {
        let covered = &messages[..messages.len() - rest.len()];
        if let Some(last) = covered
            .iter()
            .rfind(|message| message.kind == ChatMessageKind::User)
            .filter(|_| {
                !rest
                    .iter()
                    .any(|message| message.kind == ChatMessageKind::User)
            })
            .filter(|message| {
                message.status != ChatMessageStatus::Failed && !message.content.is_empty()
            })
        {
            transport.push(yours(last));
        }
        transport.push(summary_message(summary));
    }
    transport.extend(messages_for(rest, answering, Some(run), yours));
    transport
}

/// A context summary as a request carries it: a message of yours that
/// starts with Codex's summary prefix.
pub(super) fn summary_message(summary: &str) -> AiTransportMessage {
    if summary.starts_with(super::compact::SUMMARY_PREFIX) {
        text("user", summary)
    } else {
        text("user", &super::compact::summary_text(summary))
    }
}

/// The newest completed summary's text, and the messages after the one it
/// names. Without one, or when the message it names isn't in the chat,
/// every message.
pub(super) fn summarized(messages: &[ChatMessage]) -> (Option<&str>, &[ChatMessage]) {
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
/// Your messages go as their text alone.
pub(super) fn conversation(
    messages: &[ChatMessage],
    answering: &str,
    run: Option<&str>,
) -> Vec<AiTransportMessage> {
    messages_for(messages, answering, run, &|message| {
        text("user", &message.content)
    })
}

/// The runs in `messages`, other than `active`, that had nothing to report.
/// Their messages stay out of requests.
fn quiet_runs<'a>(messages: &'a [ChatMessage], active: Option<&str>) -> HashSet<&'a str> {
    messages
        .iter()
        .filter(|message| {
            message.kind == ChatMessageKind::Assistant
                && message.status == ChatMessageStatus::Completed
                && workspace_format::orb::is_quiet(&message.content)
                // A run that took a message of yours answered you.
                && !messages
                    .iter()
                    .any(|mine| mine.run_id == message.run_id && mine.given().is_some())
                && active.is_none_or(|active| message.run_id != active)
        })
        .map(|message| message.run_id.as_str())
        .collect()
}

/// The runs before `run` whose answers or tool results its requests hold,
/// as they are or in a summary, oldest first. A summary covers what the
/// summaries before it did, so a run it covers counts for good. A quiet run
/// counts only when it wrote a summary, which stays in the chat.
pub(super) fn runs_before<'a>(messages: &'a [ChatMessage], run: &str) -> Vec<&'a str> {
    let quiet = quiet_runs(messages, Some(run));
    let mut runs: Vec<&str> = Vec::new();
    for message in messages {
        let id = message.run_id.as_str();
        let holds = !message.content.trim().is_empty()
            && match message.kind {
                // Your words are trusted, and an image that goes with them
                // is marked again by each run that sends it.
                ChatMessageKind::User | ChatMessageKind::ToolCall => false,
                ChatMessageKind::Assistant => !quiet.contains(id),
                ChatMessageKind::ToolResult => {
                    !quiet.contains(id)
                        && message.tool_name.as_deref()
                            != Some(super::run::driver::INSTRUCTIONS_TOOL)
                }
                ChatMessageKind::ContextSummary => message.status == ChatMessageStatus::Completed,
            };
        if holds && id != run && !runs.contains(&id) {
            runs.push(id);
        }
    }
    runs
}

/// [`conversation`], with each message of yours as `yours` writes it.
fn messages_for(
    messages: &[ChatMessage],
    answering: &str,
    run: Option<&str>,
    yours: &dyn Fn(&ChatMessage) -> AiTransportMessage,
) -> Vec<AiTransportMessage> {
    let quiet_runs = quiet_runs(messages, run);
    let last_user = messages.iter().rposition(|message| {
        message.kind == ChatMessageKind::User && !quiet_runs.contains(message.run_id.as_str())
    });
    let counts = |index: usize, message: &ChatMessage| {
        message.id != answering
            && !quiet_runs.contains(message.run_id.as_str())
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
    let results = results_of(&kept);
    // Whether you wrote after the answer at `index`, before any other.
    let answered_by_you = |index: usize| {
        kept[index + 1..]
            .iter()
            .find(|next| match next.kind {
                ChatMessageKind::User => true,
                ChatMessageKind::Assistant => !next.content.is_empty(),
                _ => false,
            })
            .is_some_and(|next| next.kind == ChatMessageKind::User)
    };
    let mut transport: Vec<AiTransportMessage> = Vec::new();
    // The results of the calls the last message made, in the calls' order.
    // A provider that gets no ID pairs the two by that order alone, and the
    // files hold results in the order the calls ended.
    let mut answered: Vec<AiTransportMessage> = Vec::new();
    for (index, message) in kept.iter().enumerate() {
        if message.kind != ChatMessageKind::ToolCall {
            transport.append(&mut answered);
        }
        match message.kind {
            ChatMessageKind::User
                if message.status != ChatMessageStatus::Failed && !message.content.is_empty() =>
            {
                transport.push(yours(message));
            }
            ChatMessageKind::Assistant
                if !message.content.is_empty()
                    && match message.status {
                        ChatMessageStatus::Completed | ChatMessageStatus::Cancelled => true,
                        ChatMessageStatus::Interrupted | ChatMessageStatus::Failed => {
                            answered_by_you(index)
                        }
                        _ => false,
                    } =>
            {
                transport.push(text("assistant", &message.content));
            }
            ChatMessageKind::ToolCall => {
                let (Some(call_id), Some(name), Some(result)) =
                    (&message.tool_call_id, &message.tool_name, results[index])
                else {
                    continue;
                };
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
                answered.push(AiTransportMessage {
                    role: "tool".to_owned(),
                    content: vec![AiContentPart::ToolResult {
                        call_id: call_id.clone(),
                        name: Some(name.clone()),
                        content: result.content.clone(),
                    }],
                });
            }
            _ => {}
        }
    }
    transport.append(&mut answered);
    transport
}

/// The result of each tool call in `kept`, by the call's index: the first
/// one after it that pairs with it and answers no call before it, or else
/// one before it, as when another device's clock is behind. A provider may
/// use an ID again in a later answer.
fn results_of<'a>(kept: &[&'a ChatMessage]) -> Vec<Option<&'a ChatMessage>> {
    let mut left: Vec<usize> = (0..kept.len())
        .filter(|index| {
            kept[*index].kind == ChatMessageKind::ToolResult && !kept[*index].content.is_empty()
        })
        .collect();
    kept.iter()
        .enumerate()
        .map(|(index, call)| {
            let key = pair_key(call).filter(|_| call.kind == ChatMessageKind::ToolCall)?;
            let pairs = |at: &usize| pair_key(kept[*at]) == Some(key);
            let found = left
                .iter()
                .position(|at| *at > index && pairs(at))
                .or_else(|| left.iter().position(pairs))?;
            Some(kept[left.remove(found)])
        })
        .collect()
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
    drop_old_images(&mut attached, MAX_IMAGE_DATA);
    attached
}

/// The most base64 bytes of images one request carries. Anthropic takes
/// 32 MB in all.
const MAX_IMAGE_DATA: usize = 20_000_000;

/// Keep the newest images of `request` up to `most` bytes, and put a note
/// in the place of each older one: a provider refuses a request that is
/// too large, and would refuse every later one in the chat too.
fn drop_old_images(request: &mut [AiTransportMessage], most: usize) {
    let mut held = 0;
    for part in request
        .iter_mut()
        .rev()
        .flat_map(|message| message.content.iter_mut().rev())
    {
        if let AiContentPart::Image { data, .. } = part {
            held += data.len();
            if held > most {
                *part = AiContentPart::Text {
                    text: "[Noura left out an older image here to keep the request small.]"
                        .to_owned(),
                };
            }
        }
    }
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

    /// [`super::request`], with your messages as their text alone.
    fn request(
        prompt: &[AiTransportMessage],
        messages: &[ChatMessage],
        answering: &str,
        run: &str,
    ) -> Vec<AiTransportMessage> {
        super::request(prompt, messages, answering, run, &|message| {
            text("user", &message.content)
        })
    }

    #[test]
    fn only_the_newest_images_stay_in_a_large_request() {
        let image = |data: &str| AiContentPart::Image {
            media_type: "image/png".into(),
            data: data.into(),
        };
        let mut old = text("user", "old");
        old.content.push(image("aaaa"));
        let mut new = text("user", "new");
        new.content.extend([image("bbbb"), image("cccc")]);
        let mut request = [old, new.clone()];
        drop_old_images(&mut request, 8);
        assert!(
            matches!(&request[0].content[1], AiContentPart::Text { text } if text.contains("left out"))
        );
        assert_eq!(request[1], new);
    }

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
            epoch: None,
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
    fn your_message_from_another_device_goes_after_the_results_it_landed_among() {
        let call = |id: &str, kind| {
            let mut message = message(id, "run_1", kind, "{}");
            message.tool_call_id = Some(format!("call_{}", &id[1..]));
            message
        };
        let messages = [
            message("u", "run_1", ChatMessageKind::User, "Plan"),
            call("c1", ChatMessageKind::ToolCall),
            call("c2", ChatMessageKind::ToolCall),
            message("v", "run_2", ChatMessageKind::User, "Hurry"),
            call("r2", ChatMessageKind::ToolResult),
            call("r1", ChatMessageKind::ToolResult),
        ];
        assert_eq!(
            lines(&request(&[], &messages, "none", "run_1")),
            [
                "user: Plan",
                "assistant: call call_1 | call call_2",
                "tool: result call_1",
                "tool: result call_2",
                "user: Hurry",
            ]
        );
    }

    #[test]
    fn an_id_used_again_in_a_later_answer_pairs_with_its_own_result() {
        let named = |id: &str, kind, content: &str| {
            let mut message = message(id, "run_1", kind, content);
            message.tool_call_id = Some("call#read#0".to_owned());
            message
        };
        let messages = [
            message("u", "run_1", ChatMessageKind::User, "Plan"),
            named("c1", ChatMessageKind::ToolCall, "{}"),
            named("r1", ChatMessageKind::ToolResult, "one"),
            named("c2", ChatMessageKind::ToolCall, "{}"),
            named("r2", ChatMessageKind::ToolResult, "two"),
            // It hasn't ended, so it stays out.
            named("c3", ChatMessageKind::ToolCall, "{}"),
        ];
        let results = |messages: &[ChatMessage]| -> Vec<String> {
            request(&[], messages, "none", "run_1")
                .iter()
                .flat_map(|message| &message.content)
                .filter_map(|part| match part {
                    AiContentPart::ToolResult { content, .. } => Some(content.clone()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(results(&messages), ["one", "two"]);
        // A result whose call is gone, as when you deleted its file, answers
        // no later call that has its own.
        let left = named("r0", ChatMessageKind::ToolResult, "none");
        let mut messages = messages[..3].to_vec();
        messages.insert(1, left);
        assert_eq!(results(&messages), ["one"]);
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
    fn the_next_answer_sees_what_the_last_one_searched() {
        let tool = |id: &str, kind: ChatMessageKind| {
            let mut message = message(id, "run_1", kind, "{}");
            message.tool_call_id = Some("call_1".to_owned());
            message.tool_name = Some("web_search".to_owned());
            message
        };
        let messages = [
            message("u", "run_1", ChatMessageKind::User, "Latest Rust?"),
            message("a", "run_1", ChatMessageKind::Assistant, "I'll check."),
            tool("c", ChatMessageKind::ToolCall),
            tool("r", ChatMessageKind::ToolResult),
            message("b", "run_1", ChatMessageKind::Assistant, "1.100.1."),
            message("v", "run_2", ChatMessageKind::User, "Did you search?"),
        ];

        assert_eq!(
            lines(&request(&[], &messages, "", "run_2")),
            [
                "user: Latest Rust?",
                "assistant: I'll check. | call call_1",
                "tool: result call_1",
                "assistant: 1.100.1.",
                "user: Did you search?",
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

    /// You write after an answer that was cut off or failed: the model reads
    /// how far it got and what already ran. Once the run answered again by
    /// itself, that answer stands in for the one cut off.
    #[test]
    fn your_next_message_goes_on_from_a_cut_off_answer() {
        for status in [ChatMessageStatus::Interrupted, ChatMessageStatus::Failed] {
            let mut stopped = message("a", "run_1", ChatMessageKind::Assistant, "Bed 3 gets");
            stopped.status = status;
            let mut messages = vec![
                message("u", "run_1", ChatMessageKind::User, "Plan"),
                message("c", "run_1", ChatMessageKind::ToolCall, "{}"),
                message("c", "run_1", ChatMessageKind::ToolResult, "{}"),
                stopped,
                message("v", "run_2", ChatMessageKind::User, "Go on"),
            ];
            let asked = |messages: &[ChatMessage]| lines(&request(&[], messages, "", "run_2"));
            let ran = [
                "user: Plan",
                "assistant: call call_c",
                "tool: result call_c",
            ];
            assert_eq!(asked(&messages)[..3], ran);
            assert_eq!(
                asked(&messages)[3..],
                ["assistant: Bed 3 gets", "user: Go on"]
            );

            messages.insert(
                4,
                message("b", "run_1", ChatMessageKind::Assistant, "Beans."),
            );
            assert_eq!(asked(&messages)[3..], ["assistant: Beans.", "user: Go on"]);
        }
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
                "system: Be kind.".to_owned(),
                format!(
                    "user: {}\nWe planned.",
                    super::super::compact::SUMMARY_PREFIX
                ),
                "user: Next".to_owned(),
            ]
        );
    }

    #[test]
    fn a_summary_of_your_last_message_comes_after_it() {
        let tool = |id: &str, kind: ChatMessageKind, call: &str| {
            let mut message = message(id, "run_1", kind, "{}");
            message.tool_call_id = Some(call.to_owned());
            message
        };
        let summary_text = super::super::compact::summary_text("We read the first page.");
        let mut summary = message("s", "run_1", ChatMessageKind::ContextSummary, &summary_text);
        summary.summarizes_through_message_id = Some("r0".to_owned());
        let messages = [
            message("u", "run_1", ChatMessageKind::User, "Read both pages"),
            tool("c0", ChatMessageKind::ToolCall, "call_0"),
            tool("r0", ChatMessageKind::ToolResult, "call_0"),
            message("a", "run_1", ChatMessageKind::Assistant, ""),
            tool("c", ChatMessageKind::ToolCall, "call_1"),
            tool("r", ChatMessageKind::ToolResult, "call_1"),
            summary,
        ];

        // The summary names the first read: the newest answer stays.
        assert_eq!(
            lines(&request(
                &[text("system", "Be kind.")],
                &messages,
                "",
                "run_1"
            )),
            [
                "system: Be kind.".to_owned(),
                "user: Read both pages".to_owned(),
                format!("user: {summary_text}"),
                "assistant: call call_1".to_owned(),
                "tool: result call_1".to_owned(),
            ]
        );
    }

    #[test]
    fn images_follow_the_tool_results_of_their_answer() {
        let result = |call: &str| AiTransportMessage {
            role: "tool".into(),
            content: vec![AiContentPart::ToolResult {
                call_id: call.into(),
                name: Some("read".into()),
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

    /// A quiet run's messages stay out of later requests, but a summary it
    /// wrote doesn't, and one that a summary covers still counts.
    #[test]
    fn the_runs_before_are_the_ones_a_request_holds() {
        let quiet = message("m4", "quiet", ChatMessageKind::Assistant, "HEARTBEAT_OK");
        let mut messages = vec![
            message("m1", "first", ChatMessageKind::User, "Look."),
            message("m2", "first", ChatMessageKind::ToolResult, "{}"),
            message("m3", "quiet", ChatMessageKind::ToolResult, "{}"),
            quiet,
            message("m5", "failed", ChatMessageKind::User, "Hello?"),
            message("m6", "now", ChatMessageKind::User, "Build."),
            message("m7", "now", ChatMessageKind::Assistant, "Done."),
        ];
        assert_eq!(runs_before(&messages, "now"), ["first"]);
        let mut summary = message("m8", "quiet", ChatMessageKind::ContextSummary, "Tomatoes.");
        summary.summarizes_through_message_id = Some("m2".to_owned());
        messages.insert(4, summary);
        assert_eq!(runs_before(&messages, "now"), ["first", "quiet"]);
    }
}
