//! Settings' AI tools section: the MCP configuration for the open
//! workspace, its Copy button and Test connection.

use std::{
    path::PathBuf,
    sync::{Arc, mpsc::TryRecvError},
};

use super::{App, Change};
use crate::{
    NoticeKind, SettingsGroup,
    mcp_setup::{self, MCP_TEST_WAIT, McpProbe, McpServer, McpSetup, McpTest},
    settings::settings_section,
};

impl App {
    /// Offer AI tools outside Noura the MCP server that `program`, the
    /// installed `noura` binary, serves in its `mcp` mode, and test it
    /// through `probe`. This adds the AI tools section to Settings. When
    /// this copy of Noura can't name a program that keeps working after
    /// it quits, `program` says why in words, and the section shows that
    /// instead of a configuration.
    pub fn set_mcp_server(&mut self, program: Result<PathBuf, String>, probe: Arc<dyn McpProbe>) {
        self.mcp = Some(McpServer { program, probe });
        self.register_settings_section(
            settings_section::AI_TOOLS,
            "External tools",
            SettingsGroup::Workspace,
        );
    }

    /// What the AI tools section shows: the configuration for the open
    /// workspace and where Test connection stands. `None` until a client
    /// offers the MCP server, and while no workspace is open.
    pub fn mcp_setup(&self) -> Option<McpSetup> {
        let server = self.mcp.as_ref()?;
        let workspace = self.workspace.as_ref()?;
        let configuration = match &server.program {
            Ok(program) => mcp_setup::configuration(program, workspace.root()),
            Err(problem) => Err(problem.clone()),
        };
        Some(McpSetup {
            configuration,
            test: self.mcp_test.clone(),
        })
    }

    /// Put the configuration on the clipboard, and say so in Settings.
    pub fn copy_mcp_configuration(&mut self) {
        let Some(McpSetup {
            configuration: Ok(configuration),
            ..
        }) = self.mcp_setup()
        else {
            return;
        };
        self.system.copy_text(&configuration);
        self.settings_notice(
            "Configuration copied",
            "Paste it into your AI tool's MCP settings, then restart it.",
            NoticeKind::Done,
        );
    }

    /// Start the configured command as an AI tool would, off the window's
    /// thread, and wait up to [`MCP_TEST_WAIT`] for its answer, which
    /// [`App::poll`] takes. A test that runs already keeps running.
    pub fn test_mcp_connection(&mut self) {
        if self.mcp_test == McpTest::Testing {
            return;
        }
        let (Some(server), Some(workspace)) = (self.mcp.clone(), self.workspace.clone()) else {
            return;
        };
        let Ok(program) = server.program.clone() else {
            return;
        };
        let (sender, answer) = std::sync::mpsc::channel();
        let listeners = self.listeners.clone();
        let arguments = mcp_setup::arguments(workspace.root());
        let started = std::thread::Builder::new()
            .name("mcp-test".into())
            .spawn(move || {
                let result = server.probe.test(&program, &arguments, MCP_TEST_WAIT);
                let _ = sender.send(result);
                listeners.emit(Change::Settings);
            });
        self.mcp_test = match started {
            Ok(_) => {
                self.mcp_answer = Some(answer);
                McpTest::Testing
            }
            Err(error) => {
                tracing::warn!(%error, "the connection test didn't start");
                McpTest::Failed("Noura couldn't run the test. Try again.".to_owned())
            }
        };
        self.listeners.emit(Change::Settings);
    }

    /// Take Test connection's answer once it arrived.
    pub(super) fn poll_mcp_test(&mut self) -> bool {
        let Some(answer) = &self.mcp_answer else {
            return false;
        };
        let result = match answer.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Err("The test stopped before it finished. Try again.".to_owned())
            }
        };
        self.mcp_answer = None;
        self.mcp_test = match result {
            Ok(server) => McpTest::Works(server),
            Err(reason) => McpTest::Failed(reason),
        };
        self.listeners.emit(Change::Settings);
        true
    }

    /// Device-local Code Mode MCP server definitions (no secret values).
    pub fn mcp_servers(&self) -> Vec<crate::McpServerConfig> {
        self.session.ai.mcp_servers()
    }

    /// Save or update a device-local MCP server definition.
    pub fn save_mcp_server(&self, config: crate::McpServerConfig) -> Result<(), crate::AppError> {
        self.session.ai.save_mcp_server(config)
    }

    /// Remove a device-local MCP server and its keychain secrets.
    pub fn remove_mcp_server(&self, id: &str) -> Result<(), crate::AppError> {
        self.session.ai.remove_mcp_server(id)
    }

    /// Store a secret value for an MCP server's declared key in the OS keychain.
    pub fn set_mcp_secret(
        &self,
        server_id: &str,
        key: &str,
        value: &str,
    ) -> Result<(), crate::AppError> {
        self.session.ai.set_mcp_secret(server_id, key, value)
    }

    /// Delete a secret value for an MCP server key from the OS keychain.
    pub fn delete_mcp_secret(&self, server_id: &str, key: &str) -> Result<(), crate::AppError> {
        self.session.ai.delete_mcp_secret(server_id, key)
    }

    /// Which declared secret keys of `server_id` have values in the keychain.
    pub fn mcp_secrets_configured(
        &self,
        server_id: &str,
    ) -> Result<Vec<(String, bool)>, crate::AppError> {
        self.session.ai.mcp_secrets_configured(server_id)
    }

    /// The MCP servers that Chat and Orbs can use, as Settings lists them.
    pub fn mcp_server_rows(&self) -> Vec<crate::McpServerRow> {
        self.session.ai.mcp_rows()
    }

    /// Connect to the servers that Noura hasn't tried since it started, to
    /// show whether each one works, and to `again` in any case.
    pub fn check_mcp_servers(&self, again: Option<&str>) {
        self.session.ai.check_mcp_servers(again);
    }

    /// The server `id` as the dialog edits it, without its keys' values.
    pub fn mcp_draft(&self, id: &str) -> Option<crate::McpDraft> {
        self.session.ai.mcp_draft(id)
    }

    /// The names of the Orbs that can use the new server `draft` describes
    /// as soon as you add it, because their files list its ID already.
    pub fn orbs_awaiting_mcp(&self, draft: &crate::McpDraft) -> Vec<String> {
        self.session.ai.orbs_awaiting_mcp(draft)
    }

    /// Connect to the server `draft` describes, and keep it when it works,
    /// or without connecting when `anyway`. [`App::mcp_saving`] says how it
    /// goes; an error says what to change in the dialog.
    pub fn save_mcp_draft(
        &self,
        draft: &crate::McpDraft,
        anyway: bool,
    ) -> Result<(), crate::AppError> {
        self.session.ai.save_mcp_draft(draft, anyway)
    }

    /// Where the last [`App::save_mcp_draft`] stands.
    pub fn mcp_saving(&self) -> Option<crate::McpSaving> {
        self.session.ai.mcp_saving()
    }

    /// Stop the save that runs, or forget how the last one ended.
    pub fn end_mcp_saving(&self) {
        self.session.ai.end_mcp_saving();
    }

    /// Turn an MCP server on or off. Off, its program stops at once.
    pub fn turn_mcp_server(&self, id: &str, on: bool) -> Result<(), crate::AppError> {
        self.session.ai.turn_mcp_server(id, on)
    }

    /// The tools the MCP server `id` offered when Noura last reached it.
    pub fn mcp_server_tools(&self, id: &str) -> Vec<crate::McpServerTool> {
        self.session.ai.mcp_server_tools(id)
    }

    /// Turn one tool of the MCP server `id` on or off.
    pub fn turn_mcp_tool(&self, id: &str, tool: &str, on: bool) -> Result<(), crate::AppError> {
        self.session.ai.turn_mcp_tool(id, tool, on)
    }
}
