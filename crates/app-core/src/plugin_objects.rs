//! Objects of plugins' own types, written through `local-core` for the
//! plugin host. The host passes a call here only for a type the calling
//! plugin registered. Each write checks the type's schema, carries the
//! revision the plugin read, and returns once the file is durably on disk.
//! Reads come from the files, whatever the index says.

use std::{path::Path, sync::Arc};

use local_core::{CoreError, CreateObjectInput, ObjectPatch, WorkspaceObject};
use plugin_host::{
    DeviceLocale, NewObject, ObjectChanges, ObjectRecord, ObjectTypes, PropertyProblem,
    ServiceError, WorkspaceObjects, WorkspacePath,
};

use crate::{
    Workspace,
    i18n::Lang,
    plugins::{Ticks, Written},
};

/// The folders Noura keeps to itself. A plugin's path that starts with one
/// in any letter case is refused, since macOS and Windows match names
/// without case.
const RESERVED_FOLDERS: [&str; 4] = [".noura", ".git", "node_modules", "target"];

pub(crate) struct ObjectStore {
    /// The plugin, whose reads the engine notes.
    plugin: String,
    workspace: Arc<Workspace>,
    types: ObjectTypes,
    /// The display locale, used to pick localized default folder names for
    /// new built-in objects when the workspace doesn't already have one.
    locale: Option<Arc<dyn DeviceLocale>>,
    /// Hears what's written while a plugin answers something you did.
    ticks: Arc<Ticks>,
}

impl ObjectStore {
    pub(crate) fn new(plugin: &str, workspace: Arc<Workspace>, types: ObjectTypes) -> Self {
        Self {
            plugin: plugin.to_owned(),
            workspace,
            types,
            locale: None,
            ticks: Arc::default(),
        }
    }

    /// Use `locale` when choosing default folder names for new built-in
    /// objects.
    pub(crate) fn with_locale(mut self, locale: Option<Arc<dyn DeviceLocale>>) -> Self {
        self.locale = locale;
        self
    }

    fn lang(&self) -> Lang {
        self.locale
            .as_ref()
            .map_or(Lang::En, |locale| Lang::from_tag(&locale.current()))
    }

    /// The same store, whose writes `ticks` hears of.
    pub(crate) fn noting(self, ticks: Arc<Ticks>) -> Self {
        Self { ticks, ..self }
    }

    fn record(&self, object: WorkspaceObject) -> Result<ObjectRecord, ServiceError> {
        self.workspace
            .engine()
            .plugin_read(&self.plugin, [object.relative_path.as_str()]);
        self.record_of(object)
    }

    fn record_of(&self, object: WorkspaceObject) -> Result<ObjectRecord, ServiceError> {
        let path =
            WorkspacePath::new(&object.relative_path).map_err(|_| ServiceError::UnsupportedPath)?;
        let problem = self.types.problem(&object);
        Ok(ObjectRecord {
            title: local_core::title_from_path(&object.relative_path),
            properties: serde_json::to_string(&object.properties)
                .unwrap_or_else(|_| "{}".to_owned()),
            id: object.id,
            object_type: object.object_type,
            path,
            body: object.body,
            revision: object.revision,
            created: object.created,
            updated: object.updated,
            problem,
        })
    }

    /// Find the object's file from what it holds, so a stale index can't
    /// send a move or a delete to the wrong place.
    fn locate(&self, id: &str) -> Result<WorkspaceObject, ServiceError> {
        self.workspace
            .engine()
            .read_object(id)
            .map_err(|error| service_error(&error, id))
    }

    /// Refuse to put files at `paths` when an Orb, a skill or the AI's
    /// instructions would trust one of them. It holds for the plugins that
    /// ship with Noura too, since another plugin runs their commands.
    /// `shown` is the path the plugin named.
    fn refuse_trusted<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a str>,
        shown: &str,
    ) -> Result<(), ServiceError> {
        let trusted = self
            .workspace
            .engine()
            .trusted_paths(None)
            .map_err(|error| service_error(&error, shown))?;
        if paths.into_iter().any(|path| trusted.refuses_plugin(path)) {
            return Err(ServiceError::InvalidPath(shown.to_owned()));
        }
        Ok(())
    }

    /// Refuse to move the folder `from` to `destination` when one of the
    /// files in it would land where [`Self::refuse_trusted`] refuses one.
    fn refuse_trusted_in(
        &self,
        entries: &[local_core::WorkspaceEntry],
        from: &str,
        destination: &str,
    ) -> Result<(), ServiceError> {
        let prefix = format!("{from}/");
        let landing: Vec<String> = entries
            .iter()
            .filter_map(|entry| entry.relative_path.strip_prefix(&prefix))
            .map(|rest| format!("{destination}/{rest}"))
            .chain([destination.to_owned()])
            .collect();
        self.refuse_trusted(landing.iter().map(String::as_str), destination)
    }
}

impl WorkspaceObjects for ObjectStore {
    fn create(&self, object: NewObject) -> Result<ObjectRecord, ServiceError> {
        let path = object.path.as_ref().map(checked_path).transpose()?;
        let relative_path = match path {
            Some(path) => {
                self.refuse_trusted([path.as_str()], &path)?;
                Some(path)
            }
            None if object.title.trim().is_empty() => None,
            None => {
                // Without a path, pick the workspace's folder for this type:
                // reuse an existing localized or English folder if present,
                // otherwise use the active language's default folder name.
                let lang = self.lang();
                let folder = localized_type_folder(
                    self.workspace.engine().root(),
                    &object.object_type,
                    lang,
                );
                let untitled = lang.pick("Untitled", "Sans titre", "Sin título");
                let chosen =
                    self.workspace
                        .engine()
                        .free_object_path_in(&folder, &object.title, untitled);
                if !workspace_format::is_instruction_path(&chosen) {
                    self.refuse_trusted([chosen.as_str()], &chosen)?;
                }
                Some(chosen)
            }
        };
        let shown = relative_path
            .clone()
            .unwrap_or_else(|| object.title.clone());
        let input = CreateObjectInput {
            object_type: object.object_type,
            title: object.title,
            body: object.body,
            relative_path,
            properties: object.properties.into_iter().collect(),
        };
        // The folder the file makes, which undoing it takes away.
        let folder = input
            .relative_path
            .as_deref()
            .filter(|_| self.ticks.listening())
            .and_then(|path| path.rsplit_once('/'))
            .map(|(folder, _)| folder.to_owned())
            .filter(|folder| !self.workspace.engine().root().join(folder).exists());
        let created = self
            .workspace
            .engine()
            .create_object_checked(input, &self.types.schemas())
            .map_err(|error| service_error(&error, &shown))?;
        self.ticks.note(Written {
            before: None,
            after: created.value.clone(),
            folder,
        });
        self.record(created.value)
    }

    fn get(&self, id: &str) -> Result<ObjectRecord, ServiceError> {
        self.record(self.locate(id)?)
    }

    /// Every object of the type whose path a plugin can hold. One whose
    /// file name a plugin path can't carry, such as a name with a control
    /// character, is left out, so it can't fail the others.
    fn list(&self, object_type: &str) -> Result<Vec<ObjectRecord>, ServiceError> {
        let objects = self
            .workspace
            .engine()
            .list_objects(object_type)
            .map_err(|error| service_error(&error, object_type))?;
        self.workspace.engine().plugin_read(
            &self.plugin,
            objects.iter().map(|object| object.relative_path.as_str()),
        );
        let mut records = Vec::with_capacity(objects.len());
        for object in objects {
            match self.record_of(object) {
                Ok(record) => records.push(record),
                Err(_) => tracing::warn!(
                    object_type,
                    "a plugin's list left out an object whose path it can't hold"
                ),
            }
        }
        Ok(records)
    }

    /// The engine's count of the file changes, Noura's own and those it
    /// found from other apps, and of the changes to the registered types.
    fn version(&self) -> Option<u64> {
        // The schemas say which properties a listed object gets wrong.
        Some(
            self.workspace
                .engine()
                .files_version()
                .wrapping_add(self.types.generation()),
        )
    }

    fn update(
        &self,
        id: &str,
        expected_revision: &str,
        changes: ObjectChanges,
    ) -> Result<ObjectRecord, ServiceError> {
        let patch = ObjectPatch {
            title: None,
            body: changes.body,
            properties: changes.properties.into_iter().collect(),
            remove_properties: changes.remove,
            expected_revision: expected_revision.to_owned(),
        };
        let engine = self.workspace.engine();
        // The update goes through only over the revision it expects, so
        // what's read here is what it changes.
        let before = self
            .ticks
            .listening()
            .then(|| engine.read_object(id).ok())
            .flatten();
        let updated = engine
            .update_object_checked(id, patch, &self.types.schemas())
            .map_err(|error| service_error(&error, id))?;
        if let Some(before) = before {
            self.ticks.note(Written {
                before: Some(before),
                after: updated.value.clone(),
                folder: None,
            });
        }
        self.record(updated.value)
    }

    fn move_to(
        &self,
        id: &str,
        expected_revision: &str,
        path: &WorkspacePath,
    ) -> Result<ObjectRecord, ServiceError> {
        let destination = checked_path(path)?;
        self.refuse_trusted([destination.as_str()], &destination)?;
        self.locate(id)?;
        let moved = self
            .workspace
            .engine()
            .move_object(id, &destination, expected_revision)
            .map_err(|error| match error.code.as_str() {
                "revision_conflict" | "identity_conflict" | "object_not_found" => {
                    service_error(&error, id)
                }
                _ => service_error(&error, &destination),
            })?;
        let mut object = moved.value;
        object.revision = moved.revision;
        self.record(object)
    }

    fn move_folder(
        &self,
        id: &str,
        expected_revision: &str,
        folder: &WorkspacePath,
        may_write: &dyn Fn(&str) -> bool,
    ) -> Result<ObjectRecord, ServiceError> {
        let destination = checked_path(folder)?;
        let object = self.locate(id)?;
        if object.revision != expected_revision {
            return Err(ServiceError::RevisionConflict(id.to_owned()));
        }
        let Some((from, _)) = object.relative_path.rsplit_once('/') else {
            return Err(ServiceError::Failed(
                "The object isn't in a folder of its own.".to_owned(),
            ));
        };
        let engine = self.workspace.engine();
        let (entries, _) = engine
            .list_workspace_entries_counting_unsupported()
            .map_err(|error| service_error(&error, from))?;
        let prefix = format!("{from}/");
        self.refuse_trusted_in(&entries, from, &destination)?;
        for entry in &entries {
            let Some(rest) = entry.relative_path.strip_prefix(&prefix) else {
                continue;
            };
            if entry.kind == local_core::WorkspaceEntryKind::Folder || rest.contains('/') {
                return Err(ServiceError::Failed(
                    "The folder holds another folder.".to_owned(),
                ));
            }
            if crate::files::is_markdown(rest)
                && !entry.object_type.as_deref().is_some_and(may_write)
            {
                return Err(ServiceError::Failed(
                    "The folder holds a note the plugin can't move.".to_owned(),
                ));
            }
        }
        engine
            .move_folder(from, &destination)
            .map_err(|error| service_error(&error, &destination))?;
        self.record(self.locate(id)?)
    }

    fn delete(&self, id: &str, expected_revision: &str) -> Result<(), ServiceError> {
        self.locate(id)?;
        self.workspace
            .engine()
            .delete_object(id, expected_revision)
            .map(|_| ())
            .map_err(|error| service_error(&error, id))
    }

    fn create_folder(&self, folder: &WorkspacePath) -> Result<(), ServiceError> {
        let target = checked_path(folder)?;
        self.refuse_trusted([target.as_str()], &target)?;
        let engine = self.workspace.engine();
        let (entries, _) = engine
            .list_workspace_entries_counting_unsupported()
            .map_err(|error| service_error(&error, &target))?;
        if entries
            .iter()
            .any(|entry| entry.relative_path.eq_ignore_ascii_case(&target))
        {
            return Err(ServiceError::AlreadyExists(target));
        }
        engine
            .create_folder(&target)
            .map_err(|error| service_error(&error, &target))
    }

    fn rename_folder(
        &self,
        from: &WorkspacePath,
        to: &WorkspacePath,
        may_write: &dyn Fn(&str) -> bool,
    ) -> Result<(), ServiceError> {
        let source = checked_path(from)?;
        let destination = checked_path(to)?;
        if source == destination {
            return Err(ServiceError::AlreadyExists(destination));
        }
        let engine = self.workspace.engine();
        let (entries, _) = engine
            .list_workspace_entries_counting_unsupported()
            .map_err(|error| service_error(&error, &source))?;
        if !entries.iter().any(|entry| {
            entry.relative_path == source && entry.kind == local_core::WorkspaceEntryKind::Folder
        }) {
            return Err(ServiceError::NotFound(source));
        }
        let case_only = source.eq_ignore_ascii_case(&destination);
        if !case_only
            && entries
                .iter()
                .any(|entry| entry.relative_path.eq_ignore_ascii_case(&destination))
        {
            return Err(ServiceError::AlreadyExists(destination));
        }
        self.refuse_trusted_in(&entries, &source, &destination)?;
        check_owned_folder_entries(&entries, &source, may_write)?;
        engine
            .move_folder(&source, &destination)
            .map_err(|error| service_error(&error, &destination))
    }

    fn delete_folder(
        &self,
        folder: &WorkspacePath,
        may_write: &dyn Fn(&str) -> bool,
    ) -> Result<(), ServiceError> {
        let target = checked_path(folder)?;
        let engine = self.workspace.engine();
        let (entries, _) = engine
            .list_workspace_entries_counting_unsupported()
            .map_err(|error| service_error(&error, &target))?;
        if !entries.iter().any(|entry| {
            entry.relative_path == target && entry.kind == local_core::WorkspaceEntryKind::Folder
        }) {
            return Err(ServiceError::NotFound(target));
        }
        check_owned_folder_entries(&entries, &target, may_write)?;
        engine
            .trash_path(&target)
            .map(|_| ())
            .map_err(|error| service_error(&error, &target))
    }
}

/// Ensure every entry under `folder/` is a file holding an object whose type
/// `may_write` accepts, with no nested folders.
fn check_owned_folder_entries(
    entries: &[local_core::WorkspaceEntry],
    folder: &str,
    may_write: &dyn Fn(&str) -> bool,
) -> Result<(), ServiceError> {
    let prefix = format!("{folder}/");
    for entry in entries {
        let Some(rest) = entry.relative_path.strip_prefix(&prefix) else {
            continue;
        };
        if entry.kind == local_core::WorkspaceEntryKind::Folder || rest.contains('/') {
            return Err(ServiceError::Failed(
                "The folder holds another folder.".to_owned(),
            ));
        }
        if !crate::files::is_markdown(rest) || !entry.object_type.as_deref().is_some_and(may_write)
        {
            return Err(ServiceError::Failed(
                "The folder holds a file this plugin can't change.".to_owned(),
            ));
        }
    }
    Ok(())
}

/// `path` as a workspace-relative string, refused when it names a folder
/// The known folder names for built-in object types in English, French, and
/// Spanish. Unknown/third-party types keep `workspace_format::type_folder`.
fn localized_type_folder(root: &Path, object_type: &str, lang: Lang) -> String {
    let known: Option<[&str; 3]> = match object_type {
        "note" => Some(["Notes", "Notes", "Notas"]),
        "task" => Some(["Tasks", "Tâches", "Tareas"]),
        "project" => Some(["Projects", "Projets", "Proyectos"]),
        "calendar" => Some(["Calendars", "Calendriers", "Calendarios"]),
        "event" => Some(["Events", "Événements", "Eventos"]),
        "transcription" => Some(["Meetings", "Réunions", "Reuniones"]),
        _ => None,
    };
    let Some([en, fr, es]) = known else {
        return workspace_format::type_folder(object_type);
    };
    let preferred = lang.pick(en, fr, es);
    let existing: Vec<String> = std::fs::read_dir(root)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    let find = |wanted: &str| {
        let lower = wanted.to_lowercase();
        let mut matches: Vec<&str> = existing
            .iter()
            .map(String::as_str)
            .filter(|name| name.to_lowercase() == lower)
            .collect();
        matches.sort();
        matches.first().copied()
    };
    if let Some(found) = find(preferred) {
        return found.to_owned();
    }
    for candidate in [en, fr, es] {
        if let Some(found) = find(candidate) {
            return found.to_owned();
        }
    }
    preferred.to_owned()
}

/// Noura keeps to itself in any letter case.
fn checked_path(path: &WorkspacePath) -> Result<String, ServiceError> {
    let first = path.as_str().split('/').next().unwrap_or_default();
    if RESERVED_FOLDERS.contains(&workspace_format::name_key(first).as_str()) {
        return Err(ServiceError::InvalidPath(path.as_str().to_owned()));
    }
    Ok(path.as_str().to_owned())
}

/// A `local-core` error as a plugin sees it, with the details logged.
/// `what` is the ID, type or path the call named.
fn service_error(error: &CoreError, what: &str) -> ServiceError {
    match error.code.as_str() {
        "revision_conflict" => ServiceError::RevisionConflict(what.to_owned()),
        "identity_conflict" => ServiceError::IdentityConflict(what.to_owned()),
        "invalid_property" => {
            let details = error.details.clone().unwrap_or_default();
            ServiceError::InvalidProperty(PropertyProblem {
                property: details["property"].as_str().unwrap_or_default().to_owned(),
                code: details["code"].as_str().unwrap_or_default().to_owned(),
            })
        }
        "path_exists" => ServiceError::AlreadyExists(what.to_owned()),
        "empty_path"
        | "absolute_path"
        | "unsafe_path"
        | "reserved_path"
        | "symlink_escape"
        | "unsupported_extension" => ServiceError::InvalidPath(what.to_owned()),
        "unsupported_path" | "non_utf8_path" => ServiceError::UnsupportedPath,
        "object_not_found" | "file_not_found" | "invalid_object_id" => {
            ServiceError::NotFound(what.to_owned())
        }
        "title_required" => ServiceError::Failed("A title is required.".to_owned()),
        "file_not_downloaded" => ServiceError::Failed(error.message.clone()),
        "object_parse_failed" | "object_identity_changed" => ServiceError::Failed(
            "The object's file doesn't hold its properties anymore.".to_owned(),
        ),
        code => {
            tracing::warn!(code, operation = %error.operation, "a plugin's object call failed");
            ServiceError::Failed("Noura couldn't finish the object call.".to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NoSystem;

    fn store() -> ([tempfile::TempDir; 2], ObjectStore) {
        let dir = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let engine =
            local_core::WorkspaceEngine::create_with_app_data(dir.path(), app_data.path()).unwrap();
        let workspace = Arc::new(Workspace::new(engine, Arc::new(NoSystem)).unwrap());
        (
            [dir, app_data],
            ObjectStore::new("tasks", workspace, ObjectTypes::new()),
        )
    }

    #[test]
    fn folder_ops_create_rename_delete_empty_and_enforce_ownership() {
        let ([dir, _app_data], store) = store();
        let tasks_only = |object_type: &str| object_type == "task";

        let personal = WorkspacePath::new("Tasks/Personal").unwrap();
        let home = WorkspacePath::new("Tasks/Home").unwrap();
        store.create_folder(&personal).unwrap();
        assert!(dir.path().join("Tasks/Personal").is_dir());
        assert!(matches!(
            store.create_folder(&personal),
            Err(ServiceError::AlreadyExists(_))
        ));

        // Reserved and instruction folders are refused.
        assert!(matches!(
            store.create_folder(&WorkspacePath::new(".noura/bad").unwrap()),
            Err(ServiceError::InvalidPath(_))
        ));
        assert!(matches!(
            store.create_folder(&WorkspacePath::new(".agents/bad").unwrap()),
            Err(ServiceError::InvalidPath(_))
        ));

        // Empty folder renames and deletes cleanly.
        store.rename_folder(&personal, &home, &tasks_only).unwrap();
        assert!(dir.path().join("Tasks/Home").is_dir());
        assert!(!dir.path().join("Tasks/Personal").exists());
        store.delete_folder(&home, &tasks_only).unwrap();
        assert!(!dir.path().join("Tasks/Home").exists());

        // Folder with a foreign file cannot be renamed or deleted.
        let docs = WorkspacePath::new("Tasks/Docs").unwrap();
        store.create_folder(&docs).unwrap();
        std::fs::write(dir.path().join("Tasks/Docs/report.pdf"), b"%PDF").unwrap();
        assert!(matches!(
            store.rename_folder(&docs, &home, &tasks_only),
            Err(ServiceError::Failed(_))
        ));
        assert!(matches!(
            store.delete_folder(&docs, &tasks_only),
            Err(ServiceError::Failed(_))
        ));

        // Folder with a nested folder cannot be deleted.
        let parent = WorkspacePath::new("Tasks/Parent").unwrap();
        store
            .create_folder(&WorkspacePath::new("Tasks/Parent/Child").unwrap())
            .unwrap();
        assert!(matches!(
            store.delete_folder(&parent, &tasks_only),
            Err(ServiceError::Failed(_))
        ));
    }

    struct FixedLocale(&'static str);

    impl DeviceLocale for FixedLocale {
        fn current(&self) -> String {
            self.0.to_owned()
        }
    }

    #[test]
    fn default_object_folders_localize_for_new_workspaces_and_reuse_existing() {
        for (tag, expected_task, expected_cal, expected_event, expected_project, expected_note) in [
            (
                "en-US",
                "Tasks/Plan.md",
                "Calendars/Home.md",
                "Events/Meet.md",
                "Projects/Site.md",
                "Notes/Idea.md",
            ),
            (
                "fr-CA",
                "Tâches/Plan.md",
                "Calendriers/Home.md",
                "Événements/Meet.md",
                "Projets/Site.md",
                "Notes/Idea.md",
            ),
            (
                "es-MX",
                "Tareas/Plan.md",
                "Calendarios/Home.md",
                "Eventos/Meet.md",
                "Proyectos/Site.md",
                "Notas/Idea.md",
            ),
        ] {
            let ([_dir, _app_data], objects) = store();
            let objects = objects.with_locale(Some(Arc::new(FixedLocale(tag))));
            let make = |object_type: &str, title: &str| {
                objects
                    .create(NewObject {
                        object_type: object_type.into(),
                        title: title.into(),
                        path: None,
                        body: String::new(),
                        properties: serde_json::Map::new(),
                    })
                    .unwrap()
                    .path
                    .as_str()
                    .to_owned()
            };
            assert_eq!(make("task", "Plan"), expected_task, "{tag}");
            assert_eq!(make("calendar", "Home"), expected_cal, "{tag}");
            assert_eq!(make("event", "Meet"), expected_event, "{tag}");
            assert_eq!(make("project", "Site"), expected_project, "{tag}");
            assert_eq!(make("note", "Idea"), expected_note, "{tag}");
        }

        // Switching to French in a workspace that already has English `Tasks/`
        // reuses `Tasks/` instead of creating a duplicate `Tâches/` folder.
        let ([dir, _app_data], objects) = store();
        std::fs::create_dir(dir.path().join("Tasks")).unwrap();
        let fr_store = objects.with_locale(Some(Arc::new(FixedLocale("fr"))));
        let created = fr_store
            .create(NewObject {
                object_type: "task".into(),
                title: "Lait".into(),
                path: None,
                body: String::new(),
                properties: serde_json::Map::new(),
            })
            .unwrap();
        assert_eq!(created.path.as_str(), "Tasks/Lait.md");
        assert!(!dir.path().join("Tâches").exists());

        // Switching to English in a workspace that already has French `Tâches/`
        // reuses `Tâches/` instead of creating a duplicate `Tasks/` folder.
        let ([dir2, _app_data2], objects2) = store();
        std::fs::create_dir(dir2.path().join("Tâches")).unwrap();
        let en_store = objects2.with_locale(Some(Arc::new(FixedLocale("en"))));
        let created2 = en_store
            .create(NewObject {
                object_type: "task".into(),
                title: "Milk".into(),
                path: None,
                body: String::new(),
                properties: serde_json::Map::new(),
            })
            .unwrap();
        assert_eq!(created2.path.as_str(), "Tâches/Milk.md");
        assert!(!dir2.path().join("Tasks").exists());
    }

    #[test]
    fn create_without_path_still_requires_a_non_empty_title() {
        let ([dir, _app_data], objects) = store();
        let fr_store = objects.with_locale(Some(Arc::new(FixedLocale("fr-CA"))));
        for blank in ["", "   "] {
            let error = fr_store
                .create(NewObject {
                    object_type: "task".into(),
                    title: blank.into(),
                    path: None,
                    body: String::new(),
                    properties: serde_json::Map::new(),
                })
                .unwrap_err();
            assert_eq!(error, ServiceError::Failed("A title is required.".into()));
        }
        assert!(!dir.path().join("Tâches").exists());
        assert!(!dir.path().join("Tasks").exists());
    }
}
