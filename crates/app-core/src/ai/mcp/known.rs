//! The tools each MCP server offers, and the definition of each one that
//! you accepted. A server can change what a tool says it does at any time,
//! so a tool whose definition isn't the accepted one counts as new.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use parking_lot::Mutex;
use rmcp::model::Tool;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::McpTransport;

/// Relative to `app_data`, beside the servers.
const TOOLS_FILE: &str = "ai/mcp-tools.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct KnownTool {
    pub(super) name: String,
    #[serde(default)]
    pub(super) description: String,
    /// The server says that it only reads.
    #[serde(default)]
    pub(super) read_only: bool,
    /// The hash of its definition as the server last gave it.
    pub(super) definition: String,
    /// The hash of the definition you accepted, or none for a tool the
    /// server added since.
    #[serde(default)]
    pub(super) accepted: Option<String>,
}

impl KnownTool {
    pub(super) fn is_accepted(&self) -> bool {
        self.accepted.as_deref() == Some(self.definition.as_str())
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    servers: BTreeMap<String, Vec<KnownTool>>,
    /// The servers you removed, by ID, with what each one was. Another
    /// server never takes the ID, or an Orb that could use the old one
    /// could use the new one too.
    #[serde(default)]
    removed: BTreeMap<String, String>,
}

pub(super) struct Known {
    path: PathBuf,
    file: Mutex<File>,
}

impl Known {
    pub(super) fn open(app_data: &Path) -> Self {
        let path = app_data.join(TOOLS_FILE);
        let file = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            file: Mutex::new(file),
        }
    }

    fn save(&self, file: &File) {
        // Losing the file only makes the tools ask again.
        if super::write_json_file(&self.path, file).is_err() {
            tracing::warn!("couldn't save ai/mcp-tools.json");
        }
    }

    pub(super) fn tools(&self, server: &str) -> Vec<KnownTool> {
        self.file
            .lock()
            .servers
            .get(server)
            .cloned()
            .unwrap_or_default()
    }

    /// Note the tools `server` offers now. The first ones Noura hears of
    /// are those you accept with the server itself.
    pub(super) fn seen(&self, server: &str, tools: &[Tool]) {
        let mut file = self.file.lock();
        let before = file.servers.get(server);
        let now: Vec<KnownTool> = tools
            .iter()
            .map(|tool| {
                let definition = definition(tool);
                let accepted = match before {
                    None => Some(definition.clone()),
                    Some(before) => before
                        .iter()
                        .find(|known| known.name == tool.name)
                        .and_then(|known| known.accepted.clone()),
                };
                KnownTool {
                    name: tool.name.to_string(),
                    description: super::first_line(
                        tool.description.as_deref().unwrap_or_default(),
                        160,
                    ),
                    read_only: reads_only(tool),
                    definition,
                    accepted,
                }
            })
            .collect();
        if before == Some(&now) {
            return;
        }
        file.servers.insert(server.to_owned(), now);
        self.save(&file);
    }

    /// You allowed a call of `tool` as `definition` has it.
    pub(super) fn accept(&self, server: &str, tool: &str, definition: &str) {
        let mut file = self.file.lock();
        let Some(known) = file
            .servers
            .get_mut(server)
            .and_then(|tools| tools.iter_mut().find(|known| known.name == tool))
        else {
            return;
        };
        known.accepted = Some(definition.to_owned());
        self.save(&file);
    }

    /// `server` starts somewhere else now, so its tools are new to you.
    pub(super) fn forget(&self, server: &str) {
        let mut file = self.file.lock();
        if file.servers.remove(server).is_some() {
            self.save(&file);
        }
    }

    pub(super) fn removed(&self, server: &str, transport: &McpTransport) {
        let mut file = self.file.lock();
        file.servers.remove(server);
        file.removed.insert(server.to_owned(), identity(transport));
        self.save(&file);
    }

    /// Whether a server you removed had the ID `server`, unless
    /// `transport` is the same one coming back.
    pub(super) fn was_another(&self, server: &str, transport: &McpTransport) -> bool {
        self.file
            .lock()
            .removed
            .get(server)
            .is_some_and(|was| *was != identity(transport))
    }
}

fn identity(transport: &McpTransport) -> String {
    let value = match transport {
        McpTransport::Stdio { command, args, .. } => serde_json::json!([command, args]),
        McpTransport::StreamableHttp { url, .. } => serde_json::json!(url),
    };
    blake3::hash(value.to_string().as_bytes())
        .to_hex()
        .to_string()
}

pub(super) fn reads_only(tool: &Tool) -> bool {
    tool.annotations.as_ref().is_some_and(|hints| {
        hints.read_only_hint == Some(true) && hints.destructive_hint != Some(true)
    })
}

/// The hash of everything about `tool` that the AI or you go by.
pub(super) fn definition(tool: &Tool) -> String {
    let value = serde_json::json!({
        "name": tool.name,
        "title": tool.title,
        "description": tool.description,
        "input": *tool.input_schema,
        "annotations": tool.annotations,
    });
    blake3::hash(sorted(&value).as_bytes()).to_hex().to_string()
}

/// `value` as JSON with every object's keys in order, so a server that
/// lists them in another order changes nothing.
fn sorted(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let fields: Vec<String> = keys
                .into_iter()
                .map(|key| format!("{}:{}", Value::from(key.as_str()), sorted(&map[key])))
                .collect();
            format!("{{{}}}", fields.join(","))
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(sorted).collect();
            format!("[{}]", items.join(","))
        }
        other => other.to_string(),
    }
}
