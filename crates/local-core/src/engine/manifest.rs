//! The workspace manifest at `.noura/workspace.yaml` and the plugin state
//! stored beside it.

use super::*;

/// Patch for selected `.noura/workspace.yaml` fields. Omitted fields keep their
/// current value; the manifest `updated` timestamp always refreshes.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ManifestUpdateInput {
    pub enabled_plugins: Option<Vec<String>>,
    pub ignore: Option<Vec<String>>,
    /// Reject the update unless the on-disk manifest still has this
    /// `updated` value, preventing silent overwrite of external edits.
    pub expected_updated: Option<String>,
    /// Reject the update unless the on-disk manifest's bytes still have
    /// this revision, from [`WorkspaceEngine::read_manifest_revision`]. It
    /// catches outside edits that leave `updated` alone.
    pub expected_revision: Option<String>,
}

impl WorkspaceEngine {
    /// Owned snapshot of the current manifest. Returning a clone (instead
    /// of the live lock guard) means callers can hold the value across
    /// engine writes without deadlocking `manifest_update` or an external
    /// adopt on the same thread.
    pub fn manifest(&self) -> WorkspaceManifest {
        self.manifest
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    pub(super) fn current_ignore(&self) -> Vec<String> {
        self.manifest
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .ignore
            .clone()
    }

    /// The workspace's ignore patterns, compiled once for each list the
    /// manifest holds.
    pub(super) fn workspace_ignores(&self) -> Result<Arc<ignore::gitignore::Gitignore>> {
        let patterns = self.current_ignore();
        let mut cached = self
            .ignores
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((cached_patterns, ignores)) = cached.as_ref()
            && *cached_patterns == patterns
        {
            return Ok(ignores.clone());
        }
        let ignores = Arc::new(compile_workspace_ignores(&self.root, &patterns)?);
        *cached = Some((patterns, ignores.clone()));
        Ok(ignores)
    }

    pub(super) fn current_workspace_id(&self) -> String {
        self.manifest
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .id
            .clone()
    }

    /// Canonical `.noura/workspace.yaml` contents, freshly read from disk. The file
    /// wins over the in-memory snapshot, which only exists to avoid re-reading
    /// the manifest on every write.
    pub fn read_manifest(&self) -> Result<WorkspaceManifest> {
        parse_workspace_manifest(&self.read_manifest_bytes()?, "manifest_read")
    }

    /// The manifest freshly read from disk, with the revision of its bytes
    /// for [`ManifestUpdateInput::expected_revision`].
    pub fn read_manifest_revision(&self) -> Result<(WorkspaceManifest, String)> {
        let bytes = self.read_manifest_bytes()?;
        let manifest = parse_workspace_manifest(&bytes, "manifest_read")?;
        Ok((manifest, markdown::revision(&bytes)))
    }

    pub fn manifest_update(&self, input: ManifestUpdateInput) -> Result<WorkspaceManifest> {
        let update_enabled = input.enabled_plugins.is_some();
        let update_ignore = input.ignore.is_some();
        if !update_enabled && !update_ignore {
            return self.read_manifest();
        }
        let mut enabled_plugins = match input.enabled_plugins {
            Some(values) => {
                let mut values = values;
                for id in &values {
                    validate_plugin_id(id, "manifest_update")?;
                }
                values.sort();
                values.dedup();
                values
            }
            None => Vec::new(),
        };
        let ignore = match input.ignore {
            Some(values) => {
                for pattern in &values {
                    if pattern.trim().is_empty() {
                        return Err(CoreError::validation(
                            "invalid_ignore_pattern",
                            "Workspace ignore patterns must not be empty",
                            "manifest_update",
                        ));
                    }
                }
                values
            }
            None => Vec::new(),
        };
        // Held until the walk below has indexed a new ignore list.
        let _changes = self.hold_changes();
        let guard = self.write_lock("manifest_update")?;
        self.ensure_there()?;
        let current_bytes = self.read_manifest_bytes()?;
        let mut manifest = parse_workspace_manifest(&current_bytes, "manifest_update")?;
        let edited = input
            .expected_revision
            .as_ref()
            .is_some_and(|expected| markdown::revision(&current_bytes) != *expected);
        if edited
            || input
                .expected_updated
                .as_ref()
                .is_some_and(|expected| manifest.updated != *expected)
        {
            return Err(CoreError::new(
                "manifest_conflict",
                ErrorCategory::Conflict,
                ".noura/workspace.yaml changed on disk since it was last read",
                "manifest_update",
            ));
        }
        if update_enabled {
            manifest.enabled_plugins = std::mem::take(&mut enabled_plugins);
        }
        let ignore_changed = update_ignore && manifest.ignore != ignore;
        if update_ignore {
            manifest.ignore = ignore;
        }
        manifest.updated = now_rfc3339();
        validate_manifest(&manifest, "manifest_update")?;
        let bytes = serialize_workspace_manifest(&manifest, "manifest_update")?;
        // Journal like every other write site, before the write, so the
        // watcher poll does not resurface this engine's own atomic manifest
        // write as external.
        self.expect_own_write(
            WORKSPACE_MANIFEST_PATH,
            Some(&markdown::revision(bytes.as_bytes())),
        );
        if let Err(error) = atomic_write_checked(
            &self.root,
            Path::new(WORKSPACE_MANIFEST_PATH),
            bytes.as_bytes(),
            Some(&markdown::revision(&current_bytes)),
            "manifest_update",
        ) {
            self.forget_own_write(WORKSPACE_MANIFEST_PATH);
            return Err(error);
        }
        *self
            .manifest
            .write()
            .unwrap_or_else(|error| error.into_inner()) = manifest.clone();
        self.emit(
            "workspace:manifest-updated",
            EventSource::Application,
            serde_json::json!({
                "enabledPlugins": manifest.enabled_plugins,
            }),
        );
        drop(guard);
        if ignore_changed {
            // The ignore list decides what the index holds, so the index
            // follows it now, as this engine's own change. The change gate
            // is still held, so no walk can index the new list first and
            // take the change for another app's.
            self.reconcile_after_change("manifest_update", None);
        }
        Ok(manifest)
    }

    fn read_manifest_bytes(&self) -> Result<Vec<u8>> {
        std::fs::read(self.root.join(WORKSPACE_MANIFEST_PATH))
            .map_err(|error| CoreError::io(error, "manifest_read", Some(WORKSPACE_MANIFEST_PATH)))
    }

    /// The manifest of the workspace in `root`, read without opening the
    /// workspace or its index, or `None` when the folder holds no
    /// manifest. A caller can tell which workspace a folder holds before
    /// it opens one, as when a copy of a folder keeps the workspace ID
    /// and so the index of the workspace it was copied from.
    pub fn read_manifest_at(root: impl AsRef<Path>) -> Result<Option<WorkspaceManifest>> {
        let bytes = match std::fs::read(root.as_ref().join(WORKSPACE_MANIFEST_PATH)) {
            Ok(bytes) => bytes,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(None);
            }
            Err(error) => {
                return Err(CoreError::io(
                    error,
                    "manifest_read",
                    Some(WORKSPACE_MANIFEST_PATH),
                ));
            }
        };
        parse_workspace_manifest(&bytes, "manifest_read").map(Some)
    }

    /// Applies watcher events for `.noura/workspace.yaml`: journal-suppress the
    /// engine's own atomic write, then adopt any external change. The
    /// journal guard is released before the adopt so it cannot interleave
    /// with the write lock taken by `manifest_update`.
    pub(super) fn sync_external_manifest(&self, paths: &[PathBuf]) -> Result<()> {
        let touched = paths.iter().any(|path| {
            path.strip_prefix(&self.root)
                .is_ok_and(|relative| relative == Path::new(WORKSPACE_MANIFEST_PATH))
        });
        if !touched {
            return Ok(());
        }
        let ours = self
            .self_writes
            .lock()
            .map_err(|_| lock_error("watcher_poll"))?
            .reported(
                WORKSPACE_MANIFEST_PATH,
                &self.root.join(WORKSPACE_MANIFEST_PATH),
                std::time::Instant::now(),
            );
        if ours {
            return Ok(());
        }
        self.apply_external_manifest()
    }

    /// The file wins: adopt the on-disk manifest into the engine snapshot
    /// and notify listeners with the same event an application mutation
    /// emits, so runtimes re-sync from the authoritative file. An
    /// unreadable or invalid file keeps the last known-good snapshot — a
    /// hand edit can be caught mid-save — until a later event resyncs. So
    /// does the file of another workspace that took this one's place: with
    /// its ID, its files would count as this workspace's.
    fn apply_external_manifest(&self) -> Result<()> {
        // Serialize with manifest_update: the file must not change under a
        // read-modify-write while the watcher is adopting it.
        let guard = self.write_lock("manifest_external_sync")?;
        let Ok(manifest) = self.read_manifest() else {
            return Ok(());
        };
        let enabled_plugins = manifest.enabled_plugins.clone();
        let ignore_changed = {
            let mut current = self
                .manifest
                .write()
                .unwrap_or_else(|error| error.into_inner());
            if *current == manifest || current.id != manifest.id {
                return Ok(());
            }
            let ignore_changed = current.ignore != manifest.ignore;
            *current = manifest;
            ignore_changed
        };
        drop(guard);
        self.emit(
            "workspace:manifest-updated",
            EventSource::External,
            serde_json::json!({
                "enabledPlugins": enabled_plugins,
            }),
        );
        if ignore_changed {
            // The visible scope of the workspace changed; realign the
            // index now instead of waiting for periodic reconciliation.
            self.reconcile()?;
        }
        Ok(())
    }
}

pub(super) fn validate_manifest(manifest: &WorkspaceManifest, operation: &str) -> Result<()> {
    workspace_format::validate_workspace_manifest(manifest)
        .map_err(|error| map_format_error(error, operation))?;
    compile_workspace_ignores(Path::new("."), &manifest.ignore)?;
    Ok(())
}

pub(super) fn serialize_workspace_manifest(
    manifest: &WorkspaceManifest,
    operation: &str,
) -> Result<String> {
    workspace_format::serialize_workspace_manifest(manifest)
        .map_err(|error| map_format_error(error, operation))
}

fn map_format_error(error: workspace_format::FormatError, operation: &str) -> CoreError {
    match error {
        workspace_format::FormatError::InvalidObjectId => CoreError::new(
            "invalid_object_id",
            ErrorCategory::Identity,
            "The stable ID does not match the object type",
            operation,
        ),
        workspace_format::FormatError::ObjectSerialization => CoreError::new(
            "serialize_failed",
            ErrorCategory::Parse,
            "Frontmatter could not be serialized",
            operation,
        ),
        workspace_format::FormatError::InvalidManifest => CoreError::new(
            "invalid_workspace_manifest",
            ErrorCategory::Parse,
            ".noura/workspace.yaml is invalid",
            operation,
        ),
        workspace_format::FormatError::InvalidWorkspaceId => CoreError::validation(
            "invalid_workspace_id",
            "The workspace ID must be a lowercase stable workspace ID",
            operation,
        ),
        workspace_format::FormatError::InvalidPluginId => CoreError::validation(
            "invalid_plugin_id",
            "Plugin identifiers use lowercase letters, digits, and hyphens",
            operation,
        ),
        workspace_format::FormatError::UnsupportedWorkspaceVersion => CoreError::validation(
            "unsupported_workspace_version",
            "This workspace format version is not supported",
            operation,
        ),
        workspace_format::FormatError::ManifestSerialization => CoreError::new(
            "manifest_serialize_failed",
            ErrorCategory::Parse,
            ".noura/workspace.yaml could not be serialized",
            operation,
        ),
    }
}

/// Plugin identifiers match the plugin-sdk manifest pattern: a lowercase
/// letter, then lowercase letters, digits, or hyphens. Unknown plugin IDs are
/// tolerated so future ecosystem plugins do not break older builds.
fn validate_plugin_id(value: &str, operation: &str) -> Result<()> {
    if value.is_empty() || value.len() > 64 || !is_valid_plugin_id(value) {
        return Err(CoreError::validation(
            "invalid_plugin_id",
            "Plugin identifiers use lowercase letters, digits, and hyphens",
            operation,
        ));
    }
    Ok(())
}

fn is_valid_plugin_id(value: &str) -> bool {
    let mut chars = value.chars();
    let starts_lowercase = chars.next().is_some_and(|c| c.is_ascii_lowercase());
    starts_lowercase
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub(super) fn parse_workspace_manifest(bytes: &[u8], operation: &str) -> Result<WorkspaceManifest> {
    let mut manifest = workspace_format::decode_workspace_manifest(bytes)
        .map_err(|error| map_format_error(error, operation))?;
    validate_manifest(&manifest, operation)?;
    if manifest.format_version != 1 {
        return Err(map_format_error(
            workspace_format::FormatError::UnsupportedWorkspaceVersion,
            operation,
        ));
    }
    // Legacy workspaces listed the combined `ai` plugin; expand it to its
    // `chat` and `orbs` replacements before sorting and deduplicating.
    if manifest.enabled_plugins.iter().any(|id| id == "ai") {
        let mut expanded = Vec::with_capacity(manifest.enabled_plugins.len() + 1);
        for id in manifest.enabled_plugins.drain(..) {
            if id == "ai" {
                expanded.push("chat".to_owned());
                expanded.push("orbs".to_owned());
            } else {
                expanded.push(id);
            }
        }
        manifest.enabled_plugins = expanded;
    }
    // `enabled_plugins` is deduplicated with insignificant order in the
    // format; readers canonicalize so consumers never observe a raw hand
    // edit's duplicates, matching the writer's normalization.
    workspace_format::normalize_workspace_manifest(&mut manifest);
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use tempfile::tempdir;

    #[derive(Deserialize)]
    struct ConformanceFixture {
        manifest: Vec<FixtureCase>,
    }

    #[derive(Deserialize)]
    struct FixtureCase {
        valid: bool,
        value: serde_json::Value,
    }

    #[test]
    fn rust_manifest_validation_matches_shared_conformance_fixtures() {
        let fixtures: ConformanceFixture = serde_json::from_str(include_str!(
            "../../../../docs/workspace-format/fixtures/conformance-v1.json"
        ))
        .unwrap();
        for fixture in fixtures.manifest {
            let accepted = serde_json::from_value::<WorkspaceManifest>(fixture.value)
                .ok()
                .is_some_and(|manifest| validate_manifest(&manifest, "manifest_validate").is_ok());
            assert_eq!(accepted, fixture.valid);
        }
    }

    /// A folder's manifest reads without opening its index, and a copy of
    /// the folder reads with the same workspace ID.
    #[test]
    fn a_folder_s_manifest_reads_without_opening_the_workspace() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let id = engine.manifest().id;
        drop(engine);
        let copy = tempdir().unwrap();
        std::fs::create_dir(copy.path().join(".noura")).unwrap();
        std::fs::copy(
            workspace.path().join(WORKSPACE_MANIFEST_PATH),
            copy.path().join(WORKSPACE_MANIFEST_PATH),
        )
        .unwrap();
        let index = app_data.path().join("workspaces").join(&id);
        std::fs::remove_dir_all(&index).unwrap();

        let read = WorkspaceEngine::read_manifest_at(workspace.path()).unwrap();
        let copied = WorkspaceEngine::read_manifest_at(copy.path()).unwrap();

        assert_eq!(read.map(|manifest| manifest.id), Some(id.clone()));
        assert_eq!(copied.map(|manifest| manifest.id), Some(id));
        assert!(!index.exists(), "reading opened the index");
    }

    #[test]
    fn a_folder_without_a_manifest_reads_as_none_and_a_malformed_one_fails() {
        let plain = tempdir().unwrap();
        assert!(
            WorkspaceEngine::read_manifest_at(plain.path())
                .unwrap()
                .is_none()
        );
        // `.noura` is a file, not a folder.
        std::fs::write(plain.path().join(".noura"), b"x").unwrap();
        assert!(
            WorkspaceEngine::read_manifest_at(plain.path())
                .unwrap()
                .is_none()
        );

        let malformed = tempdir().unwrap();
        std::fs::create_dir(malformed.path().join(".noura")).unwrap();
        std::fs::write(malformed.path().join(WORKSPACE_MANIFEST_PATH), b"id: [").unwrap();
        assert!(WorkspaceEngine::read_manifest_at(malformed.path()).is_err());
        assert_eq!(
            std::fs::read(malformed.path().join(WORKSPACE_MANIFEST_PATH)).unwrap(),
            b"id: ["
        );
    }

    #[test]
    fn external_manifest_change_adopts_the_file_and_emits_manifest_updated() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let manifest_path = engine.root().join(WORKSPACE_MANIFEST_PATH);
        let mut events = engine.subscribe();
        let external = std::fs::read_to_string(&manifest_path)
            .unwrap()
            .replace("- calendar\n", "");
        std::fs::write(&manifest_path, external).unwrap();

        let changes = engine
            .process_external_changes(vec![manifest_path])
            .unwrap();

        assert!(changes.is_empty());
        assert!(
            !engine
                .manifest()
                .enabled_plugins
                .iter()
                .any(|id| id == "calendar")
        );
        let received = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
        let updated = received
            .iter()
            .find(|event| event.event_type == "workspace:manifest-updated")
            .unwrap();
        assert_eq!(updated.source, EventSource::External);
        assert!(
            !updated.payload["enabledPlugins"]
                .as_array()
                .unwrap()
                .iter()
                .any(|id| id == "calendar")
        );
        assert!(
            !received
                .iter()
                .any(|event| event.event_type == "file:changed")
        );
    }

    #[test]
    fn manifest_update_write_is_not_reported_as_an_external_manifest_change() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let mut events = engine.subscribe();
        let before = engine.read_manifest().unwrap();
        engine
            .manifest_update(ManifestUpdateInput {
                enabled_plugins: Some(vec!["notes".into()]),
                ..Default::default()
            })
            .unwrap();

        let manifest_path = engine.root().join(WORKSPACE_MANIFEST_PATH);
        let changes = engine
            .process_external_changes(vec![manifest_path])
            .unwrap();

        assert!(changes.is_empty());
        assert_eq!(engine.manifest().enabled_plugins, vec!["notes".to_owned()]);
        let received = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
        let manifest_events = received
            .iter()
            .filter(|event| event.event_type == "workspace:manifest-updated")
            .collect::<Vec<_>>();
        assert_eq!(manifest_events.len(), 1);
        assert_eq!(manifest_events[0].source, EventSource::Application);
        assert_ne!(engine.manifest().updated, before.updated);
    }

    #[test]
    fn invalid_external_manifest_keeps_the_last_known_good_snapshot() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let manifest_path = engine.root().join(WORKSPACE_MANIFEST_PATH);
        let before = engine.manifest();
        let mut events = engine.subscribe();
        std::fs::write(&manifest_path, "not: [valid, manifest").unwrap();

        let changes = engine
            .process_external_changes(vec![manifest_path])
            .unwrap();

        assert!(changes.is_empty());
        assert_eq!(engine.manifest().enabled_plugins, before.enabled_plugins);
        let received = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
        assert!(
            !received
                .iter()
                .any(|event| event.event_type == "workspace:manifest-updated")
        );
    }

    #[test]
    fn another_workspace_in_its_place_is_neither_taken_over_nor_changed() {
        let workspace = tempdir().unwrap();
        let other = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        drop(WorkspaceEngine::create_with_app_data(other.path(), app_data.path()).unwrap());
        let before = engine.manifest();
        let manifest_path = engine.root().join(WORKSPACE_MANIFEST_PATH);
        std::fs::copy(other.path().join(WORKSPACE_MANIFEST_PATH), &manifest_path).unwrap();
        let theirs = std::fs::read(&manifest_path).unwrap();

        engine
            .process_external_changes(vec![manifest_path.clone()])
            .unwrap();
        let error = engine
            .manifest_update(ManifestUpdateInput {
                enabled_plugins: Some(Vec::new()),
                ..Default::default()
            })
            .unwrap_err();

        assert_eq!(error.code, "workspace_folder_missing");
        assert_eq!(engine.manifest(), before);
        assert_eq!(std::fs::read(&manifest_path).unwrap(), theirs);
    }

    #[test]
    fn external_ignore_change_realigned_the_scope_immediately() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine
            .create_object(CreateObjectInput {
                object_type: "note".into(),
                title: "Scoped".into(),
                body: "needle-scoped".into(),
                relative_path: Some("scope/note.md".into()),
                properties: BTreeMap::new(),
            })
            .unwrap();
        let manifest_path = engine.root().join(WORKSPACE_MANIFEST_PATH);
        let external = std::fs::read_to_string(&manifest_path)
            .unwrap()
            .replace("ignore: []", "ignore:\n- scope/**");
        std::fs::write(&manifest_path, external).unwrap();

        engine
            .process_external_changes(vec![manifest_path])
            .unwrap();

        assert!(
            !engine
                .search(&SearchInput {
                    query: "needle-scoped".into(),
                    ..Default::default()
                })
                .unwrap()
                .iter()
                .any(|result| result.relative_path == "scope/note.md")
        );
    }

    #[test]
    fn a_new_ignore_list_reindexes_the_workspace_as_this_engine_s_own_change() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine
            .create_object(CreateObjectInput {
                object_type: "note".into(),
                title: "Draft".into(),
                body: "needle-draft".into(),
                relative_path: Some("drafts/Idea.md".into()),
                properties: BTreeMap::new(),
            })
            .unwrap();
        let found = || {
            engine
                .search(&SearchInput {
                    query: "needle-draft".into(),
                    ..Default::default()
                })
                .unwrap()
                .len()
        };
        assert_eq!(found(), 1);

        for (patterns, hits) in [(vec!["drafts/".to_owned()], 0), (Vec::new(), 1)] {
            let before = engine.change_counts();
            let mut events = engine.subscribe();
            engine
                .manifest_update(ManifestUpdateInput {
                    ignore: Some(patterns.clone()),
                    ..Default::default()
                })
                .unwrap();

            assert_eq!(found(), hits, "after saving {patterns:?}");
            let after = engine.change_counts();
            assert_eq!(after.outside, before.outside, "after saving {patterns:?}");
            assert!(after.own > before.own, "after saving {patterns:?}");
            let received = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
            assert!(
                received
                    .iter()
                    .any(|event| event.event_type == "search:index-updated")
            );
            assert!(
                received
                    .iter()
                    .all(|event| event.source == EventSource::Application),
                "{received:?}"
            );
            // A walk after the save finds nothing left to index.
            engine.reconcile().unwrap();
            assert_eq!(engine.change_counts(), after);
        }
    }

    /// Earlier versions wrote a `name` key. Such a workspace opens, and the
    /// next manifest write leaves the key out.
    #[test]
    fn a_manifest_with_a_name_key_opens_and_the_next_write_drops_it() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        std::fs::create_dir(workspace.path().join(".noura")).unwrap();
        let manifest_path = workspace.path().join(WORKSPACE_MANIFEST_PATH);
        std::fs::write(
            &manifest_path,
            "id: workspace_01j00000000000000000000000\nformat_version: 1\nname: Old name\ncreated: 2026-08-27T12:00:00Z\nupdated: 2026-08-27T12:00:00Z\nenabled_plugins: [notes]\nignore: []\n",
        )
        .unwrap();

        let engine =
            WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();
        assert_eq!(engine.manifest().id, "workspace_01j00000000000000000000000");
        assert_eq!(
            std::fs::read_to_string(&manifest_path)
                .unwrap()
                .lines()
                .nth(2),
            Some("name: Old name"),
            "opening rewrote the manifest"
        );
        engine
            .manifest_update(ManifestUpdateInput {
                ignore: Some(vec!["drafts/".into()]),
                ..Default::default()
            })
            .unwrap();

        let written = std::fs::read_to_string(&manifest_path).unwrap();
        assert!(!written.contains("name"), "{written}");
        assert_eq!(engine.read_manifest().unwrap().enabled_plugins, ["notes"]);
    }

    #[test]
    fn parsing_normalizes_duplicate_and_unsorted_enabled_plugins() {
        let manifest = "id: workspace_01j00000000000000000000000\nformat_version: 1\ncreated: 2026-08-27T12:00:00Z\nupdated: 2026-08-27T12:00:00Z\nenabled_plugins: [calendar, notes, calendar, tasks]\nignore: []\n";
        let parsed = parse_workspace_manifest(manifest.as_bytes(), "manifest_parse").unwrap();
        assert_eq!(
            parsed.enabled_plugins,
            vec![
                "calendar".to_owned(),
                "notes".to_owned(),
                "tasks".to_owned()
            ]
        );
    }

    #[test]
    fn parsing_expands_legacy_ai_plugin_to_chat_and_orbs() {
        let manifest = "id: workspace_01j00000000000000000000000\nformat_version: 1\ncreated: 2026-08-27T12:00:00Z\nupdated: 2026-08-27T12:00:00Z\nenabled_plugins: [tasks, ai, chat]\nignore: []\n";
        let parsed = parse_workspace_manifest(manifest.as_bytes(), "manifest_parse").unwrap();
        assert_eq!(
            parsed.enabled_plugins,
            vec!["chat".to_owned(), "orbs".to_owned(), "tasks".to_owned()]
        );

        let only_ai = "id: workspace_01j00000000000000000000000\nformat_version: 1\ncreated: 2026-08-27T12:00:00Z\nupdated: 2026-08-27T12:00:00Z\nenabled_plugins: [ai]\nignore: []\n";
        let parsed_only_ai =
            parse_workspace_manifest(only_ai.as_bytes(), "manifest_parse").unwrap();
        assert_eq!(
            parsed_only_ai.enabled_plugins,
            vec!["chat".to_owned(), "orbs".to_owned()]
        );
    }
}
