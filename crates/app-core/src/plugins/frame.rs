//! The frame: what the running plugins show, as of the service's last
//! change. Windows draw from a frame without the service's lock, and a
//! frame never changes once made, so a window that holds one draws a
//! whole pass from the same state while the plugins draw again on their
//! own threads. The next frame shows what they drew.

use std::{collections::BTreeMap, sync::Arc, time::Instant};

use plugin_host::{PageIcon, Surface};

use super::{
    COMMAND_PREFIX, PluginSection, PluginTool, PluginView, Plugins, SETTINGS_PREFIX, page_id,
    shown::Shown, split_page_id,
};

/// What the running plugins show: their rail pages and the views of
/// each place they draw in, their Inbox sections, Settings pages, palette
/// commands and tools, and whether they have work on its way.
#[derive(Default)]
pub struct PluginFrame {
    stamp: Stamp,
    /// Every page the running plugins add to the rail, as (rail page ID,
    /// title), by plugin.
    pages: Vec<(String, String)>,
    /// The views each running plugin drew last, by plugin ID and place.
    views: BTreeMap<String, BTreeMap<Surface, Arc<PluginView>>>,
    /// The running plugins' Inbox sections that have a view, by plugin.
    sections: Vec<Section>,
    /// Which pages of each running plugin are on screen, by plugin ID.
    shown: BTreeMap<String, Arc<Shown>>,
    /// The running plugins' pages in Settings, as (section ID, title).
    settings: Vec<(String, String)>,
    /// The commands the running plugins add to the palette, as (command
    /// ID, title).
    commands: Vec<(String, String)>,
    tools: Vec<PluginTool>,
    /// The name of each installed plugin, as its manifest gives it, by ID.
    names: BTreeMap<String, String>,
    /// The icon each plugin's manifest names, by plugin ID.
    icons: BTreeMap<String, PageIcon>,
}

/// What a frame was made from. The service makes a new frame only when
/// this changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Stamp {
    /// Counts the changes to plugins, pages and views.
    version: u64,
    /// Counts the times a running plugin ran code that may have written
    /// files.
    acts: u64,
    /// Counts the times running plugins registered or released an object
    /// type.
    types: u64,
    /// A running plugin has calls whose answers the service hasn't taken.
    working: bool,
    /// A check for a newer release, a download, a load or an install runs.
    checking: bool,
    /// When a download that didn't reach GitHub is tried again.
    retry_at: Option<Instant>,
}

/// An Inbox section, whose view the frame's views hold.
struct Section {
    plugin_id: String,
    section_id: String,
    title: String,
    /// The plugin's first rail page, whose place the section takes among
    /// the Inbox's sections.
    page_id: Option<String>,
}

impl PluginFrame {
    /// The view of the rail page `page_id`, when a running plugin adds it:
    /// what it drew, or why it can't be drawn. Reading it says a window
    /// shows the page, so read only a page you show: the plugin draws it
    /// again when files change, or now if they did while nobody looked.
    pub fn page(&self, page_id: &str) -> Option<&PluginView> {
        let (plugin, page) = split_page_id(page_id)?;
        if let Some(shown) = self.shown.get(plugin) {
            shown.read(page);
        }
        self.view(plugin, &Surface::Page(page.to_owned()))
    }

    /// The section the rail page `page_id` adds to the sidebar, when its
    /// plugin runs and drew one.
    pub fn sidebar(&self, page_id: &str) -> Option<&PluginView> {
        let (plugin, page) = split_page_id(page_id)?;
        self.view(plugin, &Surface::Sidebar(page.to_owned()))
    }

    /// The view of a plugin's page in Settings, by its section ID.
    pub fn settings(&self, section_id: &str) -> Option<&PluginView> {
        let plugin = section_id.strip_prefix(SETTINGS_PREFIX)?;
        self.view(plugin, &Surface::Settings)
    }

    /// The view of the plugin `plugin`'s Inbox section `section`.
    pub fn inbox_section(&self, plugin: &str, section: &str) -> Option<&PluginView> {
        self.view(plugin, &Surface::InboxSection(section.to_owned()))
    }

    /// Every page the running plugins add to the rail, as (rail page ID,
    /// title), by plugin.
    pub fn pages(&self) -> &[(String, String)] {
        &self.pages
    }

    /// The tools the running plugins offer to AI assistants.
    pub fn tools(&self) -> &[PluginTool] {
        &self.tools
    }

    /// The icon the manifest names of the plugin that adds the rail page
    /// `page_id`.
    pub fn icon(&self, page_id: &str) -> Option<PageIcon> {
        self.icons.get(split_page_id(page_id)?.0).copied()
    }

    /// What the frame was made from.
    pub(super) fn stamp(&self) -> Stamp {
        self.stamp
    }

    fn view(&self, plugin: &str, surface: &Surface) -> Option<&PluginView> {
        self.views.get(plugin)?.get(surface).map(Arc::as_ref)
    }

    /// The running plugins' Inbox sections, by plugin. Their views are
    /// shared with this frame.
    pub(crate) fn inbox_sections(&self) -> Vec<PluginSection> {
        self.sections
            .iter()
            .filter_map(|section| {
                let surface = Surface::InboxSection(section.section_id.clone());
                let content = self.views.get(&section.plugin_id)?.get(&surface)?;
                Some(PluginSection {
                    plugin_id: section.plugin_id.clone(),
                    section_id: section.section_id.clone(),
                    title: section.title.clone(),
                    page_id: section.page_id.clone(),
                    content: content.clone(),
                })
            })
            .collect()
    }

    /// The running plugins' pages in Settings, as (section ID, title).
    pub(crate) fn settings_pages(&self) -> &[(String, String)] {
        &self.settings
    }

    /// The commands the running plugins add to the palette, as (command
    /// ID, title).
    pub(crate) fn commands(&self) -> &[(String, String)] {
        &self.commands
    }

    /// The name of the installed plugin `id`, as its manifest gives it.
    pub(crate) fn plugin_name(&self, id: &str) -> Option<&str> {
        self.names.get(id).map(String::as_str)
    }

    /// Counts the changes the windows show: plugins, pages and views.
    pub(crate) fn version(&self) -> u64 {
        self.stamp.version
    }

    /// How many times a running plugin ran code that may have written
    /// files. Each window's open notes look at their files when this
    /// changes.
    pub(crate) fn acts(&self) -> u64 {
        self.stamp.acts
    }

    /// Counts the times running plugins registered or released an object
    /// type, so a window can check the workspace's files against their
    /// schemas again.
    pub(crate) fn types_generation(&self) -> u64 {
        self.stamp.types
    }

    /// Whether a running plugin had calls whose answers weren't taken yet.
    pub fn is_working(&self) -> bool {
        self.stamp.working
    }

    /// Whether a check for a newer release, a download, a load or an
    /// install ran.
    pub(crate) fn is_checking(&self) -> bool {
        self.stamp.checking
    }

    /// When a download that didn't reach GitHub is tried again.
    pub(crate) fn retry_at(&self) -> Option<Instant> {
        self.stamp.retry_at
    }
}

impl Plugins {
    /// What a frame made now would be made from.
    pub(super) fn stamp(&self) -> Stamp {
        Stamp {
            version: self.version,
            acts: self.acts,
            types: self.types.generation(),
            working: self.is_working(),
            checking: self.is_checking(),
            retry_at: self.downloading.retry_at(),
        }
    }

    /// A frame of what the running plugins show now. The views are shared
    /// with the service, so making one copies no view.
    pub(super) fn frame(&self) -> PluginFrame {
        let locale = self.locale_code();
        let mut frame = PluginFrame {
            stamp: self.stamp(),
            names: self
                .manifests
                .iter()
                .map(|(id, manifest)| (id.clone(), manifest.localized_name(&locale).to_owned()))
                .collect(),
            icons: self
                .manifests
                .iter()
                .filter_map(|(id, manifest)| Some((id.clone(), manifest.icon?)))
                .collect(),
            ..PluginFrame::default()
        };
        for (id, running) in self.drawing() {
            let registrations = &running.registrations;
            frame.pages.extend(
                registrations
                    .pages
                    .iter()
                    .map(|page| (page_id(id, &page.id), page.title.clone())),
            );
            let first_page = registrations
                .pages
                .first()
                .map(|page| page_id(id, &page.id));
            frame
                .sections
                .extend(registrations.sections.iter().map(|section| Section {
                    plugin_id: id.clone(),
                    section_id: section.id.clone(),
                    title: section.title.clone(),
                    page_id: first_page.clone(),
                }));
            if let Some(title) = &registrations.settings
                && running.views.contains_key(&Surface::Settings)
            {
                frame
                    .settings
                    .push((format!("{SETTINGS_PREFIX}{id}"), title.clone()));
            }
            frame
                .commands
                .extend(registrations.commands.iter().map(|command| {
                    (
                        format!("{COMMAND_PREFIX}{id}:{}", command.id),
                        command.title.clone(),
                    )
                }));
            let hosts = self
                .manifests
                .get(id)
                .map(|manifest| plugin_host::Capability::hosts(&manifest.capabilities))
                .unwrap_or_default();
            frame.tools.extend(registrations.tools.iter().map(|tool| {
                PluginTool {
                    plugin_id: id.clone(),
                    name: tool.name.clone(),
                    description: tool.description.clone(),
                    input_schema: tool.input_schema.clone(),
                    read_only: tool.read_only,
                    effect: tool.effect,
                    idempotency: tool.idempotency,
                    words: self
                        .manifests
                        .get(id)
                        .and_then(|manifest| manifest.localized_tool_words(&tool.name, &locale)),
                    network_hosts: hosts.clone(),
                }
            }));

            frame.views.insert(id.clone(), running.views.clone());
            frame.shown.insert(id.clone(), running.shown.clone());
        }
        frame
    }
}
