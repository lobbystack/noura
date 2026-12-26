//! Settings: its sections, grouped under This computer, Workspace and App,
//! and the view state of the open Settings window. The kernel's sections
//! come first; later areas such as plugins, AI and MCP add their own with
//! [`App::register_settings_section`](crate::App::register_settings_section).

use crate::{Notice, OpenAtLogin};

/// The groups Settings lists its sections under, in the order it shows
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SettingsGroup {
    /// Choices that stay on this device, such as the theme.
    ThisComputer,
    /// Choices stored in the open workspace.
    Workspace,
    /// The app itself, such as its version.
    App,
}

impl SettingsGroup {
    /// Every group, in the order Settings shows them.
    pub const ALL: [Self; 3] = [Self::ThisComputer, Self::Workspace, Self::App];

    pub fn title(self) -> &'static str {
        self.title_in(crate::i18n::Lang::En)
    }

    pub fn title_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::ThisComputer => lang.pick("This computer", "Cet ordinateur", "Este equipo"),
            Self::Workspace => lang.pick("Workspace", "Espace de travail", "Espacio de trabajo"),
            Self::App => lang.pick("App", "Application", "Aplicación"),
        }
    }
}

/// The IDs of the kernel's sections.
pub mod settings_section {
    /// Updates, Appearance and Open at login.
    pub const GENERAL: &str = "general";
    /// Sidebar, rail icons and the New menu.
    pub const INTERFACE: &str = "interface";
    /// Text size, line width and spelling.
    pub const EDITOR: &str = "editor";
    /// Every shortcut by area.
    pub const SHORTCUTS: &str = "shortcuts";
    /// The workspace's name and folder.
    pub const WORKSPACE: &str = "workspace";
    /// The plugins installed on this device and enabled in the workspace.
    pub const PLUGINS: &str = "plugins";
    /// Whether the open workspace syncs, and how its sync stands.
    pub const SYNC: &str = "workspace-sync";
    /// Speech models on this computer, the language you speak, the
    /// plugins' shortcuts and how Noura pastes.
    pub const SPEECH: &str = "speech";
    /// The sync account: the server, this computer's sign-in, your devices
    /// and the recovery kit.
    pub const SYNC_ACCOUNT: &str = "sync-account";
    /// The AI providers on this device, their keys, the web search switch,
    /// the Skills list and Stop all Orbs, which the page of Orbs or
    /// Chat in Plugins shows. Opening it opens that page. A plugin's settings live
    /// on its page there, never in a section of their own.
    pub const AI: &str = "ai-providers";
    /// The version, license, links and Copy diagnostics.
    pub const ABOUT: &str = "about";
    /// The MCP configuration that connects AI tools outside Noura, which
    /// shows once a client offers the MCP server.
    pub const AI_TOOLS: &str = "ai-tools";
}

/// The plugins whose pages in Plugins hold the AI settings when installed,
/// preferred in order (`orbs`, then `chat`). Every plugin that uses the AI
/// providers holds them too.
pub const AI_SETTINGS_PLUGINS: [&str; 2] = [crate::ORBS_PLUGIN, crate::CHAT_PLUGIN];

/// The plugin whose page in Plugins holds the Speech settings when it's
/// installed. Every plugin that uses speech holds them too.
pub const DICTATION_PLUGIN: &str = "dictation";

/// The section that shows `id`: Plugins shows AI and the plugins'
/// settings pages.
pub(crate) fn section_showing(id: &str) -> &str {
    match id {
        settings_section::AI => settings_section::PLUGINS,
        id if id.starts_with(crate::plugins::SETTINGS_PREFIX) || id.starts_with(AI_OF) => {
            settings_section::PLUGINS
        }
        id => id,
    }
}

/// Before a plugin's ID, opens the AI settings on that plugin's page.
pub(crate) const AI_OF: &str = "ai-providers:";

/// Whether `id` opens the AI settings inside Plugins.
pub(crate) fn shows_ai_settings(id: &str) -> bool {
    id == settings_section::AI || id.starts_with(AI_OF)
}

/// Before a plugin's ID, opens the Speech settings on that plugin's page.
pub(crate) const SPEECH_OF: &str = "speech:";

/// Whether `id` opens the Speech settings inside Plugins.
pub(crate) fn shows_speech_settings(id: &str) -> bool {
    id == settings_section::SPEECH || id.starts_with(SPEECH_OF)
}

/// The plugin ID behind a `plugin-settings:<id>` section ID, if `id` is one.
pub(crate) fn plugin_settings_id(id: &str) -> Option<&str> {
    id.strip_prefix(crate::plugins::SETTINGS_PREFIX)
}

/// The search-only AI entry shown under Workspace while searching settings.
pub(crate) fn ai_search_entry() -> &'static SettingsSection {
    static ENTRY: std::sync::LazyLock<SettingsSection> =
        std::sync::LazyLock::new(|| SettingsSection {
            id: settings_section::AI.to_owned(),
            title: "AI providers".to_owned(),
            group: SettingsGroup::Workspace,
            keywords: section_keywords(settings_section::AI).to_owned(),
        });
    &ENTRY
}

/// The search-only Speech entry shown under Workspace while searching settings.
pub(crate) fn speech_search_entry() -> &'static SettingsSection {
    static ENTRY: std::sync::LazyLock<SettingsSection> =
        std::sync::LazyLock::new(|| SettingsSection {
            id: settings_section::SPEECH.to_owned(),
            title: "Speech models".to_owned(),
            group: SettingsGroup::Workspace,
            keywords: section_keywords(settings_section::SPEECH).to_owned(),
        });
    &ENTRY
}

/// One section of Settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsSection {
    pub id: String,
    pub title: String,
    pub group: SettingsGroup,
    /// Other words Search settings finds the section by.
    pub keywords: String,
}

impl SettingsSection {
    /// Whether Search settings shows this section for `query`: its title
    /// in any language, or its keywords, hold the query, ignoring case and
    /// outer spaces.
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        let titles = crate::i18n::Lang::ALL.map(|lang| section_title_in(&self.id, lang));
        [Some(self.title.as_str()), Some(self.keywords.as_str())]
            .into_iter()
            .chain(titles)
            .flatten()
            .any(|text| text.to_lowercase().contains(&query))
    }
}

/// Where the kernel's sections and the sections later areas register by
/// a known ID go, in the order Settings lists them. Other sections follow
/// these in their group, in the order they register.
const SECTION_ORDER: [&str; 10] = [
    settings_section::GENERAL,
    settings_section::INTERFACE,
    settings_section::EDITOR,
    settings_section::SHORTCUTS,
    settings_section::SYNC_ACCOUNT,
    settings_section::WORKSPACE,
    settings_section::PLUGINS,
    settings_section::AI_TOOLS,
    settings_section::SYNC,
    settings_section::ABOUT,
];

/// Every kernel section that has a title.
pub(crate) const SECTIONS: [&str; 12] = [
    settings_section::GENERAL,
    settings_section::INTERFACE,
    settings_section::EDITOR,
    settings_section::SHORTCUTS,
    settings_section::SYNC_ACCOUNT,
    settings_section::WORKSPACE,
    settings_section::PLUGINS,
    settings_section::AI,
    settings_section::AI_TOOLS,
    settings_section::SPEECH,
    settings_section::SYNC,
    settings_section::ABOUT,
];

/// Where the section `id` goes among the known sections, if it is one.
pub(crate) fn section_rank(id: &str) -> Option<usize> {
    SECTION_ORDER.iter().position(|known| *known == id)
}

/// The title of a kernel Settings section, localized for `lang`.
pub fn section_title_in(id: &str, lang: crate::i18n::Lang) -> Option<&'static str> {
    Some(match id {
        settings_section::GENERAL => lang.pick("General", "Général", "General"),
        settings_section::INTERFACE => lang.pick("Interface", "Interface", "Interfaz"),
        settings_section::EDITOR => lang.pick("Editor", "Éditeur", "Editor"),
        settings_section::SHORTCUTS => lang.pick(
            "Keyboard shortcuts",
            "Raccourcis clavier",
            "Atajos de teclado",
        ),
        settings_section::SYNC_ACCOUNT => lang.pick("Account", "Compte", "Cuenta"),
        settings_section::WORKSPACE => {
            lang.pick("Workspace", "Espace de travail", "Espacio de trabajo")
        }
        settings_section::PLUGINS => lang.pick("Plugins", "Extensions", "Complementos"),
        settings_section::SYNC => lang.pick("Sync", "Synchronisation", "Sincronización"),
        settings_section::ABOUT => lang.pick("About Noura", "À propos de Noura", "Acerca de Noura"),
        settings_section::AI => lang.pick("AI providers", "Fournisseurs IA", "Proveedores de IA"),
        settings_section::SPEECH => lang.pick("Speech models", "Modèles vocaux", "Modelos de voz"),
        settings_section::AI_TOOLS => {
            lang.pick("External tools", "Outils externes", "Herramientas externas")
        }
        _ => return None,
    })
}

/// The title of an About link localized for `lang`.
pub fn about_link_title_in(title: &str, lang: crate::i18n::Lang) -> &str {
    match title {
        "Website" => lang.pick("Website", "Site web", "Sitio web"),
        "Source code" => lang.pick("Source code", "Code source", "Código fuente"),
        "Report a problem" => lang.pick(
            "Report a problem",
            "Signaler un problème",
            "Informar de un problema",
        ),
        "Report by email" => lang.pick(
            "Report by email",
            "Signaler par courriel",
            "Informar por correo",
        ),
        "Privacy policy" => lang.pick(
            "Privacy policy",
            "Politique de confidentialité",
            "Política de privacidad",
        ),
        "Terms and conditions" => lang.pick(
            "Terms and conditions",
            "Conditions d'utilisation",
            "Términos y condiciones",
        ),
        "Third-party licenses" => lang.pick(
            "Third-party licenses",
            "Licences tierces",
            "Licencias de terceros",
        ),
        other => other,
    }
}

/// The words Search settings finds a kernel section by, as the legacy
/// app listed them.
pub(crate) fn section_keywords(id: &str) -> &'static str {
    match id {
        settings_section::GENERAL => {
            "appearance theme dark light system startup login updates version language langue idioma"
        }
        settings_section::INTERFACE => {
            "rail sidebar navigation new menu button extensions files tree customize"
        }
        settings_section::EDITOR => {
            "font sans serif monospace text size line width spelling spellcheck"
        }
        settings_section::SHORTCUTS => "keys",
        settings_section::SPEECH => {
            "dictation transcription microphone models parakeet whisper language voice dictée voix \
             microphone langue dictado transcripción voz micrófono idioma"
        }
        settings_section::SYNC_ACCOUNT => "sign in log out disconnect server",
        settings_section::WORKSPACE => {
            "location rename folder path new notes default folder ignore gitignore exclude hidden files"
        }
        settings_section::PLUGINS => {
            "install tasks calendar projects graph links dictation transcription"
        }
        settings_section::AI => {
            "ai providers models api keys openai anthropic gemini chatgpt plan web search internet \
             orbs skills agents stop"
        }
        settings_section::AI_TOOLS => "mcp claude cursor assistant model context protocol",
        settings_section::SYNC => {
            "encryption recovery conflicts join devices invitations roles sharing access members people \
             delete synced copy server remove"
        }
        settings_section::ABOUT => "version license privacy terms",
        _ => "",
    }
}

/// The sections every Noura has, in the order Settings lists them.
pub(crate) fn kernel_sections() -> Vec<SettingsSection> {
    [
        (
            settings_section::GENERAL,
            "General",
            SettingsGroup::ThisComputer,
        ),
        (
            settings_section::INTERFACE,
            "Interface",
            SettingsGroup::ThisComputer,
        ),
        (
            settings_section::EDITOR,
            "Editor",
            SettingsGroup::ThisComputer,
        ),
        (
            settings_section::SHORTCUTS,
            "Keyboard shortcuts",
            SettingsGroup::ThisComputer,
        ),
        (
            settings_section::SYNC_ACCOUNT,
            "Account",
            SettingsGroup::ThisComputer,
        ),
        (
            settings_section::WORKSPACE,
            "Workspace",
            SettingsGroup::Workspace,
        ),
        (
            settings_section::PLUGINS,
            "Plugins",
            SettingsGroup::Workspace,
        ),
        (settings_section::SYNC, "Sync", SettingsGroup::Workspace),
        (settings_section::ABOUT, "About Noura", SettingsGroup::App),
    ]
    .into_iter()
    .map(|(id, title, group)| SettingsSection {
        id: id.to_owned(),
        title: title.to_owned(),
        group,
        keywords: section_keywords(id).to_owned(),
    })
    .collect()
}

/// Settings while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The ID of the section Settings shows.
    pub section: String,
    /// The Open at login switch, read from the system when Settings
    /// opened.
    pub open_at_login: OpenAtLogin,
    /// What the last action in Settings did: why it failed, or where its
    /// result went. Choosing another section clears it.
    pub notice: Option<Notice>,
    /// What Search settings holds. The section list shows only the
    /// sections that match it.
    pub query: String,
    /// The plugin whose details Plugins shows in place of its list.
    pub plugin_details: Option<String>,
    /// You asked for the speech models, so the page scrolls to them once.
    pub to_speech_models: bool,
}

/// Noura's version, as this build reports it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Noura's license.
pub const LICENSE: &str = "MIT";

/// A web page the About section links to, or an address it writes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AboutLink {
    pub title: &'static str,
    pub url: &'static str,
}

impl AboutLink {
    /// The address a `mailto:` link writes to.
    pub fn email(&self) -> Option<&'static str> {
        let address = self.url.strip_prefix("mailto:")?;
        Some(address.split_once('?').map_or(address, |(to, _)| to))
    }
}

/// The About section's links, in the order it lists them.
pub const ABOUT_LINKS: [AboutLink; 7] = [
    AboutLink {
        title: "Website",
        url: "https://noura.app/",
    },
    AboutLink {
        title: "Source code",
        url: "https://github.com/lobbystack/noura",
    },
    AboutLink {
        title: "Report a problem",
        url: "https://github.com/lobbystack/noura/issues",
    },
    // The message starts with a subject alone. Anything about you, your
    // computer or your files is yours to type.
    AboutLink {
        title: "Report by email",
        url: "mailto:hello@noura.app?subject=Problem%20with%20Noura",
    },
    AboutLink {
        title: "Privacy policy",
        url: "https://noura.app/privacy/",
    },
    AboutLink {
        title: "Terms and conditions",
        url: "https://noura.app/terms/",
    },
    THIRD_PARTY_LICENSES,
];

/// The licenses of the code Noura ships. A packaged copy opens the list
/// its package carries (see
/// [`App::set_third_party_licenses`](crate::App::set_third_party_licenses));
/// other builds open this page.
pub const THIRD_PARTY_LICENSES: AboutLink = AboutLink {
    title: "Third-party licenses",
    url: "https://github.com/lobbystack/noura/blob/main/THIRD_PARTY_NOTICES.md",
};

/// Whether `url` is a web link Noura hands to the browser: `http` or
/// `https`, with no spaces or control characters that could split it.
pub(crate) fn is_web_link(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        !rest.is_empty() && !url.chars().any(|c| c.is_whitespace() || c.is_control())
    })
}
