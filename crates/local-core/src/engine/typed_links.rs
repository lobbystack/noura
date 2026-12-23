//! Links in properties that expect one type of object, as a task's
//! `project` expects a project. Such a link leads to the first file that
//! matches and holds an object of that type, so an event that shares the
//! project's title never takes it over (`docs/workspace-format/v1.md`,
//! Links).
//!
//! The types come from the schemas plugins register. The engine keeps the
//! last ones it saw in the app data, so links follow a file that moved
//! before the plugins start, or while the plugin that owns them is off.
//! Deleting that file loses nothing: the plugins register again.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use workspace_format::{ObjectTypeRegistry, ReferenceTypes, links::LinkTargets};

use super::links::LinkPlace;
use super::*;

/// The file in the app data that keeps the types.
const FILE: &str = "reference-types.json";

pub(super) struct TypedLinks {
    file: PathBuf,
    types: Mutex<ReferenceTypes>,
}

impl TypedLinks {
    /// The types kept in `folder`, or none when it holds none that read.
    pub(super) fn open(folder: &Path) -> Self {
        let file = folder.join(FILE);
        let types = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            file,
            types: Mutex::new(types),
        }
    }

    fn get(&self) -> ReferenceTypes {
        self.types
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    fn remember(&self, schemas: &ObjectTypeRegistry) {
        let mut types = self.types.lock().unwrap_or_else(|error| error.into_inner());
        let mut next = types.clone();
        next.retain(|object_type, _| !schemas.contains(object_type));
        next.extend(schemas.reference_types());
        if next == *types {
            return;
        }
        *types = next;
        let written = serde_json::to_vec(&*types)
            .map_err(std::io::Error::from)
            .and_then(|bytes| std::fs::write(&self.file, bytes));
        if let Err(error) = written {
            tracing::warn!(%error, "the types links lead to weren't kept for the next start");
        }
    }
}

/// The reference types with the files each expected type's objects are in,
/// by canonical path.
#[derive(Default)]
pub(super) struct TypedTargets {
    types: ReferenceTypes,
    files: BTreeMap<String, HashSet<String>>,
}

impl TypedTargets {
    /// Whether an object of the type `source_type` holds properties that
    /// expect a type.
    pub(super) fn has(&self, source_type: Option<&str>) -> bool {
        source_type.is_some_and(|source_type| self.types.contains_key(source_type))
    }

    /// The files the link at `place`, in an object of the type
    /// `source_type`, may lead to, or `None` when it may lead to any.
    fn expected(&self, source_type: Option<&str>, place: &LinkPlace) -> Option<&HashSet<String>> {
        let LinkPlace::Property(property) = place else {
            return None;
        };
        self.files.get(self.types.get(source_type?)?.get(property)?)
    }

    /// The properties of an object of the type `source_type` that expect a
    /// type.
    pub(super) fn expecting(&self, source_type: Option<&str>) -> Vec<String> {
        source_type
            .and_then(|source_type| self.types.get(source_type))
            .map(|properties| properties.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Whether the property `property` of an object of the type
    /// `source_type` expects a type.
    pub(super) fn expects(&self, source_type: Option<&str>, property: &str) -> bool {
        self.expected(source_type, &LinkPlace::Property(property.to_owned()))
            .is_some()
    }

    /// The file among `targets` that the link `target`, at `place` in the
    /// file at `source`, leads to.
    pub(super) fn resolve(
        &self,
        targets: &LinkTargets,
        source: &str,
        source_type: Option<&str>,
        place: &LinkPlace,
        target: &str,
    ) -> Option<String> {
        match self.expected(source_type, place) {
            Some(files) => targets.resolve_among(source, target, |path| files.contains(path)),
            None => targets.resolve(source, target),
        }
    }

    /// The same types, with each file where `place_of` says it is.
    pub(super) fn moved(&self, place_of: impl Fn(&str) -> String) -> Self {
        Self {
            types: self.types.clone(),
            files: self
                .files
                .iter()
                .map(|(object_type, files)| {
                    let files = files.iter().map(|path| place_of(path)).collect();
                    (object_type.clone(), files)
                })
                .collect(),
        }
    }
}

impl WorkspaceEngine {
    /// Take the types links in properties lead to from `schemas`, the
    /// schemas plugins registered. Types whose plugin is off keep what they
    /// declared last.
    pub fn remember_reference_types(&self, schemas: &ObjectTypeRegistry) {
        self.typed_links.remember(schemas);
    }

    pub(super) fn typed_targets(&self, index: &IndexStore) -> Result<TypedTargets> {
        let types = self.typed_links.get();
        let mut files: BTreeMap<String, HashSet<String>> = BTreeMap::new();
        for wanted in types.values().flat_map(BTreeMap::values) {
            if !files.contains_key(wanted) {
                let paths = index
                    .paths_of_type(wanted)?
                    .iter()
                    .map(|path| self.canonical_link_path(path))
                    .collect();
                files.insert(wanted.clone(), paths);
            }
        }
        Ok(TypedTargets { types, files })
    }

    /// The file that `link`, in a property that expects an object of the
    /// type `object_type`, leads to: as
    /// [`resolve_link`](Self::resolve_link) finds it, among that type's
    /// files alone.
    pub fn resolve_typed_link(
        &self,
        source: Option<&str>,
        link: &str,
        object_type: &str,
    ) -> Result<Option<String>> {
        let target = workspace_format::links::property_link(link).unwrap_or(link);
        let target = self.canonical_link_target(target);
        let source = self.canonical_link_path(source.unwrap_or(""));
        let targets = self.link_targets()?;
        let files: HashSet<String> = self
            .index
            .lock()
            .map_err(|_| lock_error("links_read"))?
            .paths_of_type(object_type)?
            .iter()
            .map(|path| self.canonical_link_path(path))
            .collect();
        Ok(targets
            .resolve_among(&source, &target, |path| files.contains(path))
            .map(|found| self.local_link_path(&found)))
    }
}
