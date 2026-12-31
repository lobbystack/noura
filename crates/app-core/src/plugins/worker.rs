//! The thread each running plugin's calls run on, so a plugin that loops,
//! allocates or crashes never holds up a window. The service sends it
//! jobs; it calls the plugin, draws the plugin's views and sends back what
//! changed. The views on screen go first, so what you did shows without
//! waiting for the others, which draw once no other job waits.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, TryRecvError},
    },
    time::{Duration, Instant},
};

use local_core::{EntryListing, WorkspaceEntry, WorkspaceEntryKind};
use plugin_host::{
    Command, EntryChange, Event, Health, InboxSection, Page, PluginError, RunningPlugin,
    ServiceError, Surface, View, ViewKind, ViewNode, VirtualRow,
};

use super::{
    PluginView, Wake,
    concern::Known,
    navigation::{Navigator, Opening, Stayed},
    shown::Shown,
    ticks::{Ticks, Written},
};
use crate::{EntryMove, Span, session::WindowKey};

/// How long the views nobody looks at wait while other jobs keep coming.
const PUT_OFF_FOR: Duration = Duration::from_secs(1);

/// How many fields [`Texts`] remembers of each kind.
const MOST_TEXTS: usize = 100;

/// What the plugin's fields held, by node ID.
#[derive(Default)]
pub(super) struct Texts {
    /// The text you last sent from each, by the window you typed it in.
    sent: HashMap<(Option<WindowKey>, String), String>,
    /// What each field that names its object showed last.
    drawn: HashMap<String, DrawnField>,
    /// The popovers each page showed last, by the plugin's ID for the page.
    popovers: HashMap<String, Vec<String>>,
}

/// What you did that a plugin answers with a question: it opened a popover
/// and wrote nothing yet.
enum Asked {
    /// You moved this entry of a calendar grid.
    Move(EntryMove),
    /// You pressed a button. The only one that changes dates is Delete:
    /// anything else that does is a field, which you change.
    Press,
}

/// Something you did on a page, told once the page drew again.
struct Acted {
    /// The page, by the plugin's ID for it and by the rail's.
    page: String,
    on: String,
    window: Option<WindowKey>,
    /// You pressed a button.
    pressed: bool,
    /// You pressed, changed or moved something, so a question that's open
    /// afterwards is about that.
    changes: bool,
    /// The window heard of what was written for it already.
    told: bool,
    /// What this answers.
    answers: Option<Asked>,
    written: Vec<Written>,
    /// The popovers the page showed when you did it.
    open: Vec<String>,
}

/// A change to the dates of a series that its file has, while its plugin
/// still asks which others it's for. Nothing says it's done until the
/// question closes.
struct Held {
    page: String,
    on: String,
    window: Option<WindowKey>,
    /// The question.
    popover: String,
    /// The question is still about this change, not one you made after it.
    own: bool,
}

struct DrawnField {
    text: String,
    /// The revision of the object's file by then.
    revision: Option<String>,
}

/// The fields under `node` that name their object: each one's node ID, that
/// object and the text it shows.
fn named_fields<'a>(node: &'a ViewNode, found: &mut Vec<(&'a str, &'a str, &'a str)>) {
    if let ViewKind::Editable { value, .. } | ViewKind::NameField { value, .. } = &node.kind
        && let Some(object) = crate::app::object_named(&node.id)
    {
        found.push((&node.id, object, value));
    }
    for child in &node.children {
        named_fields(child, found);
    }
}

/// Something for a running plugin to do.
pub(super) enum Job {
    /// Ask what the plugin registers under each capability, then draw
    /// its views.
    Refresh,
    /// Tell the plugin about `event` at `surface`, which you did in the
    /// window given, then draw its views. Text it sends goes with the text
    /// you typed it over, and stays away from the plugin when that one
    /// changed since.
    Event(Surface, Event, Option<String>, Option<WindowKey>),
    /// Hand the plugin the calendar entry you moved on its page with this
    /// ID, in the window given, then draw its views. An entry that no longer
    /// is when you saw it stays, and the plugin never hears of it.
    EntryMoved(String, Box<(EntryMove, EntryChange)>, WindowKey),
    /// Run the command palette's command `id`, which you ran in the window
    /// given, then draw its views.
    Command(String, Option<WindowKey>),
    /// Draw the plugin's views again.
    Redraw,
    /// Files changed, or a page that missed such a change came on screen:
    /// draw the plugin's views again, without the pages nobody looks at.
    /// A change that can't concern the plugin draws nothing.
    FilesChanged,
    /// Draw only the page with this ID again, as it asked to be.
    Page(String),
    /// Hand the plugin a kernel event, such as a shortcut press, which
    /// counts as something you did, then draw its views.
    Kernel(plugin_host::KernelEvent),
    /// Draw the properties panel of the object with this ID, whose file
    /// has this revision.
    Panel(String, String),
    /// Tell the plugin about `event` in the properties panel of the object
    /// with this ID, which you did in the window given, then draw that
    /// panel and its views again. Text goes as in [`Self::Event`].
    PanelEvent(String, Event, Option<String>, Option<WindowKey>),
    /// The plugin's settings in this scope may have changed from outside
    /// it: tell the plugin when they did, then draw its views again.
    ConfigChanged(plugin_host::ConfigScope),
    /// Re-query upcoming reminders from the plugin (e.g. hourly window advance).
    RefreshReminders,
    /// You clicked a reminder notification or one of its actions.
    ReminderActed {
        id: String,
        object: String,
        action: Option<String>,
    },
    /// Fetch `count` rows from `start` of the virtual list `node` on the
    /// page `page`, for the views drawn `drawn` times.
    Rows {
        page: String,
        node: String,
        start: u32,
        count: u32,
        drawn: u64,
    },
}

impl Job {
    /// The job's name in the log.
    fn name(&self) -> &'static str {
        match self {
            Self::Refresh => "refresh",
            Self::Event(..) => "event",
            Self::EntryMoved(..) => "entry-moved",
            Self::Command(..) => "command",
            Self::Redraw => "redraw",
            Self::FilesChanged => "files-changed",
            Self::Page(_) => "page",
            Self::Kernel(_) => "kernel-event",
            Self::Panel(..) => "panel",
            Self::PanelEvent(..) => "panel-event",
            Self::Rows { .. } => "rows",
            Self::ConfigChanged(_) => "config-changed",
            Self::RefreshReminders => "refresh-reminders",
            Self::ReminderActed { .. } => "reminder-acted",
        }
    }
}

/// Rows the plugin returned for a virtual list, or why it couldn't.
pub(super) struct RowsFetched {
    pub(super) page: String,
    pub(super) node: String,
    pub(super) start: u32,
    pub(super) count: u32,
    pub(super) drawn: u64,
    pub(super) rows: Result<Vec<VirtualRow>, String>,
}

/// A properties panel the plugin drew.
#[derive(Default)]
pub(super) struct PanelDrawn {
    pub(super) object: String,
    /// The revision of the object's file it was asked to draw, or none
    /// when it drew the panel right after a press there.
    pub(super) revision: Option<String>,
    /// The panel, or none when it can't show or holds nothing.
    pub(super) view: Option<View>,
    /// Why a dev mode plugin's panel can't show.
    pub(super) problem: Option<String>,
    /// Why a dev mode plugin failed to handle the press.
    pub(super) press_problem: Option<String>,
}

/// A tool a plugin offers, with its schema compiled.
#[derive(Clone)]
pub(super) struct ToolEntry {
    pub(super) name: String,
    pub(super) description: String,
    pub(super) input_schema: String,
    pub(super) validator: Arc<jsonschema::Validator>,
    /// The manifest lists it under the `tools` capability's `read-only`
    /// and you approved that: it only reads the workspace.
    pub(super) read_only: bool,
    /// What it says it does beyond answering.
    pub(super) effect: Option<plugin_host::ToolEffect>,
    /// Whether it performs its effect once per idempotency key.
    pub(super) idempotency: Option<plugin_host::ToolIdempotency>,
}

/// What a plugin registered under its registration capabilities.
#[derive(Clone, Default)]
pub(super) struct Registrations {
    pub(super) pages: Vec<Page>,
    /// The commands it adds to the command palette.
    pub(super) commands: Vec<Command>,
    pub(super) sections: Vec<InboxSection>,
    /// The title of its page in Settings.
    pub(super) settings: Option<String>,
    pub(super) tools: Vec<ToolEntry>,
}

impl Registrations {
    /// Every place the plugin draws a view.
    pub(super) fn surfaces(&self) -> Vec<Surface> {
        let pages = self.pages.iter().flat_map(|page| {
            [
                Surface::Page(page.id.clone()),
                Surface::Sidebar(page.id.clone()),
            ]
        });
        let sections = self
            .sections
            .iter()
            .map(|section| Surface::InboxSection(section.id.clone()));
        let settings = self.settings.iter().map(|_| Surface::Settings);
        pages.chain(sections).chain(settings).collect()
    }

    /// Keep only what the plugin may still register, after you revoked a
    /// capability.
    pub(super) fn keep(&mut self, holds: impl Fn(&str) -> bool) {
        if !holds("views") {
            self.pages.clear();
        }
        if !holds("commands") {
            self.commands.clear();
        }
        if !holds("inbox-sections") {
            self.sections.clear();
        }
        if !holds("settings") {
            self.settings = None;
        }
        if !holds("tools") {
            self.tools.clear();
        }
    }
}

/// What a job changed, for the service to show.
pub(super) struct Outcome {
    pub(super) id: String,
    /// Which start of the plugin ran the job. The service ignores an
    /// outcome from a start it replaced.
    pub(super) generation: u64,
    /// How many jobs this finishes: none while a job's other views still
    /// draw.
    pub(super) finished: usize,
    /// New registrations, after [`Job::Refresh`].
    pub(super) registrations: Option<Registrations>,
    /// Updated palette commands when an action added or removed commands
    /// (such as Start/Stop Transcription).
    pub(super) commands: Option<Vec<Command>>,
    /// Why Noura didn't add some of the object types the plugin
    /// registered, after [`Job::Refresh`].
    pub(super) refused_types: Option<Vec<String>>,
    /// The views the job drew, or none when it only drew a panel.
    pub(super) views: Option<Drawn>,
    /// The page drawn alone after [`Job::Page`], by its ID.
    pub(super) page: Option<(String, PluginView)>,
    /// The properties panel the job drew.
    pub(super) panel: Option<PanelDrawn>,
    /// The rows of a virtual list the job fetched.
    pub(super) rows: Option<RowsFetched>,
    /// The plugin ran code that may have written files: it handled an
    /// event or ran a command.
    pub(super) acted: bool,
    /// The plugin's panels draw again though it didn't act, as when its
    /// recording's text changed.
    pub(super) panels_again: bool,
    /// Whether a [`Job::Refresh`] registration pass aborted due to a failure,
    /// leaving registrations incomplete until a later refresh or restart.
    pub(super) refresh_failed: bool,
    pub(super) health: Health,
    /// Why the job's event or command failed: the view the event happened
    /// in, or none for a command, and the reason in words.
    pub(super) failed: Option<(Option<Surface>, String)>,
}

/// The views a job drew.
pub(super) struct Drawn {
    pub(super) views: BTreeMap<Surface, PluginView>,
    /// The views it left as they were: pages nobody looks at, and what
    /// another outcome of the job brings.
    pub(super) skipped: Vec<Surface>,
}

/// The views the last jobs changed that aren't on screen, still to draw.
#[derive(Default)]
struct PutOff {
    surfaces: Vec<Surface>,
    /// The jobs that finish once these are drawn.
    jobs: usize,
    since: Option<Instant>,
}

impl PutOff {
    /// Whether they waited long enough to draw before the next job.
    fn is_due(&self) -> bool {
        self.since
            .is_some_and(|since| since.elapsed() >= PUT_OFF_FOR)
    }
}

/// What a plugin was doing when it failed.
#[derive(Clone, Copy)]
pub(super) enum Doing {
    Drawing,
    Handling,
    Running,
    Listing,
}

/// The worker's half of a running plugin.
pub(super) struct Worker {
    pub(super) id: String,
    pub(super) generation: u64,
    pub(super) plugin: Arc<RunningPlugin>,
    /// What the plugin asks windows to show, which only calls that answer
    /// what you did may use.
    pub(super) navigator: Arc<Navigator>,
    /// What plugins write while they answer something you did.
    pub(super) ticks: Arc<Ticks>,
    pub(super) jobs: Receiver<Job>,
    pub(super) outcomes: Sender<Outcome>,
    pub(super) wake: Option<Wake>,
    /// Set while a [`Job::Redraw`] waits, so the service queues no more.
    pub(super) redraw_queued: Arc<AtomicBool>,
    /// The same for a [`Job::FilesChanged`].
    pub(super) files_queued: Arc<AtomicBool>,
    /// Set when the plugin draws after the next [`Job::FilesChanged`]
    /// whether or not the change can concern it.
    pub(super) draws_anyway: Arc<AtomicBool>,
    /// Which of the plugin's pages are on screen.
    pub(super) shown: Arc<Shown>,
    /// The open workspace, whose work each job's log line counts.
    pub(super) workspace: Option<Arc<crate::Workspace>>,
    /// The plugin's settings, which tell whether a change came from
    /// outside it.
    pub(super) settings: Arc<super::config::PluginSettings>,
    /// You install its builds from a folder, as its author does, so its
    /// page in Settings says why a properties panel fails.
    pub(super) dev: bool,
    /// Scheduled reminders coordinator when the host provides one.
    pub(super) reminders: Option<Arc<crate::reminders::ReminderScheduler>>,
    pub(super) texts: RefCell<Texts>,
}

impl Worker {
    /// Take jobs until the service drops the plugin.
    pub(super) fn run(self) {
        let mut registrations = Registrations::default();
        let mut put_off = PutOff::default();
        let mut known = self.workspace.clone().map(Known::new);
        // The last views it drew hold an error, so any change draws again.
        let mut views_failed = false;
        // What you did last, by its page, while its plugin asks about it.
        let mut asked: Option<(String, Asked)> = None;
        let mut held: Option<Held> = None;
        loop {
            let waiting = if put_off.surfaces.is_empty() {
                self.jobs.recv().map_err(|_| TryRecvError::Disconnected)
            } else if put_off.is_due() {
                Err(TryRecvError::Empty)
            } else {
                self.jobs.try_recv()
            };
            let job = match waiting {
                Ok(job) => job,
                Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => {
                    if !self.draw_put_off(&registrations, std::mem::take(&mut put_off)) {
                        return;
                    }
                    continue;
                }
            };
            #[cfg(feature = "test-hooks")]
            while self.shown.paused.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            let started = Instant::now();
            let before = self.work();
            let name = job.name();
            let mut registered = None;
            let mut updated_commands = None;
            let mut refused_types = None;
            let mut failed = None;
            let mut refresh_failed = false;
            let mut page = None;
            let mut panel = None;
            let mut rows = None;
            let mut changed_elsewhere = None;
            let mut acted = true;
            let mut draws = true;
            let mut panels_again = false;
            let mut acted_here: Option<Acted> = None;
            let files_changed = matches!(job, Job::FilesChanged);
            // New registrations show with every view they add.
            let refreshes = matches!(job, Job::Refresh);
            let acted_on = match &job {
                Job::Event(surface, ..) => Some(surface.clone()),
                Job::EntryMoved(page, ..) => Some(Surface::Page(page.clone())),
                _ => None,
            };
            match job {
                Job::Refresh => {
                    acted = false;
                    panels_again = true;
                    let (refused, failed_types, types_error) = register_object_types(&self.plugin);
                    refused_types = Some(refused);
                    if failed_types {
                        draws = false;
                        views_failed = true;
                        refresh_failed = true;
                        failed = types_error.map(|message| (None, message));
                    } else {
                        let (reg, failed_register, register_error) = register(&self.plugin);
                        registrations = reg;
                        registered = Some(registrations.clone());
                        if failed_register {
                            draws = false;
                            views_failed = true;
                            refresh_failed = true;
                            failed = register_error.map(|message| (None, message));
                        }
                    }
                }
                Job::Page(id) => {
                    acted = false;
                    draws = false;
                    let surface = Surface::Page(id.clone());
                    page = self
                        .draw(vec![surface])
                        .into_values()
                        .next()
                        .map(|view| (id, view));
                    views_failed |= page.as_ref().is_some_and(|(_, view)| view.is_err());
                }
                Job::Panel(object, revision) => {
                    acted = false;
                    draws = false;
                    panel = Some(PanelDrawn {
                        revision: Some(revision),
                        ..self.draw_panel(object)
                    });
                }
                Job::Rows {
                    page,
                    node,
                    start,
                    count,
                    drawn,
                } => {
                    acted = false;
                    draws = false;
                    let fetched = self
                        .plugin
                        .rows(&page, &node, start, count)
                        .map_err(|error| {
                            tracing::warn!(%error, "a plugin failed to list rows");
                            failure_message(&error, Doing::Listing)
                        });
                    rows = Some(RowsFetched {
                        page,
                        node,
                        start,
                        count,
                        drawn,
                        rows: fetched,
                    });
                }
                Job::PanelEvent(object, event, over, origin) => {
                    self.navigator.set_origin(origin);
                    self.ticks.listen();
                    let now = || self.draw_panel(object.clone()).view;
                    let handled = if let Some(typed) =
                        self.changed_elsewhere(&event, over, origin, Some(&object), now)
                    {
                        changed_elsewhere = Some((origin, typed));
                        Ok(())
                    } else {
                        self.save(&event, Some(&object), || {
                            self.plugin.handle_panel_event(&object, &event)
                        })
                    };
                    self.say_repeated(None, self.ticks.take());
                    self.navigator.set_origin(None);
                    let failure = handled.err().map(|error| {
                        tracing::warn!(plugin = %self.id, %error, "a plugin failed to handle a press in a panel");
                        failure_message(&error, Doing::Handling)
                    });
                    panel = Some(PanelDrawn {
                        press_problem: failure.filter(|_| self.dev),
                        ..self.draw_panel(object)
                    });
                }
                Job::Kernel(event) => {
                    self.navigator.set_kernel(true);
                    let handled = self.plugin.handle_kernel_event(&event);
                    self.navigator.set_kernel(false);
                    if let Err(error) = handled {
                        tracing::warn!(%error, "a plugin failed to handle a kernel event");
                        failed = Some((None, failure_message(&error, Doing::Handling)));
                    }
                }
                Job::Event(surface, event, over, origin) => {
                    self.navigator.set_origin(origin);
                    self.navigator.set_settings(surface == Surface::Settings);
                    let open = match &surface {
                        Surface::Page(page) => self.popovers(page),
                        _ => Vec::new(),
                    };
                    let ticked = match &event {
                        Event::Checked(check) if check.checked => Some(check.item.clone()),
                        _ => None,
                    };
                    self.ticks.listen();
                    let now = || {
                        let drawn = self
                            .plugin
                            .render_surfaces(std::slice::from_ref(&surface))
                            .remove(0)
                            .ok()?;
                        View::from_drawn(drawn).ok()
                    };
                    let handled = if let Some(typed) =
                        self.changed_elsewhere(&event, over, origin, None, now)
                    {
                        changed_elsewhere = Some((origin, typed));
                        Ok(())
                    } else {
                        self.save(&event, None, || {
                            self.plugin.handle_surface_event(&surface, &event)
                        })
                    };
                    let page = match &surface {
                        Surface::Page(page) | Surface::Sidebar(page) => {
                            Some(super::page_id(&self.id, page))
                        }
                        Surface::InboxSection(_) => Some(crate::FILES_PAGE.to_owned()),
                        Surface::Settings => None,
                    };
                    let mut written = self.say_repeated(page.clone(), self.ticks.take());
                    let answered = asked.take();
                    if ticked.is_none()
                        && let (Surface::Page(page), Some(on)) = (&surface, page)
                    {
                        let pressed = matches!(event, Event::Pressed(_));
                        let answers = answered.filter(|(asks, _)| *asks == on && pressed);
                        acted_here = Some(Acted {
                            page: page.clone(),
                            on,
                            window: origin,
                            pressed,
                            changes: pressed || matches!(event, Event::Changed(_)),
                            told: false,
                            answers: answers.map(|(_, asked)| asked),
                            written: std::mem::take(&mut written),
                            open,
                        });
                    }
                    if let Some(item) = ticked {
                        // An event with no window has none to tell.
                        let _ = self.navigator.request(Opening::Ticked { item, written });
                    }
                    self.navigator.set_origin(None);
                    self.navigator.set_settings(false);
                    if let Err(error) = handled {
                        tracing::warn!(%error, "a plugin failed to handle an event");
                        failed = Some((Some(surface), failure_message(&error, Doing::Handling)));
                    }
                }
                Job::EntryMoved(page, entry, origin) => {
                    let (moved, change) = *entry;
                    self.navigator.set_origin(Some(origin));
                    self.ticks.listen();
                    let answer = self.move_entry(&page, moved.from, &change);
                    let written = self.ticks.take();
                    let title = moved.title.clone();
                    let on = super::page_id(&self.id, &page);
                    acted_here = Some(Acted {
                        page: page.clone(),
                        on: on.clone(),
                        window: Some(origin),
                        pressed: false,
                        changes: true,
                        told: !written.is_empty(),
                        answers: None,
                        written: Vec::new(),
                        open: Vec::new(),
                    });
                    asked = (matches!(answer, Ok(Ok(()))) && written.is_empty())
                        .then(|| (on, Asked::Move(moved.clone())));
                    let opening = match answer {
                        Ok(Ok(())) => Some(Opening::EntryMoved {
                            page: super::page_id(&self.id, &page),
                            moved,
                            written,
                        }),
                        Ok(Err(why)) => Some(Opening::EntryStayed { title, why }),
                        Err(error) => {
                            tracing::warn!(%error, "a plugin failed to move a calendar entry");
                            let reason = failure_message(&error, Doing::Handling);
                            failed = Some((Some(Surface::Page(page)), reason));
                            None
                        }
                    };
                    if let Some(opening) = opening {
                        let _ = self.navigator.request(opening);
                    }
                    self.navigator.set_origin(None);
                }
                Job::Command(id, origin) => {
                    self.navigator.set_origin(origin);
                    let ran = self.plugin.run_command(&id, "");
                    self.navigator.set_origin(None);
                    match ran {
                        Ok(Ok(_)) => {}
                        Ok(Err(message)) => {
                            tracing::warn!(%message, "a plugin's command failed");
                            failed = Some((None, format!("Its command failed: {message}")));
                        }
                        Err(error) => {
                            tracing::warn!(%error, "a plugin failed to run a command");
                            failed = Some((None, failure_message(&error, Doing::Running)));
                        }
                    }
                }
                Job::Redraw => {
                    acted = false;
                    panels_again = true;
                    self.redraw_queued.store(false, Ordering::Relaxed);
                }
                Job::FilesChanged => {
                    acted = false;
                    // Both, always: the files known now are what the next
                    // change compares with.
                    let anyway = self.draws_anyway.swap(false, Ordering::SeqCst);
                    let concerned = known
                        .as_mut()
                        .is_none_or(|known| known.concerns(&self.plugin));
                    draws = anyway || concerned || views_failed;
                    if !draws {
                        self.files_queued.store(false, Ordering::SeqCst);
                        // One that asked before the line above queued none.
                        draws = self.draws_anyway.swap(false, Ordering::SeqCst);
                    }
                    panels_again = draws;
                }
                Job::ConfigChanged(scope) => {
                    acted = false;
                    // The plugin's own save, or a change it already loaded,
                    // isn't news to it.
                    draws = self.settings.changed_since_seen(scope);
                    if draws {
                        panels_again = true;
                        if let Err(error) = self.plugin.config_changed(scope) {
                            tracing::warn!(%error, "a plugin failed to hear its settings changed");
                        }
                    }
                }
                Job::RefreshReminders => {
                    acted = false;
                    draws = false;
                    self.refresh_reminders();
                }
                Job::ReminderActed { id, object, action } => {
                    self.navigator.set_kernel(true);
                    let handled = self.plugin.reminder_acted(&id, &object, action.as_deref());
                    self.navigator.set_kernel(false);
                    if let Err(error) = handled {
                        tracing::warn!(%error, "a plugin failed to handle a reminder action");
                        failed = Some((None, failure_message(&error, Doing::Handling)));
                    }
                }
            }
            if matches!(
                name,
                "refresh"
                    | "files-changed"
                    | "config-changed"
                    | "event"
                    | "entry-moved"
                    | "command"
                    | "reminder-acted"
            ) {
                self.refresh_reminders();
            }
            let drawing = Instant::now();
            let views = draws.then(|| {
                let all = registrations.surfaces();
                let on_screen = self.shown.on_screen(&all, acted_on.as_ref());
                let mut surfaces = self.shown.drawing(all.clone(), files_changed);
                // A page an earlier job changed still draws, though nobody
                // looks at it and a change to the files alone wouldn't.
                put_off
                    .surfaces
                    .retain(|surface| all.contains(surface) && !surfaces.contains(surface));
                if !refreshes && surfaces.iter().any(|surface| on_screen.contains(surface)) {
                    let (first, later): (Vec<_>, Vec<_>) = surfaces
                        .into_iter()
                        .partition(|surface| on_screen.contains(surface));
                    surfaces = first;
                    put_off.surfaces.extend(later);
                }
                // Only now, so a page that wants its draw queues no second.
                if files_changed {
                    self.files_queued.store(false, Ordering::SeqCst);
                }
                let skipped = all
                    .into_iter()
                    .filter(|surface| !surfaces.contains(surface))
                    .collect();
                Drawn {
                    views: self.draw(surfaces),
                    skipped,
                }
            });
            if let Some(drawn) = &views {
                views_failed = drawn.views.values().any(Result::is_err);
            }
            self.tell(acted_here, &mut asked, &mut held);
            tracing::debug!(
                plugin = %self.id,
                job = name,
                surfaces = views.as_ref().map_or(0, |drawn| drawn.views.len()),
                skipped = views.as_ref().map_or(0, |drawn| drawn.skipped.len()),
                took = ?started.elapsed(),
                drawing = ?drawing.elapsed(),
                read = ?self.work().since(before),
                put_off = put_off.surfaces.len(),
                "a plugin ran a job"
            );
            #[cfg(feature = "test-hooks")]
            if files_changed {
                self.shown.worked(started.elapsed());
            }
            let finished = if !draws {
                1
            } else if put_off.surfaces.is_empty() {
                1 + std::mem::take(&mut put_off).jobs
            } else {
                put_off.jobs += 1;
                put_off.since.get_or_insert_with(Instant::now);
                0
            };
            if acted
                && !refreshes
                && !views_failed
                && plugin_host::Capability::holds(&self.plugin.granted(), "commands")
            {
                let mut commands_failed = false;
                let mut ignored_error = None;
                let latest =
                    registered_commands(&self.plugin, &mut commands_failed, &mut ignored_error);
                if !commands_failed && latest != registrations.commands {
                    registrations.commands = latest.clone();
                    updated_commands = Some(latest);
                }
            }
            if let Some((origin, typed)) = changed_elsewhere {
                // Deliver with the refreshed view, not mid-job before draw finishes.
                self.navigator.set_origin(origin);
                let _ = self.navigator.request(Opening::ChangedElsewhere { typed });
                self.navigator.set_origin(None);
            }
            let outcome = Outcome {
                id: self.id.clone(),
                generation: self.generation,
                finished,
                registrations: registered,
                commands: updated_commands,
                refused_types,
                views,
                page,
                panel,
                rows,
                acted,
                panels_again,
                refresh_failed,
                health: self.plugin.health(),
                failed,
            };
            if !self.send(outcome) {
                return;
            }
        }
    }

    /// Query this plugin for upcoming reminders and hand them to the kernel
    /// scheduler whenever the plugin holds the `reminders` capability.
    fn refresh_reminders(&self) {
        let Some(scheduler) = &self.reminders else {
            return;
        };
        if !plugin_host::Capability::holds(&self.plugin.granted(), "reminders") {
            return;
        }
        let now = std::time::SystemTime::now();
        let (from, to) = crate::reminders::ReminderScheduler::query_window(now);
        match self.plugin.upcoming_reminders(&from, &to) {
            Ok(list) => scheduler.sync_plugin(&self.id, list, now),
            Err(error) => {
                tracing::warn!(plugin = %self.id, %error, "a plugin failed to list reminders");
            }
        }
    }

    /// Tell the window you acted in, on the rail page `page`, that what the
    /// plugins `written` there handled a date of a repeating task, if it
    /// did. Returns what's left to tell it of.
    fn say_repeated(&self, page: Option<String>, written: Vec<Written>) -> Vec<Written> {
        let repeated = written.iter().any(|written| {
            let before = written.before.as_ref();
            before
                .and_then(|before| {
                    workspace_format::repeat_log::handled_between(before, &written.after)
                })
                .is_some()
        });
        if !repeated {
            return written;
        }
        // An event with no window has none to tell.
        let _ = self.navigator.request(Opening::Repeated { page, written });
        Vec::new()
    }

    /// Tell the window you acted in what `acted` changed of the dates of a
    /// repeating event, now that its page drew again. A change whose plugin
    /// asks about it is `held` until the question closes, and what the answer
    /// writes goes with it, so one Undo takes back both. The window can undo
    /// it meanwhile, but says nothing yet.
    fn tell(
        &self,
        mut acted: Option<Acted>,
        asked: &mut Option<(String, Asked)>,
        held: &mut Option<Held>,
    ) {
        if let Some(mut waiting) = held.take() {
            let here = acted.as_mut().filter(|acted| acted.page == waiting.page);
            if self.popovers(&waiting.page).contains(&waiting.popover) {
                waiting.own &= !here.is_some_and(|acted| acted.changes);
                *held = Some(waiting);
            } else {
                let (written, quiet) = match here {
                    Some(acted) if waiting.own && acted.pressed => {
                        (std::mem::take(&mut acted.written), false)
                    }
                    // Its own notice comes next.
                    Some(acted) => (Vec::new(), acted.told || !acted.written.is_empty()),
                    None => (Vec::new(), false),
                };
                let settled = Opening::DatesSettled {
                    page: waiting.on,
                    written,
                    quiet,
                };
                self.say(waiting.window, settled);
            }
        }
        let Some(acted) = acted else {
            return;
        };
        let now = self.popovers(&acted.page);
        let opened = now.into_iter().find(|now| !acted.open.contains(now));
        let (page, written) = (acted.on, acted.written);
        if written.is_empty() {
            if acted.pressed && (opened.is_some() || held.is_some()) {
                *asked = Some((page, Asked::Press));
            }
            return;
        }
        if let Some(Asked::Move(moved)) = acted.answers {
            let moved = Opening::EntryMoved {
                page,
                moved,
                written,
            };
            self.say(acted.window, moved);
            return;
        }
        let changed = written.iter().any(|written| {
            let before = written.before.as_ref();
            before
                .and_then(|before| {
                    workspace_format::repeat_dates::dates_between(before, &written.after)
                })
                .is_some()
        });
        if !changed {
            return;
        }
        let opening = match opened.filter(|_| !acted.pressed) {
            Some(popover) => {
                *held = Some(Held {
                    page: acted.page,
                    on: page.clone(),
                    window: acted.window,
                    popover,
                    own: true,
                });
                Opening::DatesWaiting { page, written }
            }
            None => Opening::DatesChanged {
                page,
                deleted: acted.answers.is_some()
                    && written.iter().all(|written| written.before.is_some()),
                written,
            },
        };
        self.say(acted.window, opening);
    }

    /// Ask `window` for `opening`. An event with no window has none to tell.
    fn say(&self, window: Option<WindowKey>, opening: Opening) {
        self.navigator.set_origin(window);
        let _ = self.navigator.request(opening);
        self.navigator.set_origin(None);
    }

    /// The popovers the page `page` showed when it drew last.
    fn popovers(&self, page: &str) -> Vec<String> {
        let texts = self.texts.borrow();
        texts.popovers.get(page).cloned().unwrap_or_default()
    }

    /// Whether the text you typed `event` over changed since its field
    /// showed it, as the view the plugin draws `now` tells: another app may
    /// have written the file and the window not shown it yet. The window then
    /// says so, and the plugin never hears of `event`. The text you sent just
    /// before from the same field is yours, not a change made elsewhere, but
    /// only in the window you typed it in, `origin`: another one still shows
    /// what you typed there earlier.
    /// `panel` is the object whose panel holds the field, if any.
    fn changed_elsewhere(
        &self,
        event: &Event,
        over: Option<String>,
        origin: Option<WindowKey>,
        panel: Option<&str>,
        now: impl FnOnce() -> Option<View>,
    ) -> Option<String> {
        let (node, text) = super::typed(event)?;
        let field = (origin, node.to_owned());
        let changed = over.is_some_and(|over| {
            let object = crate::app::object_named(node).or(panel);
            self.look_behind(&over, object);
            let view = now();
            let texts = self.texts.borrow();
            // Plugins trim what they keep.
            let before = texts.sent.get(&field).map(|before| before.trim());
            let differs =
                |shown: &str| shown != over && shown != text && before != Some(shown.trim());
            let shown = view
                .as_ref()
                .and_then(|view| super::typed_over(view.root(), event));
            match (shown, object) {
                (Some(shown), _) => differs(shown),
                // A name field ends for every window at once, when its name
                // is saved or cancelled in one of them or what it names is
                // gone. A name typed in it before says nothing after that.
                (None, _) if matches!(event, Event::Named(_)) => true,
                // The plugin may show another object by now, as when another
                // window chose one. The text still goes to its own, unless
                // that one is gone or changed since the field showed it.
                (None, Some(object)) => self.revision_of(object).is_some_and(|now| {
                    let drawn = texts.drawn.get(node);
                    now.is_none()
                        || drawn.is_some_and(|drawn| drawn.revision != now || differs(&drawn.text))
                }),
                (None, None) => before != Some(text.trim()),
            }
        });
        if changed {
            return Some(text.to_owned());
        }
        let sent = &mut self.texts.borrow_mut().sent;
        if sent.len() >= MOST_TEXTS {
            sent.clear();
        }
        sent.insert(field, text.to_owned());
        None
    }

    /// Have the plugin write the `change` to an entry on its page `page`,
    /// unless the entry no longer is at `from`, where the window showed it:
    /// another app may have written the file since. The inner error says why
    /// it stayed.
    fn move_entry(
        &self,
        page: &str,
        from: Span,
        change: &EntryChange,
    ) -> Result<Result<(), Stayed>, PluginError> {
        let surface = Surface::Page(page.to_owned());
        let now = draw(&self.plugin, vec![surface.clone()])
            .remove(&surface)
            .and_then(Result::ok)
            .and_then(|view| super::movable_entry(view.root(), &change.node, &change.entry));
        if now != Some(from) {
            return Ok(Err(Stayed::ChangedElsewhere));
        }
        let answer = self.plugin.change_entry(page, change)?;
        Ok(answer.map_err(|error| {
            tracing::warn!(plugin = %self.id, ?error, "a plugin didn't move a calendar entry");
            match error {
                ServiceError::RevisionConflict(_) | ServiceError::NotFound(_) => {
                    Stayed::ChangedElsewhere
                }
                _ => Stayed::Failed,
            }
        }))
    }

    /// The files of the open workspace, as Noura last read them.
    fn listing(&self) -> Option<Arc<EntryListing>> {
        self.workspace
            .as_ref()?
            .engine()
            .current_entries()
            .inspect_err(|error| tracing::warn!(%error, "the files couldn't be listed"))
            .ok()
    }

    /// Have the plugin `handle` the event, and tell the window when that
    /// saved the text in it: the file of the object the text belongs to is
    /// another one now. `panel` is the object whose panel holds the field, if
    /// any.
    fn save<T>(&self, event: &Event, panel: Option<&str>, handle: impl FnOnce() -> T) -> T {
        let Some((node, text)) = super::typed(event) else {
            return handle();
        };
        let Some(object) = crate::app::object_named(node).or(panel) else {
            return handle();
        };
        let before = self.file_of(object);
        let handled = handle();
        if before != self.file_of(object) {
            // An event with no window has none to tell.
            let _ = self.navigator.request(Opening::Saved {
                object: object.to_owned(),
                node: node.to_owned(),
                typed: text.to_owned(),
            });
        }
        handled
    }

    /// Where the file of `object` is and its revision, if it has one.
    fn file_of(&self, object: &str) -> Option<(String, Option<String>)> {
        let listing = self.listing()?;
        let mut entries = listing.entries.iter();
        let entry = entries.find(|entry| entry.object_id.as_deref() == Some(object))?;
        Some((entry.relative_path.clone(), entry.revision.clone()))
    }

    /// The revision of the file of `object`, `None` inside when it has no
    /// file, or no answer when the files can't be listed.
    fn revision_of(&self, object: &str) -> Option<Option<String>> {
        let listing = self.listing()?;
        let entry = listing
            .entries
            .iter()
            .find(|entry| entry.object_id.as_deref() == Some(object));
        Some(entry.and_then(|entry| entry.revision.clone()))
    }

    /// Take in what other apps did to the files behind a field that shows
    /// `text`, before the file watcher reports it, since the plugin draws
    /// from what Noura last read of them. Those are the file of `object`,
    /// the one the field belongs to, the files the plugin said its texts come
    /// from, and the ones `text` names, as a title does.
    fn look_behind(&self, text: &str, object: Option<&str>) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        let mut paths = self.navigator.sources();
        if let Some(listing) = self.listing() {
            let names = |entry: &WorkspaceEntry| {
                let stem = Path::new(&entry.relative_path).file_stem();
                stem.is_some_and(|stem| stem == text)
                    || (object.is_some() && entry.object_id.as_deref() == object)
            };
            let files = listing.entries.iter();
            paths.extend(
                files
                    .filter(|entry| entry.kind == WorkspaceEntryKind::File && names(entry))
                    .map(|entry| entry.relative_path.clone()),
            );
        }
        if let Err(error) = workspace.engine().look_at(&paths) {
            tracing::warn!(%error, "the files behind your text couldn't be read again");
        }
    }

    /// Remember what the fields of `view` that name their object show, and
    /// the revision of its file.
    fn note_fields(&self, view: &View) {
        let mut fields = Vec::new();
        named_fields(view.root(), &mut fields);
        for (node, object, text) in fields {
            let Some(revision) = self.revision_of(object) else {
                return;
            };
            let drawn = &mut self.texts.borrow_mut().drawn;
            if drawn.len() >= MOST_TEXTS {
                drawn.clear();
            }
            let field = DrawnField {
                text: text.to_owned(),
                revision,
            };
            drawn.insert(node.to_owned(), field);
        }
    }

    /// Draw `surfaces` now.
    fn draw(&self, surfaces: Vec<Surface>) -> BTreeMap<Surface, PluginView> {
        let views = draw(&self.plugin, surfaces);
        for view in views.values().flatten() {
            self.note_fields(view);
        }
        for (surface, view) in &views {
            if let Surface::Page(page) = surface {
                let mut open = Vec::new();
                if let Ok(view) = view {
                    popovers_under(view.root(), &mut open);
                }
                self.texts.borrow_mut().popovers.insert(page.clone(), open);
            }
        }
        #[cfg(feature = "test-hooks")]
        self.shown.drew(views.keys());
        views
    }

    /// How much the open workspace's engine read so far.
    fn work(&self) -> local_core::WorkCounts {
        self.workspace
            .as_ref()
            .map(|workspace| workspace.engine().work_counts())
            .unwrap_or_default()
    }

    /// Draw the views jobs left for later, which finishes those jobs.
    /// Returns whether the service still listens.
    fn draw_put_off(&self, registrations: &Registrations, put_off: PutOff) -> bool {
        let drawing = Instant::now();
        let before = self.work();
        let skipped = registrations
            .surfaces()
            .into_iter()
            .filter(|surface| !put_off.surfaces.contains(surface))
            .collect();
        let views = self.draw(put_off.surfaces);
        tracing::debug!(
            plugin = %self.id,
            surfaces = views.len(),
            drawing = ?drawing.elapsed(),
            read = ?self.work().since(before),
            "a plugin drew its views off screen"
        );
        self.send(Outcome {
            id: self.id.clone(),
            generation: self.generation,
            finished: put_off.jobs,
            registrations: None,
            commands: None,
            refused_types: None,
            views: Some(Drawn { views, skipped }),
            page: None,
            panel: None,
            rows: None,
            acted: false,
            panels_again: false,
            refresh_failed: false,
            health: self.plugin.health(),
            failed: None,
        })
    }

    /// The properties panel of the object `object`, as the plugin draws it.
    /// A plugin that returns no nodes has nothing to show there, so no panel
    /// shows. Nor does one when the plugin fails: the log says why, and so
    /// does the plugin's page in Settings to its author.
    fn draw_panel(&self, object: String) -> PanelDrawn {
        let view = match self.plugin.render_panel(&object) {
            Ok(drawn) if drawn.nodes.is_empty() => {
                return PanelDrawn {
                    object,
                    ..PanelDrawn::default()
                };
            }
            Ok(drawn) => checked(drawn, "in a properties panel").inspect_err(|problem| {
                tracing::warn!(plugin = %self.id, problem, "a plugin's properties panel can't show");
            }),
            Err(error) => {
                tracing::warn!(plugin = %self.id, %error, "a plugin failed to draw a properties panel");
                Err(failure_message(&error, Doing::Drawing))
            }
        };
        let (view, problem) = match view {
            Ok(view) => (Some(view), None),
            Err(problem) => (None, self.dev.then_some(problem)),
        };
        PanelDrawn {
            object,
            view,
            problem,
            ..PanelDrawn::default()
        }
    }

    /// Hand the service `outcome` and wake the windows. Returns whether the
    /// service still listens.
    fn send(&self, outcome: Outcome) -> bool {
        if self.outcomes.send(outcome).is_err() {
            return false;
        }
        if let Some(wake) = &self.wake {
            wake();
        }
        true
    }
}

/// Register the object types the plugin adds, when it holds
/// `object-types`, and say why Noura didn't add any it refused. The second
/// element is `true` when the call hit a store failure or stopped plugin, so
/// the caller can abort the rest of the refresh pass instead of burning
/// additional failure strikes immediately.
fn register_object_types(plugin: &RunningPlugin) -> (Vec<String>, bool, Option<String>) {
    let registered = match plugin.register_object_types() {
        Ok(registered) => registered,
        Err(PluginError::CapabilityNotDeclared { .. } | PluginError::NotExported { .. }) => {
            return (Vec::new(), false, None);
        }
        Err(error) => {
            tracing::warn!(%error, "a plugin didn't list its object types");
            let abort = aborts_pass(&error);
            let message = failure_message(&error, Doing::Running);
            return (
                vec!["It failed while listing its object types.".to_owned()],
                abort,
                abort.then_some(message),
            );
        }
    };
    let refused = registered
        .into_iter()
        .filter_map(|(object_type, result)| {
            result.err().map(|error| {
                tracing::warn!(code = error.code(), "a plugin's type wasn't added");
                format!("Noura didn't add the type {object_type}: {error}")
            })
        })
        .collect();
    (refused, false, None)
}

/// The view `drawn` makes, or why it can't be drawn. Only a page has the
/// `rows` that fetch a virtual list's rows, so a view `elsewhere` can't
/// hold one, nor a graph, which fills a page.
fn checked(drawn: plugin_host::Drawn, elsewhere: &str) -> PluginView {
    let view = View::from_drawn(drawn).map_err(|error| error.to_string())?;
    if view.graph().is_some() {
        return Err(format!("A graph can't show {elsewhere}."));
    }
    match super::virtual_list_in(view.root()) {
        Some(list) => Err(format!("The virtual list {list} can't show {elsewhere}.")),
        None => Ok(view),
    }
}

fn registered_commands(
    plugin: &RunningPlugin,
    failed: &mut bool,
    first_error: &mut Option<String>,
) -> Vec<Command> {
    let mut commands = listed(plugin.commands(), failed, first_error);
    commands.retain(|command| command.palette && valid_command(command));
    dedup_by(&mut commands, |command| command.id.clone());
    commands
}

/// What the plugin registers under each capability it holds. A list the
/// plugin can't give, because it lacks the capability or failed, is
/// empty. Stops early if a call hits a store failure so one refresh pass
/// records at most one strike. Returns the first aborting error message so
/// callers never drop registration failures silently.
fn register(plugin: &RunningPlugin) -> (Registrations, bool, Option<String>) {
    let mut failed = false;
    let mut first_error = None;
    let mut pages = listed(plugin.pages(), &mut failed, &mut first_error);
    pages.retain(valid_page);
    dedup_by(&mut pages, |page| page.id.clone());
    if failed {
        return (
            Registrations {
                pages,
                ..Registrations::default()
            },
            true,
            first_error,
        );
    }
    let commands = registered_commands(plugin, &mut failed, &mut first_error);
    if failed {
        return (
            Registrations {
                pages,
                commands,
                ..Registrations::default()
            },
            true,
            first_error,
        );
    }
    let mut sections = listed(plugin.inbox_sections(), &mut failed, &mut first_error);
    sections.retain(|section| valid_id(&section.id) && valid_title(&section.title));
    dedup_by(&mut sections, |section| section.id.clone());
    if failed {
        return (
            Registrations {
                pages,
                commands,
                sections,
                ..Registrations::default()
            },
            true,
            first_error,
        );
    }
    let settings = match plugin.settings_page() {
        Ok(title) => title.filter(|title| valid_title(title)),
        Err(error) => {
            warn_unless_declined(&error);
            if aborts_pass(&error) {
                failed = true;
                if first_error.is_none() {
                    first_error = Some(failure_message(&error, Doing::Running));
                }
            }
            None
        }
    };
    if failed {
        return (
            Registrations {
                pages,
                commands,
                sections,
                settings,
                ..Registrations::default()
            },
            true,
            first_error,
        );
    }
    // Only the read-only tools you approved run without asking: a claim
    // the manifest makes that you never saw asks like any other tool.
    let read_only = plugin_host::Capability::read_only_tools(&plugin.granted());
    let mut tools: Vec<ToolEntry> = listed(plugin.tools(), &mut failed, &mut first_error)
        .into_iter()
        .filter_map(|tool| {
            if !valid_tool_name(&tool.name) || tool.description.trim().is_empty() {
                tracing::warn!("a plugin tool without a usable name or description was left out");
                return None;
            }
            let schema: serde_json::Value = serde_json::from_str(&tool.input_schema).ok()?;
            match jsonschema::validator_for(&schema) {
                Ok(validator) => Some(ToolEntry {
                    read_only: read_only.contains(&tool.name),
                    effect: tool.effect,
                    idempotency: tool.idempotency,
                    name: tool.name,
                    description: tool.description,
                    input_schema: tool.input_schema,
                    validator: Arc::new(validator),
                }),
                Err(error) => {
                    tracing::warn!(error = %error.masked(), "a plugin tool's schema isn't valid");
                    None
                }
            }
        })
        .collect();
    dedup_by(&mut tools, |tool| tool.name.clone());
    (
        Registrations {
            pages,
            commands,
            sections,
            settings,
            tools,
        },
        failed,
        first_error,
    )
}

fn aborts_pass(error: &PluginError) -> bool {
    error.is_failure() || matches!(error, PluginError::Stopped)
}

fn listed<T>(
    result: Result<Vec<T>, PluginError>,
    failed: &mut bool,
    first_error: &mut Option<String>,
) -> Vec<T> {
    result.unwrap_or_else(|error| {
        warn_unless_declined(&error);
        if aborts_pass(&error) {
            *failed = true;
            if first_error.is_none() {
                *first_error = Some(failure_message(&error, Doing::Running));
            }
        }
        Vec::new()
    })
}

/// Note a failed listing, unless the plugin just doesn't register
/// anything there.
fn warn_unless_declined(error: &PluginError) {
    if !matches!(
        error,
        PluginError::CapabilityNotDeclared { .. } | PluginError::NotExported { .. }
    ) {
        tracing::warn!(%error, "a plugin didn't list what it registers");
    }
}

/// Keep the first item with each key.
fn dedup_by<T>(items: &mut Vec<T>, key: impl Fn(&T) -> String) {
    let mut seen = std::collections::HashSet::new();
    items.retain(|item| seen.insert(key(item)));
}

/// The IDs of the popovers under `node`.
fn popovers_under(node: &ViewNode, found: &mut Vec<String>) {
    if matches!(node.kind, ViewKind::Popover { .. }) {
        found.push(node.id.clone());
    }
    for child in &node.children {
        popovers_under(child, found);
    }
}

/// Draw the views at `surfaces`, in one pass that reads each object list
/// once. A page whose sidebar section holds no nodes adds no section.
fn draw(plugin: &RunningPlugin, surfaces: Vec<Surface>) -> BTreeMap<Surface, PluginView> {
    let drawn = plugin.render_surfaces(&surfaces);
    surfaces
        .into_iter()
        .zip(drawn)
        .filter_map(|(surface, drawn)| {
            let view = match drawn {
                Ok(drawn) => match &surface {
                    Surface::Page(_) => View::from_drawn(drawn).map_err(|error| error.to_string()),
                    Surface::Sidebar(_) if drawn.nodes.is_empty() => return None,
                    Surface::Sidebar(_) => checked(drawn, "in the sidebar"),
                    Surface::InboxSection(_) => checked(drawn, "in an Inbox section"),
                    Surface::Settings => checked(drawn, "on a page in Settings"),
                },
                Err(error) => {
                    tracing::warn!(%error, "a plugin failed to draw a view");
                    Err(failure_message(&error, Doing::Drawing))
                }
            };
            Some((surface, view))
        })
        .collect()
}

/// What Noura says of a plugin that uses a part of the plugin interface
/// this version doesn't have.
pub(super) const NEEDS_NEWER_NOURA: &str = "This plugin needs a newer version of Noura.";

/// Why a plugin's call failed, in words for the place its view would be.
pub(super) fn failure_message(error: &PluginError, doing: Doing) -> String {
    match error {
        PluginError::Deadline { deadline } => format!(
            "The plugin ran longer than its time limit of {}, so Noura stopped it.",
            seconds(*deadline)
        ),
        PluginError::MemoryCap { cap_bytes } => format!(
            "The plugin needed more than its {} MB of memory, so Noura stopped it.",
            cap_bytes >> 20
        ),
        PluginError::Stopped => {
            "The plugin failed too often. Try again in Settings > Plugins.".to_owned()
        }
        PluginError::NeedsNewerNoura(_) => NEEDS_NEWER_NOURA.to_owned(),
        PluginError::Busy { .. } => "The plugin was busy. Try again.".to_owned(),
        PluginError::CapabilityNotDeclared { .. } => {
            "The plugin needs a permission it doesn't have. Check its page in Settings > Plugins."
                .to_owned()
        }
        PluginError::NotExported { .. } => "The plugin doesn't offer this.".to_owned(),
        PluginError::Reported(said) => format!("The plugin failed: {said}"),
        PluginError::Instantiate(_) | PluginError::Call(_) => match doing {
            Doing::Drawing => "The plugin failed while drawing this view.",
            Doing::Handling => "The plugin failed while handling what you did.",
            Doing::Running => "The plugin failed while running it.",
            Doing::Listing => "The plugin failed while listing these rows.",
        }
        .to_owned(),
    }
}

/// A duration in words, such as "1 second".
fn seconds(duration: Duration) -> String {
    let millis = duration.as_millis();
    if millis.is_multiple_of(1000) {
        match millis / 1000 {
            1 => "1 second".to_owned(),
            seconds => format!("{seconds} seconds"),
        }
    } else {
        format!("{millis} ms")
    }
}

/// Whether a plugin's page has an ID and a title the rail can show.
fn valid_page(page: &Page) -> bool {
    let ok = valid_id(&page.id) && valid_title(&page.title);
    if !ok {
        tracing::warn!("a plugin page without a usable ID or title was left out");
    }
    ok
}

fn valid_command(command: &Command) -> bool {
    let ok = plugin_host::valid_command_id(&command.id) && valid_title(&command.title);
    if !ok {
        tracing::warn!("a plugin command without a usable ID or title was left out");
    }
    ok
}

/// An ID without spaces or control characters, up to 64 bytes.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && !id.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// A title that isn't blank, up to 80 characters, without control
/// characters.
fn valid_title(title: &str) -> bool {
    let title = title.trim();
    !title.is_empty() && title.chars().count() <= 80 && !title.chars().any(char::is_control)
}

/// A tool name: a lowercase letter, then lowercase letters, digits,
/// hyphens or underscores, up to 64 characters.
fn valid_tool_name(name: &str) -> bool {
    plugin_host::valid_tool_name(name)
}
