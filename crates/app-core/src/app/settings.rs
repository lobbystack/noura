//! Settings: opening it, its sections and what each section does.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use super::{App, Change};
use crate::{
    AboutLink, LoginItem, Notice, NoticeKind, OpenAtLogin, Settings, SettingsGroup,
    SettingsSection, THIRD_PARTY_LICENSES,
    diagnostics::{self, WorkspaceHealth},
    settings::{
        AI_OF, DICTATION_PLUGIN, SPEECH_OF, ai_search_entry, is_web_link, plugin_settings_id,
        section_keywords, section_rank, section_showing, settings_section, shows_ai_settings,
        shows_speech_settings, speech_search_entry,
    },
};

/// The folder and file names in a path, split at both kinds of slash.
fn path_parts(path: &str) -> impl Iterator<Item = String> + '_ {
    path.split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
}

impl App {
    /// Open Settings on its first section, or leave it on the section it
    /// shows when it's open already.
    pub fn open_settings(&mut self) {
        if self.settings.is_none() {
            self.open_settings_at(settings_section::GENERAL);
        }
    }

    /// Open Settings on the section `id`, or on its first section when
    /// nothing registered `id`. When Settings is open already, it shows
    /// the section `id`.
    pub fn open_settings_at(&mut self, id: &str) {
        if self.settings.is_some() {
            self.select_settings_section(id);
            return;
        }
        let plugin = self.plugin_showing(id);
        let to_speech_models = shows_speech_settings(id);
        let id = self.resolved_section(id);
        let section = if self.has_settings_section(id) {
            id.to_owned()
        } else {
            settings_section::GENERAL.to_owned()
        };
        self.settings_notice_source = None;
        self.settings = Some(Settings {
            section,
            open_at_login: OpenAtLogin::read(self.login_item.as_ref()),
            notice: None,
            query: String::new(),
            plugin_details: plugin,
            to_speech_models,
        });
        self.follow_settings_section();
        if self.mcp_test != crate::McpTest::Testing {
            self.mcp_test = crate::McpTest::NotRun;
        }
        self.listeners.emit(Change::Settings);
    }

    /// Whether the page should scroll to the speech models now. It asks
    /// once, after you opened Settings to them.
    pub fn take_to_speech_models(&mut self) -> bool {
        self.settings
            .as_mut()
            .is_some_and(|settings| std::mem::take(&mut settings.to_speech_models))
    }

    /// Settings, while it is open.
    pub fn settings(&self) -> Option<&Settings> {
        self.settings.as_ref()
    }

    pub fn close_settings(&mut self) {
        self.stop_recording_shortcut();
        self.settings_notice_source = None;
        if self.settings.take().is_some() {
            self.close_ignored_files();
            self.listeners.emit(Change::Settings);
        }
    }

    /// Search settings for `query`: the section list keeps only the
    /// sections whose title or keywords hold it.
    pub fn set_settings_query(&mut self, query: &str) {
        if let Some(settings) = &mut self.settings
            && settings.query != query
        {
            query.clone_into(&mut settings.query);
            self.listeners.emit(Change::Settings);
        }
    }

    /// The plugin whose page in Plugins holds the AI settings: Orbs while
    /// it's installed, else Chat, else the first installed plugin that uses
    /// the AI providers, such as Transcription. None when no installed plugin
    /// uses them. A plugin that uses them opens its own page when it asks for
    /// the AI settings.
    pub fn ai_settings_plugin(&self) -> Option<String> {
        let rows = self.plugins();
        let installed = || rows.iter().filter(|row| row.installed);
        installed()
            .find(|row| row.id == crate::ORBS_PLUGIN)
            .or_else(|| installed().find(|row| row.id == crate::CHAT_PLUGIN))
            .or_else(|| installed().find(|row| row.uses_ai()))
            .map(|row| row.id.clone())
    }

    /// The plugin whose page in Plugins holds the Speech settings: Dictation
    /// while it's on, or else the first plugin that's on and uses speech,
    /// such as Transcription. With none on, the page is the one that turns
    /// Dictation, or the first installed speech plugin, on.
    pub fn speech_settings_plugin(&self) -> Option<String> {
        let rows = self.plugins();
        let installed = || rows.iter().filter(|row| row.installed);
        let on = || installed().filter(|row| row.enabled);
        on().find(|row| row.id == DICTATION_PLUGIN)
            .or_else(|| on().find(|row| row.uses_speech()))
            .or_else(|| installed().find(|row| row.id == DICTATION_PLUGIN))
            .or_else(|| installed().find(|row| row.uses_speech()))
            .map(|row| row.id.clone())
    }

    /// The plugin page Plugins opens on for the section `id`: AI settings
    /// open [`Self::ai_settings_plugin`], Speech settings open
    /// [`Self::speech_settings_plugin`], and a plugin's own settings page
    /// opens that plugin.
    fn plugin_showing(&self, id: &str) -> Option<String> {
        if shows_ai_settings(id) {
            // The plugin that asked, when its page holds them.
            let asked = id.strip_prefix(AI_OF).and_then(|asked| {
                self.plugins()
                    .into_iter()
                    .find(|row| row.id == asked && row.installed && row.uses_ai())
            });
            asked
                .map(|row| row.id)
                .or_else(|| self.ai_settings_plugin())
        } else if shows_speech_settings(id) {
            // The plugin that asked, when its page holds them.
            let asked = id.strip_prefix(SPEECH_OF).and_then(|asked| {
                self.plugins()
                    .into_iter()
                    .find(|row| row.id == asked && row.enabled && row.uses_speech())
            });
            asked
                .map(|row| row.id)
                .or_else(|| self.speech_settings_plugin())
        } else if let Some(plugin_id) = plugin_settings_id(id) {
            self.plugins()
                .into_iter()
                .find(|row| row.id == plugin_id && row.installed)
                .map(|row| row.id)
        } else {
            None
        }
    }

    /// Resolve a section ID to the active Settings section. AI and plugin
    /// settings open Plugins; Speech opens Plugins
    /// when a speech plugin is installed, or the standalone Speech view
    /// otherwise.
    fn resolved_section<'a>(&self, id: &'a str) -> &'a str {
        if shows_speech_settings(id) {
            if self.speech_settings_plugin().is_some() {
                settings_section::PLUGINS
            } else {
                settings_section::SPEECH
            }
        } else {
            section_showing(id)
        }
    }

    fn has_settings_section(&self, id: &str) -> bool {
        id == settings_section::SPEECH || self.settings_section(id).is_some()
    }

    /// Show the details of the plugin `id` in Plugins, in place of the
    /// list, or the list again with `None`.
    pub fn show_plugin_details(&mut self, id: Option<&str>) {
        if let Some(settings) = &mut self.settings
            && settings.plugin_details.as_deref() != id
        {
            settings.plugin_details = id.map(str::to_owned);
            self.listeners.emit(Change::Settings);
        }
    }

    /// Open the page the shown section draws, and close the one it no
    /// longer shows: Workspace reads the ignored-files list when it shows.
    fn follow_settings_section(&mut self) {
        let showing = self
            .settings
            .as_ref()
            .is_some_and(|settings| settings.section == settings_section::WORKSPACE);
        if showing && self.ignored_files.is_none() {
            self.open_ignored_files();
        } else if !showing {
            self.close_ignored_files();
        }
    }

    /// Show the section `id` in the open Settings.
    /// AI, Speech (when a speech plugin is installed), and plugin settings
    /// open that plugin's page inside Plugins.
    pub fn select_settings_section(&mut self, id: &str) {
        let plugin = self.plugin_showing(id);
        let to_speech_models = shows_speech_settings(id);
        let id = self.resolved_section(id);
        if !self.has_settings_section(id) {
            return;
        }
        if self
            .settings
            .as_ref()
            .is_some_and(|settings| settings.section != id || settings.plugin_details != plugin)
        {
            self.stop_recording_shortcut();
        }
        if let Some(settings) = &mut self.settings
            && (settings.section != id || settings.plugin_details != plugin)
        {
            if settings.section != id {
                settings.notice = None;
                self.settings_notice_source = None;
            }
            settings.section = id.to_owned();
            settings.plugin_details = plugin;
            self.follow_settings_section();
            self.listeners.emit(Change::Settings);
        }
        if let Some(settings) = &mut self.settings
            && settings.to_speech_models != to_speech_models
        {
            settings.to_speech_models = to_speech_models;
            self.listeners.emit(Change::Settings);
        }
    }

    /// Add a section to Settings, after the sections already in `group`.
    /// Registering a section again renames it or moves it to `group`.
    pub fn register_settings_section(&mut self, id: &str, title: &str, group: SettingsGroup) {
        match self
            .settings_sections
            .iter_mut()
            .find(|section| section.id == id)
        {
            Some(section) => {
                title.clone_into(&mut section.title);
                section.group = group;
            }
            None => {
                let section = SettingsSection {
                    id: id.to_owned(),
                    title: title.to_owned(),
                    group,
                    keywords: section_keywords(id).to_owned(),
                };
                // A known section goes before the first known section
                // that follows it; any other goes last.
                let index = section_rank(id)
                    .and_then(|rank| {
                        self.settings_sections.iter().position(|known| {
                            section_rank(&known.id).is_some_and(|known| known > rank)
                        })
                    })
                    .unwrap_or(self.settings_sections.len());
                self.settings_sections.insert(index, section);
            }
        }
        self.listeners.emit(Change::Settings);
    }

    /// The sections Search settings shows for what it holds, by group:
    /// every section while it is empty. While it holds something, AI, Speech,
    /// and enabled plugin settings pages show as search results under
    /// Workspace and open inside Plugins.
    pub fn matching_settings_sections(&self) -> Vec<(SettingsGroup, Vec<&SettingsSection>)> {
        let query = self
            .settings
            .as_ref()
            .map(|settings| settings.query.as_str())
            .unwrap_or_default();
        if query.trim().is_empty() {
            return self.settings_sections();
        }
        let mut extras: Vec<&SettingsSection> = Vec::new();
        if self.ai_settings_plugin().is_some() {
            let ai = ai_search_entry();
            if ai.matches(query) {
                extras.push(ai);
            }
        }
        if self.speech_settings_plugin().is_some() {
            let speech = speech_search_entry();
            if speech.matches(query) {
                extras.push(speech);
            }
        }
        for section in &self.plugin_settings_sections {
            if section.matches(query) {
                extras.push(section);
            }
        }
        SettingsGroup::ALL
            .into_iter()
            .map(|group| {
                let mut sections = self
                    .settings_sections
                    .iter()
                    .filter(|section| section.group == group && section.matches(query))
                    .collect::<Vec<_>>();
                let group_extras: Vec<&SettingsSection> = extras
                    .iter()
                    .copied()
                    .filter(|section| section.group == group)
                    .collect();
                if !group_extras.is_empty() {
                    let at = sections
                        .iter()
                        .position(|section| section.id == settings_section::PLUGINS)
                        .map_or(sections.len(), |index| index + 1);
                    for (offset, extra) in group_extras.into_iter().enumerate() {
                        sections.insert(at + offset, extra);
                    }
                }
                (group, sections)
            })
            .filter(|(_, sections)| !sections.is_empty())
            .collect()
    }

    /// Settings' sections by group, in the order Settings lists them.
    /// Groups without a section are left out.
    pub fn settings_sections(&self) -> Vec<(SettingsGroup, Vec<&SettingsSection>)> {
        SettingsGroup::ALL
            .into_iter()
            .map(|group| {
                let sections = self
                    .settings_sections
                    .iter()
                    .filter(|section| section.group == group)
                    .collect::<Vec<_>>();
                (group, sections)
            })
            .filter(|(_, sections)| !sections.is_empty())
            .collect()
    }

    /// Use `item` for Open at login. Until a client calls this, the
    /// switch is off limits.
    pub fn set_login_item(&mut self, item: Arc<dyn LoginItem>) {
        self.login_item = item;
    }

    /// Add Noura to the apps that open at login, or remove it. When the
    /// system refuses, the switch stays as it was and says why.
    pub fn set_open_at_login(&mut self, enabled: bool) {
        if let Some(settings) = &mut self.settings {
            settings
                .open_at_login
                .set(self.login_item.as_ref(), enabled);
            self.listeners.emit(Change::Settings);
        }
    }

    /// Put a diagnostics report on the clipboard: the app version, the
    /// system, the open workspace's indexed file count and problem counts
    /// by kind, and the last 200 lines of the local diagnostic log with
    /// paths, file and folder names, and quoted text replaced.
    pub fn copy_diagnostics(&mut self) {
        let mut names: Vec<String> = Vec::new();
        for recent in &self.recents {
            names.push(recent.name.clone());
            names.extend(path_parts(&recent.path));
        }
        let health = self.workspace.as_ref().map(|workspace| {
            names.push(workspace.name());
            names.extend(path_parts(workspace.root()));
            let state = workspace.engine().state();
            let mut problems = BTreeMap::new();
            for problem in state.diagnostics {
                names.extend(
                    problem
                        .relative_path
                        .as_deref()
                        .map(path_parts)
                        .into_iter()
                        .flatten(),
                );
                *problems.entry(problem.code).or_insert(0) += 1;
            }
            WorkspaceHealth {
                indexed_files: state.indexed_files,
                problems,
            }
        });
        if let Some(tree) = &self.tree {
            names.extend(tree.names().map(str::to_owned));
        }
        let report = diagnostics::report(&self.log_folder, health.as_ref(), names);
        self.system.copy_text(&report);
        self.settings_notice(
            "Diagnostics copied",
            "Noura left out file names, paths and quoted text.",
            NoticeKind::Done,
        );
    }

    /// Open the web page at `url`, such as one of the About section's
    /// links, in the default browser. Only `http` and `https` links go.
    pub fn open_link(&mut self, url: &str) {
        if !is_web_link(url) {
            tracing::warn!("a link that isn't a web page was not opened");
            self.settings_notice(
                "Couldn't open the link",
                "Noura only opens links to web pages.",
                NoticeKind::Problem,
            );
            return;
        }
        if let Err(error) = self.system.open_url(url) {
            tracing::warn!(%error, "the browser didn't open");
            self.settings_notice(
                "Couldn't open the link",
                "Noura couldn't open your web browser.",
                NoticeKind::Problem,
            );
        }
    }

    /// Use the third-party license list at `path`, which this copy's
    /// package ships, for About's Third-party licenses link.
    pub fn set_third_party_licenses(&mut self, path: PathBuf) {
        self.third_party_licenses = Some(path);
    }

    /// Open one of About's links. Third-party licenses opens the list the
    /// package ships when there is one, Report a problem opens a new message
    /// in the mail app, and every other link goes to the browser through
    /// [`App::open_link`].
    pub fn open_about_link(&mut self, link: &AboutLink) {
        if let Some(address) = link.email() {
            if let Err(error) = self.system.open_url(link.url) {
                tracing::warn!(%error, "the mail app didn't open");
                self.settings_notice(
                    "Couldn't open your mail app",
                    &format!("Write to {address} instead."),
                    NoticeKind::Problem,
                );
            }
            return;
        }
        let bundled = (*link == THIRD_PARTY_LICENSES)
            .then(|| self.third_party_licenses.clone())
            .flatten();
        let Some(path) = bundled else {
            self.open_link(link.url);
            return;
        };
        if let Err(error) = self.system.open_file(&path) {
            tracing::warn!(%error, "the third-party license list didn't open");
            self.settings_notice(
                "Couldn't open the license list",
                "Couldn't open the third-party licenses.",
                NoticeKind::Problem,
            );
        }
    }

    /// Show what an action in Settings did, in Settings when it is open
    /// and as the window's notice otherwise.
    pub(super) fn settings_notice(&mut self, title: &str, message: &str, kind: NoticeKind) {
        let mut notice = Notice {
            title: title.to_owned(),
            message: message.to_owned(),
            remove_recent: None,
            create_note: None,
            settings_page: None,
            kind,
            stays: false,
        };
        let lang = self.lang();
        match &mut self.settings {
            Some(settings) => {
                self.settings_notice_source = Some((title.to_owned(), message.to_owned()));
                notice.translate(lang);
                settings.notice = Some(notice);
                self.listeners.emit(Change::Settings);
            }
            None => {
                self.put_notice(notice);
            }
        }
    }

    fn settings_section(&self, id: &str) -> Option<&SettingsSection> {
        self.settings_sections
            .iter()
            .find(|section| section.id == id)
    }
}
