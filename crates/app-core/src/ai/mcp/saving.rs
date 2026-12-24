//! Adding, changing and checking MCP servers from Settings. Connecting can
//! take a while, so it happens off the window's thread.

use std::sync::{Arc, Weak};

use tokio::sync::Notify;

use super::{McpProblem, McpServerConfig, McpServerTool, McpState, McpTransport, setup::McpDraft};
use crate::{
    AppError,
    ai::{Ai, lock},
};

/// Where saving the server in the dialog stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpSaving {
    /// Noura connects to it.
    Testing,
    /// Noura waits for you to sign in to it in the browser.
    SigningIn,
    /// It doesn't work as typed, and Noura kept nothing.
    Failed(McpProblem),
    /// Noura couldn't store it. The sentence says what to do.
    NotKept(String),
    /// Noura keeps the server with this ID.
    Saved(String),
}

impl McpSaving {
    /// The save still runs.
    pub fn running(&self) -> bool {
        matches!(self, Self::Testing | Self::SigningIn)
    }
}

/// How to save the server in the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpSave {
    /// Connect to it first.
    Tested,
    /// Keep it without connecting.
    Untested,
    /// Sign in to it in the browser, then connect.
    SignIn,
}

/// A server as its row in Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerRow {
    pub id: String,
    pub name: String,
    /// The host of its address, or its program's name.
    pub place: String,
    pub local: bool,
    /// None until Noura tried it.
    pub state: Option<McpState>,
    /// How many tools it offers that are on, and how many it offers.
    pub tools: (usize, usize),
}

/// The save that runs, or how the last one ended.
#[derive(Default)]
pub(in crate::ai) struct Save {
    number: u64,
    now: Option<McpSaving>,
    cancel: Arc<Notify>,
}

fn invalid(message: String) -> AppError {
    AppError::new("mcp_config_invalid", message)
}

fn place(config: &McpServerConfig) -> String {
    match &config.transport {
        McpTransport::Stdio { command, .. } => std::path::Path::new(command)
            .file_name()
            .map_or_else(|| command.clone(), |name| name.to_string_lossy().into()),
        McpTransport::StreamableHttp { url, .. } => super::setup::checked_url(url)
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_default(),
    }
}

impl Ai {
    pub(crate) fn mcp_rows(&self) -> Vec<McpServerRow> {
        self.mcp
            .configs()
            .into_iter()
            .map(|config| {
                let tools = self.mcp.server_tools(&config.id);
                McpServerRow {
                    name: config.display_name().to_owned(),
                    place: place(&config),
                    local: matches!(config.transport, McpTransport::Stdio { .. }),
                    state: self.mcp.state(&config.id),
                    tools: (tools.iter().filter(|tool| tool.on).count(), tools.len()),
                    id: config.id,
                }
            })
            .collect()
    }

    pub(crate) fn mcp_draft(&self, id: &str) -> Option<McpDraft> {
        self.mcp.draft(id)
    }

    /// The names of the Orbs that list the ID a new server gets already, as
    /// one that came from another of your devices may.
    pub(crate) fn orbs_awaiting_mcp(&self, draft: &McpDraft) -> Vec<String> {
        let Some(built) = draft
            .id
            .is_none()
            .then(|| self.mcp.build(draft).ok())
            .flatten()
        else {
            return Vec::new();
        };
        let Ok(engine) = self.orb_engine() else {
            return Vec::new();
        };
        self.orbs()
            .unwrap_or_default()
            .into_iter()
            .filter(|orb| {
                crate::ai::orbs::read(&engine, &orb.id)
                    .is_ok_and(|orb| orb.connectors.contains(&built.config.id))
            })
            .map(|orb| orb.title)
            .collect()
    }

    pub(crate) fn mcp_server_tools(&self, id: &str) -> Vec<McpServerTool> {
        self.mcp.server_tools(id)
    }

    pub(crate) fn turn_mcp_server(&self, id: &str, on: bool) -> Result<(), AppError> {
        self.mcp.turn(id, on).map_err(invalid)?;
        self.changed();
        Ok(())
    }

    pub(crate) fn turn_mcp_tool(&self, id: &str, tool: &str, on: bool) -> Result<(), AppError> {
        self.mcp.turn_tool(id, tool, on).map_err(invalid)?;
        self.changed();
        Ok(())
    }

    /// Connect to each server that's on and that Noura hasn't tried since
    /// it started, or to `again`, to show whether it works.
    pub(crate) fn check_mcp_servers(&self, again: Option<&str>) {
        // The dialog shows which program a command starts.
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        super::programs::look_up({
            let ai = self.weak_self();
            move || told(&ai)
        });
        for id in self.mcp.untried(again) {
            let ai = self.weak_self();
            let mcp = self.mcp.clone();
            self.runtime.spawn(async move {
                mcp.check(&id).await;
                told(&ai);
            });
        }
    }

    /// Keep the server `draft` describes, as `how` says. An error says what
    /// to change in the dialog.
    pub(crate) fn save_mcp_draft(&self, draft: &McpDraft, how: McpSave) -> Result<(), AppError> {
        let mut built = self.mcp.build(draft).map_err(invalid)?;
        let (number, cancel) = {
            let mut save = lock(&self.mcp_save);
            if save.now.as_ref().is_some_and(McpSaving::running) {
                return Ok(());
            }
            save.number += 1;
            save.now = Some(if how == McpSave::SignIn {
                McpSaving::SigningIn
            } else {
                McpSaving::Testing
            });
            save.cancel = Arc::default();
            (save.number, save.cancel.clone())
        };
        let ai = self.weak_self();
        let mcp = self.mcp.clone();
        let runtime = self.runtime.handle().clone();
        let (system, lang) = (self.system.clone(), self.lang());
        let started = std::thread::Builder::new()
            .name("mcp-save".into())
            .spawn(move || {
                let tried = if how == McpSave::Untested {
                    None
                } else {
                    let try_it = async {
                        if how == McpSave::SignIn {
                            // The address may name you, so the log has only
                            // that the browser didn't open.
                            let open = |address: &str| {
                                let opened = system.open_url(address).is_ok();
                                if !opened {
                                    tracing::warn!("the browser didn't open for an MCP sign-in");
                                }
                                opened
                            };
                            mcp.sign_in(&mut built, lang, open).await?;
                        }
                        mcp.try_out(&mut built).await
                    };
                    let tried = runtime.block_on(async {
                        tokio::select! {
                            tried = try_it => Some(tried),
                            () = cancel.notified() => None,
                        }
                    });
                    match tried {
                        Some(tried) => Some(tried),
                        None => return,
                    }
                };
                let Some(ai) = ai.upgrade() else { return };
                // Held while the server is kept, so Cancel either stops
                // the save before it or finds the server kept.
                let mut save = lock(&ai.mcp_save);
                if save.number != number || !save.now.as_ref().is_some_and(McpSaving::running) {
                    return;
                }
                save.now = Some(match tried {
                    Some(Err(problem)) => McpSaving::Failed(problem),
                    tried => match mcp.keep(built, tried.and_then(Result::ok)) {
                        Ok(id) => McpSaving::Saved(id),
                        Err(words) => McpSaving::NotKept(words),
                    },
                });
                drop(save);
                ai.changed();
            });
        if let Err(error) = started {
            tracing::warn!(%error, "an MCP server's test didn't start");
            lock(&self.mcp_save).now = None;
            return Err(invalid(
                "Noura couldn't run the test. Try again.".to_owned(),
            ));
        }
        Ok(())
    }

    pub(crate) fn mcp_saving(&self) -> Option<McpSaving> {
        lock(&self.mcp_save).now.clone()
    }

    /// Stop the test that runs, or forget how the last one ended.
    pub(crate) fn end_mcp_saving(&self) {
        let mut save = lock(&self.mcp_save);
        save.now = None;
        save.cancel.notify_one();
    }
}

fn told(ai: &Weak<Ai>) {
    if let Some(ai) = ai.upgrade() {
        ai.changed();
    }
}
