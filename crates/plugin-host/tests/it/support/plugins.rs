//! Finds the Rust plugins that `crates/plugin-sdk/build-plugins.sh` builds,
//! and lays out plugin folders around them.
//!
//! Without the built plugins the tests that need them pass with a note on
//! stderr, so a machine without the wasm32-wasip2 target can still run the
//! workspace tests. CI sets `NOURA_REQUIRE_PLUGINS=1`, which turns a
//! missing plugin into a failure.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use plugin_host::{
    Backend, FileRead, Limits, Listed, NewObject, Node, NodeKind, ObjectChanges, ObjectRead,
    ObjectRecord, PluginHost, RunningPlugin, ServiceError, Services, WorkspaceObjects,
    WorkspacePath, WorkspaceReads,
};

/// The code generator the tests run plugins on: Wasmtime's Pulley
/// interpreter when the `pulley` feature is on, as CI runs the seam 3
/// suite a second time, and Cranelift otherwise.
pub fn backend() -> Backend {
    #[cfg(feature = "pulley")]
    return Backend::Pulley;
    #[cfg(not(feature = "pulley"))]
    Backend::default_for_host()
}

/// A host on [`backend`] whose library is `library`.
pub fn host(library: &Path) -> PluginHost {
    host_with(library, Limits::for_backend(backend()))
}

/// [`host`] with these limits.
pub fn host_with(library: &Path, limits: Limits) -> PluginHost {
    PluginHost::with_backend(library, backend(), limits).expect("the host starts")
}

/// The hello plugin's manifest, as `crates/plugins/hello` ships it.
pub const HELLO_MANIFEST: &str = include_str!("../../../../plugins/hello/plugin.toml");

/// The component the build script built for the crate whose library is
/// `name`, such as `hello_plugin`, or `None` when it isn't built and CI
/// doesn't require it.
pub fn built(name: &str) -> Option<Vec<u8>> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("../../target"));
    let path = target_dir.join(format!("wasm32-wasip2/debug/{name}.wasm"));
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => {
            let message = format!(
                "the plugin {name} isn't built at {} ({error}); run crates/plugin-sdk/build-plugins.sh",
                path.display()
            );
            if std::env::var_os("NOURA_REQUIRE_PLUGINS").is_some_and(|value| value == "1") {
                panic!("{message}");
            }
            eprintln!("skipping a plugin test: {message}");
            None
        }
    }
}

/// A plugin manifest with this ID, entry and capabilities, each written as
/// it appears in `[[capabilities]]`, such as `name = "views"`.
pub fn manifest(id: &str, entry: &str, capabilities: &[&str]) -> String {
    let mut text = format!(
        "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\ninterface-version = \"0.1.2\"\n\
         entry = \"{entry}\"\nplatforms = [\"desktop\"]\n"
    );
    for capability in capabilities {
        text.push_str(&format!("\n[[capabilities]]\n{capability}\n"));
    }
    text
}

/// Write a plugin folder at `folder`: `plugin.toml` and the component at
/// `entry`.
pub fn write_folder(folder: &Path, manifest: &str, entry: &str, component: &[u8]) {
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
    let entry = folder.join(entry);
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    std::fs::write(entry, component).unwrap();
}

/// A plugin installed from `component` and started with every capability
/// its manifest declares, as `capabilities` lists them. Its folders last as
/// long as the returned guard.
pub fn running(
    component: &[u8],
    capabilities: &[&str],
    workspace: Option<Arc<dyn WorkspaceReads>>,
) -> (Arc<RunningPlugin>, [tempfile::TempDir; 2]) {
    start(
        "probe",
        component,
        capabilities,
        Services {
            workspace,
            ..Services::default()
        },
        Limits::for_backend(backend()),
    )
}

/// [`running`], as the plugin `id`, with `services`.
pub fn running_as(
    id: &str,
    component: &[u8],
    capabilities: &[&str],
    services: Services,
) -> (Arc<RunningPlugin>, [tempfile::TempDir; 2]) {
    start(
        id,
        component,
        capabilities,
        services,
        Limits::for_backend(backend()),
    )
}

/// A plugin with the ID `id` installed from `component` and started with
/// every capability its manifest declares, using `services`, under
/// `limits`. Its folders last as long as the returned guard.
pub fn start(
    id: &str,
    component: &[u8],
    capabilities: &[&str],
    services: Services,
    limits: Limits,
) -> (Arc<RunningPlugin>, [tempfile::TempDir; 2]) {
    let folder = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    write_folder(
        folder.path(),
        &manifest(id, "plugin.wasm", capabilities),
        "plugin.wasm",
        component,
    );
    let host = host_with(library.path(), limits);
    host.install(&host.inspect(folder.path()).unwrap()).unwrap();
    let loaded = host.load(id).unwrap();
    let plugin = host.start(&loaded, &loaded.manifest().capabilities, services);
    (plugin, [folder, library])
}

/// The text of each text node in `nodes`, in order.
pub fn texts(nodes: &[Node]) -> Vec<String> {
    nodes
        .iter()
        .filter_map(|node| match &node.kind {
            NodeKind::Text(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A workspace that answers from fixed lists, after `delay` as a slow disk
/// would, and counts the calls that reach it. With a `revision`, it
/// reports that nothing changed since it was set.
#[derive(Default)]
pub struct FakeWorkspace {
    pub listing: Vec<Listed>,
    pub files: Vec<FileRead>,
    pub objects: Vec<ObjectRead>,
    pub delay: Duration,
    pub calls: Mutex<Vec<String>>,
    pub revision: Mutex<Option<u64>>,
}

impl FakeWorkspace {
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl WorkspaceReads for FakeWorkspace {
    fn list_entries(&self) -> Result<Vec<Listed>, ServiceError> {
        self.calls.lock().unwrap().push("list".into());
        Ok(self.listing.clone())
    }

    fn version(&self) -> Option<u64> {
        *self.revision.lock().unwrap()
    }

    fn revision(&self) -> Option<u64> {
        *self.revision.lock().unwrap()
    }

    fn read_file(&self, path: &WorkspacePath) -> Result<FileRead, ServiceError> {
        self.calls.lock().unwrap().push(format!("read-file {path}"));
        std::thread::sleep(self.delay);
        self.files
            .iter()
            .find(|file| &file.path == path)
            .cloned()
            .ok_or_else(|| ServiceError::NotFound(path.to_string()))
    }

    fn read_object(&self, id: &str) -> Result<ObjectRead, ServiceError> {
        self.calls.lock().unwrap().push(format!("read-object {id}"));
        self.objects
            .iter()
            .find(|object| object.id == id)
            .cloned()
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))
    }

    fn read_object_at(&self, path: &WorkspacePath) -> Result<ObjectRead, ServiceError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("read-object-at {path}"));
        self.objects
            .iter()
            .find(|object| &object.path == path)
            .cloned()
            .ok_or_else(|| ServiceError::NotFound(path.to_string()))
    }

    /// `[[Title]]`, as Noura links an object whose title no other shares.
    fn link_to(&self, id: &str) -> Result<String, ServiceError> {
        self.calls.lock().unwrap().push(format!("link-to {id}"));
        self.objects
            .iter()
            .find(|object| object.id == id)
            .map(|object| format!("[[{}]]", object.title))
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))
    }

    /// The object whose title the link names, ignoring case.
    fn resolve_link(
        &self,
        link: &str,
        from: Option<&WorkspacePath>,
    ) -> Result<Option<ObjectRead>, ServiceError> {
        self.calls.lock().unwrap().push(format!(
            "resolve-link {link} {}",
            from.map_or("", WorkspacePath::as_str)
        ));
        let target = link.trim().trim_start_matches("[[").trim_end_matches("]]");
        let target = target.split(['#', '|']).next().unwrap_or_default();
        Ok(self
            .objects
            .iter()
            .find(|object| object.title.eq_ignore_ascii_case(target))
            .cloned())
    }
}

/// An object service that keeps objects in memory, answers each call after
/// `delay` as a slow disk would, answers every write with `refuse` when it
/// is set, and counts the calls that reach it. With a `version`, it
/// reports that version, and each write moves it on.
#[derive(Default)]
pub struct FakeObjects {
    pub objects: Mutex<Vec<ObjectRecord>>,
    pub refuse: Option<ServiceError>,
    pub delay: Duration,
    pub calls: Mutex<Vec<String>>,
    pub version: Mutex<Option<u64>>,
}

impl FakeObjects {
    /// An empty service that reports a version.
    pub fn versioned() -> Self {
        Self {
            version: Mutex::new(Some(1)),
            ..Self::default()
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn call(&self, call: String) -> Result<(), ServiceError> {
        self.calls.lock().unwrap().push(call);
        std::thread::sleep(self.delay);
        self.refuse.clone().map_or(Ok(()), Err)
    }

    /// A write `call`, which moves the version on once it's done.
    fn write(&self, call: String) -> Result<(), ServiceError> {
        self.call(call)?;
        if let Some(version) = self.version.lock().unwrap().as_mut() {
            *version += 1;
        }
        Ok(())
    }

    fn find(&self, id: &str) -> Result<ObjectRecord, ServiceError> {
        self.objects
            .lock()
            .unwrap()
            .iter()
            .find(|object| object.id == id)
            .cloned()
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))
    }
}

impl WorkspaceObjects for FakeObjects {
    fn create(&self, object: NewObject) -> Result<ObjectRecord, ServiceError> {
        self.write(format!("create {} {}", object.object_type, object.title))?;
        let record = ObjectRecord {
            id: format!("{}_01jbcdefghjkmnpqrstvwxyz0a", object.object_type),
            object_type: object.object_type.clone(),
            title: object.title.clone(),
            path: object.path.clone().unwrap_or_else(|| {
                WorkspacePath::new(&format!("{}s/{}.md", object.object_type, object.title)).unwrap()
            }),
            body: object.body,
            properties: serde_json::Value::Object(object.properties).to_string(),
            revision: "rev-1".into(),
            created: Some("2026-10-20T10:00:00Z".into()),
            updated: Some("2026-10-20T10:00:00Z".into()),
            problem: None,
        };
        self.objects.lock().unwrap().push(record.clone());
        Ok(record)
    }

    fn get(&self, id: &str) -> Result<ObjectRecord, ServiceError> {
        self.call(format!("get {id}"))?;
        self.find(id)
    }

    fn list(&self, object_type: &str) -> Result<Vec<ObjectRecord>, ServiceError> {
        self.call(format!("list {object_type}"))?;
        Ok(self
            .objects
            .lock()
            .unwrap()
            .iter()
            .filter(|object| object.object_type == object_type)
            .cloned()
            .collect())
    }

    fn update(
        &self,
        id: &str,
        expected_revision: &str,
        changes: ObjectChanges,
    ) -> Result<ObjectRecord, ServiceError> {
        self.write(format!(
            "update {id} {expected_revision} {}",
            serde_json::Value::Object(changes.properties)
        ))?;
        self.find(id)
    }

    fn move_to(
        &self,
        id: &str,
        expected_revision: &str,
        path: &WorkspacePath,
    ) -> Result<ObjectRecord, ServiceError> {
        self.write(format!("move {id} {expected_revision} {path}"))?;
        let mut object = self.find(id)?;
        object.path = path.clone();
        Ok(object)
    }

    fn delete(&self, id: &str, expected_revision: &str) -> Result<(), ServiceError> {
        self.write(format!("delete {id} {expected_revision}"))
    }

    fn version(&self) -> Option<u64> {
        *self.version.lock().unwrap()
    }
}
