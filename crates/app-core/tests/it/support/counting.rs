//! A provider that asks for one tool a set number of times, then answers,
//! and writes a summary whenever Noura asks for one. It records the size
//! of each request as Noura estimates it: four characters a token, four
//! tokens a message, the tools included.

use std::{
    future::Future,
    pin::Pin,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use local_core::{
    AiContentPart, AiProviderEventStream, AiProviderStreamEvent, AiStopReason, AiStreamer,
    AiToolCall, AiUsage, ResolvedAiStreamRequest,
};
use serde_json::Value;

use super::ai::message_line;

/// The start of Codex's compaction prompt, which ends a summary request.
pub const SUMMARY_PROMPT: &str = "You are performing a CONTEXT CHECKPOINT COMPACTION.";

/// Codex's summary prefix, which starts each summary.
pub const SUMMARY_PREFIX: &str = include_str!("../../../src/ai/compact/summary_prefix.md");

/// Call IDs never repeat, across providers too.
static CALLS: AtomicUsize = AtomicUsize::new(0);

/// One request, as the provider saw it.
#[derive(Debug, Clone)]
pub struct Seen {
    /// It asked for a summary.
    pub summary: bool,
    /// Its size in tokens, as Noura estimates it.
    pub tokens: u64,
    /// Each message as `role: text`, system messages included.
    pub lines: Vec<String>,
}

pub struct Counting {
    /// How many answers ask for the tool.
    asks: usize,
    tool: &'static str,
    arguments: Value,
    /// The tokens each answer reports, read and written, if any.
    usage: Option<(i32, i32)>,
    seen: Mutex<Vec<Seen>>,
}

impl Counting {
    pub fn new(asks: usize, tool: &'static str, arguments: Value) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            asks,
            tool,
            arguments,
            usage: None,
            seen: Mutex::new(Vec::new()),
        })
    }

    /// The same, reporting `read` and `written` tokens for each answer.
    pub fn reporting(
        asks: usize,
        tool: &'static str,
        arguments: Value,
        read: i32,
        written: i32,
    ) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            asks,
            tool,
            arguments,
            usage: Some((read, written)),
            seen: Mutex::new(Vec::new()),
        })
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    /// The requests for an answer, not for a summary.
    pub fn answers(&self) -> Vec<Seen> {
        self.seen()
            .into_iter()
            .filter(|seen| !seen.summary)
            .collect()
    }
}

/// The size of `request` in tokens, as Noura estimates it.
pub fn tokens(request: &ResolvedAiStreamRequest) -> u64 {
    let characters: usize = request
        .messages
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
            AiContentPart::Thought { .. } => 0,
            // Noura counts an image as a fixed size; these tests send none.
            AiContentPart::Image { .. } => 0,
        })
        .sum();
    let tools: usize = request
        .tools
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
    (characters as u64).div_ceil(4) + 4 * request.messages.len() as u64 + (tools as u64).div_ceil(4)
}

impl AiStreamer for Counting {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = local_core::Result<AiProviderEventStream>> + Send + '_>> {
        let lines: Vec<String> = request.messages.iter().map(message_line).collect();
        let summary = lines
            .last()
            .is_some_and(|line| line.starts_with(&format!("user: {SUMMARY_PROMPT}")));
        let mut seen = self.seen.lock().unwrap();
        let answered = seen.iter().filter(|seen| !seen.summary).count();
        seen.push(Seen {
            summary,
            tokens: tokens(&request),
            lines,
        });
        drop(seen);
        // Each call differs, as a run that repeats itself ends sooner.
        let mut arguments = self.arguments.clone();
        arguments["turn"] = answered.into();
        let (text, calls) = if summary {
            ("We read the pages so far.".to_owned(), Vec::new())
        } else if answered < self.asks {
            (
                String::new(),
                vec![AiToolCall {
                    call_id: format!("call_{}", CALLS.fetch_add(1, Ordering::SeqCst)),
                    name: self.tool.to_owned(),
                    arguments,
                }],
            )
        } else {
            ("Done.".to_owned(), Vec::new())
        };
        let mut events = Vec::new();
        if !text.is_empty() {
            events.push(Ok(AiProviderStreamEvent::TextDelta(text)));
        }
        events.push(Ok(AiProviderStreamEvent::Completed {
            usage: self.usage.map(|(read, written)| AiUsage {
                prompt_tokens: Some(read),
                completion_tokens: Some(written),
                total_tokens: Some(read + written),
            }),
            stop_reason: Some(AiStopReason::Completed { raw: "stop".into() }),
            tool_calls: calls,
        }));
        Box::pin(async move {
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}
