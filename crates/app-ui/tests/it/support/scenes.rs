//! Named states of the window, each built from files, fakes and plugins:
//! `scenes::build("tasks-page")` gives a test the Tasks page on a small
//! garden workspace, and `scenes::draw` gives a render or the `scenes`
//! module's `snap` the same state in a full-size window, in light or dark.
//!
//! A scene builds what at least one test or render starts from. A test
//! that needs a state of its own builds it with [`Stage`], or with the
//! harness functions in `support`.

use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use app_core::{
    App, Platform,
    ai_client::{
        AiProviderEventStream, AiProviderStreamEvent, AiStreamer, AiToolCall,
        ResolvedAiStreamRequest,
    },
};
use app_ui::{NouraUi, WindowControl, WindowControls};
use egui::{Modifiers, Theme, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable as _};

use super::{
    FakePicker, FakeProbe, FakeSystem, builder, create_workspace, edge_to_edge,
    files::{self, note, project, task},
    plugins::{self, CALENDAR, CHAT, DICTATION, ORBS, PROJECTS, Shipped, TASKS, TRANSCRIPTION},
    set_up_provider, settle, test_window, wait_until,
};

pub type Ui = Harness<'static, NouraUi>;

/// How a scene builds, or `None` when a plugin it needs isn't built.
type Build = fn(Draw) -> Option<Scene>;

/// A change to the app before its window opens.
type Change = Box<dyn FnOnce(&mut App)>;

/// Each scene's name, what it shows, and how it builds.
const SCENES: &[(&str, &str, Build)] = &[
    ("welcome", "The first window, before any workspace", welcome),
    (
        "studio",
        "A studio's notes, journal, projects and tasks, with no plugins",
        studio,
    ),
    (
        "studio-plugins",
        "The studio with Tasks, Calendar and Projects on",
        studio_plugins,
    ),
    (
        "studio-calendar",
        "The studio with a month of events in four calendars, and Tasks and Calendar on",
        studio_calendar,
    ),
    (
        "website-note",
        "The website's window with three notes open in tabs and Website relaunch showing",
        website_note,
    ),
    (
        "pdf-tall",
        "A PDF page 14,000 points tall, and a note that embeds it",
        pdf_tall,
    ),
    ("pdf-text", "A three-page PDF of text, and a note", pdf_text),
    (
        "tasks-page",
        "The Tasks page on two tasks, one long overdue, and a project",
        tasks_page,
    ),
    (
        "projects-board",
        "The Projects page on Garden's board of three tasks",
        projects_board,
    ),
    (
        "calendar-page",
        "The Calendar page on a week with a task, a retreat, an event and a meeting",
        calendar_page,
    ),
];

/// A window in a scene's state. The window keeps the app data and the
/// workspace until it drops.
pub struct Scene {
    pub harness: Ui,
    /// The workspace's folder.
    pub folder: PathBuf,
    /// The app data folder.
    pub app_data: PathBuf,
    /// What the app asked the computer to do.
    pub system: Arc<FakeSystem>,
}

/// How a scene's window draws.
#[derive(Clone, Copy)]
pub enum Draw {
    /// As the tests draw: [`builder`]'s size on this computer's platform,
    /// with no renderer.
    Test,
    /// As the renders draw: [`WINDOW_SIZE`] edge to edge in `theme`, on
    /// Linux unless the scene picks a platform, through wgpu when `gpu`
    /// holds.
    Window { theme: Theme, gpu: bool },
}

/// The scenes' names and what each shows.
pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    SCENES.iter().map(|(name, shows, _)| (*name, *shows))
}

/// The scene `name` as the tests draw it, or `None` when a plugin it needs
/// isn't built.
#[track_caller]
pub fn build(name: &str) -> Option<Scene> {
    draw(name, Draw::Test)
}

/// The scene `name`, drawn as `how` says, or `None` when a plugin it needs
/// isn't built.
#[track_caller]
pub fn draw(name: &str, how: Draw) -> Option<Scene> {
    let Some((.., build)) = SCENES.iter().find(|(scene, ..)| *scene == name) else {
        let known: Vec<_> = names().map(|(name, _)| name).collect();
        panic!("no scene is named {name:?}; the scenes are {known:?}");
    };
    build(how)
}

/// The window's size in points when it draws as [`Draw::Window`].
pub const WINDOW_SIZE: [f32; 2] = [1200.0, 780.0];

/// Pixels per point in a [`Draw::Window`]: `NOURA_RENDER_SCALE`, or 2 as
/// on a Retina display.
pub fn scale() -> f32 {
    std::env::var("NOURA_RENDER_SCALE")
        .ok()
        .and_then(|scale| scale.parse().ok())
        .unwrap_or(2.0)
}

/// Seconds between the frames of a [`Draw::Window`]: `NOURA_RENDER_STEP`,
/// such as a film's 60th of a second, or a quarter so animations finish
/// in a few steps.
fn step() -> f32 {
    std::env::var("NOURA_RENDER_STEP")
        .ok()
        .and_then(|step| step.parse().ok())
        .unwrap_or(0.25)
}

/// What a scene starts from: app data, a workspace, the clock and the
/// platform, and changes to the app before its window opens.
pub struct Stage {
    app_data: tempfile::TempDir,
    parent: tempfile::TempDir,
    folder: PathBuf,
    platform: Option<Platform>,
    now: Option<&'static str>,
    speech_endpoint: Option<String>,
    launch: Vec<Change>,
}

impl Default for Stage {
    fn default() -> Self {
        let parent = tempfile::tempdir().unwrap();
        Self {
            app_data: tempfile::tempdir().unwrap(),
            folder: parent.path().to_owned(),
            parent,
            platform: None,
            now: None,
            speech_endpoint: None,
            launch: Vec::new(),
        }
    }
}

impl Stage {
    /// A workspace named `name`, opened at launch.
    pub fn workspace(name: &str) -> Self {
        let stage = Self::default();
        let folder = stage.parent.path().join(name);
        stage.at(folder)
    }

    /// The workspace at `folder`, which the caller removes, opened at
    /// launch.
    pub fn at(mut self, folder: PathBuf) -> Self {
        create_workspace(self.app_data.path(), &folder);
        self.folder = folder;
        self
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn app_data(&self) -> &Path {
        self.app_data.path()
    }

    /// Write `text` to `path` in the workspace.
    pub fn write(&self, path: &str, text: &str) -> &Self {
        files::write(&self.folder, path, text);
        self
    }

    /// Copy the app-core fixture `fixture`, such as `pdf/tall.pdf`, to
    /// `path` in the workspace.
    pub fn copy_fixture(&self, fixture: &str, path: &str) -> &Self {
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../app-core/tests/fixtures")
            .join(fixture);
        std::fs::copy(from, self.folder.join(path)).unwrap();
        self
    }

    /// Install `shipped`, on or off as `on` says. `None` when one of them
    /// isn't built.
    pub fn install(&self, shipped: &[Shipped], on: bool) -> Option<&Self> {
        plugins::install_shipped(self.app_data.path(), self.parent.path(), shipped, on)?;
        Some(self)
    }

    /// Stop the clock plugins read at `instant`, an RFC 3339 instant.
    pub fn now(mut self, instant: &'static str) -> Self {
        self.now = Some(instant);
        self
    }

    /// Draw on `platform` whatever the [`Draw`] says.
    pub fn platform(mut self, platform: Platform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Change the app with `change` before its window opens.
    pub fn on_launch(mut self, change: impl FnOnce(&mut App) + 'static) -> Self {
        self.launch.push(Box::new(change));
        self
    }

    /// Download speech models from `url`.
    pub fn speech_endpoint(mut self, url: String) -> Self {
        self.speech_endpoint = Some(url);
        self
    }

    /// Open the window as `how` says, and let it settle.
    pub fn draw(self, how: Draw) -> Scene {
        let platform = self.platform.unwrap_or(match how {
            Draw::Test => Platform::current(),
            Draw::Window { .. } => Platform::Linux,
        });
        let system = FakeSystem::new(platform);
        if let Some(now) = self.now {
            system.set_now(now);
        }
        if let Some(url) = self.speech_endpoint {
            *system.speech_endpoint.lock().unwrap() = url;
        }
        let mut app = App::launch_with(self.app_data.path(), system.clone());
        app.set_web_client(Arc::new(app_core::web_client::OfflineWebClient));
        app.set_ai_suggestions_auto(false);
        for change in self.launch {
            change(&mut app);
        }
        let app_data = self.app_data.path().to_owned();
        let keep = (self.app_data, self.parent);
        let mut harness = match how {
            Draw::Test => test_window(app, platform, FakePicker::default(), keep),
            Draw::Window { theme, gpu } => window(app, platform, theme, gpu, 0.25, keep),
        };
        settle(&mut harness);
        Scene {
            harness,
            folder: self.folder,
            app_data,
            system,
        }
    }
}

/// A window drawing `app` edge to edge as eframe draws it, with the
/// window buttons a Linux desktop lays out, and through wgpu when `gpu`
/// holds, with the editor's text renderer registered as the desktop app
/// registers it. A step of it lasts `frame` seconds, and it keeps `keep`
/// as long as it lives.
pub fn window(
    app: App,
    platform: Platform,
    theme: Theme,
    gpu: bool,
    frame: f32,
    keep: impl Sized + 'static,
) -> Ui {
    if platform == Platform::MacOs {
        // macOS draws shortcuts such as ⌘K from San Francisco, as the
        // desktop app does.
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFNS.ttf") {
            app_ui::fonts::set_fallback(bytes);
        }
    }
    let mut fonts = editor_egui::fonts::default_font_database();
    editor_egui::fonts::prefer_sans(&mut fonts, app_ui::fonts::editor_faces());
    // The renderer exists before the window's context, so the font system
    // comes from a context of its own, then moves to the window's.
    let font_system = editor_egui::register_font_system(&egui::Context::default(), fonts);
    let mut builder = builder()
        .with_size(WINDOW_SIZE)
        .with_pixels_per_point(scale())
        .with_step_dt(step())
        .with_render_cursor(false)
        .with_step_dt(frame)
        .with_theme(theme);
    if platform == Platform::MacOs {
        builder = builder.allow_missing_glyphs();
    }
    let mut builder = builder.with_context_setup({
        let font_system = Arc::clone(&font_system);
        move |ctx| {
            app_ui::theme::install(ctx);
            editor_egui::install_font_system(ctx, font_system);
        }
    });
    if gpu {
        let render_state = egui_kittest::wgpu::create_render_state(
            egui_kittest::wgpu::default_wgpu_setup(),
            egui_wgpu::RendererOptions::PREDICTABLE,
        );
        editor_egui::register_render_callback_resources(
            &render_state.device,
            &render_state.queue,
            render_state.target_format,
            &mut render_state.renderer.write(),
            font_system,
            1,
        );
        builder = builder.renderer(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(
            render_state,
        ));
    }
    let ui = NouraUi::new(app, Box::new(FakePicker::default()));
    let mut harness = builder.build_ui_state(
        move |ui, state: &mut NouraUi| {
            let _ = &keep;
            edge_to_edge(ui, state);
        },
        ui,
    );
    let controls = (platform == Platform::Linux).then(linux_controls);
    harness.state_mut().set_window_controls(controls);
    harness.input_mut().system_theme = Some(theme);
    harness
}

/// The buttons a Linux window draws with GNOME's `appmenu:minimize,close`
/// layout, the one the owner's desktop uses.
fn linux_controls() -> WindowControls {
    WindowControls {
        start: vec![],
        end: vec![WindowControl::Minimize, WindowControl::Close],
    }
}

fn welcome(how: Draw) -> Option<Scene> {
    Some(Stage::default().draw(how))
}

/// Sunday November 22 at 2 pm in Toronto, the day the studio's scenes
/// show.
const STUDIO_NOW: &str = "2026-11-22T14:00:00Z";

/// The studio's workspace: its notes, journal, reading list, projects and
/// tasks, on its day.
fn studio_stage() -> Stage {
    write_studio(Stage::workspace("Studio"))
}

/// Write the studio's files in `stage`'s workspace, and set its clock to
/// the studio's day.
fn write_studio(stage: Stage) -> Stage {
    let stage = stage.now(STUDIO_NOW);
    stage.write("Design/Website relaunch.md", RELAUNCH);
    let notes = [
        (
            "Design/Type specimens.md",
            "b",
            "Type specimens",
            "Sizes, weights and tracking.",
        ),
        (
            "Design/Brand colors.md",
            "c",
            "Brand colors",
            "The palette.",
        ),
        ("Journal/2026-11-20.md", "d", "Thursday", "Review day."),
        ("Journal/2026-11-21.md", "e", "Friday", "Quiet."),
        (
            "Reading/The shape of design.md",
            "f",
            "The shape of design",
            "Frank Chimero.",
        ),
        ("Meeting notes.md", "g", "Meeting notes", "Weekly sync."),
    ];
    for (path, id, title, body) in notes {
        stage.write(path, &note(id, &format!("# {title}\n\n{body}\n")));
    }
    stage.write(
        "Ideas.md",
        &note(
            "h",
            "A note with no heading shows its name above the text.\n\n\
             - A quieter empty state for the inbox\n\
             - Keyboard shortcuts on the welcome screen\n",
        ),
    );
    stage.write(
        "Projects/Studio admin/Studio admin.md",
        "---\nid: project_01jbcdefghjkmnpqrstvwxyz0b\ntype: project\nstatus: active\n\
         created: 2026-09-01T10:00:00Z\nupdated: 2026-11-19T15:00:00Z\n---\n\
         Invoices, renewals and supplies.\n",
    );
    stage.write(
        "Projects/Spring launch/Spring launch.md",
        "---\nid: project_01jbcdefghjkmnpqrstvwxyz0a\ntype: project\nstatus: active\n\
         created: 2026-10-20T10:00:00Z\nupdated: 2026-11-20T16:30:00Z\n---\n\
         The new website, live with the spring catalogue.\n",
    );
    for (id, title, properties, body) in STUDIO_TASKS {
        stage.write(&format!("Tasks/{title}.md"), &task(id, properties, body));
    }
    stage
}

fn studio(how: Draw) -> Option<Scene> {
    Some(studio_stage().draw(how))
}

/// The studio on `platform`, drawn as `how` says.
pub fn studio_on(platform: Platform, how: Draw) -> Scene {
    studio_stage().platform(platform).draw(how)
}

fn studio_plugins(how: Draw) -> Option<Scene> {
    let stage = studio_stage();
    stage.install(&[TASKS, CALENDAR, PROJECTS], true)?;
    Some(stage.draw(how))
}

/// The studio in `stage`, with four calendars and a month of events,
/// with all-day and multi-day events and a day with more events than a
/// month's cell shows.
fn write_studio_calendar(stage: Stage) -> Stage {
    let stage = write_studio(stage);
    for (id, name, color) in CALENDARS {
        stage.write(
            &format!("Calendars/{name}.md"),
            &format!("---\nid: {id}\ntype: calendar\ncolor: {color}\n---\n"),
        );
    }
    for (index, (calendar, title, start, end)) in EVENTS.into_iter().enumerate() {
        let time = |at: &str| {
            if at.contains('T') {
                format!("{at}:00-05:00")
            } else {
                at.to_owned()
            }
        };
        stage.write(
            &format!("Events/{title}.md"),
            &format!(
                "---\nid: event_01jbcdefghjkmnpqrstvw{index:05}\ntype: event\n\
                 calendar: {}\nstart: {}\nend: {}\n---\n",
                CALENDARS[calendar].0,
                time(start),
                time(end)
            ),
        );
    }
    stage
}

fn studio_calendar(how: Draw) -> Option<Scene> {
    let stage = write_studio_calendar(Stage::workspace("Studio"));
    stage.install(&[TASKS, CALENDAR], true)?;
    Some(stage.draw(how))
}

/// Where the Noura binary sits in a Mac install, which Settings' MCP
/// configuration names.
const MAC_PROGRAM: &str = "/Applications/Noura.app/Contents/MacOS/noura";

/// The website's window on the studio's calendar workspace in `stage`:
/// a macOS window with Tasks, Calendar, Projects and AI on, Dictation and
/// Transcription installed but off, `answers` as the AI provider, and
/// the MCP server installed. `None` when a plugin isn't built.
pub fn website(how: Draw, stage: Stage, answers: Answers) -> Option<Scene> {
    let stage = write_studio_calendar(stage).platform(Platform::MacOs);
    stage.install(&[TASKS, CALENDAR, PROJECTS, CHAT, ORBS], true)?;
    stage.install(&[DICTATION, TRANSCRIPTION], false)?;
    set_up_provider(stage.app_data());
    let stage = stage.on_launch(move |app| {
        app.set_ai_client(Arc::new(answers));
        let probe = FakeProbe(Ok("noura 0.8.2".into()));
        app.set_mcp_server(Ok(MAC_PROGRAM.into()), Arc::new(probe));
    });
    Some(stage.draw(how))
}

/// The website's answer to "What's left before the website relaunch?",
/// from the relaunch note and the studio's tasks.
const ANSWER: &str = "Going by **Website relaunch** and your tasks, four things \
stand between you and launch:\n\n\
1. **Send the sitemap to the studio**, four days late\n\
2. **Book the photographer**, due today\n\
3. **Prototype the product grid**, with Theo\n\
4. **Audit the journal links**, by December 2\n\n\
I'll add a task to settle the `/shop` redirects and analytics.";

/// What the AI says once it created the task [`ANSWER`] promises.
const ADDED: &str = "Added **Settle the shop redirects and analytics**, due tomorrow.";

/// The answers the website's screenshots show.
fn website_answers() -> Answers {
    Answers::new(
        ANSWER,
        (
            "tasks/Settle the shop redirects and analytics.md",
            "---\ntype: task\nstatus: todo\npriority: high\ndue: 2026-11-23\n---\n",
        ),
        ADDED,
    )
}

fn website_note(how: Draw) -> Option<Scene> {
    let mut scene = website(how, Stage::workspace("Studio"), website_answers())?;
    open_relaunch_note(&mut scene.harness);
    Some(scene)
}

/// Open the Design, Journal and Reading folders, and keep three notes open
/// in tabs, as in a day's work, with Website relaunch showing. The note's
/// row keeps the keyboard, so the editor shows no caret; focus rings show
/// only after a key press, and none came yet.
pub fn open_relaunch_note(harness: &mut Ui) {
    for folder in ["Design", "Journal", "Reading"] {
        harness
            .get_by_role_and_label(Role::TreeItem, folder)
            .click();
        settle(harness);
    }
    for note in ["Type specimens", "Meeting notes", "Website relaunch"] {
        harness
            .get_by_role_and_label(Role::TreeItem, note)
            .click_modifiers(Modifiers::COMMAND);
        settle(harness);
    }
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::MultilineTextInput, "Note text")
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::TreeItem, "Website relaunch")
        .focus();
    settle(harness);
}

/// A provider that answers with `text` a few words at a time, then writes
/// a task's file, as a plain chat adds one: `task` is its path and
/// content. Its next answer is `follow_up`, and later ones say Done.
pub struct Answers {
    text: &'static str,
    task: (&'static str, &'static str),
    follow_up: &'static str,
    requests: AtomicUsize,
}

impl Answers {
    pub fn new(
        text: &'static str,
        task: (&'static str, &'static str),
        follow_up: &'static str,
    ) -> Self {
        Self {
            text,
            task,
            follow_up,
            requests: AtomicUsize::new(0),
        }
    }
}

impl AiStreamer for Answers {
    fn stream(
        &self,
        _request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = app_core::ai_client::Result<AiProviderEventStream>> + Send + '_>>
    {
        let index = self.requests.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move {
            let text = match index {
                0 => self.text,
                1 => self.follow_up,
                _ => "Done.",
            };
            let mut events: Vec<_> = text
                .split_inclusive(' ')
                .map(|words| AiProviderStreamEvent::TextDelta(words.to_owned()))
                .collect();
            let tool_calls = if index == 0 {
                vec![AiToolCall {
                    call_id: "call_1".into(),
                    name: "write".into(),
                    arguments: serde_json::json!({
                        "path": self.task.0,
                        "content": self.task.1,
                    }),
                }]
            } else {
                Vec::new()
            };
            events.push(AiProviderStreamEvent::Completed {
                usage: None,
                stop_reason: None,
                tool_calls,
            });
            let stream: AiProviderEventStream =
                Box::pin(futures::stream::iter(events.into_iter().map(Ok)));
            Ok(stream)
        })
    }
}

fn pdf_tall(how: Draw) -> Option<Scene> {
    let stage = Stage::workspace("Reading");
    stage.copy_fixture("pdf/tall.pdf", "tall.pdf").write(
        "Saved page.md",
        &note(
            "a",
            "# Saved page\n\nThe article, as saved.\n\n![[tall.pdf]]\n",
        ),
    );
    Some(stage.draw(how))
}

fn pdf_text(how: Draw) -> Option<Scene> {
    let stage = Stage::workspace("Reading");
    stage
        .copy_fixture("pdf/text.pdf", "text.pdf")
        .write("Plan.md", &note("a", "# Plan\n\nTo read.\n"));
    Some(stage.draw(how))
}

/// Open the rail's page `page` and wait until the node `role` labeled
/// `ready` shows.
pub fn open_rail_page(harness: &mut Ui, page: &str, role: Role, ready: &str) {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, page)
        .click();
    wait_until(harness, |harness| {
        harness.query_by_role_and_label(role, ready).is_some()
    });
}

fn tasks_page(how: Draw) -> Option<Scene> {
    let stage = Stage::workspace("Garden");
    stage
        .write(
            "tasks/Water the beds.md",
            &task(
                "a",
                "status: todo\npriority: medium\ndue: 2020-01-06\n",
                "Notes.\n",
            ),
        )
        .write(
            "tasks/Read the manual.md",
            &task("b", "status: todo\npriority: high\n", "Notes.\n"),
        )
        .write("projects/Garden/Garden.md", &project("h", "Overview.\n"))
        .install(&[TASKS], true)?;
    let mut scene = stage.draw(how);
    open_rail_page(&mut scene.harness, "Tasks", Role::ListBox, "Views");
    Some(scene)
}

fn projects_board(how: Draw) -> Option<Scene> {
    let stage = Stage::workspace("Garden");
    let task = |id: &str, properties: &str| {
        task(
            id,
            &format!("{properties}project: '[[Garden]]'\n"),
            "Notes.\n",
        )
    };
    stage
        .write(
            "projects/Garden/Garden.md",
            &project("h", "Grow vegetables.\n"),
        )
        .write("projects/Garden/Soil.md", &note("a", "Loam.\n"))
        .write(
            "tasks/Water.md",
            &task("a", "status: todo\npriority: medium\nkanban_order: a0\n"),
        )
        .write(
            "tasks/Weed.md",
            &task("b", "status: todo\npriority: high\nkanban_order: a1\n"),
        )
        .write(
            "tasks/Rake.md",
            &task("c", "status: in-progress\npriority: medium\n"),
        )
        .install(&[TASKS, PROJECTS], true)?;
    let mut scene = stage.draw(how);
    open_rail_page(&mut scene.harness, "Projects", Role::Group, "Task board");
    Some(scene)
}

/// The Home calendar's ID in `calendar-page`.
pub const HOME_CALENDAR: &str = "calendar_01jbcdefghjkmnpqrstvwxyz0e";

/// A task at 9:00, a three-day retreat, the calendars Home and Work with a
/// dentist's appointment in Work at 10:00 on Thursday, and a meeting with
/// Ada and Grace at 10:00 on Friday, at 11:00 on Wednesday 21 October
/// 2026 in Toronto.
fn calendar_page(how: Draw) -> Option<Scene> {
    let stage = Stage::workspace("Garden").now("2026-10-21T15:00:00Z");
    stage
        .write(
            "tasks/Standup.md",
            &task(
                "a",
                "status: todo\npriority: high\n\
                 start: 2026-10-21T13:00:00Z\nend: 2026-10-21T13:30:00Z\n",
                "Notes.\n",
            ),
        )
        .write(
            "Retreat.md",
            "---\nid: project_01jbcdefghjkmnpqrstvwxyz0b\ntype: project\nstatus: active\n\
             start: 2026-10-19\nend: 2026-10-22\n\
             created: 2026-10-01T10:00:00Z\nupdated: 2026-10-01T10:00:00Z\n---\nOverview.\n",
        )
        .write(
            "Calendars/Work.md",
            "---\nid: calendar_01jbcdefghjkmnpqrstvwxyz0c\ntype: calendar\ncolor: green\n---\n",
        )
        .write(
            "Calendars/Home.md",
            &format!("---\nid: {HOME_CALENDAR}\ntype: calendar\ncolor: blue\n---\n"),
        )
        .write(
            "Meetings/Sync.md",
            "---\nid: transcription_01jbcdefghjkmnpqrstvwxyz0f\ntype: transcription\n\
             start: 2026-10-23T14:00:00Z\nend: 2026-10-23T14:30:00Z\nattendees:\n- Ada\n- Grace\n---\n",
        )
        .write(
            "Events/Dentist.md",
            "---\nid: event_01jbcdefghjkmnpqrstvwxyz0d\ntype: event\n\
             calendar: calendar_01jbcdefghjkmnpqrstvwxyz0c\nstart: 2026-10-22T14:00:00Z\n\
             end: 2026-10-22T15:00:00Z\n---\n",
        )
        .install(&[TASKS, CALENDAR], true)?;
    let mut scene = stage.draw(how);
    open_rail_page(&mut scene.harness, "Calendar", Role::Grid, "Calendar");
    Some(scene)
}

/// The note the studio's scenes open: Website relaunch, with headings,
/// lists, a checklist, a quote and inline styles.
const RELAUNCH: &str = "---\nid: note_01jbcdefghjkmnpqrstvwxyz0a\ntype: note\n\
created: 2026-11-02T10:00:00Z\nupdated: 2026-11-20T16:30:00Z\n---\n\
# Website relaunch\n\n\
The new site goes live with the spring catalogue. This note keeps the plan, \
the open questions and what we decided in Thursday's review, so anyone joining \
can catch up in five minutes.\n\n\
## Goals\n\n\
- Cut the home page to one clear story and a single call to action\n\
- Load in under a second on a phone over 4G\n\
- Move the journal off the old CMS without breaking a single link\n\
- Give every catalogue photo real alt text\n\n\
## Timeline\n\n\
1. Content audit and sitemap, by **November 28**\n\
2. Design review with the studio\n\
3. Build, then a week of *quiet* launch\n\n\
## Open questions\n\n\
- [x] Who owns the photography budget?\n\
- [ ] Do we keep the `/shop` redirects?\n\
- [ ] Which analytics, if any\n\n\
> Ship the smallest site that tells the story well, then listen.\n\n\
### Notes from the review\n\n\
Mara liked the quieter type but asked for more contrast on the captions. \
Theo will prototype the product grid at two densities so we can compare them \
side by side before the next review.\n";

/// The studio's tasks: (ID suffix, title, properties, body).
const STUDIO_TASKS: [(&str, &str, &str, &str); 15] = [
    (
        "a",
        "Send the sitemap to the studio",
        "status: todo\npriority: high\ndue: 2026-11-18\nproject: '[[Spring launch]]'\n",
        "Final sitemap from the content audit, with the journal's sections.\n",
    ),
    (
        "b",
        "Book the photographer",
        "status: todo\npriority: medium\ndue: 2026-11-22\nproject: '[[Spring launch]]'\n",
        "",
    ),
    (
        "c",
        "Draft the launch email",
        "status: todo\npriority: low\ndue: 2026-11-26\nproject: '[[Spring launch]]'\n",
        "",
    ),
    (
        "d",
        "Audit the journal links",
        "status: todo\npriority: medium\nassignee: Mara\ndue: 2026-12-02\nproject: '[[Spring launch]]'\n",
        "",
    ),
    (
        "e",
        "Pick an analytics tool",
        "status: todo\ndue: 2026-11-27\nproject: '[[Spring launch]]'\n",
        "",
    ),
    (
        "f",
        "Order sample prints",
        "status: done\ncompleted: 2026-11-19T15:00:00Z\nproject: '[[Studio admin]]'\n",
        "",
    ),
    (
        "g",
        "Prototype the product grid",
        "status: in-progress\npriority: high\nassignee: Theo\ndue: 2026-11-23\nproject: '[[Spring launch]]'\n",
        "Three and four columns on the catalogue page, with and without prices \
         under the photos. Print both for Monday's review.\n",
    ),
    (
        "h",
        "Raise the contrast on the captions",
        "status: todo\npriority: medium\nassignee: Mara\ndue: 2026-11-24\nproject: '[[Spring launch]]'\n",
        "Mara's note from the review: the grey captions fail on the cream background.\n",
    ),
    (
        "j",
        "Renew the studio domain",
        "status: todo\npriority: urgent\ndue: 2026-11-25\nproject: '[[Studio admin]]'\n",
        "",
    ),
    (
        "k",
        "Write alt text for the catalogue photos",
        "status: todo\npriority: low\ndue: 2026-11-30\nproject: '[[Spring launch]]'\n",
        "",
    ),
    (
        "m",
        "Invoice the November retainer",
        "status: todo\npriority: medium\ndue: 2026-11-30\nproject: '[[Studio admin]]'\n",
        "",
    ),
    (
        "n",
        "Map the old journal URLs to the new ones",
        "status: todo\npriority: medium\ndue: 2026-12-04\nproject: '[[Spring launch]]'\n",
        "",
    ),
    (
        "p",
        "Finish the content audit",
        "status: done\npriority: high\ncompleted: 2026-11-20T17:00:00Z\nproject: '[[Spring launch]]'\n",
        "",
    ),
    (
        "q",
        "Export the brand colors for the developers",
        "status: done\ncompleted: 2026-11-21T11:00:00Z\n",
        "",
    ),
    (
        "r",
        "Back up the photo archive",
        "status: todo\npriority: low\ndue: 2026-12-01\nproject: '[[Studio admin]]'\n",
        "",
    ),
];

/// The calendars of the calendar fixture: (ID, name, color).
const CALENDARS: [(&str, &str, &str); 4] = [
    ("calendar_01jbcdefghjkmnpqrstvwxyz0a", "Personal", "purple"),
    ("calendar_01jbcdefghjkmnpqrstvwxyz0b", "Family", "yellow"),
    ("calendar_01jbcdefghjkmnpqrstvwxyz0c", "Work", "blue"),
    ("calendar_01jbcdefghjkmnpqrstvwxyz0d", "Holidays", "red"),
];

/// The events of the calendar fixture, in Toronto's time in November:
/// (calendar, title, start, end). A date start makes an all-day event.
const EVENTS: [(usize, &str, &str, &str); 30] = [
    (
        2,
        "Bring the laptop in",
        "2026-11-04T09:00",
        "2026-11-04T09:30",
    ),
    (2, "Studio meeting", "2026-11-04T14:00", "2026-11-04T15:00"),
    (2, "Course sign-up", "2026-11-05T10:00", "2026-11-05T10:30"),
    (
        0,
        "Pottery class sign-up",
        "2026-11-05T18:00",
        "2026-11-05T18:30",
    ),
    (
        2,
        "Finish the Figma mockups",
        "2026-11-08T13:00",
        "2026-11-08T16:00",
    ),
    (
        2,
        "Ideation workshop",
        "2026-11-10T09:00",
        "2026-11-10T12:00",
    ),
    (3, "Remembrance Day", "2026-11-11", "2026-11-12"),
    (0, "Coffee with Sam", "2026-11-13T10:00", "2026-11-13T11:00"),
    (
        2,
        "Prepare the interview",
        "2026-11-16T15:00",
        "2026-11-16T16:00",
    ),
    (
        0,
        "Remote management class",
        "2026-11-19T18:00",
        "2026-11-19T20:00",
    ),
    (2, "Solo work block", "2026-11-20T09:00", "2026-11-20T12:00"),
    (1, "Brunch at Mom's", "2026-11-22T11:00", "2026-11-22T13:00"),
    (2, "Interview", "2026-11-23T09:00", "2026-11-23T10:00"),
    (2, "Design review", "2026-11-23T09:30", "2026-11-23T11:00"),
    (0, "Dentist", "2026-11-23T12:30", "2026-11-23T13:30"),
    (
        0,
        "Call the plumber",
        "2026-11-23T15:00",
        "2026-11-23T15:30",
    ),
    (0, "Gym", "2026-11-23T17:30", "2026-11-23T18:30"),
    (1, "Dinner with Ana", "2026-11-23T19:00", "2026-11-23T21:00"),
    (1, "Mom's birthday", "2026-11-25", "2026-11-26"),
    (0, "Cabin trip", "2026-11-26", "2026-11-29"),
    (
        2,
        "Quarterly planning",
        "2026-11-27T10:00",
        "2026-11-27T12:00",
    ),
    (1, "Dad's party", "2026-11-29", "2026-11-30"),
    (
        2,
        "Final presentation",
        "2026-12-01T10:00",
        "2026-12-01T11:00",
    ),
    (
        2,
        "Project report due",
        "2026-12-02T17:00",
        "2026-12-02T17:30",
    ),
    (
        2,
        "Presentation rehearsal",
        "2026-12-03T09:00",
        "2026-12-03T10:00",
    ),
    (
        0,
        "Pay the hydro bill",
        "2026-12-03T12:00",
        "2026-12-03T12:30",
    ),
    (1, "Dinner with Dad", "2026-12-04T18:30", "2026-12-04T20:30"),
    (2, "Team project", "2026-12-05T10:00", "2026-12-05T12:00"),
    (2, "Typography exam", "2026-12-08T09:00", "2026-12-08T12:00"),
    (
        2,
        "Interaction exam",
        "2026-12-09T09:00",
        "2026-12-09T12:00",
    ),
];
