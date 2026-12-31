//! The tools Tasks offers AI assistants, through MCP and in Noura's chats:
//! `list`, `create`, `update` and `complete`. Each takes the JSON input of
//! the command with its name, which [`crate::commands`] documents, and
//! answers as the command does. Noura checks each call's arguments against
//! the tool's schema before the plugin sees them, and a write the workspace
//! format refuses, such as a due date that isn't a date, or one that
//! carries a revision the task's file no longer holds, changes nothing and
//! answers with the command's refusal.

use plugin_sdk::{Tool, ToolEffect};

use crate::commands;

/// The task fields a tool sets, with the values each takes. `null` clears
/// a field on update.
const PROPERTIES: &str = r#"{
  "type": "object",
  "properties": {
    "status": {"title": "Status", "enum": ["todo", "in-progress", "done", "cancelled", null]},
    "priority": {"title": "Priority", "enum": ["low", "medium", "high", "urgent", null]},
    "assignee": {"title": "Assignee", "type": ["string", "null"], "description": "The name of the person who does the task."},
    "project": {"title": "Project", "type": ["string", "null"], "description": "A link to a project, such as [[Garden]], or the project's stable ID."},
    "source": {"title": "From", "type": ["string", "null"], "description": "A link to the object the task came from, such as [[Team sync]], or its stable ID."},
    "due": {"title": "Due", "type": ["string", "null"], "description": "A day as YYYY-MM-DD, or an RFC 3339 time with its offset."},
    "repeat": {"title": "Repeat", "type": ["string", "null"], "description": "An RFC 5545 recurrence rule, such as FREQ=WEEKLY;BYDAY=MO. The task needs a due date, which is the first date."},
    "repeat_from": {"title": "Repeat from", "enum": ["due", "completion", null], "description": "completion counts from the day the task is done instead of from its due date."},
    "kanban_order": {"type": ["string", "null"]}
  },
  "additionalProperties": false
}"#;

/// The tools, each with its schema.
pub(crate) fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "list".into(),
            description: "List tasks, each with its stable ID, title, path, revision and \
                          properties, but not its body. Filter by status, project or assignee."
                .into(),
            input_schema: r#"{
  "type": "object",
  "properties": {
    "status": {"enum": ["todo", "in-progress", "done", "cancelled"]},
    "project": {"type": "string", "description": "A link to a project, such as [[Garden]], or the project's stable ID."},
    "assignee": {"type": "string", "description": "A person's name. Case doesn't matter."}
  },
  "additionalProperties": false
}"#
            .into(),
            effect: Some(ToolEffect::Read),
        idempotency: None,
        },
        Tool {
            name: "create".into(),
            description: "Create a task with a title, and optionally a body and task fields. \
                          Its file goes in the Tasks folder, named after the title. Answers \
                          with the task's stable ID and revision."
                .into(),
            input_schema: format!(
                r#"{{
  "type": "object",
  "properties": {{
    "title": {{"title": "Title", "type": "string", "minLength": 1}},
    "body": {{"title": "Notes", "type": "string"}},
    "properties": {PROPERTIES}
  }},
  "required": ["title"],
  "additionalProperties": false
}}"#
            ),
            effect: Some(ToolEffect::Change),
        idempotency: None,
        },
        Tool {
            name: "update".into(),
            description: "Change a task's fields or body, by its stable ID. Pass the revision \
                          you read: a task that changed since stays as it is. A null field \
                          clears it."
                .into(),
            input_schema: format!(
                r#"{{
  "type": "object",
  "properties": {{
    "id": {{"type": "string"}},
    "expected_revision": {{"type": "string"}},
    "body": {{"title": "Notes", "type": "string"}},
    "properties": {PROPERTIES}
  }},
  "required": ["id", "expected_revision"],
  "additionalProperties": false
}}"#
            ),
            effect: Some(ToolEffect::Change),
        idempotency: None,
        },
        Tool {
            name: "complete".into(),
            description: "Mark a task done, by its stable ID. A repeating task moves to its \
                          next due date and stays open. Pass the revision you read: a task \
                          that changed since stays as it is."
                .into(),
            input_schema: r#"{
  "type": "object",
  "properties": {
    "id": {"type": "string"},
    "expected_revision": {"type": "string"}
  },
  "required": ["id", "expected_revision"],
  "additionalProperties": false
}"#
            .into(),
            effect: Some(ToolEffect::Change),
        idempotency: None,
        },
    ]
}

/// Run the tool `name` with `arguments`, which matched its schema.
pub(crate) fn call(name: &str, arguments: &str) -> Result<String, String> {
    match name {
        "list" | "create" | "update" | "complete" => commands::run(name, arguments),
        _ => Err(format!("Tasks has no tool {name}.")),
    }
}
