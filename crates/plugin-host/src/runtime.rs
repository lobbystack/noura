//! The Wasmtime setup every plugin runs on: the engine and its code
//! generator, each store's memory cap, the epoch ticker behind call
//! deadlines, and the WASI interfaces the host never links. Trial S7
//! measured these.

use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use wasmtime::component::Component;
use wasmtime::{Config, Engine, ResourceLimiter, Trap};

/// Wasmtime stores one pointer per table element, so table elements count
/// toward the store's memory cap at this size.
const TABLE_ELEMENT_BYTES: usize = size_of::<usize>();

/// The most core instances, tables and linear memories one store may create.
/// The TypeScript hello plugin needs 11 core instances, 3 tables and 3
/// memories. Each memory reserves address space, and Wasmtime's defaults allow
/// 10,000 of each.
pub const MAX_INSTANCES: usize = 32;
/// See [`MAX_INSTANCES`].
pub const MAX_TABLES: usize = 8;
/// See [`MAX_INSTANCES`].
pub const MAX_MEMORIES: usize = 8;

/// How often the host advances the engine's epoch, which bounds how precisely
/// a call deadline fires.
const EPOCH_TICK: Duration = Duration::from_millis(10);

/// The most process-awake time a single ticker wake credits. Anything larger
/// indicates OS sleep or mobile app suspension rather than real execution
/// time, so clamping avoids an unbounded catch-up loop and stops suspended
/// wall-clock time from killing healthy plugins on resume.
const MAX_TICK_STEP: Duration = Duration::from_millis(50);

/// Default call deadline for native Cranelift code.
const CRANELIFT_CALL_DEADLINE: Duration = Duration::from_secs(1);

/// Default call deadline for Pulley's bytecode interpreter.
#[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
const PULLEY_CALL_DEADLINE: Duration = Duration::from_secs(15);

/// One-time instantiation budget for Pulley's bytecode interpreter, so cold
/// startup across several plugins on a phone doesn't trip the call timer.
#[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
const PULLEY_START_DEADLINE: Duration = Duration::from_secs(30);

/// WASI interfaces the host never links. Plugins reach files and the network
/// only through the host's own capability interfaces.
const FORBIDDEN_IMPORTS: [&str; 3] = ["wasi:filesystem/", "wasi:sockets/", "wasi:http/"];

/// The code generator that turns a component into code the host runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// Native code from Cranelift.
    Cranelift,
    /// Bytecode for Wasmtime's Pulley interpreter, which Cranelift also
    /// compiles. The host never runs native code it generated.
    #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
    Pulley,
}

impl Backend {
    /// The code generator this host runs on: Pulley on iOS and Android,
    /// where apps may not generate native code, and Cranelift on desktop.
    #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
    pub fn default_for_host() -> Self {
        if cfg!(any(target_os = "ios", target_os = "android")) {
            Self::Pulley
        } else {
            Self::Cranelift
        }
    }

    /// The code generator this host runs on: Pulley on iOS and Android,
    /// where apps may not generate native code, and Cranelift on desktop.
    #[cfg(not(any(feature = "pulley", target_os = "ios", target_os = "android")))]
    pub fn default_for_host() -> Self {
        Self::Cranelift
    }

    /// One-time instantiation + export-lookup deadline for `backend`.
    /// Tight custom deadlines (below the backend default) are preserved for tests.
    pub(crate) fn start_deadline(self, limits: Limits) -> Duration {
        match self {
            Self::Cranelift => limits.call_deadline,
            #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
            Self::Pulley if limits.call_deadline < PULLEY_CALL_DEADLINE => limits.call_deadline,
            #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
            Self::Pulley => limits.call_deadline.max(PULLEY_START_DEADLINE),
        }
    }
}

/// What one plugin instance may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most memory the instance's store may hold, in bytes: its linear
    /// memories plus its table elements.
    pub memory_bytes: usize,
    /// How long one call into the plugin may run, counting only the
    /// plugin's own work.
    pub call_deadline: Duration,
    /// How long one call may take in all, time spent waiting for the
    /// network or for another plugin included. This bounds a plugin that
    /// waits in a loop. The host checks it when the call deadline passes,
    /// so it fires no sooner than that.
    pub max_call_time: Duration,
}

impl Limits {
    /// Default limits tuned for `backend`: 1 second per call on Cranelift's
    /// native code, and 10 seconds on Pulley's bytecode interpreter.
    pub fn for_backend(backend: Backend) -> Self {
        let call_deadline = match backend {
            Backend::Cranelift => CRANELIFT_CALL_DEADLINE,
            #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
            Backend::Pulley => PULLEY_CALL_DEADLINE,
        };
        Self {
            memory_bytes: 256 << 20,
            call_deadline,
            max_call_time: Duration::from_secs(120),
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::for_backend(Backend::Cranelift)
    }
}

/// An engine for components on `backend`, with epoch interruption for call
/// deadlines.
pub(crate) fn engine(backend: Backend) -> wasmtime::Result<Engine> {
    let mut config = wasmtime_config(backend)?;
    config.epoch_interruption(true);
    Engine::new(&config)
}

/// The Wasmtime configuration every guest Noura runs starts from: the
/// component model and the code generator for `backend`. Plugins add epoch
/// interruption for their call deadlines; the collaboration sandbox adds fuel
/// instead, so no clock decides its verdicts.
pub fn wasmtime_config(backend: Backend) -> wasmtime::Result<Config> {
    let mut config = Config::new();
    config.wasm_component_model(true);
    match backend {
        Backend::Cranelift => {}
        #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
        Backend::Pulley => {
            let target = match (
                cfg!(target_pointer_width = "64"),
                cfg!(target_endian = "big"),
            ) {
                (true, false) => "pulley64",
                (true, true) => "pulley64be",
                (false, false) => "pulley32",
                (false, true) => "pulley32be",
            };
            config.target(target)?;
            // Phones have no Mach exception ports to spare for traps, and
            // their per-process virtual address space cannot hold Wasmtime's
            // 64-bit defaults (4 GiB `memory_reservation` plus 2 GiB
            // `memory_reservation_for_growth` per linear memory).
            #[cfg(any(target_os = "ios", target_os = "android"))]
            configure_mobile_memory(&mut config);
        }
    }
    Ok(config)
}

/// Configures Wasmtime for mobile address-space and trap limits.
///
/// Wasmtime 48 defaults to a 4 GiB `memory_reservation`, a 2 GiB
/// `memory_reservation_for_growth`, and `memory_init_cow(true)` on 64-bit
/// targets, which selects `MmapMemory::new`. Disabling signals-based traps,
/// guards, upfront reservations, and CoW init selects `MallocMemory::new`
/// (~1.375 MiB per plugin instead of 4 GiB), keeping all five bundled plugins
/// plus `collab-sandbox` well inside physical iOS VA limits and automatically
/// invalidating older `.cwasm` caches via `precompile_compatibility_hash()`.
#[cfg(any(
    all(test, feature = "pulley"),
    target_os = "ios",
    target_os = "android"
))]
pub(crate) fn configure_mobile_memory(config: &mut Config) {
    config.signals_based_traps(false);
    config.memory_guard_size(0);
    config.memory_reservation(0);
    config.memory_reservation_for_growth(1 << 20);
    config.memory_init_cow(false);
    config.memory_may_move(true);
}

/// The names of the interfaces `component` imports.
pub(crate) fn imports(component: &Component) -> Vec<String> {
    component
        .component_type()
        .imports(component.engine())
        .map(|(name, _)| name.to_string())
        .collect()
}

/// The first import of `component` that the host never provides: WASI's
/// filesystem, sockets or HTTP.
pub(crate) fn forbidden_import(component: &Component) -> Option<String> {
    imports(component).into_iter().find(|import| {
        FORBIDDEN_IMPORTS
            .iter()
            .any(|prefix| import.starts_with(prefix))
    })
}

/// The newest `noura:plugin` version that `component` imports or exports an
/// interface of, or none when it uses no interface of Noura's.
pub(crate) fn built_against(component: &Component) -> Option<semver::Version> {
    let plugin = component.component_type();
    let engine = component.engine();
    let version = |name: &str| {
        let (_, version) = name.strip_prefix("noura:plugin/")?.split_once('@')?;
        semver::Version::parse(version).ok()
    };
    let imports = plugin.imports(engine).filter_map(|(name, _)| version(name));
    let exports = plugin.exports(engine).filter_map(|(name, _)| version(name));
    imports.chain(exports).max()
}

/// Epoch ticks for a deadline, plus one because the first tick can come at
/// any moment after the call starts.
pub(crate) fn deadline_ticks(deadline: Duration) -> u64 {
    let ticks = deadline.as_nanos().div_ceil(EPOCH_TICK.as_nanos());
    u64::try_from(ticks).unwrap_or(u64::MAX - 1) + 1
}

/// Why a call into a plugin failed: its deadline passed, its store hit the
/// memory cap, or something else, described by `error`.
pub(crate) enum Failure {
    Deadline,
    MemoryCap { cap_bytes: usize },
    Other(String),
}

impl Failure {
    pub(crate) fn of(limiter: &StoreLimiter, error: &wasmtime::Error) -> Self {
        if error.downcast_ref::<Trap>() == Some(&Trap::Interrupt) {
            Self::Deadline
        } else if limiter.cap_hit {
            Self::MemoryCap {
                cap_bytes: limiter.cap_bytes,
            }
        } else {
            Self::Other(format!("{error:?}"))
        }
    }
}

/// Caps the memory one store holds, its linear memories plus its table
/// elements, and counts what it holds.
///
/// A growth the limiter grants stays counted even if Wasmtime then fails it.
/// Wasmtime can report a failed growth that it never asked the limiter about,
/// so a refund could free budget the store still uses. Refusing growth past a
/// memory's or table's own maximum up front leaves allocation failures as the
/// only granted growth that fails, and counting those errs on the safe side.
pub struct StoreLimiter {
    pub(crate) cap_bytes: usize,
    pub(crate) memory_bytes: usize,
    table_bytes: usize,
    /// The cap refused a growth since the current call or instantiation began.
    pub(crate) cap_hit: bool,
}

impl StoreLimiter {
    /// A limiter that lets a store hold at most `cap_bytes`.
    pub fn new(cap_bytes: usize) -> Self {
        Self {
            cap_bytes,
            memory_bytes: 0,
            table_bytes: 0,
            cap_hit: false,
        }
    }

    /// Whether the cap refused a growth since [`Self::clear_cap_hit`].
    pub fn cap_hit(&self) -> bool {
        self.cap_hit
    }

    /// Forgets earlier refusals, as before a new call.
    pub fn clear_cap_hit(&mut self) {
        self.cap_hit = false;
    }

    /// The linear memory the store holds, in bytes.
    pub fn memory_bytes(&self) -> usize {
        self.memory_bytes
    }

    /// Whether `growth` more bytes fit under the cap, noting a refusal.
    fn fits(&mut self, growth: usize) -> bool {
        let total = self
            .memory_bytes
            .saturating_add(self.table_bytes)
            .saturating_add(growth);
        if total > self.cap_bytes {
            self.cap_hit = true;
            return false;
        }
        true
    }
}

impl ResourceLimiter for StoreLimiter {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if maximum.is_some_and(|maximum| desired > maximum) {
            return Ok(false);
        }
        let growth = desired.saturating_sub(current);
        if !self.fits(growth) {
            return Ok(false);
        }
        self.memory_bytes += growth;
        Ok(true)
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if maximum.is_some_and(|maximum| desired > maximum) {
            return Ok(false);
        }
        let growth = desired
            .saturating_sub(current)
            .saturating_mul(TABLE_ELEMENT_BYTES);
        if !self.fits(growth) {
            return Ok(false);
        }
        self.table_bytes += growth;
        Ok(true)
    }

    fn instances(&self) -> usize {
        MAX_INSTANCES
    }

    fn tables(&self) -> usize {
        MAX_TABLES
    }

    fn memories(&self) -> usize {
        MAX_MEMORIES
    }
}

/// Process-awake clock shared by the epoch ticker and active plugin calls.
///
/// Each wake credits at most [`MAX_TICK_STEP`], which preserves accurate
/// timing across OS timer granularity (such as Windows' 15.6 ms quantum) and
/// brief scheduling delays while preventing long OS sleep or iOS background
/// suspension from causing an unbounded catch-up loop or charging suspended
/// wall-clock time against a call's deadline.
pub(crate) struct TickerClock {
    elapsed: Duration,
    last_wake: Instant,
    ticks: u64,
}

impl TickerClock {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            elapsed: Duration::ZERO,
            last_wake: now,
            ticks: 0,
        }
    }

    /// Credit one ticker wake at `now` and return how many epoch ticks to
    /// advance the engine by (bounded by `MAX_TICK_STEP / EPOCH_TICK`).
    pub(crate) fn tick(&mut self, now: Instant) -> u64 {
        let step = now
            .saturating_duration_since(self.last_wake)
            .min(MAX_TICK_STEP);
        self.elapsed = self.elapsed.saturating_add(step);
        self.last_wake = now;
        let due =
            u64::try_from(self.elapsed.as_nanos() / EPOCH_TICK.as_nanos()).unwrap_or(u64::MAX);
        let delta = due.saturating_sub(self.ticks);
        self.ticks = due;
        delta
    }

    /// Monotonic process-awake reading at `now`.
    pub(crate) fn now(&self, now: Instant) -> Duration {
        let since_wake = now
            .saturating_duration_since(self.last_wake)
            .min(MAX_TICK_STEP);
        self.elapsed.saturating_add(since_wake)
    }
}

/// Advances the engine's epoch every tick until it is dropped, and provides
/// a suspension-resilient elapsed clock for plugin call deadlines.
pub(crate) struct EpochTicker {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
    clock: Arc<Mutex<TickerClock>>,
}

impl EpochTicker {
    pub(crate) fn start(engine: Engine) -> std::io::Result<Self> {
        let (stop, stopped) = mpsc::channel::<()>();
        let clock = Arc::new(Mutex::new(TickerClock::new(Instant::now())));
        let ticker_clock = Arc::clone(&clock);
        let thread = std::thread::Builder::new()
            .name("plugin-epochs".into())
            .spawn(move || {
                while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(EPOCH_TICK) {
                    let delta = ticker_clock.lock().tick(Instant::now());
                    for _ in 0..delta {
                        engine.increment_epoch();
                    }
                }
            })?;
        Ok(Self {
            stop: Some(stop),
            thread: Some(thread),
            clock,
        })
    }

    /// Process-awake time since this ticker started.
    pub(crate) fn elapsed(&self) -> Duration {
        self.clock.lock().now(Instant::now())
    }
}

impl Drop for EpochTicker {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: usize = 64 << 10;

    #[test]
    fn a_failed_growth_wasmtime_never_asked_about_refunds_nothing() {
        let mut limiter = StoreLimiter::new(4 * PAGE);

        for pages in 1..=4 {
            assert!(
                limiter
                    .memory_growing((pages - 1) * PAGE, pages * PAGE, None)
                    .expect("growth")
            );
            // Wasmtime reports growth past a memory type's own limits this
            // way, without calling `memory_growing` first.
            limiter
                .memory_grow_failed(wasmtime::format_err!("exceeds the memory type's limits"))
                .expect("failure noted");
        }

        assert_eq!(limiter.memory_bytes, 4 * PAGE);
        assert!(
            !limiter
                .memory_growing(4 * PAGE, 5 * PAGE, None)
                .expect("growth")
        );
    }

    #[test]
    fn growth_past_a_declared_maximum_is_refused_without_counting() {
        let mut limiter = StoreLimiter::new(16 * PAGE);

        assert!(
            !limiter
                .memory_growing(PAGE, 3 * PAGE, Some(2 * PAGE))
                .expect("growth")
        );
        assert!(!limiter.table_growing(10, 20, Some(15)).expect("growth"));

        assert_eq!((limiter.memory_bytes, limiter.table_bytes), (0, 0));
        assert!(!limiter.cap_hit);
    }

    #[test]
    fn table_elements_and_linear_memory_share_the_cap() {
        let mut limiter = StoreLimiter::new(2 * PAGE);
        let elements_per_page = PAGE / TABLE_ELEMENT_BYTES;

        assert!(limiter.memory_growing(0, PAGE, None).expect("growth"));
        assert!(
            limiter
                .table_growing(0, elements_per_page, None)
                .expect("growth")
        );
        assert!(
            !limiter
                .table_growing(elements_per_page, elements_per_page + 1, None)
                .expect("growth")
        );

        assert!(limiter.cap_hit);
        assert_eq!(limiter.memory_bytes + limiter.table_bytes, 2 * PAGE);
    }

    #[test]
    fn default_for_host_uses_pulley_only_on_phones() {
        #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
        if cfg!(any(target_os = "ios", target_os = "android")) {
            assert_eq!(Backend::default_for_host(), Backend::Pulley);
            return;
        }
        assert_eq!(Backend::default_for_host(), Backend::Cranelift);
    }

    #[test]
    fn mobile_pulley_config_avoids_signals_and_guard_reservations() {
        #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
        {
            let config = wasmtime_config(Backend::Pulley).expect("the Pulley config builds");
            let engine = Engine::new(&config).expect("the Pulley engine starts");
            #[cfg(any(target_os = "ios", target_os = "android"))]
            {
                use std::hash::{Hash as _, Hasher as _};
                let hash_of = |e: &Engine| {
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    e.precompile_compatibility_hash().hash(&mut h);
                    h.finish()
                };
                let mut default_config = Config::new();
                default_config.wasm_component_model(true);
                default_config.target("pulley64").expect("pulley64 target");
                let default_engine = Engine::new(&default_config).expect("default engine");
                assert_ne!(
                    hash_of(&engine),
                    hash_of(&default_engine),
                    "mobile Pulley config must differ from Wasmtime's multi-GiB defaults"
                );
            }
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            let _ = &engine;
        }
        #[cfg(not(any(feature = "pulley", target_os = "ios", target_os = "android")))]
        {
            wasmtime_config(Backend::Cranelift).expect("the Cranelift config builds");
        }
    }

    #[test]
    fn limits_for_backend_uses_backend_appropriate_deadlines() {
        let cranelift = Limits::for_backend(Backend::Cranelift);
        assert_eq!(cranelift, Limits::default());
        assert_eq!(cranelift.call_deadline, Duration::from_secs(1));
        assert_eq!(cranelift.memory_bytes, 256 << 20);
        assert_eq!(cranelift.max_call_time, Duration::from_secs(120));

        #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
        {
            let pulley = Limits::for_backend(Backend::Pulley);
            assert_eq!(pulley.call_deadline, Duration::from_secs(15));
            assert_eq!(
                Backend::Pulley.start_deadline(pulley),
                Duration::from_secs(30)
            );
            assert_eq!(pulley.memory_bytes, cranelift.memory_bytes);
            assert_eq!(pulley.max_call_time, cranelift.max_call_time);
        }
    }

    #[test]
    #[cfg(any(feature = "pulley", target_os = "ios", target_os = "android"))]
    fn ios_pulley_engine_flags_build_on_host() {
        let mut default_config =
            wasmtime_config(Backend::Pulley).expect("the Pulley config builds");
        default_config.epoch_interruption(true);
        let default_engine =
            Engine::new(&default_config).expect("the default Pulley engine starts");

        let mut config = wasmtime_config(Backend::Pulley).expect("the Pulley config builds");
        config.epoch_interruption(true);
        configure_mobile_memory(&mut config);
        let engine = Engine::new(&config).expect("the iOS Pulley engine starts");
        use std::hash::{Hash as _, Hasher as _};
        let hash_of = |e: &Engine| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            e.precompile_compatibility_hash().hash(&mut h);
            h.finish()
        };
        assert_ne!(
            hash_of(&engine),
            hash_of(&default_engine),
            "configure_mobile_memory must alter Wasmtime's engine configuration hash"
        );

        // Instantiate and grow a linear-memory module on Pulley with the exact
        // mobile reservation settings so we catch Wasmtime flag incompatibilities
        // on macOS before archiving for iPhone.
        let module = wasmtime::Module::new(
            &engine,
            r#"(module (memory (export "mem") 1 64) (func (export "grow") (param i32) (result i32) (memory.grow (local.get 0))))"#,
        )
        .expect("core module compiles on mobile Pulley");
        let mut store = wasmtime::Store::new(&engine, ());
        store.set_epoch_deadline(1_000);
        let instance =
            wasmtime::Instance::new(&mut store, &module, &[]).expect("module instantiates");
        let grow = instance
            .get_typed_func::<i32, i32>(&mut store, "grow")
            .expect("grow export exists");
        assert_eq!(grow.call(&mut store, 4).expect("grow succeeds"), 1);
        let mem = instance
            .get_memory(&mut store, "mem")
            .expect("mem export exists");
        assert_eq!(mem.size(&store), 5);
    }

    #[test]
    #[cfg(feature = "pulley")]
    fn all_five_bundled_mobile_plugins_run_simultaneously_under_mobile_pulley() {
        let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/ios/Noura/Resources/KernelPlugins");
        let plugins = ["calendar", "chat", "orbs", "projects", "tasks"];
        if plugins
            .iter()
            .any(|id| !base.join(id).join(format!("{id}_plugin.wasm")).is_file())
        {
            eprintln!("Skipping: bundled mobile plugins not built at {base:?}");
            return;
        }
        let mut config = wasmtime_config(Backend::Pulley).expect("the Pulley config builds");
        config.epoch_interruption(true);
        configure_mobile_memory(&mut config);
        let engine = Engine::new(&config).expect("the mobile Pulley engine starts");
        let epochs = Arc::new(EpochTicker::start(engine.clone()).expect("epoch ticker"));
        let limits = Limits::for_backend(Backend::Pulley);
        let start_deadline = Backend::Pulley.start_deadline(limits);

        // Hold all five live instances simultaneously to verify combined VA
        // footprint and measure cold instantiation + registration + first render.
        let mut live = Vec::new();
        for id in plugins {
            let folder = base.join(id);
            let manifest_bytes =
                std::fs::read_to_string(folder.join("plugin.toml")).expect("read plugin.toml");
            let manifest = crate::PluginManifest::parse(&manifest_bytes).expect("parse manifest");
            let wasm_bytes =
                std::fs::read(folder.join(format!("{id}_plugin.wasm"))).expect("read wasm");
            let t_compile = Instant::now();
            let component = Component::new(&engine, &wasm_bytes).expect("compile to Pulley");
            let compile_ms = t_compile.elapsed().as_secs_f64() * 1000.0;

            let linked =
                crate::instance::LinkedPlugin::new(&engine, &component).expect("link plugin");
            let t_start = Instant::now();
            let mut instance = crate::instance::PluginInstance::start(
                &linked,
                &engine,
                &epochs,
                limits,
                start_deadline,
                crate::instance::Owner {
                    plugin: id,
                    token: live.len() as u64 + 1,
                    reads: &Arc::new(crate::Reads::default()),
                },
                Arc::new(parking_lot::RwLock::new(manifest.capabilities.clone())),
                crate::Services::default(),
            )
            .expect("instantiate under mobile Pulley");
            let start_ms = t_start.elapsed().as_secs_f64() * 1000.0;

            let t_reg = Instant::now();
            let types = instance
                .register_object_types()
                .map(|v| v.len())
                .unwrap_or(0);
            let pages = instance.pages().expect("list pages");
            let commands = instance.commands().map(|v| v.len()).unwrap_or(0);
            let reg_ms = t_reg.elapsed().as_secs_f64() * 1000.0;

            let t_render = Instant::now();
            let mut rendered_nodes = 0usize;
            for page in &pages {
                if let Ok(nodes) = instance.render(&page.id) {
                    rendered_nodes += nodes.len();
                }
            }
            let render_ms = t_render.elapsed().as_secs_f64() * 1000.0;

            eprintln!(
                "PULLEY[{id}]: compile={compile_ms:.1}ms start={start_ms:.1}ms reg={reg_ms:.1}ms (types={types}, pages={}, cmds={commands}) render={render_ms:.1}ms (nodes={rendered_nodes})",
                pages.len()
            );
            assert!(
                !pages.is_empty(),
                "{id} must register at least one page under mobile Pulley"
            );
            live.push((id, instance));
        }
        assert_eq!(live.len(), 5);
    }

    #[test]
    fn ticker_clock_tracks_normal_and_coarse_timer_wakes_accurately() {
        let origin = Instant::now();
        let mut clock = TickerClock::new(origin);

        // Normal 10 ms ticks advance one tick each.
        let mut total_ticks = 0;
        for i in 1..=10 {
            let now = origin + Duration::from_millis(i * 10);
            total_ticks += clock.tick(now);
            assert_eq!(clock.now(now), Duration::from_millis(i * 10));
        }
        assert_eq!(total_ticks, 10);

        // Coarse OS timer wakes (like Windows' 15.625 ms quantum) stay accurate
        // without drifting behind real awake time.
        let mut coarse = TickerClock::new(origin);
        let mut coarse_ticks = 0;
        for i in 1..=64 {
            let now = origin + Duration::from_micros(i * 15_625);
            coarse_ticks += coarse.tick(now);
        }
        // 64 * 15.625 ms = 1000 ms = 100 ticks.
        assert_eq!(coarse_ticks, 100);
        assert_eq!(
            coarse.now(origin + Duration::from_secs(1)),
            Duration::from_secs(1)
        );
    }

    #[test]
    fn ticker_clock_clamps_os_suspension_jumps_and_stays_monotonic() {
        let origin = Instant::now();
        let mut clock = TickerClock::new(origin);

        let before_suspend = origin + Duration::from_millis(30);
        assert_eq!(clock.tick(before_suspend), 3);
        assert_eq!(clock.now(before_suspend), Duration::from_millis(30));

        // Simulate a 30-minute OS suspension while the app is backgrounded.
        let after_suspend = before_suspend + Duration::from_secs(1800);

        // Reading the clock before the ticker thread wakes is still clamped.
        let read_before_tick = clock.now(after_suspend);
        assert_eq!(read_before_tick, Duration::from_millis(30) + MAX_TICK_STEP);

        // The ticker wake advances by at most MAX_TICK_STEP / EPOCH_TICK ticks
        // rather than spinning 180,000 times.
        let delta_ticks = clock.tick(after_suspend);
        assert_eq!(
            delta_ticks,
            u64::try_from(MAX_TICK_STEP.as_nanos() / EPOCH_TICK.as_nanos()).unwrap()
        );
        let read_after_tick = clock.now(after_suspend);
        assert!(read_after_tick >= read_before_tick);
        assert_eq!(read_after_tick, Duration::from_millis(30) + MAX_TICK_STEP);

        // Subsequent normal ticks resume cleanly from the clamped point.
        let resumed = after_suspend + Duration::from_millis(10);
        assert_eq!(clock.tick(resumed), 1);
        assert_eq!(
            clock.now(resumed),
            Duration::from_millis(40) + MAX_TICK_STEP
        );
    }
}
