//! Live locale switching across the seven shipped first-party Wasm plugins.
//!
//! Each test starts a real built `.wasm` component with a mutable
//! [`DeviceLocale`], then switches `"en"` -> `"fr"` -> `"es"` on the same
//! running plugin instance and checks that pages, commands, inbox sections,
//! settings pages, and rendered views update immediately.

use crate::support;
use std::sync::{Arc, Mutex};

use plugin_host::{
    AiChat, AiChats, AiCompletion, AiCompletionRequest, AiFailure, AiMessage, AiProvider,
    AiRequest, AiRetention, AiRun, AiToolDefinition, AiToolResult, AiWebPage, AiWebResult,
    Capability, DeviceLocale, Node, ObjectTypes, RunningPlugin, ServiceError, Services, Surface,
};
use support::plugins::{self, FakeObjects, FakeWorkspace};

const TASKS_MANIFEST: &str = include_str!("../../../plugins/tasks/plugin.toml");
const PROJECTS_MANIFEST: &str = include_str!("../../../plugins/projects/plugin.toml");
const CALENDAR_MANIFEST: &str = include_str!("../../../plugins/calendar/plugin.toml");
const CHAT_MANIFEST: &str = include_str!("../../../plugins/chat/plugin.toml");
const ORBS_MANIFEST: &str = include_str!("../../../plugins/orbs/plugin.toml");
const DICTATION_MANIFEST: &str = include_str!("../../../plugins/dictation/plugin.toml");
const TRANSCRIPTION_MANIFEST: &str = include_str!("../../../plugins/transcription/plugin.toml");

struct SwitchableLocale(Mutex<String>);

impl SwitchableLocale {
    fn new(tag: &str) -> Arc<Self> {
        Arc::new(Self(Mutex::new(tag.to_owned())))
    }

    fn set(&self, tag: &str) {
        *self.0.lock().unwrap() = tag.to_owned();
    }
}

impl DeviceLocale for SwitchableLocale {
    fn current(&self) -> String {
        self.0.lock().unwrap().clone()
    }
}

struct EmptyAi;

impl AiChats for EmptyAi {
    fn complete(&self, _request: AiCompletionRequest) -> Result<AiCompletion, AiFailure> {
        Err(AiFailure {
            code: "unused".to_owned(),
            message: "unused".to_owned(),
        })
    }

    fn providers(&self) -> Result<Vec<AiProvider>, ServiceError> {
        Ok(vec![AiProvider {
            id: "local".to_owned(),
            name: "Local".to_owned(),
            kind: "ollama".to_owned(),
            model: "llama3".to_owned(),
        }])
    }

    fn chats(&self) -> Result<Vec<AiChat>, ServiceError> {
        Ok(Vec::new())
    }

    fn read_chat(&self, id: &str) -> Result<(AiChat, Vec<AiMessage>), ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn create_chat(&self) -> Result<AiChat, ServiceError> {
        Err(ServiceError::NotFound("unused".to_owned()))
    }

    fn rename_chat(&self, id: &str, _: &str, _: &str) -> Result<AiChat, ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn set_retention(&self, id: &str, _: AiRetention, _: &str) -> Result<AiChat, ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn workspace_tools(&self) -> Result<Vec<AiToolDefinition>, ServiceError> {
        Ok(Vec::new())
    }

    fn send(&self, _: AiRequest) -> Result<AiRun, ServiceError> {
        Err(ServiceError::NotFound("unused".to_owned()))
    }

    fn answer_tools(
        &self,
        id: &str,
        _: Vec<AiToolResult>,
        _: Vec<AiToolDefinition>,
    ) -> Result<AiRun, ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn run_tools(&self, id: &str) -> Result<AiRun, ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn resume(&self, id: &str, _: &str, _: Vec<AiToolDefinition>) -> Result<AiRun, ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn read_run(&self, id: &str) -> Result<AiRun, ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn stop(&self, _: &str) -> Result<(), ServiceError> {
        Ok(())
    }

    fn web_ready(&self) -> Result<bool, ServiceError> {
        Ok(false)
    }

    fn web_search(&self, _: &str, _: Option<u32>) -> Result<Vec<AiWebResult>, AiFailure> {
        Ok(Vec::new())
    }

    fn web_fetch(&self, _: &str) -> Result<AiWebPage, AiFailure> {
        Err(AiFailure {
            code: "unused".to_owned(),
            message: "unused".to_owned(),
        })
    }
}

fn start_shipped(
    id: &str,
    wasm_name: &str,
    manifest: &str,
    locale: Arc<SwitchableLocale>,
) -> Option<(Arc<RunningPlugin>, [tempfile::TempDir; 2])> {
    let component = plugins::built(wasm_name)?;
    let folder = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    let entry = format!("{wasm_name}.wasm");
    plugins::write_folder(folder.path(), manifest, &entry, &component);
    let host = plugins::host(library.path());
    host.install(&host.inspect(folder.path()).unwrap()).unwrap();
    let loaded = host.load(id).unwrap();
    let plugin = host.start(
        &loaded,
        &loaded.manifest().capabilities,
        Services {
            workspace: Some(Arc::new(FakeWorkspace::default())),
            objects: Some(Arc::new(FakeObjects::default())),
            ai: Some(Arc::new(EmptyAi)),
            types: ObjectTypes::new(),
            locale: Some(locale),
            ..Services::default()
        },
    );
    if loaded
        .manifest()
        .capabilities
        .contains(&Capability::ObjectTypes)
    {
        for (name, result) in plugin.register_object_types().unwrap() {
            assert_eq!(result, Ok(()), "{id} failed to register {name}");
        }
    }
    Some((plugin, [folder, library]))
}

fn assert_rendered_contains(label: &str, nodes: &[Node], expected: &str) {
    let debug = format!("{nodes:?}");
    assert!(
        debug.contains(expected),
        "{label}: expected {expected:?} in rendered nodes:\n{debug}"
    );
}

#[test]
fn tasks_plugin_switches_locale_live() {
    let locale = SwitchableLocale::new("en");
    let Some((plugin, _dirs)) =
        start_shipped("tasks", "tasks_plugin", TASKS_MANIFEST, locale.clone())
    else {
        return;
    };

    for (tag, page_title, new_task, due_today) in [
        ("en", "Tasks", "New task", "Due today"),
        ("fr-CA", "Tâches", "Nouvelle tâche", "Pour aujourd'hui"),
        ("es-MX", "Tareas", "Nueva tarea", "Para hoy"),
    ] {
        locale.set(tag);
        let pages = plugin.pages().unwrap();
        assert_eq!(pages[0].title, page_title, "{tag}");
        let commands = plugin.commands().unwrap();
        assert!(
            commands.iter().any(|cmd| cmd.title == new_task),
            "{tag}: commands={commands:?}"
        );
        let sections = plugin.inbox_sections().unwrap();
        assert_eq!(sections[0].title, due_today, "{tag}");
        assert_rendered_contains(
            tag,
            &plugin
                .render_surface(&Surface::Page(pages[0].id.clone()))
                .unwrap(),
            new_task,
        );
    }
}

#[test]
fn projects_plugin_switches_locale_live() {
    let locale = SwitchableLocale::new("en");
    let Some((plugin, _dirs)) = start_shipped(
        "projects",
        "projects_plugin",
        PROJECTS_MANIFEST,
        locale.clone(),
    ) else {
        return;
    };

    for (tag, page_title, new_project) in [
        ("en", "Projects", "New project"),
        ("fr", "Projets", "Nouveau projet"),
        ("es", "Proyectos", "Nuevo proyecto"),
    ] {
        locale.set(tag);
        let pages = plugin.pages().unwrap();
        assert_eq!(pages[0].title, page_title, "{tag}");
        let commands = plugin.commands().unwrap();
        assert!(
            commands.iter().any(|cmd| cmd.title == new_project),
            "{tag}: commands={commands:?}"
        );
        assert_rendered_contains(
            tag,
            &plugin
                .render_surface(&Surface::Page(pages[0].id.clone()))
                .unwrap(),
            new_project,
        );
    }
}

#[test]
fn calendar_plugin_switches_locale_live() {
    let locale = SwitchableLocale::new("en");
    let Some((plugin, _dirs)) = start_shipped(
        "calendar",
        "calendar_plugin",
        CALENDAR_MANIFEST,
        locale.clone(),
    ) else {
        return;
    };

    for (tag, page_title, new_event, next_seven) in [
        ("en", "Calendar", "New event", "Next 7 days"),
        ("fr", "Calendrier", "Nouvel événement", "7 prochains jours"),
        ("es", "Calendario", "Nuevo evento", "Próximos 7 días"),
    ] {
        locale.set(tag);
        let pages = plugin.pages().unwrap();
        assert_eq!(pages[0].title, page_title, "{tag}");
        let commands = plugin.commands().unwrap();
        assert!(
            commands.iter().any(|cmd| cmd.title == new_event),
            "{tag}: commands={commands:?}"
        );
        let sections = plugin.inbox_sections().unwrap();
        assert_eq!(sections[0].title, next_seven, "{tag}");
        assert_rendered_contains(
            tag,
            &plugin
                .render_surface(&Surface::Page(pages[0].id.clone()))
                .unwrap(),
            new_event,
        );
    }
}

#[test]
fn chat_plugin_switches_locale_live() {
    let locale = SwitchableLocale::new("en");
    let Some((plugin, _dirs)) = start_shipped("chat", "chat_plugin", CHAT_MANIFEST, locale.clone())
    else {
        return;
    };

    for (tag, new_chat, empty_title, prompt_hint) in [
        ("en", "New chat", "How can I help?", "Ask anything"),
        (
            "fr",
            "Nouveau chat",
            "Comment puis-je vous aider ?",
            "Posez votre question",
        ),
        (
            "es",
            "Nuevo chat",
            "¿En qué te ayudo?",
            "Pregunta lo que quieras",
        ),
    ] {
        locale.set(tag);
        let pages = plugin.pages().unwrap();
        let commands = plugin.commands().unwrap();
        assert!(
            commands.iter().any(|cmd| cmd.title == new_chat),
            "{tag}: commands={commands:?}"
        );
        let page = plugin
            .render_surface(&Surface::Page(pages[0].id.clone()))
            .unwrap();
        assert_rendered_contains(tag, &page, empty_title);
        assert_rendered_contains(tag, &page, prompt_hint);
        assert_rendered_contains(
            tag,
            &plugin
                .render_surface(&Surface::Sidebar(pages[0].id.clone()))
                .unwrap(),
            new_chat,
        );
    }
}

#[test]
fn orbs_plugin_switches_locale_live() {
    let locale = SwitchableLocale::new("en");
    let Some((plugin, _dirs)) = start_shipped("orbs", "orbs_plugin", ORBS_MANIFEST, locale.clone())
    else {
        return;
    };

    for (tag, new_orb, empty_title) in [
        ("en", "New orb", "Create your first Orb"),
        ("fr", "Nouvel Orb", "Créez votre premier Orb"),
        ("es", "Nuevo Orb", "Crea tu primer Orb"),
    ] {
        locale.set(tag);
        let pages = plugin.pages().unwrap();
        let commands = plugin.commands().unwrap();
        assert!(
            commands.iter().any(|cmd| cmd.title == new_orb),
            "{tag}: commands={commands:?}"
        );
        assert_rendered_contains(
            tag,
            &plugin
                .render_surface(&Surface::Page(pages[0].id.clone()))
                .unwrap(),
            empty_title,
        );
    }
}

#[test]
fn dictation_plugin_switches_locale_live() {
    let locale = SwitchableLocale::new("en");
    let Some((plugin, _dirs)) = start_shipped(
        "dictation",
        "dictation_plugin",
        DICTATION_MANIFEST,
        locale.clone(),
    ) else {
        return;
    };

    for (tag, settings_title, custom_words) in [
        ("en", "Dictation", "Custom Words"),
        ("fr", "Dictée", "Mots personnalisés"),
        ("es", "Dictado", "Palabras personalizadas"),
    ] {
        locale.set(tag);
        assert_eq!(
            plugin.settings_page().unwrap().as_deref(),
            Some(settings_title),
            "{tag}"
        );
        assert_rendered_contains(
            tag,
            &plugin.render_surface(&Surface::Settings).unwrap(),
            custom_words,
        );
    }
}

#[test]
fn transcription_plugin_switches_locale_live() {
    let locale = SwitchableLocale::new("en");
    let Some((plugin, _dirs)) = start_shipped(
        "transcription",
        "transcription_plugin",
        TRANSCRIPTION_MANIFEST,
        locale.clone(),
    ) else {
        return;
    };

    for (tag, settings_title, new_transcription) in [
        ("en", "Transcription", "New Transcription"),
        ("fr", "Transcription", "Nouvelle transcription"),
        ("es", "Transcripción", "Nueva transcripción"),
    ] {
        locale.set(tag);
        assert_eq!(
            plugin.settings_page().unwrap().as_deref(),
            Some(settings_title),
            "{tag}"
        );
        let commands = plugin.commands().unwrap();
        assert!(
            commands.iter().any(|cmd| cmd.title == new_transcription),
            "{tag}: commands={commands:?}"
        );
    }
}
