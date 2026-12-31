//! What a plugin wrote when it answered something you did, so Noura can put
//! it back. While a plugin answers, the object stores note here how each
//! object was before and after an update, and which ones are new. Undoing
//! writes the old values of only what the answer changed, over the object as
//! it is then, so a change someone made meanwhile stays, and one to the same
//! value keeps the undo from writing at all. A new object goes to the trash,
//! unless someone changed it since. All of it goes back or none of it.

use std::{
    collections::HashMap,
    sync::Mutex,
    thread::{self, ThreadId},
};

use local_core::{CoreError, ObjectPatch, WorkspaceEngine};
use workspace_format::{ObjectTypeRegistry, WorkspaceObject};

/// An object one call wrote, as it was before and after.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Written {
    /// None for a new object.
    pub(crate) before: Option<WorkspaceObject>,
    pub(crate) after: WorkspaceObject,
    /// The folder the new object's file made for itself.
    pub(crate) folder: Option<String>,
}

// JSON values compare equal to themselves: JSON has no NaN.
impl Eq for Written {}

/// Why what a plugin wrote couldn't be undone.
#[derive(Debug)]
pub(crate) enum NotUndone {
    /// What the plugin wrote changed again since, or its file went away.
    Changed,
    /// The write failed, with this error code.
    Failed(String),
}

impl NotUndone {
    fn of(error: CoreError) -> Self {
        match error.code.as_str() {
            "revision_conflict" | "object_not_found" | "file_not_found" => Self::Changed,
            _ => Self::Failed(error.code),
        }
    }
}

/// What plugins write while they answer something you did, by the thread
/// that answers. A plugin's calls into another one, as the board's into
/// Tasks, run on its own thread, so what those write counts too.
#[derive(Default)]
pub(crate) struct Ticks(Mutex<HashMap<ThreadId, Vec<Written>>>);

impl Ticks {
    fn noted(&self) -> std::sync::MutexGuard<'_, HashMap<ThreadId, Vec<Written>>> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Note what plugins write on this thread from now on.
    pub(crate) fn listen(&self) {
        self.noted().insert(thread::current().id(), Vec::new());
    }

    /// Whether a write on this thread answers something you did.
    pub(crate) fn listening(&self) -> bool {
        self.noted().contains_key(&thread::current().id())
    }

    pub(crate) fn note(&self, written: Written) {
        if let Some(list) = self.noted().get_mut(&thread::current().id()) {
            list.push(written);
        }
    }

    /// What this thread wrote since [`Self::listen`], oldest first.
    pub(crate) fn take(&self) -> Vec<Written> {
        self.noted()
            .remove(&thread::current().id())
            .unwrap_or_default()
    }
}

/// Each object `written` holds once, as it was before the first write and
/// after the last, in the order of the first.
pub(crate) fn joined(written: &[Written]) -> Vec<Written> {
    let mut joined: Vec<Written> = Vec::new();
    for next in written {
        match joined
            .iter_mut()
            .find(|held| held.after.id == next.after.id)
        {
            Some(held) => held.after = next.after.clone(),
            None => joined.push(next.clone()),
        }
    }
    joined
}

/// Whether [`undo`] would put anything back. It leaves names as they are.
pub(crate) fn can_undo(written: &[Written]) -> bool {
    joined(written).iter().any(|written| {
        written.before.as_ref().is_none_or(|before| {
            before.properties != written.after.properties || before.body != written.after.body
        })
    })
}

/// What puts one object back.
enum Step {
    /// Change the object with this ID.
    Patch(String, ObjectPatch),
    /// Trash the new file at this path, whose bytes have this revision, and
    /// the folder it made.
    Trash(String, String, Option<String>),
}

/// Put back what `written` changed, and return the paths of the files it
/// made, which go to the trash. Nothing changes unless all of it can go
/// back. The old objects come first, so when Noura stops in between, dates
/// show twice and none are lost.
pub(crate) fn undo(
    written: &[Written],
    engine: &WorkspaceEngine,
    schemas: &ObjectTypeRegistry,
) -> Result<Vec<String>, NotUndone> {
    let mut steps = joined(written)
        .into_iter()
        .map(|written| written.step(engine))
        .collect::<Result<Vec<Step>, NotUndone>>()?;
    steps.sort_by_key(|step| matches!(step, Step::Trash(..)));
    let mut trashed = Vec::new();
    for step in steps {
        match step {
            Step::Patch(id, patch) => {
                engine
                    .update_object_checked(&id, patch, schemas)
                    .map_err(NotUndone::of)?;
            }
            Step::Trash(path, revision, folder) => {
                engine
                    .trash_file_if_unchanged(&path, &revision)
                    .map_err(NotUndone::of)?;
                if let Some(folder) = folder {
                    // One that holds something by now stays.
                    let _ = engine.remove_empty_folder(&folder);
                }
                trashed.push(path);
            }
        }
    }
    Ok(trashed)
}

impl Written {
    /// What puts the object back, as its file is now.
    fn step(self, engine: &WorkspaceEngine) -> Result<Step, NotUndone> {
        let now = engine.read_object(&self.after.id).map_err(NotUndone::of)?;
        let Some(before) = &self.before else {
            let same = now.revision == self.after.revision
                && now.relative_path == self.after.relative_path;
            return if same {
                Ok(Step::Trash(now.relative_path, now.revision, self.folder))
            } else {
                Err(NotUndone::Changed)
            };
        };
        self.patch(before, &now)
            .map(|patch| Step::Patch(now.id.clone(), patch))
            .ok_or(NotUndone::Changed)
    }

    /// The change that puts `now` back, or none when it no longer holds
    /// what the update wrote.
    fn patch(&self, before: &WorkspaceObject, now: &WorkspaceObject) -> Option<ObjectPatch> {
        let after = &self.after;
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

    fn changed(before: WorkspaceObject, after: WorkspaceObject) -> Written {
        Written {
            before: Some(before),
            after,
            folder: None,
        }
    }

    #[test]
    fn only_what_the_check_changed_goes_back() {
        let written = changed(
            task("in-progress", None, "Notes."),
            task("done", None, "Notes."),
        );
        // Someone set a priority and wrote notes meanwhile: both stay.
        let now = task("done", Some("high"), "More notes.");
        let patch = written
            .patch(written.before.as_ref().unwrap(), &now)
            .unwrap();
        assert_eq!(patch.expected_revision, now.revision);
        assert_eq!(patch.body, None);
        assert!(patch.remove_properties.is_empty());
        assert_eq!(
            patch.properties.into_iter().collect::<Vec<_>>(),
            [("status".to_owned(), json!("in-progress"))]
        );

        // Someone reopened it since, so there's nothing to put back.
        assert!(
            written
                .patch(
                    written.before.as_ref().unwrap(),
                    &task("todo", None, "Notes.")
                )
                .is_none()
        );
    }

    #[test]
    fn a_property_the_check_added_goes_away_and_a_body_it_changed_comes_back() {
        let written = changed(
            task("todo", None, "- [ ] Dig"),
            task("todo", Some("low"), "- [x] Dig"),
        );
        let patch = written
            .patch(written.before.as_ref().unwrap(), &written.after)
            .unwrap();
        assert_eq!(patch.remove_properties, ["priority"]);
        assert_eq!(patch.body.as_deref(), Some("- [ ] Dig"));
        assert!(
            written
                .patch(
                    written.before.as_ref().unwrap(),
                    &task("todo", Some("low"), "- [x] Dig deeper")
                )
                .is_none()
        );
    }

    #[test]
    fn only_writes_on_the_answering_thread_count() {
        let ticks = Ticks::default();
        let written = changed(task("todo", None, ""), task("done", None, ""));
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

    const OLD: &str = "Events/Planning.md";
    const NEW: &str = "Events/2027-01-05/Planning.md";

    /// A workspace where a series ended, twice over, and a second one took
    /// over in a folder of its own, and what was written for it.
    fn split() -> (tempfile::TempDir, WorkspaceEngine, Vec<Written>) {
        let folder = tempfile::tempdir().unwrap();
        let app_data = folder.path().join(".app-data");
        let engine = WorkspaceEngine::create_with_app_data(folder.path(), &app_data).unwrap();
        let schemas = ObjectTypeRegistry::new();
        let create = |path: &str, repeat: &str| {
            let input = local_core::CreateObjectInput {
                object_type: "event".into(),
                title: String::new(),
                body: "Notes.\n".into(),
                relative_path: Some(path.into()),
                properties: [("repeat".to_owned(), json!(repeat))].into(),
            };
            engine.create_object_checked(input, &schemas).unwrap().value
        };
        let first = create(OLD, "FREQ=WEEKLY");
        let second = Written {
            before: None,
            after: create(NEW, "FREQ=DAILY"),
            folder: Some("Events/2027-01-05".into()),
        };
        let mut written = vec![second];
        let mut before = first;
        for count in [3, 2] {
            let patch = ObjectPatch {
                title: None,
                body: None,
                properties: [(
                    "repeat".to_owned(),
                    json!(format!("FREQ=WEEKLY;COUNT={count}")),
                )]
                .into(),
                remove_properties: Vec::new(),
                expected_revision: before.revision.clone(),
            };
            let updated = engine.update_object_checked(&before.id, patch, &schemas);
            let after = updated.unwrap().value;
            written.push(changed(before, after.clone()));
            before = after;
        }
        (folder, engine, written)
    }

    #[test]
    fn an_answer_that_made_a_file_goes_back_whole() {
        let (folder, engine, written) = split();
        let trashed = undo(&written, &engine, &ObjectTypeRegistry::new()).unwrap();
        assert_eq!(trashed, [NEW]);
        let old = std::fs::read_to_string(folder.path().join(OLD)).unwrap();
        assert!(old.contains("repeat: FREQ=WEEKLY\n"), "{old}");
        // The folder the file made goes with it.
        assert!(!folder.path().join("Events/2027-01-05").exists());
        // It can't go back twice.
        let again = undo(&written, &engine, &ObjectTypeRegistry::new());
        assert!(matches!(again, Err(NotUndone::Changed)), "{again:?}");
    }

    #[test]
    fn a_new_file_someone_changed_keeps_both_as_they_are() {
        let edits: [fn(&std::path::Path); 3] = [
            |root| {
                let text = std::fs::read_to_string(root.join(NEW)).unwrap();
                std::fs::write(root.join(NEW), text + "Ada comes too.\n").unwrap();
            },
            |root| std::fs::rename(root.join(NEW), root.join("Events/Ours.md")).unwrap(),
            |root| std::fs::remove_file(root.join(NEW)).unwrap(),
        ];
        for edit in edits {
            let (folder, engine, written) = split();
            edit(folder.path());
            engine.reconcile().unwrap();
            let old = std::fs::read(folder.path().join(OLD)).unwrap();
            let undone = undo(&written, &engine, &ObjectTypeRegistry::new());
            assert!(matches!(undone, Err(NotUndone::Changed)), "{undone:?}");
            assert_eq!(std::fs::read(folder.path().join(OLD)).unwrap(), old);
        }
    }

    #[test]
    fn an_old_file_someone_changed_keeps_the_new_one() {
        let (folder, engine, written) = split();
        let text = std::fs::read_to_string(folder.path().join(OLD)).unwrap();
        let theirs = text.replace("COUNT=2", "COUNT=9");
        std::fs::write(folder.path().join(OLD), &theirs).unwrap();
        let undone = undo(&written, &engine, &ObjectTypeRegistry::new());
        assert!(matches!(undone, Err(NotUndone::Changed)), "{undone:?}");
        assert!(folder.path().join(NEW).exists());
        assert_eq!(
            std::fs::read_to_string(folder.path().join(OLD)).unwrap(),
            theirs
        );
    }

    #[test]
    fn a_folder_that_holds_something_else_by_now_stays() {
        let (folder, engine, written) = split();
        let other = folder.path().join("Events/2027-01-05/Agenda.md");
        std::fs::write(&other, "Ours.\n").unwrap();
        undo(&written, &engine, &ObjectTypeRegistry::new()).unwrap();
        assert!(other.exists());
        assert!(!folder.path().join(NEW).exists());
    }
}
