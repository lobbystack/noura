//! What checking a box in a plugin's page changed, so Noura can put it
//! back. While a plugin answers the check, its object store notes here how
//! each object it updates was before and after. Undoing writes the old
//! values of only what the check changed, over the object as it is then, so
//! a change someone made meanwhile stays, and one to the same value keeps
//! the undo from writing at all.

use std::{
    sync::Mutex,
    thread::{self, ThreadId},
};

use local_core::{CoreError, ObjectPatch, WorkspaceEngine};
use workspace_format::{ObjectTypeRegistry, WorkspaceObject};

/// An object one update wrote, as it was before and after.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Written {
    pub(crate) before: WorkspaceObject,
    pub(crate) after: WorkspaceObject,
}

// JSON values compare equal to themselves: JSON has no NaN.
impl Eq for Written {}

/// Why a check couldn't be undone.
#[derive(Debug)]
pub(crate) enum NotUndone {
    /// What the check wrote changed again since, or its file went away.
    Changed,
    /// The write failed, with this error code.
    Failed(String),
}

impl NotUndone {
    fn of(error: CoreError) -> Self {
        match error.code.as_str() {
            "revision_conflict" | "object_not_found" => Self::Changed,
            _ => Self::Failed(error.code),
        }
    }
}

/// What one running plugin writes while it answers a check.
#[derive(Default)]
pub(crate) struct Ticks(Mutex<Option<(ThreadId, Vec<Written>)>>);

impl Ticks {
    fn noted(&self) -> std::sync::MutexGuard<'_, Option<(ThreadId, Vec<Written>)>> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Note what the plugin writes on this thread from now on.
    pub(crate) fn listen(&self) {
        *self.noted() = Some((thread::current().id(), Vec::new()));
    }

    /// Whether a write on this thread answers a check. Another plugin's
    /// call into this one, on its own thread, doesn't.
    pub(crate) fn listening(&self) -> bool {
        self.noted()
            .as_ref()
            .is_some_and(|(thread, _)| *thread == thread::current().id())
    }

    pub(crate) fn note(&self, written: Written) {
        if let Some((thread, list)) = self.noted().as_mut()
            && *thread == thread::current().id()
        {
            list.push(written);
        }
    }

    /// What was written since [`Self::listen`], oldest first.
    pub(crate) fn take(&self) -> Vec<Written> {
        self.noted()
            .take()
            .map(|(_, written)| written)
            .unwrap_or_default()
    }
}

impl Written {
    /// Put back what the update changed: each property and the body, when
    /// it still holds what the update wrote.
    pub(crate) fn undo(
        &self,
        engine: &WorkspaceEngine,
        schemas: &ObjectTypeRegistry,
    ) -> Result<(), NotUndone> {
        let now = engine.read_object(&self.after.id).map_err(NotUndone::of)?;
        let Some(patch) = self.patch(&now) else {
            return Err(NotUndone::Changed);
        };
        engine
            .update_object_checked(&self.after.id, patch, schemas)
            .map(drop)
            .map_err(NotUndone::of)
    }

    /// The change that puts `now` back, or none when it no longer holds
    /// what the update wrote.
    fn patch(&self, now: &WorkspaceObject) -> Option<ObjectPatch> {
        let (before, after) = (&self.before, &self.after);
        let mut patch = ObjectPatch {
            title: None,
            body: None,
            properties: Default::default(),
            remove_properties: Vec::new(),
            expected_revision: now.revision.clone(),
        };
        let added = after
            .properties
            .keys()
            .filter(|key| !before.properties.contains_key(*key));
        for key in before.properties.keys().chain(added) {
            let (old, new) = (before.properties.get(key), after.properties.get(key));
            if old == new {
                continue;
            }
            if now.properties.get(key) != new {
                return None;
            }
            match old {
                Some(old) => {
                    patch.properties.insert(key.clone(), old.clone());
                }
                None => patch.remove_properties.push(key.clone()),
            }
        }
        if before.body != after.body {
            if now.body != after.body {
                return None;
            }
            patch.body = Some(before.body.clone());
        }
        Some(patch)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn task(status: &str, priority: Option<&str>, body: &str) -> WorkspaceObject {
        let mut properties = std::collections::BTreeMap::new();
        properties.insert("status".to_owned(), json!(status));
        if let Some(priority) = priority {
            properties.insert("priority".to_owned(), json!(priority));
        }
        WorkspaceObject {
            id: "task_a".to_owned(),
            object_type: "task".to_owned(),
            title: "Pay rent".to_owned(),
            body: body.to_owned(),
            relative_path: "tasks/Pay rent.md".to_owned(),
            revision: format!("{status}{priority:?}{body}"),
            created: None,
            updated: None,
            properties,
        }
    }

    #[test]
    fn only_what_the_check_changed_goes_back() {
        let written = Written {
            before: task("in-progress", None, "Notes."),
            after: task("done", None, "Notes."),
        };
        // Someone set a priority and wrote notes meanwhile: both stay.
        let now = task("done", Some("high"), "More notes.");
        let patch = written.patch(&now).unwrap();
        assert_eq!(patch.expected_revision, now.revision);
        assert_eq!(patch.body, None);
        assert!(patch.remove_properties.is_empty());
        assert_eq!(
            patch.properties.into_iter().collect::<Vec<_>>(),
            [("status".to_owned(), json!("in-progress"))]
        );

        // Someone reopened it since, so there's nothing to put back.
        assert!(written.patch(&task("todo", None, "Notes.")).is_none());
    }

    #[test]
    fn a_property_the_check_added_goes_away_and_a_body_it_changed_comes_back() {
        let written = Written {
            before: task("todo", None, "- [ ] Dig"),
            after: task("todo", Some("low"), "- [x] Dig"),
        };
        let patch = written.patch(&written.after).unwrap();
        assert_eq!(patch.remove_properties, ["priority"]);
        assert_eq!(patch.body.as_deref(), Some("- [ ] Dig"));
        assert!(
            written
                .patch(&task("todo", Some("low"), "- [x] Dig deeper"))
                .is_none()
        );
    }

    #[test]
    fn only_writes_on_the_answering_thread_count() {
        let ticks = Ticks::default();
        let written = Written {
            before: task("todo", None, ""),
            after: task("done", None, ""),
        };
        ticks.note(written.clone());
        assert!(!ticks.listening());
        ticks.listen();
        thread::scope(|scope| {
            scope.spawn(|| {
                assert!(!ticks.listening());
                ticks.note(written.clone());
            });
        });
        ticks.note(written.clone());
        assert_eq!(ticks.take(), [written]);
        assert!(!ticks.listening());
    }
}
