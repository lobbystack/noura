//! A started plugin that several threads may call, and the router that
//! carries one plugin's command calls to another.
//!
//! [`RunningPlugin`] starts its store on its first call and again after a
//! call fails, since a store that trapped can't run again. A plugin that
//! fails [`MAX_FAILURES`] times within [`FAILURE_WINDOW`] stops for the
//! session until [`RunningPlugin::restart`]. Calls into one plugin take
//! turns. A command call from another plugin waits at most the call
//! deadline for its turn, and a call that would come back into a plugin
//! waiting for it fails at once, so a cycle never hangs.

use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use wasmtime::Engine;
use wasmtime::component::Component;

use crate::{
    Capability, ClockReading, Command, ConfigScope, Drawn, EntryChange, Event, InboxSection,
    KernelEvent, Limits, Node, Page, PluginError, PluginManifest, Reads, ServiceError, Services,
    Tool, VirtualRow,
    instance::{CallError, Grants, LinkedPlugin, Lists, Owner, PluginInstance, Registration},
    object_types::next_instance,
    runtime::EpochTicker,
    slow_work,
};

/// How many failures stop a plugin for the session, when they come within
/// [`FAILURE_WINDOW`] of each other.
pub const MAX_FAILURES: usize = 3;

/// See [`MAX_FAILURES`].
pub const FAILURE_WINDOW: Duration = Duration::from_secs(60);

/// Where a plugin draws a view.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Surface {
    /// A page in the rail, by the plugin's page ID.
    Page(String),
    /// The section a page adds to the sidebar while it shows, by the
    /// plugin's page ID.
    Sidebar(String),
    /// A section in the Inbox, by the plugin's section ID.
    InboxSection(String),
    /// The plugin's page in Settings.
    Settings,
}

impl Surface {
    /// The capability a plugin needs to draw here.
    pub fn capability(&self) -> &'static str {
        match self {
            Self::Page(_) | Self::Sidebar(_) => "views",
            Self::InboxSection(_) => "inbox-sections",
            Self::Settings => "settings",
        }
    }
}

/// Whether a plugin keeps failing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Health {
    /// Its failures within the last [`FAILURE_WINDOW`].
    pub recent_failures: usize,
    /// It failed [`MAX_FAILURES`] times within [`FAILURE_WINDOW`] and runs
    /// no more calls until [`RunningPlugin::restart`].
    pub stopped: bool,
    /// It stopped at its first call, because it needs a newer version of
    /// Noura.
    pub needs_newer_noura: bool,
}

/// A plugin's cached pre-linked component and active store, when it has one.
/// A call holds it while it runs. Caching `linked` avoids re-linking every
/// WIT interface whenever a store restarts.
#[derive(Default)]
struct Slot {
    linked: Option<LinkedPlugin>,
    instance: Option<PluginInstance>,
}

/// A plugin's recent failures. It has its own lock, which no call holds
/// while the plugin runs, so reading a plugin's health never waits for
/// its call.
#[derive(Default)]
struct Failures {
    /// When each recent failure happened, oldest first.
    at: Vec<Instant>,
    stopped: bool,
    /// Why this version of Noura can't start it, when it can't.
    needs_newer_noura: Option<String>,
    /// What the last failure was.
    last: Option<String>,
}

/// A started plugin. Each call runs its code in the plugin's own store,
/// with only the capabilities the plugin declares and you approved. The
/// object types it registers stay its own across new stores until it is
/// dropped or loses the `object-types` capability.
pub struct RunningPlugin {
    manifest: PluginManifest,
    /// Holds the object types the plugin registers.
    token: u64,
    component: Component,
    engine: Engine,
    epochs: Arc<EpochTicker>,
    limits: Limits,
    start_deadline: Duration,
    grants: Grants,
    services: Services,
    slot: Mutex<Slot>,
    /// The lists the plugin read as it drew its views last. A drawing pass
    /// holds them while it holds the slot.
    lists: Mutex<Lists>,
    failures: Mutex<Failures>,
    /// What it has read of the workspace.
    reads: Arc<Reads>,
}

impl RunningPlugin {
    #[allow(
        clippy::too_many_arguments,
        reason = "internal constructor taking the host's execution parameters"
    )]
    pub(crate) fn new(
        manifest: PluginManifest,
        component: Component,
        engine: Engine,
        epochs: Arc<EpochTicker>,
        limits: Limits,
        start_deadline: Duration,
        approved: &[Capability],
        services: Services,
    ) -> Self {
        let grants = Arc::new(RwLock::new(Capability::granted(
            &manifest.capabilities,
            approved,
        )));
        Self {
            manifest,
            token: next_instance(),
            component,
            engine,
            epochs,
            limits,
            start_deadline,
            grants,
            services,
            slot: Mutex::new(Slot::default()),
            lists: Mutex::default(),
            failures: Mutex::new(Failures::default()),
            reads: Arc::default(),
        }
    }

    pub fn id(&self) -> &str {
        &self.manifest.id
    }

    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    /// What the plugin has read of the workspace since it started.
    pub fn reads(&self) -> &Reads {
        &self.reads
    }

    /// Whether the plugin read the clock on an earlier day, so what it
    /// shows as today may be yesterday.
    pub fn drew_another_day(&self) -> bool {
        let now = self
            .services
            .clock
            .as_ref()
            .map_or_else(ClockReading::system, |clock| clock.now());
        self.reads.is_from_another_day(&now.day())
    }

    /// What the plugin may use now: what it declares and you approved.
    pub fn granted(&self) -> Vec<Capability> {
        self.grants.read().clone()
    }

    /// Use `approved` from the plugin's next call on, as after you revoke
    /// a capability. Without `object-types`, the plugin's types are no
    /// longer its own.
    pub fn set_approved(&self, approved: &[Capability]) {
        let granted = Capability::granted(&self.manifest.capabilities, approved);
        if !Capability::holds(&granted, "object-types") {
            self.services.types.release(self.token);
        }
        *self.grants.write() = granted;
        if let Some(router) = self.services.router.upgrade() {
            router.changed();
        }
    }

    /// Whether the plugin keeps failing. This doesn't wait for a call
    /// that is running.
    pub fn health(&self) -> Health {
        let mut failures = self.failures.lock();
        failures.forget_old();
        Health {
            recent_failures: failures.at.len(),
            stopped: failures.stopped,
            needs_newer_noura: failures.needs_newer_noura.is_some(),
        }
    }

    /// Let a stopped plugin run again, in a new store, with its failures
    /// forgotten. A stopped plugin runs no call, so this waits for none.
    pub fn restart(&self) {
        let mut slot = self.slot.lock();
        slot.instance = None;
        *self.failures.lock() = Failures::default();
    }

    pub fn pages(&self) -> Result<Vec<Page>, PluginError> {
        self.call(PluginInstance::pages)
    }

    pub fn render(&self, page: &str) -> Result<Vec<Node>, PluginError> {
        self.call(|instance| instance.render(page))
    }

    /// Rows `start` up to `start + count` of the virtual list `node` in a
    /// page's view, as the plugin returned them. See [`crate::check_rows`]
    /// for the checks before drawing them.
    pub fn rows(
        &self,
        page: &str,
        node: &str,
        start: u32,
        count: u32,
    ) -> Result<Vec<VirtualRow>, PluginError> {
        self.call(|instance| instance.rows(page, node, start, count))
    }

    pub fn handle_event(&self, page: &str, event: &Event) -> Result<(), PluginError> {
        self.call(|instance| instance.handle_event(page, event))
    }

    /// The nodes of the section the page `page` adds to the sidebar: none
    /// for no section.
    pub fn render_sidebar(&self, page: &str) -> Result<Vec<Node>, PluginError> {
        self.call(|instance| instance.render_sidebar(page))
    }

    /// Hand the plugin a kernel event: a shortcut, a menu bar entry, the
    /// microphone or a recording. It counts as something you did, so the
    /// caller marks it as an answer to you, as for a view's event.
    pub fn handle_kernel_event(&self, event: &KernelEvent) -> Result<(), PluginError> {
        self.call(|instance| instance.handle_kernel_event(event))
    }

    /// Tell the plugin its settings in `scope` changed from outside it.
    pub fn config_changed(&self, scope: ConfigScope) -> Result<(), PluginError> {
        self.call(|instance| instance.config_changed(scope))
    }

    pub fn commands(&self) -> Result<Vec<Command>, PluginError> {
        self.call(PluginInstance::commands)
    }

    /// Run the command `id`. The inner result is the command's own
    /// answer or the message it failed with.
    pub fn run_command(
        &self,
        id: &str,
        input: &str,
    ) -> Result<Result<String, String>, PluginError> {
        self.call(|instance| instance.run_command(id, input))
    }

    pub fn inbox_sections(&self) -> Result<Vec<InboxSection>, PluginError> {
        self.call(PluginInstance::inbox_sections)
    }

    pub fn settings_page(&self) -> Result<Option<String>, PluginError> {
        self.call(PluginInstance::settings_page)
    }

    pub fn tools(&self) -> Result<Vec<Tool>, PluginError> {
        self.call(PluginInstance::tools)
    }

    /// Run the tool `name` with JSON `arguments`. The inner result is the
    /// tool's own answer or the message it failed with.
    pub fn call_tool(
        &self,
        name: &str,
        arguments: &str,
        key: Option<&str>,
    ) -> Result<Result<String, String>, PluginError> {
        self.call(|instance| instance.call_tool(name, arguments, key))
    }

    /// Ask the plugin for its object types and register each one in the
    /// workspace's registry. Needs the `object-types` capability. Each type
    /// comes back with whether it registered: the kernel's own types, a
    /// type another plugin holds and an invalid schema each fail with a
    /// structured error, and the other types register all the same. Types
    /// it registered before and no longer lists stay its own.
    pub fn register_object_types(&self) -> Result<Vec<Registration>, PluginError> {
        self.call(PluginInstance::register_object_types)
    }

    /// The object types the plugin lists, without registering them.
    pub(crate) fn listed_object_types(&self) -> Result<Vec<String>, PluginError> {
        self.call(PluginInstance::listed_object_types)
    }

    /// Give up the object types the plugin holds, as when it turns off.
    /// Another start of it registers them again.
    pub fn release_object_types(&self) {
        self.services.types.release(self.token);
    }

    /// The types the plugin holds, sorted.
    pub fn object_types(&self) -> Vec<String> {
        let types = &self.services.types;
        types
            .types_of(&self.manifest.id)
            .into_iter()
            .filter(|object_type| types.held_by(object_type, self.token))
            .collect()
    }

    /// The nodes of the properties panel of the object `object`, one of
    /// the plugin's types. Needs the `object-types` capability.
    pub fn render_panel(&self, object: &str) -> Result<Drawn, PluginError> {
        self.call(|instance| instance.drawn(|instance| instance.render_panel(object)))
    }

    /// Tell the plugin about `event` in the properties panel of the object
    /// `object`.
    pub fn handle_panel_event(&self, object: &str, event: &Event) -> Result<(), PluginError> {
        self.call(|instance| instance.handle_panel_event(object, event))
    }

    /// The nodes of the view at `surface`.
    pub fn render_surface(&self, surface: &Surface) -> Result<Vec<Node>, PluginError> {
        self.call(|instance| render_surface(instance, surface))
    }

    /// The nodes of the views at `surfaces`, in order, drawn as one pass:
    /// no other call into the plugin runs between them, and each list the
    /// plugin reads answers every view of the pass until the workspace
    /// changes, and the next pass too when nothing changed before it. Each
    /// view is a call of its own, with its own deadline. A single pass
    /// records at most one failure strike: if instantiation fails, or if a
    /// second surface fails in the same pass, the remaining surfaces return
    /// that error without re-instantiating or burning extra strikes.
    pub fn render_surfaces(&self, surfaces: &[Surface]) -> Vec<Result<Drawn, PluginError>> {
        let mut slot = self.slot.lock();
        let revision = self
            .services
            .workspace
            .as_ref()
            .and_then(|workspace| workspace.revision());
        let mut kept = self.lists.lock();
        let mut lists = std::mem::take(&mut *kept);
        lists.start_pass(revision);
        let mut pass_failed = false;
        let mut abort_with: Option<PluginError> = None;
        let mut drawn = Vec::with_capacity(surfaces.len());
        for surface in surfaces {
            if let Some(error) = &abort_with {
                drawn.push(Err(error.clone()));
                continue;
            }
            let (result, start_failed) = self.run_once(
                &mut slot,
                vec![self.manifest.id.clone()],
                !pass_failed,
                |instance| {
                    instance.lend_lists(std::mem::take(&mut lists));
                    let drawn = instance
                        .drawn(|instance| render_surface(instance, surface))
                        .and_then(|mut drawn| {
                            if let Surface::Page(page) = surface {
                                drawn.changeable =
                                    instance.changeable_entries(page, &drawn.nodes)?;
                            }
                            Ok(drawn)
                        });
                    lists = instance.take_lists();
                    drawn
                },
            );
            if let Err(error) = &result {
                if start_failed || matches!(error, PluginError::Stopped) {
                    pass_failed = true;
                    abort_with = Some(error.clone());
                } else if error.is_failure() {
                    if pass_failed {
                        abort_with = Some(error.clone());
                    } else {
                        pass_failed = true;
                        if self.failures.lock().stopped {
                            abort_with = Some(PluginError::Stopped);
                        }
                    }
                }
            }
            drawn.push(result);
        }
        *kept = lists;
        drawn
    }

    /// Tell the plugin about `event` in the view at `surface`.
    pub fn handle_surface_event(
        &self,
        surface: &Surface,
        event: &Event,
    ) -> Result<(), PluginError> {
        self.call(|instance| match surface {
            Surface::Page(page) | Surface::Sidebar(page) => instance.handle_event(page, event),
            Surface::InboxSection(section) => instance.handle_inbox_event(section, event),
            Surface::Settings => instance.handle_settings_event(event),
        })
    }

    /// Tell the plugin you moved an entry of a calendar grid on its page
    /// `page`. The inner error is the plugin's own answer.
    pub fn change_entry(
        &self,
        page: &str,
        change: &EntryChange,
    ) -> Result<Result<(), ServiceError>, PluginError> {
        self.call(|instance| instance.change_entry(page, change))
    }

    /// Every reminder this plugin schedules in `[from, to)`.
    pub fn upcoming_reminders(
        &self,
        from: &str,
        to: &str,
    ) -> Result<Vec<crate::Reminder>, PluginError> {
        self.call(|instance| instance.upcoming_reminders(from, to))
    }

    /// Tell the plugin you clicked a reminder notification or one of its actions.
    pub fn reminder_acted(
        &self,
        id: &str,
        object: &str,
        action: Option<&str>,
    ) -> Result<(), PluginError> {
        self.call(|instance| instance.reminder_acted(id, object, action))
    }

    /// What the plugin's last failure was, for whoever wrote it.
    pub fn last_failure(&self) -> Option<String> {
        self.failures.lock().last.clone()
    }

    /// Start the plugin's store now, when it has none, instead of on its
    /// first call.
    pub(crate) fn start_store(&self) -> Result<(), PluginError> {
        self.call(|_| Ok(()))
    }

    /// A call that nothing else waits for: it takes its turn however long
    /// the plugin's other calls take.
    fn call<R>(
        &self,
        call: impl FnOnce(&mut PluginInstance) -> Result<R, PluginError>,
    ) -> Result<R, PluginError> {
        let mut slot = self.slot.lock();
        self.run(&mut slot, vec![self.manifest.id.clone()], call)
    }

    /// A call that the plugins in `chain` wait for. It fails as busy when
    /// it doesn't get its turn within the call deadline.
    fn call_for(
        &self,
        chain: &[String],
        call: impl FnOnce(&mut PluginInstance) -> Result<Offered, PluginError>,
    ) -> Result<Offered, PluginError> {
        let Some(mut slot) = self.slot.try_lock_for(self.limits.call_deadline) else {
            return Err(PluginError::Busy {
                plugin: self.manifest.id.clone(),
            });
        };
        let mut chain = chain.to_vec();
        chain.push(self.manifest.id.clone());
        self.run(&mut slot, chain, call)
    }

    fn run<R>(
        &self,
        slot: &mut Slot,
        chain: Vec<String>,
        call: impl FnOnce(&mut PluginInstance) -> Result<R, PluginError>,
    ) -> Result<R, PluginError> {
        self.run_once(slot, chain, true, call).0
    }

    /// Run `call`, returning `(result, start_failed)` where `start_failed`
    /// is `true` when the plugin was already stopped or failed while linking
    /// or instantiating its store before `call` ran.
    fn run_once<R>(
        &self,
        slot: &mut Slot,
        chain: Vec<String>,
        record_failure: bool,
        call: impl FnOnce(&mut PluginInstance) -> Result<R, PluginError>,
    ) -> (Result<R, PluginError>, bool) {
        {
            let failures = self.failures.lock();
            if let Some(why) = &failures.needs_newer_noura {
                return (Err(PluginError::NeedsNewerNoura(why.clone())), true);
            }
            if failures.stopped {
                return (Err(PluginError::Stopped), true);
            }
        }
        if slot.instance.is_none() {
            slow_work::note();
        }
        let linked = match &slot.linked {
            Some(linked) => linked,
            None => match LinkedPlugin::new(&self.engine, &self.component) {
                Ok(linked) => slot.linked.insert(linked),
                Err(error) => {
                    if record_failure {
                        self.failed(&error);
                    }
                    return (Err(error), true);
                }
            },
        };
        let instance = match &mut slot.instance {
            Some(instance) => instance,
            empty => match PluginInstance::start(
                linked,
                &self.engine,
                &self.epochs,
                self.limits,
                self.start_deadline,
                Owner {
                    plugin: &self.manifest.id,
                    token: self.token,
                    reads: &self.reads,
                },
                self.grants.clone(),
                self.services.clone(),
            ) {
                Ok(instance) => empty.insert(instance),
                Err(error) => {
                    if record_failure {
                        self.failed(&error);
                    }
                    return (Err(error), true);
                }
            },
        };
        instance.begin(chain);
        let started = Instant::now();
        let result = call(instance);
        let took = started.elapsed();
        if let Err(error) = &result {
            if !matches!(
                error,
                PluginError::CapabilityNotDeclared { .. } | PluginError::NotExported { .. }
            ) {
                tracing::warn!(
                    plugin = %self.manifest.id,
                    ?took,
                    %error,
                    "plugin call failed"
                );
            }
            if error.is_failure() {
                // A store that trapped can't run again. Keep `slot.linked` so
                // the next start reuses the pre-linked `InstancePre`.
                slot.instance = None;
                if record_failure {
                    self.failed(error);
                }
            }
        } else if took >= Duration::from_millis(500) {
            tracing::warn!(plugin = %self.manifest.id, ?took, "slow plugin call");
        }
        (result, false)
    }

    /// Note a failure, and stop the plugin when it keeps failing.
    fn failed(&self, error: &PluginError) {
        let id = &self.manifest.id;
        tracing::warn!(plugin = id, %error, "a plugin call failed");
        let mut failures = self.failures.lock();
        failures.forget_old();
        failures.at.push(Instant::now());
        failures.last = Some(error.to_string());
        if let PluginError::NeedsNewerNoura(why) = error {
            failures.needs_newer_noura = Some(why.clone());
            failures.stopped = true;
        } else if failures.at.len() >= MAX_FAILURES {
            tracing::warn!(plugin = id, "a plugin kept failing and stopped");
            failures.stopped = true;
        }
    }
}

impl Drop for RunningPlugin {
    fn drop(&mut self) {
        self.services.types.release(self.token);
    }
}

fn render_surface(
    instance: &mut PluginInstance,
    surface: &Surface,
) -> Result<Vec<Node>, PluginError> {
    match surface {
        Surface::Page(page) => instance.render(page),
        Surface::Sidebar(page) => instance.render_sidebar(page),
        Surface::InboxSection(section) => instance.render_inbox_section(section),
        Surface::Settings => instance.render_settings(),
    }
}

impl Failures {
    fn forget_old(&mut self) {
        self.at.retain(|failed| failed.elapsed() < FAILURE_WINDOW);
    }
}

/// What a command call found in its target.
enum Offered {
    /// The target ran the command: its answer or its own failure.
    Ran(Result<String, String>),
    /// The target doesn't offer the command to other plugins.
    No,
}

/// Hears which plugin ran a command another plugin called, or failed
/// while running one, so the app can draw that plugin's views again and
/// learn whether it stopped.
pub type CalledListener = Arc<dyn Fn(&str) + Send + Sync>;

/// The running plugins whose commands other plugins may call.
#[derive(Default)]
pub struct Router {
    plugins: RwLock<BTreeMap<String, Arc<RunningPlugin>>>,
    called: RwLock<Option<CalledListener>>,
    /// Counts the changes to which plugins run and what they may use.
    changes: AtomicU64,
}

impl Router {
    /// Let other plugins call `plugin`'s commands, in place of any plugin
    /// with its ID.
    pub fn insert(&self, plugin: Arc<RunningPlugin>) {
        self.plugins.write().insert(plugin.id().to_owned(), plugin);
        self.changed();
    }

    /// Stop routing calls to the plugin `id`, as when it turns off.
    pub fn remove(&self, id: &str) {
        self.plugins.write().remove(id);
        self.changed();
    }

    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }

    /// A number that grows with each change to which plugins run and what
    /// they may use.
    pub(crate) fn version(&self) -> u64 {
        self.changes.load(Ordering::SeqCst)
    }

    /// What the plugin `id` has read, while other plugins may call it.
    pub(crate) fn reads(&self, id: &str) -> Option<Arc<Reads>> {
        Some(self.plugins.read().get(id)?.reads.clone())
    }

    /// Call `listener` with a plugin's ID after it runs a command another
    /// plugin called, or fails while running one.
    pub fn on_called(&self, listener: CalledListener) {
        *self.called.write() = Some(listener);
    }

    /// Run `command` of `plugin` for the plugins in `chain`, the caller
    /// last. The caller's capabilities were checked already.
    pub(crate) fn call(
        &self,
        chain: &[String],
        plugin: &str,
        command: &str,
        input: &str,
    ) -> Result<String, CallError> {
        let target = format!("{plugin}/{command}");
        if chain.iter().any(|waiting| waiting == plugin) {
            return Err(CallError::Busy(plugin.to_owned()));
        }
        let Some(running) = self.plugins.read().get(plugin).cloned() else {
            return Err(CallError::TargetUnavailable(target));
        };
        let outcome = running.call_for(chain, |instance| {
            let offers = instance
                .commands()?
                .iter()
                .any(|offered| offered.id == command && offered.plugins);
            if !offers {
                return Ok(Offered::No);
            }
            instance.run_command(command, input).map(Offered::Ran)
        });
        let ran = match &outcome {
            Ok(Offered::Ran(_)) => true,
            Err(error) => error.is_failure(),
            Ok(Offered::No) => false,
        };
        if ran && let Some(listener) = self.called.read().clone() {
            listener(plugin);
        }
        match outcome {
            Ok(Offered::Ran(answer)) => answer.map_err(CallError::Failed),
            Ok(Offered::No)
            | Err(PluginError::CapabilityNotDeclared { .. } | PluginError::Stopped) => {
                Err(CallError::TargetUnavailable(target))
            }
            Err(PluginError::Busy { plugin }) => Err(CallError::Busy(plugin)),
            // The target's own failure, such as a trap's message, stays
            // in the local log: the caller is another plugin's code.
            Err(error) => {
                tracing::warn!(%error, target, "a plugin failed running another plugin's call");
                Err(CallError::Failed(format!(
                    "The {plugin} plugin failed while running {command}."
                )))
            }
        }
    }
}
