//! Workspace tools: the tools that plugins on in the workspace register,
//! as the model sees them, the question Noura asks before a call that may
//! change the workspace runs, and what a call's result says.

use plugin_host::AiToolDefinition;

use crate::{AppError, PluginTool};

/// Between a plugin's ID and its tool's name in the name the model sees.
/// Plugin IDs hold no underscore, so the first one ends the plugin's ID.
const SEPARATOR: &str = "__";

/// The longest tool name providers take.
const MAX_NAME: usize = 64;

/// The plugins running in the open workspace and the tools they register.
/// The session gives the AI service one, so a run reaches tools without
/// holding the plugins service.
pub(crate) trait ToolBox: Send + Sync {
    /// The tools of the plugins running in the open workspace.
    fn tools(&self) -> Vec<PluginTool>;

    /// The name of the plugin `id`, as its manifest gives it.
    fn plugin_name(&self, id: &str) -> Option<String>;

    /// Run the tool `name` of the plugin `plugin` with `arguments`, which
    /// must match its schema, and wait for its answer.
    fn call(&self, plugin: &str, name: &str, arguments: &str) -> Result<String, AppError>;
}

/// The approval sheet (ADR 0009): Noura asks before a call whose class
/// asks under its Orb's approval mode. The kernel writes every word, from
/// the tool and the call's arguments, never from the model's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiToolPrompt {
    /// The run that asked, its chat, and the model's ID for the call.
    pub run: String,
    pub chat: String,
    pub call: String,
    /// The action, such as "Reach example.com" or "Create a task".
    pub title: String,
    /// The Orb that asked, and the run's chat.
    pub orb: String,
    pub run_title: String,
    /// The tool, as its plugin names it. Its description is written for
    /// the model, so the prompt leaves it out.
    pub tool: String,
    pub plugin_id: String,
    pub plugin_name: String,
    /// The call's arguments, one field each in its schema's order, when
    /// the tool's schema names every field the call holds.
    pub fields: Vec<(String, String)>,
    /// The call's input, as indented JSON.
    pub input: String,
    /// The scopes you may allow it for, Once first.
    pub scopes: Vec<crate::approvals::ApprovalScope>,
    /// When it asked.
    pub since: jiff::Timestamp,
    /// The call as an approval record names it.
    pub asked: crate::approvals::Asked,
}

/// The fields of `arguments`, a JSON object, in the order the JSON Schema
/// `schema` lists its properties, each value as text, or none when the
/// schema doesn't name every one of them.
pub(super) fn fields(arguments: &str, schema: &str) -> Vec<(String, String)> {
    let Ok(serde_json::Value::Object(values)) = serde_json::from_str(arguments) else {
        return Vec::new();
    };
    let Ok(schema) = serde_json::from_str::<serde_json::Value>(schema) else {
        return Vec::new();
    };
    let Some(properties) = schema.get("properties").and_then(|value| value.as_object()) else {
        return Vec::new();
    };
    if values.is_empty() || values.keys().any(|key| !properties.contains_key(key)) {
        return Vec::new();
    }
    properties
        .keys()
        .filter_map(|key| {
            let value = values.get(key)?;
            let text = match value {
                serde_json::Value::String(text) => text.clone(),
                other => serde_json::to_string_pretty(other).unwrap_or_default(),
            };
            Some((key.clone(), text))
        })
        .collect()
}

/// The name the model sees for the tool `tool` of the plugin `plugin`,
/// or none when it would be longer than providers take.
fn qualified(plugin: &str, tool: &str) -> Option<String> {
    let name = format!("{plugin}{SEPARATOR}{tool}");
    (name.len() <= MAX_NAME).then_some(name)
}

/// The plugin and the tool a name the model sees stands for.
pub(super) fn split(name: &str) -> Option<(&str, &str)> {
    let (plugin, tool) = name.split_once(SEPARATOR)?;
    (plugin_host::valid_plugin_id(plugin) && !tool.is_empty()).then_some((plugin, tool))
}

/// The tools of `tools`, as the model sees them.
pub(super) fn definitions(tools: &[PluginTool]) -> Vec<AiToolDefinition> {
    tools
        .iter()
        .filter_map(|tool| {
            let name = qualified(&tool.plugin_id, &tool.name);
            if name.is_none() {
                tracing::warn!("a plugin tool whose name is too long for providers was left out");
            }
            Some(AiToolDefinition {
                name: name?,
                description: tool.description.clone(),
                input_schema: tool.input_schema.clone(),
            })
        })
        .collect()
}

/// The registered tool that the name `name` the model sees stands for.
pub(super) fn find<'a>(name: &str, tools: &'a [PluginTool]) -> Option<&'a PluginTool> {
    let (plugin, tool) = split(name)?;
    tools
        .iter()
        .find(|known| known.plugin_id == plugin && known.name == tool)
}

/// The plugins whose tools `tools` names.
pub(super) fn plugins_of(tools: &[AiToolDefinition]) -> Vec<String> {
    let mut plugins: Vec<String> = tools
        .iter()
        .filter_map(|tool| split(&tool.name))
        .map(|(plugin, _)| plugin.to_owned())
        .collect();
    plugins.sort();
    plugins.dedup();
    plugins
}

/// `arguments`, a JSON object as the model sent it, indented for the
/// prompt.
pub(super) fn indented(arguments: &str) -> String {
    serde_json::from_str::<serde_json::Value>(arguments)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| arguments.to_owned())
}

/// How a tool call ended, as its result and its tool-call message say.
pub(super) enum Settled {
    /// The tool ran and answered with this.
    Answered(String),
    /// You denied the call, closed the prompt, stopped the chat or opened
    /// another workspace.
    Denied,
    /// The tool, or Noura, failed before or while it ran.
    Failed { code: &'static str, message: String },
    /// The tool refused the call, with what the model needs to try again,
    /// such as a file's current revision.
    Refused {
        code: String,
        message: String,
        details: serde_json::Value,
    },
    /// The plugin the run relied on was turned off.
    Disabled,
    /// A quit stopped the call, and Noura can't tell whether it ran, so it
    /// doesn't run it again.
    Interrupted,
    /// The call ran before a quit, as its key in the run record says, and
    /// its answer was lost.
    Finished,
    /// The run reached one of its budgets before the call started, so it
    /// didn't run.
    Held,
}

/// The error code a tool call records when it couldn't run.
pub(super) const PLUGIN_DISABLED: &str = "plugin-disabled";
pub(super) const TOOL_FAILED: &str = "tool-failed";
pub(super) const TOOL_NOT_FOUND: &str = "tool-not-found";
pub(super) const INTERRUPTED: &str = "orb_interrupted";
pub(super) const RUN_LIMIT: &str = "run_limit";

impl Settled {
    /// The result's content, as JSON text for the model.
    pub(super) fn content(&self) -> String {
        let value = match self {
            Self::Answered(answer) => serde_json::from_str::<serde_json::Value>(answer)
                .unwrap_or_else(|_| serde_json::Value::String(answer.clone())),
            Self::Denied => serde_json::json!({ "denied": true }),
            Self::Failed { code, message } => {
                serde_json::json!({ "error": { "code": code, "message": message } })
            }
            Self::Refused {
                code,
                message,
                details,
            } => {
                let mut error = serde_json::json!({ "code": code, "message": message });
                if let (Some(error), Some(details)) = (error.as_object_mut(), details.as_object()) {
                    for (key, value) in details {
                        error.insert(key.clone(), value.clone());
                    }
                }
                serde_json::json!({ "error": error })
            }
            Self::Disabled => serde_json::json!({
                "error": {
                    "code": PLUGIN_DISABLED,
                    "message": "The plugin that offers this tool was turned off.",
                }
            }),
            Self::Interrupted => serde_json::json!({
                "error": {
                    "code": INTERRUPTED,
                    "message": "Noura stopped before this call finished and won't run it again.",
                }
            }),
            Self::Held => serde_json::json!({
                "error": {
                    "code": RUN_LIMIT,
                    "message": "The run reached its limit before this call ran. Call it again if you still need it.",
                }
            }),
            Self::Finished => serde_json::json!({
                "done": true,
                "note": "This call finished before Noura stopped, and its answer was lost.",
            }),
        };
        value.to_string()
    }

    /// The status and error code of the call's tool-call message.
    pub(super) fn status(&self) -> (local_core::ChatMessageStatus, Option<String>) {
        use local_core::ChatMessageStatus;
        match self {
            Self::Answered(_) | Self::Denied | Self::Finished | Self::Held => {
                (ChatMessageStatus::Completed, None)
            }
            Self::Interrupted => (ChatMessageStatus::Interrupted, Some(INTERRUPTED.to_owned())),
            Self::Failed { code, .. } => (ChatMessageStatus::Failed, Some((*code).to_owned())),
            Self::Refused { code, .. } => (ChatMessageStatus::Failed, Some(code.clone())),
            Self::Disabled => (
                ChatMessageStatus::Interrupted,
                Some(PLUGIN_DISABLED.to_owned()),
            ),
        }
    }

    /// How a call whose tool ran, or failed to, ended.
    pub(super) fn of(outcome: Result<String, AppError>) -> Self {
        match outcome {
            Ok(answer) => Self::Answered(answer),
            Err(error) => Self::Failed {
                code: if error.code == "plugin_tool_unknown" {
                    TOOL_NOT_FOUND
                } else {
                    TOOL_FAILED
                },
                message: error.message,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(plugin: &str, name: &str) -> PluginTool {
        PluginTool {
            plugin_id: plugin.to_owned(),
            name: name.to_owned(),
            description: "Does it.".to_owned(),
            input_schema: "{}".to_owned(),
            read_only: false,
            effect: None,
        }
    }

    #[test]
    fn the_model_sees_each_tool_under_its_plugin() {
        let tools = [tool("tasks", "create"), tool("tasks", "do_it")];
        let names: Vec<String> = definitions(&tools)
            .into_iter()
            .map(|tool| tool.name)
            .collect();
        assert_eq!(names, ["tasks__create", "tasks__do_it"]);
        assert_eq!(find("tasks__do_it", &tools), Some(&tools[1]));
        assert_eq!(find("tasks__gone", &tools), None);
        assert_eq!(find("echo", &tools), None);
        assert_eq!(split("Tasks__create"), None);
    }

    #[test]
    fn a_name_too_long_for_providers_is_left_out() {
        let tools = [tool("tasks", &"a".repeat(60))];
        assert!(definitions(&tools).is_empty());
    }

    #[test]
    fn each_ending_says_what_happened_to_the_model() {
        assert_eq!(
            Settled::Answered("{\"id\":\"task_1\"}".into()).content(),
            "{\"id\":\"task_1\"}"
        );
        assert_eq!(Settled::Answered("done".into()).content(), "\"done\"");
        assert_eq!(Settled::Denied.content(), "{\"denied\":true}");
        assert_eq!(
            Settled::Failed {
                code: TOOL_FAILED,
                message: "No.".into()
            }
            .content(),
            "{\"error\":{\"code\":\"tool-failed\",\"message\":\"No.\"}}"
        );
    }
}
