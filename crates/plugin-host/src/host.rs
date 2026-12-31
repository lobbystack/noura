//! The plugin host and its library: the plugins installed on this device,
//! each with a copy of its manifest and component and the code this
//! device compiled from them.
//!
//! The library is a folder in this device's app data:
//!
//! ```text
//! <library>/<id>/plugin.toml        the manifest, as installed
//! <library>/<id>/component.wasm     the component, as installed
//! <library>/<id>/<key>.cwasm        the code compiled from it
//! ```
//!
//! The key names the component's bytes and the engine's configuration, so
//! a new build or a Wasmtime update compiles again. The host runs compiled
//! code only from its library and never accepts code compiled elsewhere.

use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use wasmtime::Engine;
use wasmtime::component::Component;

use crate::{
    Archive, Capability, InstallError, InstallErrorCode, PluginError, PluginManifest,
    RunningPlugin, Services,
    archive::MAX_COMPONENT_BYTES,
    manifest::{read_manifest_bytes, read_regular},
    runtime::{self, Backend, EpochTicker, Limits},
    slow_work,
};

/// The installed copy of a plugin's manifest and component.
const INSTALLED_MANIFEST: &str = "plugin.toml";
const INSTALLED_COMPONENT: &str = "component.wasm";
const COMPILED_EXTENSION: &str = "cwasm";

/// Folders being written or replaced start with this, so a crash leaves
/// nothing that looks installed.
const WORK_PREFIX: &str = ".work-";

/// The largest entry component of a plugin that Noura's AI built, whose
/// bytes nobody chose. The TypeScript kit's plugins take 2 MB, and one of
/// this size compiles in about a second.
pub const MAX_BUILT_COMPONENT_BYTES: u64 = 16 << 20;

/// Names this process's work folders apart.
static WORK_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Compiles, caches and runs plugins. Each running plugin gets its own
/// store.
pub struct PluginHost {
    engine: Engine,
    limits: Limits,
    start_deadline: std::time::Duration,
    epochs: Arc<EpochTicker>,
    library: PathBuf,
    /// Held while installed files are read or change places, never while
    /// anything compiles, so a load reads one whole build and Windows
    /// doesn't refuse a rename for a file it has open.
    files: Mutex<()>,
}

/// When a file last changed, and its size.
type FileStamp = (std::time::SystemTime, u64);

/// What [`PluginHost::folder_stamp`] saw of a build. A file that is missing
/// or can't be read is None.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderStamp {
    manifest: Option<FileStamp>,
    component: Option<FileStamp>,
}

/// A plugin folder or release archive the host read and compiled in
/// memory, waiting for you to approve its capabilities. Dropping it leaves
/// nothing behind.
#[derive(Clone)]
pub struct Candidate {
    manifest: PluginManifest,
    folder: Option<PathBuf>,
    manifest_bytes: Vec<u8>,
    component_bytes: Vec<u8>,
    component: Component,
}

impl Candidate {
    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    /// The folder it came from, unless it came from a release archive.
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Names the manifest's and the component's bytes, so a reload can
    /// tell a new build from the one installed.
    pub fn digest(&self) -> String {
        digest(&self.manifest_bytes, &self.component_bytes)
    }

    /// Write the build to the new folder `folder`, which
    /// [`PluginHost::inspect_update`] reads back.
    pub fn write_to(&self, folder: &Path) -> Result<(), InstallError> {
        let entry = folder.join(&self.manifest.entry);
        std::fs::create_dir_all(entry.parent().unwrap_or(folder))
            .and_then(|()| write_durably(&entry, &self.component_bytes))
            .and_then(|()| write_durably(&folder.join(INSTALLED_MANIFEST), &self.manifest_bytes))
            .map_err(|error| InstallError::storage("keep the plugin's build", &error))
    }
}

/// A build written whole to a work folder in the library, ready to go in
/// place with [`PluginHost::place`]. Dropping it removes the folder.
pub struct Staged {
    work: PathBuf,
    digest: String,
    manifest: PluginManifest,
    /// Its code, unless it was staged without compiling it.
    component: Option<Component>,
    placed: bool,
}

impl Staged {
    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    /// See [`Candidate::digest`].
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// The build to start, from the code it was staged with, or none when
    /// [`PluginHost::load`] has to compile it.
    pub fn loaded(&self) -> Option<LoadedPlugin> {
        Some(LoadedPlugin {
            manifest: self.manifest.clone(),
            component: self.component.clone()?,
            source: CodeSource::Compiled,
            digest: self.digest.clone(),
        })
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.placed {
            let _ = std::fs::remove_dir_all(&self.work);
        }
    }
}

/// Where the code of a loaded plugin came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeSource {
    /// The library's compiled code.
    Cache,
    /// The host compiled the installed component, and cached the result.
    Compiled,
}

/// An installed plugin, compiled and ready to start.
pub struct LoadedPlugin {
    manifest: PluginManifest,
    component: Component,
    source: CodeSource,
    digest: String,
}

impl LoadedPlugin {
    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    pub fn source(&self) -> CodeSource {
        self.source
    }

    /// See [`Candidate::digest`].
    pub fn digest(&self) -> &str {
        &self.digest
    }
}

impl PluginHost {
    /// A host on this platform's default backend (Pulley on phones when
    /// enabled, Cranelift on desktop) whose library is the folder `library`.
    pub fn new(library: impl Into<PathBuf>) -> Result<Self, InstallError> {
        let backend = Backend::default_for_host();
        Self::with_backend(library, backend, Limits::for_backend(backend))
    }

    /// A host on this platform's default backend with custom `limits`.
    pub fn with_limits(library: impl Into<PathBuf>, limits: Limits) -> Result<Self, InstallError> {
        Self::with_backend(library, Backend::default_for_host(), limits)
    }

    pub fn with_backend(
        library: impl Into<PathBuf>,
        backend: Backend,
        limits: Limits,
    ) -> Result<Self, InstallError> {
        let host = Self::start_host(library.into(), backend, limits)?;
        host.remove_leftover_work();
        Ok(host)
    }

    /// A host on this platform's default backend for a library another
    /// process installs into, as the MCP server runs beside the app. It
    /// leaves the work folders of installs in progress alone, and only
    /// loads what is installed.
    pub fn shared(library: impl Into<PathBuf>) -> Result<Self, InstallError> {
        let backend = Backend::default_for_host();
        Self::start_host(library.into(), backend, Limits::for_backend(backend))
    }

    /// The resource limits each plugin store started by this host runs under.
    pub fn limits(&self) -> Limits {
        self.limits
    }

    fn start_host(
        library: PathBuf,
        backend: Backend,
        limits: Limits,
    ) -> Result<Self, InstallError> {
        let engine = runtime::engine(backend)
            .map_err(|error| InstallError::storage("start the plugin host", &error))?;
        let epochs = EpochTicker::start(engine.clone())
            .map_err(|error| InstallError::storage("start the plugin host", &error))?;
        Ok(Self {
            engine,
            limits,
            start_deadline: backend.start_deadline(limits),
            epochs: Arc::new(epochs),
            library,
            files: Mutex::new(()),
        })
    }

    /// Read the plugin folder `folder` and compile its component, without
    /// writing anything or running any of its code. Refuses a plugin whose
    /// ID is installed already.
    pub fn inspect(&self, folder: &Path) -> Result<Candidate, InstallError> {
        let (manifest, manifest_bytes) = read_manifest_bytes(folder)?;
        self.refuse_installed(&manifest)?;
        self.candidate(folder, manifest, manifest_bytes)
    }

    /// Compile the component of the release archive `archive`, as
    /// [`Self::inspect`] does for a folder. Only the archive's manifest and
    /// entry component reach the library; its other files, compiled code
    /// among them, never do.
    pub fn inspect_archive(&self, archive: Archive) -> Result<Candidate, InstallError> {
        self.refuse_installed(&archive.manifest)?;
        self.compiled_candidate(None, archive)
    }

    /// Compile a release archive that updates the installed plugin `id`,
    /// as [`Self::inspect_update`] does for a folder. An archive that holds
    /// another plugin is refused.
    pub fn inspect_archive_update(
        &self,
        id: &str,
        archive: Archive,
    ) -> Result<Candidate, InstallError> {
        if archive.manifest.id != id {
            return Err(InstallError::new(
                InstallErrorCode::DifferentPlugin,
                format!(
                    "The release holds the plugin {new}. Only a release of {id} can update it.",
                    new = archive.manifest.id
                ),
            ));
        }
        self.compiled_candidate(None, archive)
    }

    fn refuse_installed(&self, manifest: &PluginManifest) -> Result<(), InstallError> {
        if self.is_installed(&manifest.id) {
            return Err(InstallError::new(
                InstallErrorCode::AlreadyInstalled,
                format!(
                    "A plugin with the ID {} is installed already. Uninstall it first.",
                    manifest.id
                ),
            ));
        }
        Ok(())
    }

    /// Read a new build of the installed plugin `id` from `folder`, as
    /// [`Self::inspect`] does for a new plugin.
    pub fn inspect_update(&self, id: &str, folder: &Path) -> Result<Candidate, InstallError> {
        let (manifest, manifest_bytes) = read_manifest_bytes(folder)?;
        if manifest.id != id {
            return Err(InstallError::new(
                InstallErrorCode::InvalidManifest,
                format!(
                    "The folder now holds the plugin {new} in place of {id}. Uninstall {id} \
                     to install {new}.",
                    new = manifest.id
                ),
            ));
        }
        self.candidate(folder, manifest, manifest_bytes)
    }

    /// Read a build that Noura's AI wrote, as [`Self::inspect_update`]
    /// does. Nobody waits for it at a dialog, so it takes a smaller
    /// component, and compiles one build at a time.
    pub fn inspect_built(&self, folder: &Path) -> Result<Candidate, InstallError> {
        let (manifest, manifest_bytes) = read_manifest_bytes(folder)?;
        let entry = resolve_entry(folder, &manifest.entry)?;
        let component_bytes = read_component(&entry, &manifest.entry, MAX_BUILT_COMPONENT_BYTES)?;
        let read = Archive {
            manifest,
            manifest_bytes,
            component_bytes,
        };
        static TURN: Mutex<()> = Mutex::new(());
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        self.compiled_candidate(Some(folder), read)
    }

    /// Names the build in `folder` as [`Candidate::digest`] does, without
    /// compiling it, so a reload can skip a build that is installed
    /// already.
    pub fn folder_digest(&self, folder: &Path) -> Result<String, InstallError> {
        let (manifest, manifest_bytes) = read_manifest_bytes(folder)?;
        let entry = resolve_entry(folder, &manifest.entry)?;
        let component_bytes = read_component(&entry, &manifest.entry, MAX_COMPONENT_BYTES)?;
        Ok(digest(&manifest_bytes, &component_bytes))
    }

    /// When the manifest and the component of the build in `folder` last
    /// changed, and their sizes: a cheap way to see that there may be a new
    /// build, for [`Self::folder_digest`] to confirm.
    pub fn folder_stamp(&self, folder: &Path) -> FolderStamp {
        let entry = read_manifest_bytes(folder)
            .and_then(|(manifest, _)| resolve_entry(folder, &manifest.entry));
        FolderStamp {
            manifest: file_stamp(&folder.join(INSTALLED_MANIFEST)),
            component: entry.ok().and_then(|entry| file_stamp(&entry)),
        }
    }

    /// The installed plugin's manifest and the digest of its installed
    /// build, read without compiling it.
    pub fn installed(&self, id: &str) -> Result<(PluginManifest, String), InstallError> {
        let (manifest, manifest_bytes, component_bytes) = self.read_installed(id)?;
        Ok((manifest, digest(&manifest_bytes, &component_bytes)))
    }

    /// The installed build of the plugin `id`, in memory, so
    /// [`Self::update`] can put it back after a newer build fails.
    pub fn installed_build(&self, id: &str) -> Result<Candidate, InstallError> {
        let loaded = self.load(id)?;
        let (manifest, manifest_bytes, component_bytes) = self.read_installed(id)?;
        Ok(Candidate {
            manifest,
            folder: None,
            manifest_bytes,
            component_bytes,
            component: loaded.component,
        })
    }

    fn read_installed(&self, id: &str) -> Result<(PluginManifest, Vec<u8>, Vec<u8>), InstallError> {
        if !self.is_installed(id) {
            return Err(not_installed(id));
        }
        let folder = self.library.join(id);
        let manifest_bytes = std::fs::read(folder.join(INSTALLED_MANIFEST))
            .map_err(|error| InstallError::storage("read the installed plugin", &error))?;
        let manifest = std::str::from_utf8(&manifest_bytes)
            .map_err(|_| {
                InstallError::new(
                    InstallErrorCode::InvalidManifest,
                    "The installed plugin's manifest isn't UTF-8 text.",
                )
            })
            .and_then(PluginManifest::parse)?;
        let component_bytes = std::fs::read(folder.join(INSTALLED_COMPONENT))
            .map_err(|error| InstallError::storage("read the installed plugin", &error))?;
        Ok((manifest, manifest_bytes, component_bytes))
    }

    fn candidate(
        &self,
        folder: &Path,
        manifest: PluginManifest,
        manifest_bytes: Vec<u8>,
    ) -> Result<Candidate, InstallError> {
        let entry = resolve_entry(folder, &manifest.entry)?;
        let component_bytes = read_component(&entry, &manifest.entry, MAX_COMPONENT_BYTES)?;
        self.compiled_candidate(
            Some(folder),
            Archive {
                manifest,
                manifest_bytes,
                component_bytes,
            },
        )
    }

    /// Compile the component of a plugin read from `folder` or an archive.
    fn compiled_candidate(
        &self,
        folder: Option<&Path>,
        read: Archive,
    ) -> Result<Candidate, InstallError> {
        let Archive {
            manifest,
            manifest_bytes,
            component_bytes,
        } = read;
        if Engine::detect_precompiled(&component_bytes).is_some() {
            return Err(InstallError::new(
                InstallErrorCode::PrecompiledCode,
                format!(
                    "{} holds code compiled elsewhere. Noura installs only WebAssembly \
                     components and compiles them itself.",
                    manifest.entry
                ),
            ));
        }
        let component = self.compile(&component_bytes, &manifest.entry)?;
        // An earlier Noura goes by the manifest alone, so one that names an
        // older interface would install there and never draw.
        if let Some(built) = runtime::built_against(&component)
            && built > manifest.interface_version
        {
            return Err(InstallError::new(
                InstallErrorCode::InvalidManifest,
                format!(
                    "The plugin is built against plugin interface {built}, but its \
                     interface-version says {}.",
                    manifest.interface_version
                ),
            ));
        }
        Ok(Candidate {
            manifest,
            folder: folder.map(Path::to_owned),
            manifest_bytes,
            component_bytes,
            component,
        })
    }

    fn compile(&self, bytes: &[u8], entry: &str) -> Result<Component, InstallError> {
        slow_work::note();
        let compile = || Component::new(&self.engine, bytes);
        let compiled = match compile_threads() {
            Some(pool) => pool.install(compile),
            None => compile(),
        };
        let component = compiled.map_err(|error| {
            let detail = format!("{error:#}");
            tracing::warn!(error = %detail, "a plugin's component didn't compile");
            InstallError {
                detail: Some(detail),
                ..InstallError::new(
                    InstallErrorCode::NotAComponent,
                    format!("{entry} isn't a WebAssembly component that Noura can run."),
                )
            }
        })?;
        if let Some(import) = runtime::forbidden_import(&component) {
            return Err(InstallError::new(
                InstallErrorCode::ForbiddenImport,
                format!(
                    "The plugin imports {import}, which Noura doesn't provide. Plugins reach \
                     files and the network only through capabilities."
                ),
            ));
        }
        Ok(component)
    }

    /// Install `candidate` in the library with its compiled code. Refuses
    /// a plugin whose ID is installed already.
    pub fn install(&self, candidate: &Candidate) -> Result<(), InstallError> {
        self.refuse_installed(&candidate.manifest)?;
        self.place(&mut self.stage(candidate)?)
    }

    /// Replace the installed plugin with the new build `candidate`, as a
    /// reload does.
    pub fn update(&self, candidate: &Candidate) -> Result<(), InstallError> {
        if !self.is_installed(&candidate.manifest.id) {
            return Err(not_installed(&candidate.manifest.id));
        }
        self.replace(&mut self.stage(candidate)?)
    }

    /// Write `candidate` and its compiled code to a work folder in the
    /// library, where nothing reads it, for [`Self::place`] or
    /// [`Self::replace`] to put in place.
    pub fn stage(&self, candidate: &Candidate) -> Result<Staged, InstallError> {
        let staged = self.staged(
            &candidate.manifest,
            &candidate.manifest_bytes,
            &candidate.component_bytes,
            Some(candidate.component.clone()),
        )?;
        self.write_code(
            &staged.work,
            &candidate.component,
            &candidate.component_bytes,
        )?;
        sync_folder(&staged.work);
        Ok(staged)
    }

    /// Stage the build of the plugin `id` that [`Candidate::write_to`] kept
    /// in `folder`, without compiling it: the next [`Self::load`] does. A
    /// folder that no longer holds the build `digest` is refused.
    pub fn stage_kept(
        &self,
        id: &str,
        folder: &Path,
        digest: &str,
    ) -> Result<Staged, InstallError> {
        let (manifest, manifest_bytes) = read_manifest_bytes(folder)?;
        let entry = resolve_entry(folder, &manifest.entry)?;
        let component_bytes = read_component(&entry, &manifest.entry, MAX_COMPONENT_BYTES)?;
        if manifest.id != id || self::digest(&manifest_bytes, &component_bytes) != digest {
            return Err(InstallError::new(
                InstallErrorCode::DifferentPlugin,
                format!("The kept build of {id} changed on disk."),
            ));
        }
        let staged = self.staged(&manifest, &manifest_bytes, &component_bytes, None)?;
        sync_folder(&staged.work);
        Ok(staged)
    }

    fn staged(
        &self,
        manifest: &PluginManifest,
        manifest_bytes: &[u8],
        component_bytes: &[u8],
        component: Option<Component>,
    ) -> Result<Staged, InstallError> {
        std::fs::create_dir_all(&self.library)
            .map_err(|error| InstallError::storage("create the plugin library", &error))?;
        let staged = Staged {
            work: self.work_path(),
            digest: digest(manifest_bytes, component_bytes),
            manifest: manifest.clone(),
            component,
            placed: false,
        };
        std::fs::create_dir(&staged.work)
            .and_then(|()| write_durably(&staged.work.join(INSTALLED_MANIFEST), manifest_bytes))
            .and_then(|()| write_durably(&staged.work.join(INSTALLED_COMPONENT), component_bytes))
            .map_err(|error| InstallError::storage("copy the plugin", &error))?;
        Ok(staged)
    }

    /// Install `staged` as a new plugin. It only renames a folder. Refuses
    /// a plugin whose ID is installed already.
    pub fn place(&self, staged: &mut Staged) -> Result<(), InstallError> {
        let _files = self.files();
        self.refuse_installed(&staged.manifest)?;
        std::fs::rename(&staged.work, self.library.join(&staged.manifest.id))
            .map_err(|error| InstallError::storage("install the plugin", &error))?;
        staged.placed = true;
        sync_folder(&self.library);
        Ok(())
    }

    /// Put `staged` in place of the installed build of its plugin. It only
    /// renames folders and removes the old one. When it fails, the
    /// installed build stays.
    pub fn replace(&self, staged: &mut Staged) -> Result<(), InstallError> {
        let _files = self.files();
        let id = &staged.manifest.id;
        let installed = self.library.join(id);
        if !self.is_installed(id) {
            return Err(not_installed(id));
        }
        let old = self.work_path();
        std::fs::rename(&installed, &old)
            .and_then(|()| std::fs::rename(&staged.work, &installed))
            .map_err(|error| {
                if !installed.exists() {
                    let _ = std::fs::rename(&old, &installed);
                }
                InstallError::storage("install the new build", &error)
            })?;
        staged.placed = true;
        sync_folder(&self.library);
        if let Err(error) = std::fs::remove_dir_all(&old) {
            tracing::warn!(%error, "an old plugin build wasn't removed");
        }
        Ok(())
    }

    fn files(&self) -> MutexGuard<'_, ()> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Load the installed plugin `id`: its compiled code from the library,
    /// or the installed component compiled again when that code is missing
    /// or was compiled for another engine.
    pub fn load(&self, id: &str) -> Result<LoadedPlugin, InstallError> {
        slow_work::note();
        let (manifest, manifest_bytes, component_bytes, code) = {
            let _files = self.files();
            let (manifest, manifest_bytes, component_bytes) = self.read_installed(id)?;
            let name = self.compiled_name(&component_bytes);
            let code = read_compiled(&self.library.join(id).join(name));
            (manifest, manifest_bytes, component_bytes, code)
        };
        let (component, source) = match code.and_then(|code| self.load_compiled(&code)) {
            Some(component) => (component, CodeSource::Cache),
            None => {
                let component = self.compile(&component_bytes, &manifest.entry)?;
                // The code runs from memory, so a cache that can't be
                // written only means the next load compiles again.
                if let Err(error) = self.cache(id, &component, &component_bytes) {
                    tracing::warn!(error = %error.message, "compiled plugin code wasn't cached");
                }
                (component, CodeSource::Compiled)
            }
        };
        if let Some(import) = runtime::forbidden_import(&component) {
            return Err(InstallError::new(
                InstallErrorCode::ForbiddenImport,
                format!("The plugin imports {import}, which Noura doesn't provide."),
            ));
        }
        Ok(LoadedPlugin {
            manifest,
            component,
            source,
            digest: digest(&manifest_bytes, &component_bytes),
        })
    }

    /// Remove the installed plugin `id`: its manifest, its component and
    /// its compiled code. The folder it came from stays as it is.
    pub fn uninstall(&self, id: &str) -> Result<(), InstallError> {
        if !self.is_installed(id) {
            return Err(not_installed(id));
        }
        let _files = self.files();
        let old = self.work_path();
        std::fs::rename(self.library.join(id), &old)
            .map_err(|error| InstallError::storage("uninstall the plugin", &error))?;
        sync_folder(&self.library);
        std::fs::remove_dir_all(&old)
            .map_err(|error| InstallError::storage("remove the plugin's files", &error))
    }

    /// The IDs of the installed plugins, sorted.
    pub fn installed_ids(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(&self.library) else {
            return Vec::new();
        };
        let mut ids: Vec<String> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|id| crate::valid_plugin_id(id) && self.is_installed(id))
            .collect();
        ids.sort();
        ids
    }

    /// Start a loaded plugin. It may use what its manifest declares and
    /// `approved` holds; a call that needs anything else fails without
    /// reaching `services`. Its code first runs, in a store of its own, on
    /// its first call.
    pub fn start(
        &self,
        loaded: &LoadedPlugin,
        approved: &[Capability],
        services: Services,
    ) -> Arc<RunningPlugin> {
        Arc::new(RunningPlugin::new(
            loaded.manifest.clone(),
            loaded.component.clone(),
            self.engine.clone(),
            self.epochs.clone(),
            self.limits,
            self.start_deadline,
            approved,
            services,
        ))
    }

    /// `candidate` with the capabilities in `approved` and `services`,
    /// without installing it, to try it before it installs.
    pub fn trial(
        &self,
        candidate: &Candidate,
        approved: &[Capability],
        services: Services,
    ) -> RunningPlugin {
        RunningPlugin::new(
            candidate.manifest.clone(),
            candidate.component.clone(),
            self.engine.clone(),
            self.epochs.clone(),
            self.limits,
            self.start_deadline,
            approved,
            services,
        )
    }

    /// Start `candidate`'s component once, in a store of its own with no
    /// capabilities and no services, then drop it. Its start code runs, as
    /// before a plugin's first call; none of its exports do.
    pub fn try_start(&self, candidate: &Candidate) -> Result<(), PluginError> {
        self.trial(candidate, &[], Services::default())
            .start_store()
    }

    /// The object types `candidate` lists. It runs with `object-types` and
    /// no services, so it reads and writes nothing.
    pub fn declared_types(&self, candidate: &Candidate) -> Result<Vec<String>, PluginError> {
        self.types_listed(&candidate.manifest, &candidate.component)
    }

    /// The object types the loaded plugin `plugin` lists, as
    /// [`Self::declared_types`] does.
    pub fn loaded_types(&self, plugin: &LoadedPlugin) -> Result<Vec<String>, PluginError> {
        self.types_listed(&plugin.manifest, &plugin.component)
    }

    fn types_listed(
        &self,
        manifest: &PluginManifest,
        component: &Component,
    ) -> Result<Vec<String>, PluginError> {
        if !Capability::holds(&manifest.capabilities, "object-types") {
            return Ok(Vec::new());
        }
        RunningPlugin::new(
            manifest.clone(),
            component.clone(),
            self.engine.clone(),
            self.epochs.clone(),
            self.limits,
            self.start_deadline,
            &[Capability::ObjectTypes],
            Services::default(),
        )
        .listed_object_types()
    }

    /// Whether the library holds the plugin `id`.
    pub fn is_installed(&self, id: &str) -> bool {
        crate::valid_plugin_id(id) && self.library.join(id).join(INSTALLED_MANIFEST).is_file()
    }

    /// Write `component`'s compiled code into `folder`.
    fn write_code(
        &self,
        folder: &Path,
        component: &Component,
        component_bytes: &[u8],
    ) -> Result<PathBuf, InstallError> {
        let path = folder.join(self.compiled_name(component_bytes));
        let code = component
            .serialize()
            .map_err(|error| InstallError::storage("cache the compiled plugin", &error))?;
        write_durably(&path, &code)
            .map_err(|error| InstallError::storage("cache the compiled plugin", &error))?;
        Ok(path)
    }

    /// Keep `component`'s compiled code in the folder of the installed
    /// plugin `id`, and remove code compiled from other builds or for other
    /// engines. The app and the MCP server share the library, so the code
    /// goes to a work folder first and takes its name only once it is
    /// whole: the other process never reads half of it. A plugin that was
    /// removed or replaced while its code compiled keeps none of it.
    fn cache(
        &self,
        id: &str,
        component: &Component,
        component_bytes: &[u8],
    ) -> Result<(), InstallError> {
        let failed =
            |error: std::io::Error| InstallError::storage("cache the compiled plugin", &error);
        let work = self.work_path();
        std::fs::create_dir(&work).map_err(failed)?;
        let kept = self
            .write_code(&work, component, component_bytes)
            .and_then(|code| {
                let folder = self.library.join(id);
                let _files = self.files();
                let current = std::fs::read(folder.join(INSTALLED_COMPONENT));
                if !current.is_ok_and(|current| current == component_bytes) {
                    return Ok(());
                }
                let name = self.compiled_name(component_bytes);
                std::fs::rename(&code, folder.join(&name)).map_err(failed)?;
                sync_folder(&folder);
                for entry in std::fs::read_dir(&folder)
                    .into_iter()
                    .flatten()
                    .filter_map(Result::ok)
                {
                    let path = entry.path();
                    let stale = path
                        .extension()
                        .is_some_and(|extension| extension == COMPILED_EXTENSION)
                        && entry.file_name() != name.as_str();
                    if stale && let Err(error) = std::fs::remove_file(&path) {
                        tracing::warn!(%error, "stale compiled plugin code wasn't removed");
                    }
                }
                Ok(())
            });
        let _ = std::fs::remove_dir_all(&work);
        kept
    }

    /// The compiled code `code`, read from the library, when this engine
    /// can run it.
    ///
    /// The code is in memory rather than mapped from the file, so a
    /// running plugin holds no file in the library open. Windows refuses to
    /// rename a folder that holds an open file, which would stop
    /// [`Self::replace`] from replacing a running plugin's build.
    fn load_compiled(&self, code: &[u8]) -> Option<Component> {
        // SAFETY: Wasmtime runs deserialized code without verifying it. The
        // bytes come from this host's library, in this device's app data,
        // where only Noura writes, and `write_code` wrote them from a
        // component this host compiled. Code from a plugin's folder never
        // gets here: `inspect` refuses precompiled code, and a file name
        // holds the hash of the component it was compiled from.
        match unsafe { Component::deserialize(&self.engine, code) } {
            Ok(component) => Some(component),
            Err(error) => {
                tracing::warn!(error = %format!("{error:#}"), "cached plugin code didn't load");
                None
            }
        }
    }

    /// The compiled code's file name for these component bytes on this
    /// engine.
    fn compiled_name(&self, component_bytes: &[u8]) -> String {
        let mut engine = std::hash::DefaultHasher::new();
        self.engine
            .precompile_compatibility_hash()
            .hash(&mut engine);
        let component = blake3::hash(component_bytes).to_hex();
        format!(
            "{}-{:016x}.{COMPILED_EXTENSION}",
            &component[..32],
            engine.finish()
        )
    }

    fn work_path(&self) -> PathBuf {
        self.library.join(self.work_name())
    }

    /// A name no other write in this library uses.
    fn work_name(&self) -> String {
        let n = WORK_COUNTER.fetch_add(1, Ordering::Relaxed);
        format!("{WORK_PREFIX}{}-{n}", std::process::id())
    }

    /// Remove the work folders an interrupted install or update left, and
    /// the compiled code an interrupted cache write left in a plugin's
    /// folder.
    fn remove_leftover_work(&self) {
        let Ok(entries) = std::fs::read_dir(&self.library) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            if is_work(&entry.path()) {
                if let Err(error) = std::fs::remove_dir_all(entry.path()) {
                    tracing::warn!(%error, "an interrupted plugin install wasn't cleaned up");
                }
                continue;
            }
            let Ok(files) = std::fs::read_dir(entry.path()) else {
                continue;
            };
            for file in files.filter_map(Result::ok) {
                if is_work(&file.path())
                    && let Err(error) = std::fs::remove_file(file.path())
                {
                    tracing::warn!(%error, "an interrupted cache write wasn't cleaned up");
                }
            }
        }
    }
}

fn not_installed(id: &str) -> InstallError {
    InstallError::new(
        InstallErrorCode::NotInstalled,
        format!("The plugin {id} isn't installed on this device."),
    )
}

fn file_stamp(path: &Path) -> Option<FileStamp> {
    let file = std::fs::metadata(path).ok()?;
    Some((file.modified().ok()?, file.len()))
}

/// The entry component's path, once it is sure to name a file inside
/// `folder`, through links too.
fn resolve_entry(folder: &Path, entry: &str) -> Result<PathBuf, InstallError> {
    let outside = || {
        InstallError::new(
            InstallErrorCode::EntryOutsideFolder,
            format!("The entry component {entry} isn't inside the plugin's folder."),
        )
    };
    let missing = || {
        InstallError::new(
            InstallErrorCode::EntryMissing,
            format!("The plugin's folder has no {entry}. Build the plugin, then try again."),
        )
    };
    let folder = folder
        .canonicalize()
        .map_err(|error| InstallError::storage("read the plugin's folder", &error))?;
    let path = match folder.join(entry).canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(missing()),
        Err(error) => return Err(InstallError::storage("read the entry component", &error)),
    };
    if !path.starts_with(&folder) {
        return Err(outside());
    }
    if !path.is_file() {
        return Err(missing());
    }
    Ok(path)
}

fn read_component(path: &Path, entry: &str, most: u64) -> Result<Vec<u8>, InstallError> {
    let read = read_regular(path, most)
        .map_err(|error| InstallError::storage("read the entry component", &error))?;
    read.ok_or_else(|| {
        InstallError::new(
            InstallErrorCode::NotAComponent,
            format!("{entry} isn't a file, or is larger than {} MB.", most >> 20),
        )
    })
}

/// The compiled code file at `path`, when it is there.
fn read_compiled(path: &Path) -> Option<Vec<u8>> {
    match std::fs::read(path) {
        Ok(code) => Some(code),
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(%error, "cached plugin code wasn't read");
            }
            None
        }
    }
}

/// The threads that compile plugins: half the cores, so the windows keep
/// theirs. None when they can't start, and then a build compiles on every
/// core.
fn compile_threads() -> Option<&'static rayon::ThreadPool> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        rayon::ThreadPoolBuilder::new()
            .num_threads((cores / 2).max(1))
            .thread_name(|n| format!("plugin-build-{n}"))
            .build()
            .map_err(|error| tracing::warn!(%error, "the build threads didn't start"))
            .ok()
    })
    .as_ref()
}

fn digest(manifest: &[u8], component: &[u8]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&(manifest.len() as u64).to_le_bytes());
    hasher.update(manifest);
    hasher.update(component);
    hasher.finalize().to_hex().to_string()
}

/// Whether `path` names a work folder or a cache write in progress.
fn is_work(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(WORK_PREFIX))
}

fn write_durably(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Sync a folder so the entries just written or renamed in it are on disk.
/// The library is a cache of what you installed, so a folder that can't be
/// synced, as on Windows, is noted and passed over.
fn sync_folder(folder: &Path) {
    #[cfg(unix)]
    if let Err(error) = std::fs::File::open(folder).and_then(|folder| folder.sync_all()) {
        tracing::warn!(%error, "a plugin library folder wasn't synced");
    }
    #[cfg(not(unix))]
    let _ = folder;
}
