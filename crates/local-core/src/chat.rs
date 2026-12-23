use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{CoreError, ErrorCategory, Result, WorkspaceObject, markdown, valid_object_id};

/// The property that is `true` while a message of yours waits: no run gave
/// it to the model yet.
const PENDING: &str = "pending";

/// The property that says when a run gave the model a message of yours that
/// waited: its place in the chat from then on.
const GIVEN: &str = "given";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ChatRetention {
    Ephemeral,
    Permanent,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ChatMessageKind {
    User,
    Assistant,
    ToolCall,
    ToolResult,
    ContextSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ChatMessageStatus {
    InProgress,
    Completed,
    Interrupted,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub id: String,
    pub title: String,
    /// The Orb whose thread the chat is, or none for a plain chat, which
    /// belongs to the default Orb. A chat file without `orb_id` reads as
    /// none, so chats from before Orbs need no change.
    pub orb_id: Option<String>,
    pub retention: ChatRetention,
    pub retention_days: Option<u32>,
    pub relative_path: String,
    pub revision: String,
    pub created: String,
    pub updated: String,
    pub properties: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub chat_id: String,
    pub run_id: String,
    pub kind: ChatMessageKind,
    pub status: ChatMessageStatus,
    pub content_type: String,
    pub content: String,
    pub relative_path: String,
    pub revision: String,
    pub created: String,
    pub updated: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub tool_call_id: Option<String>,
    pub tool_name: Option<String>,
    pub error_code: Option<String>,
    pub summarizes_through_message_id: Option<String>,
    /// The write lease epoch that wrote the message, when a run wrote it.
    pub epoch: Option<u64>,
    /// The file's other properties, with [`PENDING`] and [`GIVEN`] of a
    /// message of yours sent while a run worked.
    pub properties: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatRead {
    pub chat: Chat,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateChatInput {
    pub title: String,
    pub retention: Option<ChatRetention>,
    pub retention_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeChatRetentionInput {
    pub chat_id: String,
    pub retention: ChatRetention,
    pub retention_days: Option<u32>,
    pub expected_chat_revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameChatInput {
    pub chat_id: String,
    pub title: String,
    pub expected_chat_revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppendChatUserMessageInput {
    pub chat_id: String,
    pub run_id: String,
    pub content: String,
    pub epoch: Option<u64>,
    pub expected_chat_revision: String,
}

/// A run that gives the model a message of yours that waited.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GiveChatMessageInput {
    pub chat_id: String,
    pub message_id: String,
    /// The run that takes it.
    pub run_id: String,
    pub epoch: Option<u64>,
    pub expected_chat_revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeginChatAssistantInput {
    pub chat_id: String,
    pub run_id: String,
    pub provider_id: String,
    pub model_id: String,
    pub epoch: Option<u64>,
    pub expected_chat_revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishChatAssistantInput {
    pub chat_id: String,
    pub message_id: String,
    pub content: String,
    pub status: ChatMessageStatus,
    pub error_code: Option<String>,
    pub expected_chat_revision: String,
    pub expected_message_revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeginChatToolCallInput {
    pub chat_id: String,
    pub run_id: String,
    pub tool_call_id: String,
    pub tool_name: String,
    pub content: String,
    pub epoch: Option<u64>,
    pub expected_chat_revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishChatToolCallInput {
    pub chat_id: String,
    pub message_id: String,
    pub content: String,
    pub status: ChatMessageStatus,
    pub error_code: Option<String>,
    pub expected_chat_revision: String,
    pub expected_message_revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppendChatToolResultInput {
    pub chat_id: String,
    pub run_id: String,
    pub tool_call_id: String,
    pub tool_name: String,
    pub content: String,
    pub epoch: Option<u64>,
    pub expected_chat_revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppendChatContextSummaryInput {
    pub chat_id: String,
    pub run_id: String,
    pub summarizes_through_message_id: String,
    pub content: String,
    pub epoch: Option<u64>,
    pub expected_chat_revision: String,
}

impl Chat {
    pub(crate) fn workspace_object(&self) -> WorkspaceObject {
        let mut properties = self.properties.clone();
        properties.insert("title".into(), self.title.clone().into());
        if let Some(orb_id) = &self.orb_id {
            properties.insert("orb_id".into(), orb_id.clone().into());
        }
        properties.insert("retention".into(), enum_json(&self.retention));
        properties.insert(
            "retention_days".into(),
            self.retention_days
                .map_or(serde_json::Value::Null, Into::into),
        );
        WorkspaceObject {
            id: self.id.clone(),
            object_type: "chat".into(),
            title: self.title.clone(),
            body: String::new(),
            relative_path: self.relative_path.clone(),
            revision: self.revision.clone(),
            created: Some(self.created.clone()),
            updated: Some(self.updated.clone()),
            properties,
        }
    }
}

impl ChatMessage {
    /// Where the message stands in its chat, to sort by: when a run gave it
    /// to the model, or when it was written. A message that waits comes
    /// after every other.
    pub fn place(&self) -> (bool, Option<jiff::Timestamp>, &str) {
        let time = self.given().unwrap_or(&self.created);
        (self.pending(), time.parse().ok(), &self.id)
    }

    /// Whether it's a message of yours that no run gave the model yet.
    pub fn pending(&self) -> bool {
        self.properties.get(PENDING) == Some(&serde_json::Value::Bool(true))
    }

    /// When a run gave the model this message of yours, which waited, in
    /// RFC 3339.
    pub fn given(&self) -> Option<&str> {
        self.properties.get(GIVEN)?.as_str()
    }

    /// Make it wait for a run to give it to the model.
    pub(crate) fn wait(&mut self) {
        self.properties.remove(GIVEN);
        self.properties.insert(PENDING.into(), true.into());
    }

    /// A run gave it to the model at `time`.
    pub(crate) fn give(&mut self, time: String) {
        self.properties.remove(PENDING);
        self.properties.insert(GIVEN.into(), time.into());
    }

    pub(crate) fn workspace_object(&self) -> WorkspaceObject {
        let mut properties = self.properties.clone();
        properties.insert("chat_id".into(), self.chat_id.clone().into());
        properties.insert("run_id".into(), self.run_id.clone().into());
        properties.insert("kind".into(), enum_json(&self.kind));
        properties.insert("status".into(), enum_json(&self.status));
        properties.insert("content_type".into(), self.content_type.clone().into());
        insert_optional(&mut properties, "provider_id", &self.provider_id);
        insert_optional(&mut properties, "model_id", &self.model_id);
        insert_optional(&mut properties, "tool_call_id", &self.tool_call_id);
        insert_optional(&mut properties, "tool_name", &self.tool_name);
        insert_optional(&mut properties, "error_code", &self.error_code);
        insert_optional(
            &mut properties,
            "summarizes_through_message_id",
            &self.summarizes_through_message_id,
        );
        properties.insert(
            "epoch".into(),
            self.epoch.map_or(serde_json::Value::Null, Into::into),
        );
        WorkspaceObject {
            id: self.id.clone(),
            object_type: "chat-message".into(),
            title: String::new(),
            body: self.content.clone(),
            relative_path: self.relative_path.clone(),
            revision: self.revision.clone(),
            created: Some(self.created.clone()),
            updated: Some(self.updated.clone()),
            properties,
        }
    }
}

pub(crate) fn parse_chat(relative_path: &str, bytes: &[u8]) -> Result<Chat> {
    let (mut properties, content) = frontmatter(bytes, "chat_parse")?;
    if !content.is_empty() {
        return Err(invalid("Chat Markdown must not have a body", "chat_parse"));
    }
    let id = take_required_string(&mut properties, "id", "chat_parse")?;
    let object_type = take_required_string(&mut properties, "type", "chat_parse")?;
    if !valid_object_id(&id, "chat") || object_type != "chat" {
        return Err(invalid(
            "The chat stable ID or type is invalid",
            "chat_parse",
        ));
    }
    let title = take_required_string(&mut properties, "title", "chat_parse")?;
    let orb_id = take_optional_string(&mut properties, "orb_id", "chat_parse")?;
    if orb_id
        .as_deref()
        .is_some_and(|orb_id| !valid_object_id(orb_id, "orb"))
    {
        return Err(invalid("orb_id must be an Orb's stable ID", "chat_parse"));
    }
    let retention: ChatRetention = take_enum(&mut properties, "retention", "chat_parse")?;
    let retention_days = take_optional_u32(&mut properties, "retention_days", "chat_parse")?;
    validate_retention(retention, retention_days, "chat_parse")?;
    let created = take_timestamp(&mut properties, "created", "chat_parse")?;
    let updated = take_timestamp(&mut properties, "updated", "chat_parse")?;
    Ok(Chat {
        id,
        title,
        orb_id,
        retention,
        retention_days,
        relative_path: relative_path.into(),
        revision: markdown::revision(bytes),
        created,
        updated,
        properties,
    })
}

pub(crate) fn parse_chat_message(relative_path: &str, bytes: &[u8]) -> Result<ChatMessage> {
    let (mut properties, content) = frontmatter(bytes, "chat_message_parse")?;
    let id = take_required_string(&mut properties, "id", "chat_message_parse")?;
    let object_type = take_required_string(&mut properties, "type", "chat_message_parse")?;
    if !valid_object_id(&id, "chat-message") || object_type != "chat-message" {
        return Err(invalid(
            "The chat message stable ID or type is invalid",
            "chat_message_parse",
        ));
    }
    let chat_id = take_required_string(&mut properties, "chat_id", "chat_message_parse")?;
    if !valid_object_id(&chat_id, "chat") {
        return Err(invalid(
            "Chat messages require a stable chat_id",
            "chat_message_parse",
        ));
    }
    let message = ChatMessage {
        id,
        chat_id,
        run_id: take_required_string(&mut properties, "run_id", "chat_message_parse")?,
        kind: take_enum(&mut properties, "kind", "chat_message_parse")?,
        status: take_enum(&mut properties, "status", "chat_message_parse")?,
        content_type: take_required_string(&mut properties, "content_type", "chat_message_parse")?,
        content,
        relative_path: relative_path.into(),
        revision: markdown::revision(bytes),
        created: take_timestamp(&mut properties, "created", "chat_message_parse")?,
        updated: take_timestamp(&mut properties, "updated", "chat_message_parse")?,
        provider_id: take_optional_string(&mut properties, "provider_id", "chat_message_parse")?,
        model_id: take_optional_string(&mut properties, "model_id", "chat_message_parse")?,
        tool_call_id: take_optional_string(&mut properties, "tool_call_id", "chat_message_parse")?,
        tool_name: take_optional_string(&mut properties, "tool_name", "chat_message_parse")?,
        error_code: take_optional_string(&mut properties, "error_code", "chat_message_parse")?,
        summarizes_through_message_id: take_optional_string(
            &mut properties,
            "summarizes_through_message_id",
            "chat_message_parse",
        )?,
        epoch: take_optional_epoch(&mut properties, "epoch", "chat_message_parse")?,
        properties,
    };
    validate_message_shape(&message, "chat_message_parse")?;
    Ok(message)
}

/// Whether a link in the chat message `bytes` hold may follow a file that
/// moved: the message is Markdown, not a tool's JSON, and no run still
/// writes it.
pub(crate) fn takes_new_links(relative_path: &str, bytes: &[u8]) -> bool {
    parse_chat_message(relative_path, bytes).is_ok_and(|message| {
        message.content_type == "text/markdown" && message.status != ChatMessageStatus::InProgress
    })
}

pub(crate) fn serialize_chat(chat: &Chat) -> Result<Vec<u8>> {
    let mut fields = chat.properties.clone();
    fields.insert("id".into(), chat.id.clone().into());
    fields.insert("type".into(), "chat".into());
    fields.insert("title".into(), chat.title.clone().into());
    // A plain chat has no `orb_id` line, so its bytes stay as they were
    // before Orbs.
    let orb_id = match &chat.orb_id {
        Some(orb_id) => {
            fields.insert("orb_id".into(), orb_id.clone().into());
            &["orb_id"][..]
        }
        None => {
            fields.remove("orb_id");
            &[][..]
        }
    };
    fields.insert("retention".into(), enum_json(&chat.retention));
    fields.insert(
        "retention_days".into(),
        chat.retention_days
            .map_or(serde_json::Value::Null, Into::into),
    );
    fields.insert("created".into(), chat.created.clone().into());
    fields.insert("updated".into(), chat.updated.clone().into());
    let known: Vec<&str> = ["id", "type", "title"]
        .into_iter()
        .chain(orb_id.iter().copied())
        .chain(["retention", "retention_days", "created", "updated"])
        .collect();
    serialize_frontmatter(fields, &known, String::new())
}

pub(crate) fn serialize_chat_message(message: &ChatMessage) -> Result<Vec<u8>> {
    let mut fields = message.properties.clone();
    fields.insert("id".into(), message.id.clone().into());
    fields.insert("type".into(), "chat-message".into());
    fields.insert("chat_id".into(), message.chat_id.clone().into());
    fields.insert("run_id".into(), message.run_id.clone().into());
    fields.insert("kind".into(), enum_json(&message.kind));
    fields.insert("status".into(), enum_json(&message.status));
    fields.insert("content_type".into(), message.content_type.clone().into());
    insert_optional(&mut fields, "provider_id", &message.provider_id);
    insert_optional(&mut fields, "model_id", &message.model_id);
    insert_optional(&mut fields, "tool_call_id", &message.tool_call_id);
    insert_optional(&mut fields, "tool_name", &message.tool_name);
    insert_optional(&mut fields, "error_code", &message.error_code);
    insert_optional(
        &mut fields,
        "summarizes_through_message_id",
        &message.summarizes_through_message_id,
    );
    fields.insert(
        "epoch".into(),
        message.epoch.map_or(serde_json::Value::Null, Into::into),
    );
    fields.insert("created".into(), message.created.clone().into());
    fields.insert("updated".into(), message.updated.clone().into());
    let content = if matches!(
        &message.kind,
        ChatMessageKind::ToolCall | ChatMessageKind::ToolResult
    ) {
        canonical_json(&message.content, "chat_serialize")?
    } else {
        message.content.clone()
    };
    serialize_frontmatter(
        fields,
        &[
            "id",
            "type",
            "chat_id",
            "run_id",
            "kind",
            "status",
            "content_type",
            "provider_id",
            "model_id",
            "tool_call_id",
            "tool_name",
            "error_code",
            "summarizes_through_message_id",
            "epoch",
            "created",
            "updated",
        ],
        content,
    )
}

pub(crate) fn validate_message_shape(message: &ChatMessage, operation: &str) -> Result<()> {
    if message.run_id.trim().is_empty() || message.run_id.chars().any(char::is_control) {
        return Err(invalid(
            "run_id must be a non-empty single-line string",
            operation,
        ));
    }
    let waits = |value: Option<&serde_json::Value>| match value {
        None | Some(serde_json::Value::Null) => Ok(false),
        Some(serde_json::Value::Bool(waits)) => Ok(*waits),
        Some(_) => Err(invalid("pending must be true or false", operation)),
    };
    let pending = waits(message.properties.get(PENDING))?;
    let given = match message.properties.get(GIVEN) {
        None | Some(serde_json::Value::Null) => false,
        Some(value) => {
            value
                .as_str()
                .and_then(|value| value.parse::<jiff::Timestamp>().ok())
                .ok_or_else(|| invalid("given must be an RFC 3339 timestamp", operation))?;
            true
        }
    };
    if (pending || given)
        && (message.kind != ChatMessageKind::User
            || message.status != ChatMessageStatus::Completed
            || (pending && given))
    {
        return Err(invalid(
            "Only a completed user message may be pending or given, and not both",
            operation,
        ));
    }
    let tool = matches!(
        message.kind,
        ChatMessageKind::ToolCall | ChatMessageKind::ToolResult
    );
    if tool {
        if message.content_type != "application/json"
            || message.tool_call_id.is_none()
            || message.tool_name.is_none()
        {
            return Err(invalid(
                "Tool messages require application/json, tool_call_id, and tool_name",
                operation,
            ));
        }
        canonical_json(&message.content, operation)?;
    } else if message.content_type != "text/markdown" {
        return Err(invalid(
            "Non-tool messages require text/markdown",
            operation,
        ));
    }
    let assistant = message.kind == ChatMessageKind::Assistant;
    if assistant != (message.provider_id.is_some() && message.model_id.is_some()) {
        return Err(invalid(
            "Assistant messages require provider_id and model_id",
            operation,
        ));
    }
    if !assistant && (message.provider_id.is_some() || message.model_id.is_some()) {
        return Err(invalid(
            "Only assistant messages may include provider_id or model_id",
            operation,
        ));
    }
    if !tool && (message.tool_call_id.is_some() || message.tool_name.is_some()) {
        return Err(invalid(
            "Only tool messages may include tool metadata",
            operation,
        ));
    }
    let error_code_is_valid = match message.status {
        ChatMessageStatus::Failed => message.error_code.is_some(),
        ChatMessageStatus::Interrupted => true,
        ChatMessageStatus::InProgress
        | ChatMessageStatus::Completed
        | ChatMessageStatus::Cancelled => message.error_code.is_none(),
    };
    if !error_code_is_valid {
        return Err(invalid(
            "Failed messages require error_code; interrupted messages may include it; other statuses omit it",
            operation,
        ));
    }
    if let Some(id) = &message.summarizes_through_message_id {
        if message.kind != ChatMessageKind::ContextSummary || !valid_object_id(id, "chat-message") {
            return Err(invalid(
                "Only context summaries may reference summarizes_through_message_id",
                operation,
            ));
        }
    } else if message.kind == ChatMessageKind::ContextSummary {
        return Err(invalid(
            "Context summaries require summarizes_through_message_id",
            operation,
        ));
    }
    if message
        .error_code
        .as_ref()
        .is_some_and(|value| !valid_error_code(value))
    {
        return Err(invalid(
            "error_code must use ASCII letters, digits, dots, hyphens, or underscores",
            operation,
        ));
    }
    for value in [
        &message.provider_id,
        &message.model_id,
        &message.tool_call_id,
        &message.tool_name,
    ] {
        if value
            .as_ref()
            .is_some_and(|value| value.is_empty() || value.chars().any(char::is_control))
        {
            return Err(invalid(
                "Optional message metadata must be non-empty and single-line",
                operation,
            ));
        }
    }
    Ok(())
}

fn valid_error_code(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

pub(crate) fn canonical_json(content: &str, operation: &str) -> Result<String> {
    let value = serde_json::from_str::<serde_json::Value>(content)
        .map_err(|_| invalid("Tool message content must be valid JSON", operation))?;
    serde_json::to_string(&value)
        .map_err(|_| invalid("Tool message content could not be serialized", operation))
}

pub(crate) fn validate_retention(
    retention: ChatRetention,
    days: Option<u32>,
    operation: &str,
) -> Result<()> {
    match (retention, days) {
        (ChatRetention::Ephemeral, Some(30)) | (ChatRetention::Permanent, None) => Ok(()),
        (ChatRetention::Ephemeral, _) => Err(invalid(
            "Ephemeral chats require retention_days: 30",
            operation,
        )),
        (ChatRetention::Permanent, _) => Err(invalid(
            "Permanent chats require retention_days: null",
            operation,
        )),
    }
}

/// The frontmatter and the content of a chat file, read through the
/// workspace format's envelope, so a chat reads as the index reads it.
fn frontmatter(
    bytes: &[u8],
    operation: &str,
) -> Result<(BTreeMap<String, serde_json::Value>, String)> {
    let object = match markdown::parse_markdown("chat.md", bytes) {
        markdown::ParsedMarkdown::Managed(object) => object,
        markdown::ParsedMarkdown::Unmanaged {
            frontmatter: None, ..
        } => {
            return Err(invalid(
                "Chat Markdown requires YAML frontmatter",
                operation,
            ));
        }
        markdown::ParsedMarkdown::Unmanaged { .. } => {
            return Err(invalid("id is required", operation));
        }
        markdown::ParsedMarkdown::Malformed { .. } => {
            return Err(invalid("Chat frontmatter is invalid", operation));
        }
    };
    let mut properties = object.properties;
    properties.insert("id".into(), object.id.into());
    properties.insert("type".into(), object.object_type.into());
    for (key, value) in [("created", object.created), ("updated", object.updated)] {
        if let Some(value) = value {
            properties.insert(key.into(), value.into());
        }
    }
    let content = object.body;
    Ok((
        properties,
        content
            .strip_prefix('\n')
            .unwrap_or(&content)
            .trim_end_matches('\n')
            .to_owned(),
    ))
}

/// A chat file: its frontmatter, `known` keys first in that order and the
/// other keys after them by key, then the content after a blank line.
fn serialize_frontmatter(
    mut fields: BTreeMap<String, serde_json::Value>,
    known: &[&str],
    content: String,
) -> Result<Vec<u8>> {
    let mut entries: Vec<(&str, serde_json::Value)> = known
        .iter()
        .map(|key| (*key, fields.remove(*key).unwrap_or(serde_json::Value::Null)))
        .collect();
    entries.extend(
        fields
            .iter()
            .map(|(key, value)| (key.as_str(), value.clone())),
    );
    let mut output = workspace_format::frontmatter_block(&entries)
        .map_err(|_| invalid("Chat frontmatter could not be serialized", "chat_serialize"))?;
    if !content.is_empty() {
        output.push('\n');
        output.push_str(content.trim_end());
        output.push('\n');
    }
    Ok(output.into_bytes())
}

fn take_required_string(
    fields: &mut BTreeMap<String, serde_json::Value>,
    key: &str,
    operation: &str,
) -> Result<String> {
    take_optional_string(fields, key, operation)?
        .ok_or_else(|| invalid(&format!("{key} is required"), operation))
}
fn take_optional_string(
    fields: &mut BTreeMap<String, serde_json::Value>,
    key: &str,
    operation: &str,
) -> Result<Option<String>> {
    match fields.remove(key) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(value)) if !value.is_empty() => Ok(Some(value)),
        _ => Err(invalid(
            &format!("{key} must be a non-empty string or null"),
            operation,
        )),
    }
}
fn take_optional_u32(
    fields: &mut BTreeMap<String, serde_json::Value>,
    key: &str,
    operation: &str,
) -> Result<Option<u32>> {
    match fields.remove(key) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value).map(Some).map_err(|_| {
            invalid(
                &format!("{key} must be an unsigned integer or null"),
                operation,
            )
        }),
    }
}
fn take_optional_epoch(
    fields: &mut BTreeMap<String, serde_json::Value>,
    key: &str,
    operation: &str,
) -> Result<Option<u64>> {
    match fields.remove(key) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(value) => value.as_u64().map(Some).ok_or_else(|| {
            invalid(
                &format!("{key} must be an unsigned integer or null"),
                operation,
            )
        }),
    }
}
fn take_timestamp(
    fields: &mut BTreeMap<String, serde_json::Value>,
    key: &str,
    operation: &str,
) -> Result<String> {
    let value = take_required_string(fields, key, operation)?;
    value
        .parse::<jiff::Timestamp>()
        .map_err(|_| invalid(&format!("{key} must be an RFC 3339 timestamp"), operation))?;
    Ok(value)
}
fn take_enum<T: for<'de> Deserialize<'de>>(
    fields: &mut BTreeMap<String, serde_json::Value>,
    key: &str,
    operation: &str,
) -> Result<T> {
    fields
        .remove(key)
        .ok_or_else(|| invalid(&format!("{key} is required"), operation))
        .and_then(|value| {
            serde_json::from_value(value)
                .map_err(|_| invalid(&format!("{key} is invalid"), operation))
        })
}
fn enum_json<T: Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or(serde_json::Value::Null)
}
fn insert_optional(
    fields: &mut BTreeMap<String, serde_json::Value>,
    key: &str,
    value: &Option<String>,
) {
    fields.insert(
        key.into(),
        value.clone().map_or(serde_json::Value::Null, Into::into),
    );
}
fn invalid(message: &str, operation: &str) -> CoreError {
    CoreError::new(
        "invalid_chat_markdown",
        ErrorCategory::Parse,
        message,
        operation,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Fixture {
        name: String,
        valid: bool,
        value: serde_json::Value,
    }

    #[derive(Deserialize)]
    struct Fixtures {
        chat: Vec<Fixture>,
        chat_message: Vec<Fixture>,
    }

    #[test]
    fn tool_messages_round_trip_json_and_unknown_properties() {
        let message = ChatMessage {
            id: "chat-message_01j00000000000000000000000".into(),
            chat_id: "chat_01j00000000000000000000000".into(),
            run_id: "run_1".into(),
            kind: ChatMessageKind::ToolCall,
            status: ChatMessageStatus::InProgress,
            content_type: "application/json".into(),
            content: "{\"query\":\"release\"}".into(),
            relative_path: "messages/2026-09-02/chat-message_01j00000000000000000000000.md".into(),
            revision: String::new(),
            created: "2026-09-02T12:00:00Z".into(),
            updated: "2026-09-02T12:00:00Z".into(),
            provider_id: None,
            model_id: None,
            tool_call_id: Some("call_1".into()),
            tool_name: Some("workspace.search".into()),
            error_code: None,
            summarizes_through_message_id: None,
            epoch: None,
            properties: BTreeMap::from([("future_field".into(), serde_json::json!(true))]),
        };
        let bytes = serialize_chat_message(&message).unwrap();
        let parsed = parse_chat_message(&message.relative_path, &bytes).unwrap();
        assert_eq!(parsed.properties["future_field"], true);
        assert_eq!(serialize_chat_message(&parsed).unwrap(), bytes);
    }

    #[test]
    fn a_message_that_waits_comes_last_until_a_run_gives_it() {
        let message = |id: &str, created: &str| {
            let yaml = format!(
                "---\nid: chat-message_{id}\ntype: chat-message\n\
                 chat_id: chat_01j00000000000000000000000\nrun_id: run_1\nkind: user\n\
                 status: completed\ncontent_type: text/markdown\ncreated: {created}\n\
                 updated: {created}\n---\n\nHello\n"
            );
            parse_chat_message("messages/m.md", yaml.as_bytes()).unwrap()
        };
        let mut waits = message("01j00000000000000000000001", "2026-09-02T12:01:00Z");
        let later = message("01j00000000000000000000002", "2026-09-02T12:02:00Z");
        let last = message("01j00000000000000000000003", "2026-09-02T12:04:00Z");
        let plain = serialize_chat_message(&waits).unwrap();
        assert!(!String::from_utf8(plain).unwrap().contains("pending"));

        waits.wait();
        assert!(waits.place() > last.place());
        let bytes = serialize_chat_message(&waits).unwrap();
        let mut read = parse_chat_message("messages/m.md", &bytes).unwrap();
        assert!(read.pending());

        read.give("2026-09-02T12:03:00Z".into());
        let bytes = serialize_chat_message(&read).unwrap();
        let read = parse_chat_message("messages/m.md", &bytes).unwrap();
        assert!(!read.pending());
        assert_eq!(read.given(), Some("2026-09-02T12:03:00Z"));
        assert!(later.place() < read.place() && read.place() < last.place());
    }

    #[test]
    fn a_title_ending_in_a_line_separator_reads_back_as_written() {
        for ending in ['\u{2028}', '\u{2029}'] {
            let chat = Chat {
                id: "chat_01j00000000000000000000000".into(),
                title: format!("Plans{ending}"),
                orb_id: None,
                retention: ChatRetention::Permanent,
                retention_days: None,
                relative_path: "chats/plans--000000/chat.md".into(),
                revision: String::new(),
                created: "2026-09-02T12:00:00Z".into(),
                updated: "2026-09-02T12:00:00Z".into(),
                properties: BTreeMap::new(),
            };
            let bytes = serialize_chat(&chat).unwrap();
            let parsed = parse_chat(&chat.relative_path, &bytes).unwrap();
            assert_eq!(parsed.title, chat.title);
        }
    }

    #[test]
    fn a_block_scalar_written_last_reads_as_the_index_reads_it() {
        let bytes = b"---\nid: chat-message_01j00000000000000000000000\ntype: chat-message\nchat_id: chat_01j00000000000000000000000\nrun_id: run_1\nkind: user\nstatus: completed\ncontent_type: text/markdown\ncreated: 2026-09-02T12:00:00Z\nupdated: 2026-09-02T12:00:00Z\nnote: |\n  first line\n---\n\nHello\n";
        let message = parse_chat_message("messages/m.md", bytes).unwrap();
        assert_eq!(message.properties["note"], "first line\n");
        assert_eq!(message.content, "Hello");
        let markdown::ParsedMarkdown::Managed(indexed) = markdown::parse_markdown("m.md", bytes)
        else {
            panic!("the message is a managed object");
        };
        assert_eq!(indexed.properties["note"], message.properties["note"]);
    }

    #[test]
    fn malformed_tool_json_and_invalid_retention_are_rejected() {
        let message = ChatMessage {
            id: "chat-message_01j00000000000000000000000".into(),
            chat_id: "chat_01j00000000000000000000000".into(),
            run_id: "run_1".into(),
            kind: ChatMessageKind::ToolResult,
            status: ChatMessageStatus::Completed,
            content_type: "application/json".into(),
            content: "not json".into(),
            relative_path: String::new(),
            revision: String::new(),
            created: "2026-09-02T12:00:00Z".into(),
            updated: "2026-09-02T12:00:00Z".into(),
            provider_id: None,
            model_id: None,
            tool_call_id: Some("call_1".into()),
            tool_name: Some("workspace.search".into()),
            error_code: None,
            summarizes_through_message_id: None,
            epoch: None,
            properties: BTreeMap::new(),
        };
        assert!(validate_message_shape(&message, "chat_test").is_err());
        assert!(validate_retention(ChatRetention::Ephemeral, Some(7), "chat_test").is_err());
    }

    #[test]
    fn rust_chat_validation_matches_shared_conformance_fixtures() {
        let fixtures: Fixtures = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/workspace-format/fixtures/conformance-v1.json"
        )))
        .unwrap();

        for fixture in fixtures.chat {
            let yaml = serde_yaml_ng::to_string(&fixture.value).unwrap();
            let bytes = format!("---\n{yaml}---\n");
            assert_eq!(
                parse_chat("chats/test--000000/chat.md", bytes.as_bytes()).is_ok(),
                fixture.valid,
                "chat fixture: {}",
                fixture.name,
            );
        }

        for fixture in fixtures.chat_message {
            let yaml = serde_yaml_ng::to_string(&fixture.value).unwrap();
            let body = match fixture
                .value
                .get("kind")
                .and_then(serde_json::Value::as_str)
            {
                Some("tool-call" | "tool-result") => "{\"value\":true}\n",
                _ => "",
            };
            let bytes = format!("---\n{yaml}---\n{body}");
            assert_eq!(
                parse_chat_message(
                    "chats/test--000000/messages/2026-09-02/chat-message_01j00000000000000000000000.md",
                    bytes.as_bytes(),
                )
                .is_ok(),
                fixture.valid,
                "chat message fixture: {}",
                fixture.name,
            );
        }
    }
}
