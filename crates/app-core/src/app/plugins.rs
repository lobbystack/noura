//! The Plugins page and what plugins add: installing a plugin from a
//! folder, installing the plugins that ship with Noura, turning a plugin
//! on or off in the open workspace, revoking and allowing what it may use, approving or declining a new build, starting a plugin
//! that failed, the pages, commands, Inbox sections, Settings pages and
//! tools running plugins add, and the properties panel a plugin draws
//! beside an object of its own type. Every window shares the session's
//! plugins service and shows what the plugins it runs add.

use std::{
    ops::Range,
    path::PathBuf,
    sync::{Arc, mpsc::TryRecvError},
    time::{Duration, Instant},
};

use jiff::{civil::Date, tz::TimeZone};
use plugin_host::{Event, Field, Naming, View, ViewKind, ViewNode, VirtualRow};

use super::{App, Change, unsaved::UnsavedText};
use crate::{
    AppError, EntryMove, NoticeKind, OpenAs, PluginDownloads, PluginFrame, PluginInstall,
    PluginRow, PluginTool, PluginView, SettingsGroup, TabId,
    plugins::{
        Asked, Opening, PluginAction, PluginInput, PluginSource, SETTINGS_PREFIX, Stayed, ViewAt,
        is_plugin_page,
    },
    session::WindowKey,
};

/// How long a window that closes, a quit, a workspace switch, a plugin you
/// turn off or the system ending Noura waits for plugins to save what you were
/// still typing. A plugin has a second for its own work in a call, so only one
/// that waits for something else, such as the network, or has a lot to do
/// first takes longer.
pub(super) const TYPING_TIMEOUT: Duration = Duration::from_secs(3);

/// How long a window that stayed open once waits when you ask again, if you
/// typed more since: enough for a plugin that isn't stuck, and you don't
/// notice it.
pub(super) const AGAIN_TIMEOUT: Duration = Duration::from_millis(300);

/// How many saved texts a window remembers, one for each field.
const MOST_SAVED: usize = 100;

/// Where a plugin's view shows, for what you type in its name fields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PluginPlace {
    /// The rail page with this ID.
    Page(String),
    /// The sidebar section of the rail page with this ID.
    Sidebar(String),
    /// The properties panel of the object open in this tab.
    Panel(TabId),
    /// A plugin's Inbox section.
    Inbox { plugin: String, section: String },
    /// A plugin's page in Settings, by its section ID.
    Settings(String),
}

/// What you typed in a plugin's name field, until its plugin took the
/// name and the field went away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NameDraft {
    pub place: PluginPlace,
    /// The object whose panel holds the field.
    pub object: Option<(String, String)>,
    /// The name field's node ID.
    pub node: String,
    /// The name the field started from.
    pub started: String,
    pub typed: String,
    /// The name went to the plugin, which hasn't answered yet.
    pub sent: bool,
    /// The plugin got the name and kept the field open, and said why.
    pub refused: bool,
}

impl NameDraft {
    /// Whether the field says what it names: something new, an object by its
    /// stable ID, or what its node ID ends with, as `rename-list:Groceries`
    /// does for a list that has no ID.
    fn says_what(&self) -> bool {
        let of = self.node.strip_suffix(&self.started);
        self.started.is_empty()
            || names_object(&self.node)
            || of.is_some_and(|node| node.ends_with(':'))
    }

    /// The name you typed, unless it's empty or the one the field started
    /// from.
    fn new_name(&self) -> Option<&str> {
        let name = self.typed.trim();
        (!name.is_empty() && name != self.started.trim()).then_some(name)
    }
}

/// What you typed in an editable text of a plugin's view and haven't left,
/// so its plugin doesn't have it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HeldText {
    place: PluginPlace,
    /// The object whose panel holds the field, which another object may
    /// take the tab from before the text goes.
    object: Option<(String, String)>,
    field: Field,
    /// The text the field showed before you typed, if it replaces existing
    /// text. `None` for an add field, which replaces nothing.
    over: Option<String>,
}

/// What you type in the plugins' fields of one window that hasn't reached
/// them.
#[derive(Debug, Default)]
pub(crate) struct Typing {
    names: Vec<NameDraft>,
    /// The text of the field that has the keyboard.
    held: Option<HeldText>,
    /// The text of fields you left, until their plugins answer.
    going: Vec<Sent>,
}

/// Text you typed in `window` that a plugin was asked to save.
#[derive(Debug)]
pub(crate) struct Sent {
    window: WindowKey,
    asked: Asked,
    typed: String,
}

/// Whether the node ID `node` of a plugin's view holds the stable ID of an
/// object, as `title:task_01jbcdefghjkmnpqrstvwxyz0a` does. That node never
/// stands for another object.
pub fn names_object(node: &str) -> bool {
    object_named(node).is_some()
}

/// The stable ID the node ID `node` holds, as [`names_object`] tells.
pub(crate) fn object_named(node: &str) -> Option<&str> {
    node.split(|letter: char| !letter.is_ascii_alphanumeric() && !"-_".contains(letter))
        .find(|part| {
            part.rsplit_once('_').is_some_and(|(object_type, _)| {
                workspace_format::valid_object_id(part, object_type)
            })
        })
}

/// A plugin a step in a chat installed, and its first page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepPlugin {
    pub name: String,
    pub page_id: String,
}

impl App {
    /// The Plugins page's rows: every plugin installed on this device or
    /// enabled in the open workspace.
    pub fn plugins(&self) -> Vec<PluginRow> {
        self.session.plugins().rows()
    }

    /// Open the install dialog for the plugin at `source`. The dialog lists
    /// the capabilities the plugin declares, or says why Noura won't
    /// install it. An address that isn't a release on GitHub is refused
    /// with a message, and nothing is fetched. The dialog shows that Noura
    /// reads the plugin until [`App::poll`] takes it, then lists what it
    /// declares, with a warning for a release that nobody reviewed it.
    /// None of the plugin's code runs until you approve.
    pub fn review_plugin(&mut self, source: PluginSource) {
        let (review, download) = self.session.plugins().review(&source);
        self.plugin_install = Some(review);
        self.plugin_download = download;
        self.plugin_installing = None;
        self.listeners.emit(Change::Plugins);
    }

    /// Show the plugin that finished downloading and compiling in the
    /// install dialog.
    fn poll_plugin_download(&mut self) -> bool {
        let Some(download) = &self.plugin_download else {
            return false;
        };
        let review = match download.try_recv() {
            Ok(review) => review,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.plugin_download = None;
                self.plugin_install = self.plugin_install.take().map(PluginInstall::stopped);
                self.listeners.emit(Change::Plugins);
                return true;
            }
        };
        self.plugin_download = None;
        if self
            .plugin_install
            .as_ref()
            .is_some_and(|install| install.reading)
        {
            self.plugin_install = Some(review);
        }
        self.listeners.emit(Change::Plugins);
        true
    }

    /// Download plugin releases through `transport` in place of the
    /// network, as tests do with a stand-in for GitHub.
    #[cfg(feature = "test-hooks")]
    pub fn set_plugin_release_transport(
        &mut self,
        transport: std::sync::Arc<dyn local_core::WebTransport>,
    ) {
        self.session.plugins().set_release_transport(transport);
    }

    /// The install dialog, while it is open.
    pub fn plugin_install(&self) -> Option<&PluginInstall> {
        self.plugin_install.as_ref()
    }

    /// Approve every capability the dialog lists and start installing the
    /// plugin on this device. Returns whether the install started. The
    /// dialog closes once the plugin is in place, or says why it isn't.
    pub fn approve_plugin_install(&mut self) -> bool {
        let Some(install) = &mut self.plugin_install else {
            return false;
        };
        if install.problem.is_some() || install.reading || install.installing {
            return false;
        }
        let started = match self.session.plugins().install(install) {
            Ok(waiting) => {
                install.installing = true;
                self.plugin_installing = Some(waiting);
                true
            }
            Err(error) => {
                install.problem = Some(error.message);
                false
            }
        };
        self.plugins_changed();
        self.listeners.emit(Change::Plugins);
        started
    }

    /// Close the install dialog once its plugin is in place, or say in it
    /// why the plugin didn't install.
    fn poll_plugin_installing(&mut self) -> bool {
        let Some(result) = self
            .plugin_installing
            .as_ref()
            .and_then(crate::plugins::InstallWait::ended)
        else {
            return false;
        };
        self.plugin_installing = None;
        match result {
            Ok(()) => self.plugin_install = None,
            Err(error) => {
                if let Some(install) = &mut self.plugin_install {
                    install.installing = false;
                    install.problem = Some(error.message);
                }
            }
        }
        self.listeners.emit(Change::Plugins);
        true
    }

    /// Close the install dialog. A plugin that is still downloading,
    /// compiling or installing then never installs.
    pub fn cancel_plugin_install(&mut self) {
        self.plugin_download = None;
        self.plugin_installing = None;
        if self.plugin_install.take().is_some() {
            self.listeners.emit(Change::Plugins);
        }
    }

    /// Take the plugins Noura makes that aren't inside the app from
    /// `downloads`, and download those the open workspace waits for.
    pub fn set_plugin_downloads(&mut self, downloads: PluginDownloads) {
        self.session.plugins().set_downloads(downloads);
        self.plugins_changed();
    }

    /// Say once that plugins you chose in the welcome dialog, or that are on
    /// and not on this computer, didn't arrive.
    fn tell_missed_plugins(&mut self) {
        let missed = self.session.plugins().take_missed();
        if missed.is_empty() {
            return;
        }
        let names = missed.join(", ");
        let title = crate::format_in!(
            self.lang(),
            "Couldn't download {names}",
            "Téléchargement impossible : {names}",
            "No se pudo descargar: {names}"
        );
        self.settings_notice(
            &title,
            "Try again in Settings > Plugins.",
            NoticeKind::Problem,
        );
    }

    /// When to call [`App::poll`] to try again a plugin's download that
    /// didn't reach GitHub.
    pub fn next_plugin_retry(&self) -> Option<Instant> {
        self.session.plugins().frame().retry_at()
    }

    /// Install the plugins in `folder`, one per subfolder, as the plugins
    /// inside the app, approved, and update the installed ones to
    /// these builds, on threads of their own. A packaged copy of Noura
    /// calls this at launch, and reads the folder only then.
    pub fn set_shipped_plugins(&mut self, folder: PathBuf) {
        self.session.plugins().install_shipped(&folder, false);
        self.plugins_changed();
    }

    /// Do what [`Self::set_shipped_plugins`] does, and reload each plugin
    /// when a new build lands in `folder`, for a copy of Noura you run
    /// from its repository.
    pub fn develop_shipped_plugins(&mut self, folder: PathBuf) {
        self.session.plugins().install_shipped(&folder, true);
        self.plugins_changed();
    }

    /// Do `action` to the plugin `id`, as Settings > Plugins asks. Returns
    /// whether it worked; when it didn't, a notice says why.
    pub fn act_on_plugin(&mut self, id: &str, action: PluginAction) -> bool {
        // A plugin you turn off or remove still saves what you typed in it.
        // So does what you typed in another window, which goes with it.
        let mut sent = self.send_all_typing();
        for window in self.session.typing_windows() {
            if window != self.key {
                sent.extend(self.hand_over(window));
            }
        }
        self.wait_for_typing(&sent);
        let result = self.session.plugins().act(id, &action);
        self.plugins_changed();
        match result {
            Ok(()) => true,
            Err(error) => {
                let title = failure_title(&action);
                self.settings_notice(title, &error.message, NoticeKind::Problem);
                false
            }
        }
    }

    /// Whether plugins are loading, compiling or installing, or have calls
    /// whose answers [`App::poll`] hasn't shown yet. All of that runs off
    /// the window's thread, so a slow or broken plugin never holds up a
    /// frame.
    pub fn is_plugin_work_pending(&self) -> bool {
        if self.closed {
            return false;
        }
        let frame = self.session.plugins().frame();
        self.plugin_download.is_some()
            || self.plugin_installing.is_some()
            || frame.is_working()
            || frame.is_checking()
    }

    /// What the running plugins show, as of their last change: one frame
    /// that stays as it is while the plugins draw again, so a window can
    /// draw a whole pass from it. The next frame shows what they drew.
    pub fn plugin_frame(&self) -> Arc<PluginFrame> {
        self.session.plugins().frame()
    }

    /// Hold the plugin of the rail page `page_id` before its next job, or
    /// let it go on, so a test sees what shows before the plugin answers.
    #[cfg(feature = "test-hooks")]
    pub fn pause_plugin_for_testing(&self, page_id: &str, paused: bool) {
        self.session.plugins().pause(page_id, paused);
    }

    /// Have each event wait for its plugin's answer, as when the plugin
    /// answers before the window's pass ends.
    #[cfg(feature = "test-hooks")]
    pub fn answer_plugin_events_at_once_for_testing(&mut self, at_once: bool) {
        self.answers_at_once = at_once;
    }

    /// How long this window waited each time for plugins to save what you
    /// typed, before it went.
    #[cfg(feature = "test-hooks")]
    pub fn typing_waits_for_testing(&self) -> &[Duration] {
        &self.typing_waits
    }

    /// The work the plugin of the rail page `page_id` did.
    #[cfg(feature = "test-hooks")]
    pub fn plugin_work_for_testing(&self, page_id: &str) -> crate::plugins::PluginWork {
        self.session.plugins().work(page_id)
    }

    /// Hold back every plugin that finished loading, compiling or
    /// installing until the answer drops.
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn hold_prepared_plugins_for_testing(&self) -> crate::plugins::HeldPlugins {
        self.session.plugins().hold_prepared()
    }

    /// Whether the rail page `page_id` is a plugin's.
    pub fn is_plugin_page(&self, page_id: &str) -> bool {
        is_plugin_page(page_id)
    }

    /// The plugin that the step `step` of a chat installed or updated, while
    /// it has a page here.
    pub fn plugin_of_step(&self, step: &str) -> Option<StepPlugin> {
        let installed = self.session.ai.installed_in_step(step)?;
        let first = format!("plugin:{}:", installed.plugin);
        let frame = self.plugin_frame();
        let (page_id, _) = frame
            .pages()
            .iter()
            .find(|(page, _)| page.starts_with(&first))?;
        Some(StepPlugin {
            name: installed.name,
            page_id: page_id.clone(),
        })
    }

    /// What the plugin that the step `step` of a chat installed can do, or
    /// what an update added, to show under the step. None when it keeps to
    /// itself.
    pub fn line_under_step(&self, step: &str) -> Option<String> {
        self.session.ai.installed_in_step(step)?.can_do
    }

    /// The routine title created by `step`, when `step` is a `suggest_routine`
    /// milestone to render as a quiet centered line in the thread.
    pub fn routine_milestone(&self, step: &str) -> Option<String> {
        self.session.ai.routine_milestone(step)
    }

    /// The plugin whose page `page_id` is.
    pub fn plugin_of_page(page_id: &str) -> Option<&str> {
        crate::plugins::split_page_id(page_id).map(|(plugin, _)| plugin)
    }

    /// This computer's time zone, where the days of a plugin's calendar
    /// grid start and end.
    pub fn time_zone(&self) -> TimeZone {
        self.system.time_zone()
    }

    /// Today's date on this computer's clock, which a calendar grid marks.
    pub fn today(&self) -> Date {
        self.system.now().to_zoned(self.system.time_zone()).date()
    }

    /// The language and region, as a BCP 47 tag such as `fr-CA`, that a
    /// calendar grid names months, weekdays and times in, when chosen or
    /// when this computer says.
    pub fn locale(&self) -> Option<String> {
        match self.preferences.language {
            crate::LanguageChoice::System => self.system.locale(),
            _ => Some(self.effective_locale()),
        }
    }

    /// Tell the plugin that draws the view at `place` about `event` there,
    /// such as a press, a selection or a changed input. The plugin hears of
    /// it on its own thread and draws again, and open notes take what it
    /// wrote once its answer arrives: at once when they have nothing
    /// unsaved, and merged with your typing at their next save when they
    /// have. A date or a date and time of the wrong form never reaches it.
    pub fn send_plugin_event(&mut self, place: &PluginPlace, event: &Event) {
        self.send_plugin_text(place, event, None);
    }

    /// Do what [`Self::send_plugin_event`] does for `event` with text you
    /// typed `over` the one its field showed, as [`crate::typed_over`]
    /// finds it. When that one changed elsewhere since, even if this window
    /// hasn't shown it yet, the plugin never hears of the event and a
    /// notice says so.
    pub fn send_plugin_text(&mut self, place: &PluginPlace, event: &Event, over: Option<&str>) {
        self.forget_name_draft(place, event);
        if let Event::Changed(field) = event {
            self.drop_plugin_text(place, &field.node);
        }
        let object = self.plugin_object(place);
        if let Some((node, _)) = crate::plugins::typed(event) {
            // It isn't saved until its plugin says so, also when it's the
            // same text as one that was.
            self.saved_texts.retain(|(_, saved), _| saved != node);
        }
        self.send_event_about(self.key, place, object.as_ref(), event, over);
        if crate::plugins::typed(event).is_some()
            && let Some(sent) = self.sent(self.key, place, object.as_ref(), event)
        {
            self.note_going(sent);
        }
    }

    /// Hold `sent` until its plugin answers, for a window that goes first.
    fn note_going(&mut self, sent: Sent) {
        let mut going = self.typing(|typing| std::mem::take(&mut typing.going));
        going.push(sent);
        going.retain(|sent| !self.plugins_answered(std::slice::from_ref(sent)));
        self.typing(|typing| typing.going = going);
    }

    /// Tell the plugin that draws the view at `place` in `window`, of
    /// `object` for a panel, about `event` there, with the text you typed it
    /// `over`.
    fn send_event_about(
        &mut self,
        window: WindowKey,
        place: &PluginPlace,
        object: Option<&(String, String)>,
        event: &Event,
        over: Option<&str>,
    ) {
        self.note_tick(place, event);
        let Some(at) = view_at(place, object) else {
            return;
        };
        // A chat this event sends works in the folder of the note this
        // window shows.
        let note = self
            .active_tab()
            .and_then(|tab| tab.file())
            .filter(|file| crate::files::is_markdown(&file.relative_path))
            .map(|file| file.relative_path.clone());
        if window == self.key {
            self.session.ai.set_focus(note);
        }
        self.session.plugins().send(PluginInput::Event {
            at,
            event,
            over,
            window,
        });
        #[cfg(feature = "test-hooks")]
        if self.answers_at_once
            && let Some(sent) = self.sent(window, place, object, event)
        {
            self.wait_for_typing(&[sent]);
        }
        self.plugins_changed();
    }

    /// Hand the plugin that draws the page at `place` the entry you `moved`
    /// in its calendar grid. It stays where it is until the plugin draws it
    /// at its new time. A notice then says so and offers Undo, or says why it
    /// stayed, as when it changed elsewhere since.
    pub fn move_plugin_entry(&mut self, place: &PluginPlace, moved: EntryMove) {
        let PluginPlace::Page(page) = place else {
            return;
        };
        if moved.from == moved.to {
            return;
        }
        let change = moved.change(&self.time_zone());
        self.session.plugins().send(PluginInput::EntryMoved {
            page,
            moved,
            change,
            window: self.key,
        });
        self.plugins_changed();
    }

    /// Open the web address `url`, which you clicked in the plugin's view at
    /// `place`, or return it when you should see the whole of it first: the
    /// AI built the plugin, which may not reach its host. Every web address
    /// in a plugin's view opens through here.
    #[must_use = "an address it returns opens once you confirm it"]
    pub fn open_plugin_link(&mut self, place: &PluginPlace, url: &str) -> Option<String> {
        let object = self.plugin_object(place);
        // A view that is gone tells nothing about its plugin.
        let asks = view_at(place, object.as_ref())
            .is_none_or(|at| self.session.plugins().link_asks(at, url));
        if asks {
            return Some(url.to_owned());
        }
        self.open_link(url);
        None
    }

    /// The type and ID of the object whose properties panel `place` is.
    pub fn plugin_object(&self, place: &PluginPlace) -> Option<(String, String)> {
        match place {
            PluginPlace::Panel(tab) => self.panel_object(*tab),
            _ => None,
        }
    }

    /// The type and ID of the object open in `tab`.
    fn panel_object(&self, tab: TabId) -> Option<(String, String)> {
        let session = self.notes.sessions.get(&tab)?;
        Some((
            session.object_type()?.to_owned(),
            session.object_id()?.to_owned(),
        ))
    }

    /// Keep `field`, what the editable text you're typing in at `place`
    /// sends once you leave it instead of the text `over`, so that it reaches
    /// its plugin when the window closes first. You type in one field at a
    /// time.
    pub fn hold_plugin_text(&mut self, place: &PluginPlace, field: Field, over: Option<&str>) {
        let held = HeldText {
            place: place.clone(),
            object: self.plugin_object(place),
            field,
            over: over.map(str::to_owned),
        };
        self.typing(|typing| typing.held = Some(held));
    }

    /// Do `with` to what this window holds of the text you type in plugins'
    /// fields.
    fn typing<R>(&self, with: impl FnOnce(&mut Typing) -> R) -> R {
        self.session.typing(self.key, with)
    }

    /// Whether the text of the field `node` at `place` still waits to reach
    /// its plugin.
    pub fn holds_plugin_text(&self, place: &PluginPlace, node: &str) -> bool {
        self.typing(|typing| {
            typing
                .held
                .as_ref()
                .is_some_and(|held| held.place == *place && held.field.node == node)
        })
    }

    /// Whether the plugin saved `text`, the last one it got from the field
    /// `node` at `place`, to the file of the object the field belongs to.
    pub fn saved_plugin_text(&self, place: &PluginPlace, node: &str, text: &str) -> bool {
        let panel = self.plugin_object(place).map(|(_, id)| id);
        let Some(object) = object_named(node).map(str::to_owned).or(panel) else {
            return false;
        };
        let saved = self.saved_texts.get(&(object, node.to_owned()));
        saved.is_some_and(|saved| saved == text)
    }

    /// Forget the text of the field `node` at `place`: its plugin has it, or
    /// you put the old text back.
    pub fn drop_plugin_text(&mut self, place: &PluginPlace, node: &str) {
        if self.holds_plugin_text(place, node) {
            self.typing(|typing| typing.held = None);
        }
    }

    /// Once the window drew, send each name you typed in a field you left
    /// without a click or a key in it first, as by a shortcut to another page.
    /// `shown` says whether the window just drew the view at a place.
    ///
    /// A field ends for every window when its plugin stops drawing it: its
    /// name was saved or cancelled in one of them, or what it names is gone.
    /// A name you typed in it here is never sent after that, and a notice
    /// offers to copy it, unless the plugin already said why it didn't take it.
    ///
    /// A field that doesn't say what it names waits until the window closes.
    pub fn send_names_left(&mut self, shown: impl Fn(&PluginPlace) -> bool) {
        let drafts = self.typing(|typing| std::mem::take(&mut typing.names));
        if !drafts.is_empty() {
            let frame = self.plugin_frame();
            let (mut stay, mut left, mut ended) = (Vec::new(), Vec::new(), Vec::new());
            for draft in drafts {
                if draft.sent {
                    stay.push(draft);
                } else if self.ended(&frame, &draft) {
                    ended.push(draft);
                } else if !shown(&draft.place) && draft.says_what() {
                    left.push(draft);
                } else {
                    stay.push(draft);
                }
            }
            self.typing(|typing| typing.names = stay);
            for draft in left {
                if let Some(sent) = self.send_name(self.key, &draft) {
                    self.note_going(sent);
                }
            }
            for draft in ended.iter().filter(|draft| !draft.refused) {
                if let Some(name) = draft.new_name() {
                    self.show_changed_elsewhere(name.to_owned());
                }
            }
        }
        self.note_text_held();
    }

    /// Whether you still type something in a plugin's field.
    pub fn has_unsaved_plugin_text(&self) -> bool {
        self.holds_typing()
    }

    /// Whether you still type something in a plugin's field.
    pub(super) fn holds_typing(&self) -> bool {
        self.typing(|typing| {
            typing.held.is_some() || !typing.names.is_empty() || !typing.going.is_empty()
        })
    }

    /// Send the text you're typing in an editable text to its plugin, as
    /// leaving the field does.
    pub fn send_held_text(&mut self) {
        if let Some(held) = self.typing(|typing| typing.held.take())
            && let Some(sent) = self.send_held(self.key, held)
        {
            self.note_going(sent);
        }
    }

    /// Send `held`, which you type in `window`, to its plugin. Returns what
    /// the plugin has to answer.
    fn send_held(&mut self, window: WindowKey, held: HeldText) -> Option<Sent> {
        let event = Event::Changed(held.field);
        let object = held.object.as_ref();
        self.send_event_about(window, &held.place, object, &event, held.over.as_deref());
        self.sent(window, &held.place, object, &event)
    }

    /// The text in `event`, which the plugin that draws the view at `place`
    /// in `window`, of `object` for a panel, just got.
    fn sent(
        &self,
        window: WindowKey,
        place: &PluginPlace,
        object: Option<&(String, String)>,
        event: &Event,
    ) -> Option<Sent> {
        Some(Sent {
            window,
            asked: self.session.plugins().asked(view_at(place, object)?)?,
            typed: crate::plugins::typed(event)
                .map(|(_, text)| text.to_owned())
                .unwrap_or_default(),
        })
    }

    /// Send everything you still type in plugins' fields to its plugin, as
    /// when the window closes. Returns what the plugins have to answer
    /// before it's saved: nothing when no field held anything new.
    pub(super) fn send_all_typing(&mut self) -> Vec<Sent> {
        self.hand_over(self.key)
    }

    /// Do what [`Self::send_all_typing`] does for the fields of `window`.
    fn hand_over(&mut self, window: WindowKey) -> Vec<Sent> {
        let typing = self.session.typing(window, std::mem::take);
        let held = typing.held.and_then(|held| self.send_held(window, held));
        let mut sent = typing.going;
        sent.extend(held);
        sent.retain(|sent| !self.plugins_answered(std::slice::from_ref(sent)));
        for draft in typing.names {
            // A name sent before may still wait for its plugin's answer.
            if draft.sent {
                let object = draft.object.as_ref();
                sent.extend(self.sent(window, &draft.place, object, &naming(&draft)));
            } else {
                sent.extend(self.send_name(window, &draft));
            }
        }
        sent
    }

    /// Whether the plugins did all they were asked with `sent`, or stopped
    /// meanwhile.
    pub(super) fn plugins_answered(&self, sent: &[Sent]) -> bool {
        sent.iter()
            .all(|sent| self.session.plugins().has_answered(&sent.asked))
    }

    /// Wait until the plugins took all of `sent`, for at most
    /// [`TYPING_TIMEOUT`], as the app ends without another frame or the
    /// plugin stops next. The window you typed the rest in says that it
    /// wasn't saved.
    pub(super) fn wait_for_typing(&mut self, sent: &[Sent]) {
        let start = Instant::now();
        self.poll_plugins();
        while !self.plugins_answered(sent) {
            if start.elapsed() >= TYPING_TIMEOUT {
                tracing::warn!("a plugin didn't take what you typed in time");
                for sent in sent {
                    if !self.plugins_answered(std::slice::from_ref(sent)) {
                        let typed = sent.typed.clone();
                        let plugins = self.session.plugins();
                        plugins.tell(sent.window, Opening::NotTaken { typed });
                    }
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            self.poll_plugins();
        }
        #[cfg(feature = "test-hooks")]
        self.typing_waits.push(start.elapsed());
    }

    /// Say that a plugin didn't take the last text in `sent` in time. The
    /// window stays open for that once.
    pub(super) fn show_not_taken(&mut self, sent: &[Sent]) {
        tracing::warn!("a plugin didn't take what you typed in time");
        let mut late = sent.iter().rev();
        if let Some(sent) = late.find(|sent| !self.plugins_answered(std::slice::from_ref(*sent))) {
            self.show_not_saved(sent.typed.clone());
            self.stayed = true;
        }
    }

    /// Say that the text you `typed` wasn't saved, since its field changed
    /// elsewhere, and offer to copy it.
    fn show_changed_elsewhere(&mut self, typed: String) {
        self.show_unsaved(UnsavedText {
            text: typed,
            changed_elsewhere: true,
        });
    }

    fn show_not_saved(&mut self, typed: String) {
        self.show_unsaved(UnsavedText {
            text: typed,
            changed_elsewhere: false,
        });
    }

    /// Say that `text` wasn't saved, and offer to copy it.
    pub(super) fn show_unsaved(&mut self, text: UnsavedText) {
        let why = if text.changed_elsewhere {
            AppError::new("revision_conflict", "It changed elsewhere.")
        } else {
            AppError::new("plugin_timeout", "Noura couldn't save this text.")
        };
        self.show_notice("Your text wasn't saved", why, None);
        self.notice_text = Some(text);
    }

    /// Say what the plugins didn't take in time once the quit that waited for
    /// them ended in another window.
    fn poll_late(&mut self) {
        let Some((sent, until)) = &self.late else {
            return;
        };
        let answered = self.plugins_answered(sent);
        if !answered && Instant::now() < *until {
            return;
        }
        if let Some((sent, _)) = self.late.take() {
            if !answered {
                self.show_not_taken(&sent);
            }
            self.note_text_held();
        }
    }

    /// Keep what you typed in the name field `node_id` of the plugin view
    /// at `place`, which started from `started`, so that a name still in
    /// the field when the window closes reaches the plugin first.
    pub fn set_plugin_name_draft(
        &mut self,
        place: PluginPlace,
        node_id: &str,
        started: &str,
        typed: &str,
    ) {
        let draft = NameDraft {
            object: self.plugin_object(&place),
            place,
            node: node_id.to_owned(),
            started: started.to_owned(),
            typed: typed.to_owned(),
            sent: false,
            refused: false,
        };
        self.typing(|typing| {
            let same = |held: &&mut NameDraft| held.place == draft.place && held.node == draft.node;
            match typing.names.iter_mut().find(same) {
                Some(held) => *held = draft,
                None => typing.names.push(draft),
            }
        });
    }

    /// Forget what you typed in the name field `node_id` at `place`, as
    /// once the field sent its name or you cancelled it.
    pub fn clear_plugin_name_draft(&mut self, place: &PluginPlace, node_id: &str) {
        self.typing(|typing| {
            typing
                .names
                .retain(|draft| !(draft.place == *place && draft.node == node_id));
        });
    }

    /// A cancel from a name field ends what it held. A name it sent waits
    /// for the plugin's answer: the field may stay with the name in it, as
    /// after a create that failed.
    fn forget_name_draft(&mut self, place: &PluginPlace, event: &Event) {
        match event {
            Event::Named(naming) => self.typing(|typing| {
                if let Some(draft) = typing
                    .names
                    .iter_mut()
                    .find(|draft| draft.place == *place && draft.node == naming.node)
                {
                    draft.sent = true;
                }
            }),
            Event::Cancelled(node) => {
                let node = node.clone();
                self.clear_plugin_name_draft(place, &node);
            }
            _ => {}
        }
    }

    /// Once the plugins answered, a name that reached its plugin is done
    /// when its field went away or starts from another name. When the
    /// field still shows as it did, the name in it waits again to reach
    /// the plugin if the window closes.
    fn settle_name_drafts(&mut self) {
        if !self.typing(|typing| typing.names.iter().any(|draft| draft.sent)) {
            return;
        }
        let frame = self.plugin_frame();
        let drafts = self.typing(|typing| std::mem::take(&mut typing.names));
        let names = drafts
            .into_iter()
            .filter_map(|mut draft| {
                if !draft.sent {
                    return Some(draft);
                }
                let shows = self.shows_name_field(&frame, &draft);
                draft.sent = false;
                draft.refused = true;
                shows.then_some(draft)
            })
            .collect();
        self.typing(|typing| typing.names = names);
    }

    /// Whether the view at the draft's place still shows its name field as it
    /// started.
    fn shows_name_field(&self, frame: &PluginFrame, draft: &NameDraft) -> bool {
        self.view_holds(frame, &draft.place, |view| {
            shows_name_field(view.root(), &draft.node, &draft.started)
        })
    }

    /// Whether the plugin stopped drawing the draft's name field in the view
    /// at its place.
    fn ended(&self, frame: &PluginFrame, draft: &NameDraft) -> bool {
        self.view_holds(frame, &draft.place, |view| !holds(view.root(), &draft.node))
    }

    /// Whether the view at `place`, as `frame` shows it or as its plugin drew
    /// the panel, is as `test` says.
    fn view_holds(
        &self,
        frame: &PluginFrame,
        place: &PluginPlace,
        test: impl Fn(&View) -> bool,
    ) -> bool {
        let shows =
            |view: Option<&PluginView>| view.and_then(|view| view.as_ref().ok()).is_some_and(&test);
        match place {
            PluginPlace::Page(page_id) => shows(frame.page(page_id)),
            PluginPlace::Sidebar(page_id) => shows(frame.sidebar(page_id)),
            PluginPlace::Panel(tab) => self.plugin_panel(*tab).as_ref().is_some_and(&test),
            PluginPlace::Inbox { plugin, section } => shows(frame.inbox_section(plugin, section)),
            PluginPlace::Settings(section_id) => shows(frame.settings(section_id)),
        }
    }

    /// Send the name in `draft`, which you typed in `window`, to its plugin,
    /// unless it names nothing new. Returns what the plugin has to answer.
    fn send_name(&mut self, window: WindowKey, draft: &NameDraft) -> Option<Sent> {
        draft.new_name()?;
        let (event, object) = (naming(draft), draft.object.as_ref());
        self.send_event_about(window, &draft.place, object, &event, Some(&draft.started));
        self.sent(window, &draft.place, object, &event)
    }

    /// The rows in `range` of the virtual list `node_id` in the plugin
    /// page `page_id`. The plugin fetches rows on its own thread as they're
    /// first asked for, and a row is `None` until it arrives. The error
    /// says why the plugin's rows can't be shown.
    pub fn plugin_rows(
        &mut self,
        page_id: &str,
        node_id: &str,
        range: Range<u32>,
    ) -> Result<Vec<Option<VirtualRow>>, String> {
        self.session.plugins().virtual_rows(page_id, node_id, range)
    }

    /// Draw the plugin page `page_id`, which a window shows now, again when
    /// the time it asked for came. Returns how long until then, so the
    /// window draws a frame then. A page no window shows is never asked
    /// about, so it doesn't draw.
    pub fn plugin_page_redraw(&self, page_id: &str) -> Option<Duration> {
        self.session.plugins().page_redraw(page_id)
    }

    /// Whether the Settings section `section_id` is a plugin's page.
    pub fn is_plugin_settings(&self, section_id: &str) -> bool {
        section_id.starts_with(SETTINGS_PREFIX)
    }

    /// The tools running plugins offer to AI assistants, while each plugin
    /// is on and holds the `tools` capability.
    pub fn plugin_tools(&self) -> Vec<PluginTool> {
        self.plugin_frame().tools().to_vec()
    }

    /// Call the tool `name` of the plugin `plugin_id` with JSON
    /// `arguments`, and wait for its answer. Arguments that don't match
    /// the tool's schema never reach the plugin. Call this off the window's
    /// thread: the plugin may take up to its call deadline.
    pub fn call_plugin_tool(
        &self,
        plugin_id: &str,
        name: &str,
        arguments: &str,
    ) -> Result<String, AppError> {
        self.session
            .plugins()
            .call_tool(plugin_id, name, arguments, None)
    }

    /// The properties panel the plugin that holds the type of the object
    /// open in `tab` draws at the top of its note. `None` when the tab shows
    /// no object of a running plugin's type, or the plugin has nothing to
    /// show for it or fails to draw it. The plugin draws on its own thread,
    /// so the panel it drew last shows until its new one arrives.
    pub fn plugin_panel(&self, tab: TabId) -> Option<View> {
        let session = self.notes.sessions.get(&tab)?;
        let object_type = session.object_type()?;
        let object_id = session.object_id()?;
        self.session
            .plugins()
            .panel(object_type, object_id, session.revision())
            // A root with nothing in it shows nothing.
            .filter(|view| !view.root().children.is_empty())
    }

    /// Show what changed in the plugins service now, and wake the other
    /// windows to show it too.
    fn plugins_changed(&mut self) {
        self.poll_plugins();
        self.session.wake_all();
    }

    /// Take new plugin builds and the running plugins' answers, and show
    /// what the plugins add when it changed. Returns whether anything did.
    pub(super) fn poll_plugins(&mut self) -> bool {
        let downloaded = self.poll_plugin_download();
        let (frame, openings) = self.session.plugins().poll(Some(self.key));
        self.note_unsaved(&openings);
        let downloaded = self.poll_plugin_installing() || downloaded;
        let (version, acts, types) = (frame.version(), frame.acts(), frame.types_generation());
        if types != self.types_seen {
            // A plugin registered or released a type: the files of that
            // type are checked against its schema again, or no longer.
            self.types_seen = types;
            self.relist();
        }
        if !frame.is_working() {
            self.settle_name_drafts();
        }
        // Text that wasn't saved shows here before the window goes.
        let kept = |opening: &Opening| matches!(opening, Opening::ChangedElsewhere { .. });
        let stays = !self.stayed && self.is_leaving_window() && openings.iter().any(kept);
        if stays {
            self.keep_editing();
        }
        self.poll_late();
        self.typing_sent_while_leaving();
        let acted = acts != self.plugin_acts_seen;
        if acted {
            // Open notes take what the plugins wrote.
            self.plugin_acts_seen = acts;
            self.check_notes_on_disk();
        }
        let opened = !openings.is_empty();
        if version == self.plugins_seen {
            self.open_for_plugins(openings);
            self.show_asked_name(&frame);
            self.stayed |= stays;
            return downloaded || acted || opened;
        }
        self.plugins_seen = version;
        self.tell_missed_plugins();
        self.show_plugin_pages(frame.pages());
        self.open_for_plugins(openings);
        self.show_asked_name(&frame);
        self.stayed |= stays;
        self.show_plugin_settings(frame.settings_pages());
        self.listeners.emit(Change::Plugins);
        self.listeners.emit(Change::Commands);
        self.listeners.emit(Change::Inbox);
        true
    }

    /// Do what running plugins asked of this window, oldest first: show
    /// objects, pages once they are in the rail, and Settings, and move
    /// objects to the trash. An object Noura can't find says so; a page the plugin
    /// doesn't add is passed over.
    fn open_for_plugins(&mut self, openings: Vec<Opening>) {
        if self.closed || self.is_leaving_window() {
            return;
        }
        for opening in openings {
            match opening {
                Opening::Object { id, how } => self.open_object(&id, how),
                Opening::Path { path, how } => self.open_file(&path, how),
                Opening::Url(url) => {
                    if let Err(error) = self.system.open_url(&url) {
                        tracing::warn!(%error, "the default browser didn't open an address");
                    }
                }
                Opening::Page(page_id) => {
                    if self.rail.page(&page_id).is_some() {
                        self.open_page(&page_id, OpenAs::Preview);
                        self.page_opened = Some(page_id);
                    }
                }
                Opening::Trash(id) => self.trash_object(&id),
                Opening::Settings(section) => self.open_settings_at(&section),
                Opening::Ticked { item, written } => self.show_tick(&item, written),
                Opening::Repeated { page, written } => self.show_repeated(page, written),
                Opening::DatesChanged {
                    page,
                    written,
                    deleted,
                } => self.show_dates_changed(page, written, deleted),
                Opening::DatesWaiting { page, written } => self.hold_dates(page, written),
                Opening::DatesSettled {
                    page,
                    written,
                    quiet,
                } => self.settle_dates(page, written, quiet),
                Opening::ChangedElsewhere { typed } => self.show_changed_elsewhere(typed),
                Opening::Saved {
                    object,
                    node,
                    typed,
                } => {
                    if self.saved_texts.len() >= MOST_SAVED {
                        self.saved_texts.clear();
                    }
                    self.forget_unsaved(&typed);
                    self.saved_texts.insert((object, node), typed);
                }
                Opening::NotTaken { typed } => self.show_not_saved(typed),
                Opening::EntryMoved {
                    page,
                    moved,
                    written,
                } => self.show_moved(page, &moved, written),
                Opening::EntryStayed { title, why } => {
                    let error = match why {
                        Stayed::ChangedElsewhere => {
                            AppError::new("revision_conflict", "It changed elsewhere.")
                        }
                        Stayed::Failed => AppError::new("not_moved", ""),
                    };
                    let title = format!("Couldn't move \u{201c}{title}\u{201d}");
                    self.show_notice(&title, error, None);
                }
            }
        }
    }

    /// Show the hidden sidebar once the page a plugin opened asks for a name
    /// there, as a new project's, which you couldn't see otherwise.
    fn show_asked_name(&mut self, frame: &PluginFrame) {
        let Some(Ok(view)) = self
            .page_opened
            .as_deref()
            .and_then(|page| frame.sidebar(page))
        else {
            return;
        };
        let asks = asks_name(view.root());
        if asks && !self.layout.sidebar_shown {
            self.toggle_sidebar();
        }
        if asks || !frame.is_working() {
            self.page_opened = None;
        }
    }

    /// Move the object with the stable ID `id` to the trash, wherever its
    /// file is now, as Move to Trash in the file tree does, but leaving the
    /// tree's current row where it is.
    fn trash_object(&mut self, id: &str) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        match workspace.engine().read_object(id) {
            Ok(object) => self.trash_item(&object.relative_path, false),
            Err(error) => {
                tracing::warn!(code = %error.code, "a plugin asked to trash an object Noura can't read");
                self.show_notice(
                    "Couldn't move it to the trash",
                    AppError::new(
                        "object_not_found",
                        "Noura couldn't find it in the workspace.",
                    ),
                    None,
                );
            }
        }
    }

    /// Open the object with the stable ID `id` as `how` says, wherever its
    /// file is now.
    fn open_object(&mut self, id: &str, how: OpenAs) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        match workspace.engine().read_object(id) {
            Ok(object) => self.open_file(&object.relative_path, how),
            Err(error) => {
                tracing::warn!(code = %error.code, "a plugin asked to open an object Noura can't read");
                self.show_notice(
                    "Couldn't open it",
                    AppError::new(
                        "object_not_found",
                        "Noura couldn't find it in the workspace.",
                    ),
                    None,
                );
            }
        }
    }

    /// Make the rail's plugin pages `pages`, as (page ID, title).
    pub(super) fn show_plugin_pages(&mut self, pages: &[(String, String)]) {
        let gone: Vec<String> = self
            .rail
            .ordered()
            .iter()
            .filter(|page| is_plugin_page(&page.id))
            .filter(|page| !pages.iter().any(|(id, _)| *id == page.id))
            .map(|page| page.id.clone())
            .collect();
        for id in gone {
            self.unregister_page(&id);
        }
        for (id, title) in pages {
            let shown = self.rail.page(id).map(|page| page.title.as_str());
            if shown != Some(title.as_str()) {
                self.register_page(id, title);
            }
        }
    }

    /// Keep Settings' search entries for plugin settings pages in sync with
    /// `pages`, as (section ID, title). Plugin settings live inside each
    /// plugin's details page in Plugins rather than the main Settings sidebar.
    fn show_plugin_settings(&mut self, pages: &[(String, String)]) {
        let next: Vec<crate::SettingsSection> = pages
            .iter()
            .map(|(id, title)| crate::SettingsSection {
                id: id.clone(),
                title: title.clone(),
                group: SettingsGroup::Workspace,
                keywords: String::new(),
            })
            .collect();
        if self.plugin_settings_sections != next {
            self.plugin_settings_sections = next;
            self.listeners.emit(Change::Settings);
        }
    }

    /// Take the plugin pages out of the rail, without touching the tabs,
    /// before a workspace's saved tabs come back: a tab on a plugin page
    /// waits until its plugin adds the page again.
    pub(super) fn forget_plugin_pages(&mut self) {
        let pages: Vec<String> = self
            .rail
            .ordered()
            .iter()
            .filter(|page| is_plugin_page(&page.id))
            .map(|page| page.id.clone())
            .collect();
        for id in pages {
            self.rail.unregister(&id);
        }
    }
}

/// The title of the notice that says why `action` failed.
fn failure_title(action: &PluginAction) -> &'static str {
    match action {
        PluginAction::SetEnabled(true) => "Couldn't turn the plugin on",
        PluginAction::SetEnabled(false) => "Couldn't turn the plugin off",
        PluginAction::Add => "Couldn't add the plugin",
        PluginAction::Uninstall => "Couldn't remove the plugin",
        PluginAction::ApproveUpdate => "Couldn't run the new build",
        PluginAction::DeclineUpdate => "Couldn't keep the installed build",
        PluginAction::CheckForUpdate => "Couldn't check for updates",
        PluginAction::Revoke(_) => "Couldn't revoke the permission",
        PluginAction::Allow(_) => "Couldn't allow the permission",
        PluginAction::Restart => "Couldn't start the plugin",
    }
}

/// What leaving the name field of `draft` sends.
fn naming(draft: &NameDraft) -> Event {
    Event::Named(Naming {
        node: draft.node.clone(),
        name: draft.typed.trim().to_owned(),
    })
}

/// Whether `node` or a node under it is `id`.
fn holds(node: &ViewNode, id: &str) -> bool {
    node.id == id || node.children.iter().any(|child| holds(child, id))
}

/// Whether `node` or a node under it is a name field.
fn asks_name(node: &ViewNode) -> bool {
    matches!(node.kind, ViewKind::NameField { .. }) || node.children.iter().any(asks_name)
}

/// Whether `node` or a node under it is the name field `id`, starting from
/// `started`.
fn shows_name_field(node: &ViewNode, id: &str, started: &str) -> bool {
    if node.id == id {
        return matches!(&node.kind, ViewKind::NameField { value, .. } if value == started);
    }
    node.children
        .iter()
        .any(|child| shows_name_field(child, id, started))
}

/// The view at `place`, whose panel shows `object`.
fn view_at<'a>(place: &'a PluginPlace, object: Option<&'a (String, String)>) -> Option<ViewAt<'a>> {
    Some(match place {
        PluginPlace::Page(page_id) => ViewAt::Page(page_id),
        PluginPlace::Sidebar(page_id) => ViewAt::Sidebar(page_id),
        PluginPlace::Settings(section_id) => ViewAt::Settings(section_id),
        PluginPlace::Inbox { plugin, section } => ViewAt::Inbox { plugin, section },
        PluginPlace::Panel(_) => {
            let (object_type, object_id) = object?;
            ViewAt::Panel {
                object_type,
                object_id,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{super::unsaved::UnsavedText, names_object};
    use crate::{App, LanguageChoice};

    #[test]
    fn a_plugin_that_didnt_take_text_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::launch(dir.path());
        app.show_unsaved(UnsavedText {
            text: "Typed.".to_owned(),
            changed_elsewhere: false,
        });
        let notice = app.notice().expect("the notice");
        assert_eq!(notice.title, "Your text wasn't saved");
        assert_eq!(notice.message, "Noura couldn't save this text.");

        app.set_language(LanguageChoice::Fr);
        app.show_unsaved(UnsavedText {
            text: "Typed.".to_owned(),
            changed_elsewhere: false,
        });
        let notice = app.notice().expect("the notice");
        assert_eq!(notice.message, "Noura n'a pas pu enregistrer ce texte.");
    }

    #[test]
    fn a_node_names_an_object_only_with_its_whole_stable_id() {
        for node in [
            "title:task_01jbcdefghjkmnpqrstvwxyz0a",
            "subtask-name:0:5f3a:task_01jbcdefghjkmnpqrstvwxyz0a",
            "task_01jbcdefghjkmnpqrstvwxyz0a/body",
            "orb-instructions:orb_00000000000000000000000000",
        ] {
            assert!(names_object(node), "{node}");
        }
        for node in [
            "title",
            "title:task-42",
            "size:large",
            "title:task_",
            "title:task_01jb",
            "title:_01jbcdefghjkmnpqrstvwxyz0a",
        ] {
            assert!(!names_object(node), "{node}");
        }
    }
}
