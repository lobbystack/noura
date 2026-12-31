//! Seam 3: the Calendar plugin's manifest in the real host. Calendar reads
//! the workspace, registers its calendar and event types, and
//! adds a page and an Inbox section. Code running under its capabilities
//! writes only objects of its own types. A file that fails to read is read again on the next draw, and
//! a file read before the index saw an edit is read again once the
//! listing's revision differs from the bytes read. The app-core suite
//! runs the plugin against real files.

use crate::support;
use std::sync::{Arc, Mutex};

use plugin_host::{
    Capability, ClockReading, DeviceClock, Entry, EntryChange, EntryKind, Event, Field, FileRead,
    Listed, NodeKind, ObjectRead, ObjectRecord, ObjectTypes, RunningPlugin, ServiceError, Services,
    Target, Value, WorkspacePath, WorkspaceReads, read_manifest,
};
use support::plugins::{self, FakeObjects};
use workspace_format::PropertySchema;

/// The Calendar plugin's manifest, as its crate ships it.
const MANIFEST: &str = include_str!("../../../plugins/calendar/plugin.toml");

/// The Calendar plugin's fixture of the types it registers.
const FIXTURE: &str = include_str!("../../../plugins/calendar/fixtures/calendar-types-v1.json");

#[test]
fn calendar_declares_workspace_reads_its_types_a_view_and_an_inbox_section() {
    let Some(calendar) = plugins::built("calendar_plugin") else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    plugins::write_folder(folder.path(), MANIFEST, "calendar_plugin.wasm", &calendar);

    let manifest = read_manifest(folder.path()).unwrap();

    assert_eq!(manifest.id, "calendar");
    let names: Vec<&str> = manifest.capabilities.iter().map(Capability::name).collect();
    assert_eq!(
        names,
        [
            "workspace-read",
            "object-types",
            "views",
            "inbox-sections",
            "settings",
            "reminders",
            "commands",
        ]
    );
}

#[test]
fn the_plugin_registers_the_fixtures_schemas() {
    let Some(component) = plugins::built("calendar_plugin") else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    plugins::write_folder(folder.path(), MANIFEST, "calendar_plugin.wasm", &component);
    let library = tempfile::tempdir().unwrap();
    let host = plugins::host(library.path());
    host.install(&host.inspect(folder.path()).unwrap()).unwrap();
    let loaded = host.load("calendar").unwrap();
    let types = ObjectTypes::new();
    let running = host.start(
        &loaded,
        &loaded.manifest().capabilities,
        Services {
            types: types.clone(),
            ..Services::default()
        },
    );

    let registered = running.register_object_types().unwrap();

    let names = ["calendar", "event"];
    assert_eq!(
        registered,
        names.map(|name| (name.to_owned(), Ok(()))).to_vec()
    );
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    for name in names {
        assert_eq!(types.owner(name).as_deref(), Some("calendar"));
        let expected: PropertySchema =
            serde_json::from_value(fixture["schemas"][name].clone()).unwrap();
        assert_eq!(types.schemas().schema(name), Some(&expected), "{name}");
    }
}

#[test]
fn code_running_under_the_calendar_capabilities_is_denied_a_write_of_another_type() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    // The probe's code under the Calendar manifest: the same ID and the
    // same capabilities, approved in full.
    let folder = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    plugins::write_folder(folder.path(), MANIFEST, "calendar_plugin.wasm", &probe);
    let host = plugins::host(library.path());
    host.install(&host.inspect(folder.path()).unwrap()).unwrap();
    let loaded = host.load("calendar").unwrap();
    let plugin = host.start(
        &loaded,
        &loaded.manifest().capabilities,
        Services::default(),
    );

    let nodes = plugin.render("create-object:note:Plan").unwrap();

    assert_eq!(
        plugins::texts(&nodes),
        ["error capability-not-declared object-types"]
    );
}

/// 11:00 on Wednesday 21 October 2026 in Toronto.
struct FixedClock;

impl DeviceClock for FixedClock {
    fn now(&self) -> ClockReading {
        ClockReading {
            instant: "2026-10-21T15:00:00Z".into(),
            time_zone: "America/Toronto".into(),
        }
    }
}

/// A workspace holding one note, `Plan.md`, whose listing, bytes and
/// readability a test changes as it goes.
struct ChangingWorkspace {
    /// The revision the index lists for the file.
    listed: Mutex<String>,
    /// The object the file holds now.
    object: Mutex<ObjectRead>,
    /// Whether a read fails, as for a file that lives only in the cloud.
    unreadable: Mutex<bool>,
    reads: Mutex<usize>,
}

impl ChangingWorkspace {
    fn new(revision: &str, date: &str) -> Self {
        Self {
            listed: Mutex::new(revision.to_owned()),
            object: Mutex::new(plan(revision, date)),
            unreadable: Mutex::new(false),
            reads: Mutex::new(0),
        }
    }

    fn reads(&self) -> usize {
        *self.reads.lock().unwrap()
    }
}

/// The note `Plan.md` at `revision`, dated `date`.
fn plan(revision: &str, date: &str) -> ObjectRead {
    ObjectRead {
        id: "note_01jbcdefghjkmnpqrstvwxyz0a".into(),
        object_type: "note".into(),
        title: "Plan".into(),
        path: WorkspacePath::new("Plan.md").unwrap(),
        body: String::new(),
        properties: format!("{{\"date\":\"{date}\"}}"),
        revision: revision.into(),
    }
}

impl WorkspaceReads for ChangingWorkspace {
    fn list_entries(&self) -> Result<Vec<Listed>, ServiceError> {
        Ok(vec![Listed::Entry(Entry {
            path: WorkspacePath::new("Plan.md").unwrap(),
            kind: EntryKind::File,
            object_id: Some("note_01jbcdefghjkmnpqrstvwxyz0a".into()),
            object_type: Some("note".into()),
            revision: Some(self.listed.lock().unwrap().clone()),
        })])
    }

    fn read_file(&self, path: &WorkspacePath) -> Result<FileRead, ServiceError> {
        Err(ServiceError::NotFound(path.to_string()))
    }

    fn read_object(&self, id: &str) -> Result<ObjectRead, ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn read_object_at(&self, _path: &WorkspacePath) -> Result<ObjectRead, ServiceError> {
        *self.reads.lock().unwrap() += 1;
        if *self.unreadable.lock().unwrap() {
            return Err(ServiceError::Failed(
                "The file isn't downloaded from the cloud.".into(),
            ));
        }
        Ok(self.object.lock().unwrap().clone())
    }
}

/// The Calendar plugin as it ships, reading `workspace` on the fixed
/// clock, and the folders it lives in.
fn calendar(
    workspace: Arc<ChangingWorkspace>,
) -> Option<(Arc<RunningPlugin>, [tempfile::TempDir; 2])> {
    calendar_with(Services {
        workspace: Some(workspace),
        ..Services::default()
    })
}

/// The Calendar plugin as it ships, on the fixed clock, with `services`.
fn calendar_with(services: Services) -> Option<(Arc<RunningPlugin>, [tempfile::TempDir; 2])> {
    let calendar = plugins::built("calendar_plugin")?;
    let folder = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    plugins::write_folder(folder.path(), MANIFEST, "calendar_plugin.wasm", &calendar);
    let host = plugins::host(library.path());
    host.install(&host.inspect(folder.path()).unwrap()).unwrap();
    let loaded = host.load("calendar").unwrap();
    let plugin = host.start(
        &loaded,
        &loaded.manifest().capabilities,
        Services {
            clock: Some(Arc::new(FixedClock)),
            ..services
        },
    );
    Some((plugin, [folder, library]))
}

/// The starts of the entries the Calendar page draws now.
fn starts(plugin: &RunningPlugin) -> Vec<String> {
    plugin
        .render("calendar")
        .unwrap()
        .into_iter()
        .filter_map(|node| match node.kind {
            NodeKind::Entry(entry) => Some(entry.start),
            _ => None,
        })
        .collect()
}

#[test]
fn a_file_that_failed_to_read_shows_its_date_once_it_reads_with_the_same_bytes() {
    let workspace = Arc::new(ChangingWorkspace::new("rev-1", "2026-10-21"));
    *workspace.unreadable.lock().unwrap() = true;
    let Some((plugin, _folders)) = calendar(workspace.clone()) else {
        return;
    };

    assert!(starts(&plugin).is_empty());
    assert_eq!(workspace.reads(), 1);

    // The file downloads again with the same bytes, so the index's
    // revision never changes.
    *workspace.unreadable.lock().unwrap() = false;
    assert_eq!(starts(&plugin), ["2026-10-21"]);
    assert_eq!(workspace.reads(), 2);

    // A read that succeeded isn't repeated while the revision holds.
    assert_eq!(starts(&plugin), ["2026-10-21"]);
    assert_eq!(workspace.reads(), 2);
}

#[test]
fn a_file_that_fails_to_read_after_an_edit_keeps_its_last_date_until_it_reads() {
    let workspace = Arc::new(ChangingWorkspace::new("rev-1", "2026-10-21"));
    let Some((plugin, _folders)) = calendar(workspace.clone()) else {
        return;
    };
    assert_eq!(starts(&plugin), ["2026-10-21"]);

    // The file changes and then leaves the device before Calendar reads it.
    *workspace.object.lock().unwrap() = plan("rev-2", "2026-10-22");
    *workspace.listed.lock().unwrap() = "rev-2".into();
    *workspace.unreadable.lock().unwrap() = true;
    assert_eq!(starts(&plugin), ["2026-10-21"]);

    *workspace.unreadable.lock().unwrap() = false;
    assert_eq!(starts(&plugin), ["2026-10-22"]);
}

#[test]
fn a_file_read_before_the_index_saw_an_edit_reads_again_when_the_edit_is_undone() {
    // The index still lists the first revision, but the file already
    // holds an edit that moved the date.
    let workspace = Arc::new(ChangingWorkspace::new("rev-1", "2026-10-21"));
    *workspace.object.lock().unwrap() = plan("rev-2", "2026-10-22");
    let Some((plugin, _folders)) = calendar(workspace.clone()) else {
        return;
    };
    assert_eq!(starts(&plugin), ["2026-10-22"]);

    // The edit is undone before the index looks, so the listing never
    // changes.
    *workspace.object.lock().unwrap() = plan("rev-1", "2026-10-21");
    assert_eq!(starts(&plugin), ["2026-10-21"]);
    assert_eq!(workspace.reads(), 2);
    assert_eq!(starts(&plugin), ["2026-10-21"]);
    assert_eq!(workspace.reads(), 2);
}

const DINNER: &str = "event_01jbcdefghjkmnpqrstvwxyz1a";

/// A workspace whose files are the objects in the service it holds.
struct Objects(Arc<FakeObjects>);

impl WorkspaceReads for Objects {
    fn list_entries(&self) -> Result<Vec<Listed>, ServiceError> {
        let objects = self.0.objects.lock().unwrap();
        let entry = |object: &ObjectRecord| {
            Listed::Entry(Entry {
                path: object.path.clone(),
                kind: EntryKind::File,
                object_id: Some(object.id.clone()),
                object_type: Some(object.object_type.clone()),
                revision: Some(object.revision.clone()),
            })
        };
        Ok(objects.iter().map(entry).collect())
    }

    fn read_file(&self, path: &WorkspacePath) -> Result<FileRead, ServiceError> {
        Err(ServiceError::NotFound(path.to_string()))
    }

    fn read_object(&self, id: &str) -> Result<ObjectRead, ServiceError> {
        Err(ServiceError::NotFound(id.to_owned()))
    }

    fn read_object_at(&self, path: &WorkspacePath) -> Result<ObjectRead, ServiceError> {
        let objects = self.0.objects.lock().unwrap();
        let object = objects.iter().find(|object| object.path == *path);
        let object = object.ok_or_else(|| ServiceError::NotFound(path.to_string()))?;
        Ok(ObjectRead {
            id: object.id.clone(),
            object_type: object.object_type.clone(),
            title: object.title.clone(),
            path: object.path.clone(),
            body: object.body.clone(),
            properties: object.properties.clone(),
            revision: object.revision.clone(),
        })
    }
}

/// The plugin over a workspace that holds one event, Dinner, and its files.
fn with_dinner() -> Option<(Arc<RunningPlugin>, Arc<FakeObjects>, [tempfile::TempDir; 2])> {
    let objects = Arc::new(FakeObjects::default());
    objects.objects.lock().unwrap().push(ObjectRecord {
        id: DINNER.into(),
        object_type: "event".into(),
        title: "Dinner".into(),
        path: WorkspacePath::new("Events/Dinner.md").unwrap(),
        body: "Bring wine.".into(),
        properties: r#"{"start":"2026-10-21T22:00:00Z","end":"2026-10-21T23:00:00Z"}"#.into(),
        revision: "rev-1".into(),
        created: None,
        updated: None,
        problem: None,
    });
    let (plugin, folders) = calendar_with(Services {
        workspace: Some(Arc::new(Objects(objects.clone()))),
        objects: Some(objects.clone()),
        ..Services::default()
    })?;
    for (_, registered) in plugin.register_object_types().unwrap() {
        registered.unwrap();
    }
    Some((plugin, objects, folders))
}

/// Another app writes Dinner's file.
fn elsewhere(objects: &FakeObjects, change: impl FnOnce(&mut ObjectRecord)) {
    let mut objects = objects.objects.lock().unwrap();
    change(&mut objects[0]);
    objects[0].revision = "rev-2".into();
}

/// The writes that reached the files, and none of the reads.
fn writes(objects: &FakeObjects) -> Vec<String> {
    let mut calls = objects.calls();
    calls.retain(|call| !call.starts_with("get") && !call.starts_with("list"));
    calls
}

/// Noura checks that a field still shows what you typed over, and then
/// hands your text over. Another app's title or notes that land in between
/// stay.
#[test]
fn text_never_goes_over_what_another_app_wrote_since_the_popover_drew() {
    let typed = |name: &str, text: &str| {
        Event::Changed(Field {
            node: format!("{name}:{DINNER}"),
            value: Value::Text(text.into()),
        })
    };
    for (name, theirs) in [
        ("event-notes", "Bring dessert."),
        ("event-title", "Late dinner"),
    ] {
        let Some((plugin, objects, _folders)) = with_dinner() else {
            return;
        };
        let send = |event| plugin.handle_event("calendar", &event).unwrap();
        send(Event::Selected(Target {
            node: "calendar".into(),
            item: format!("{DINNER}:start"),
        }));
        plugin.render("calendar").unwrap();

        elsewhere(&objects, |event| {
            if name == "event-notes" {
                event.body = theirs.into();
            } else {
                event.title = theirs.into();
            }
        });
        send(typed(name, "Mine"));
        assert_eq!(writes(&objects), Vec::<String>::new(), "{name}");
        let drawn = plugins::texts(&plugin.render("calendar").unwrap());
        assert!(
            drawn
                .iter()
                .any(|text| text.contains("changed in another app")),
            "{drawn:?}"
        );

        // Over what the popover shows now, it goes in.
        send(typed(name, "Mine"));
        assert_eq!(writes(&objects).len(), 1, "{name}");
        assert!(writes(&objects)[0].contains("rev-2"), "{name}");
    }
}

/// Noura checks that an entry is still where you took it, and then hands
/// the move over. A time another app writes in between stays.
#[test]
fn a_move_never_goes_over_a_time_another_app_wrote_since_the_grid_drew() {
    let Some((plugin, objects, _folders)) = with_dinner() else {
        return;
    };
    let later = EntryChange {
        node: "calendar".into(),
        entry: format!("{DINNER}:start"),
        start: "2026-10-22T18:00:00-04:00".into(),
        end: "2026-10-22T19:00:00-04:00".into(),
    };
    assert_eq!(starts(&plugin), ["2026-10-21T22:00:00Z"]);

    elsewhere(&objects, |event| {
        event.properties = event.properties.replace("T22:00", "T21:00");
    });
    let answer = plugin.change_entry("calendar", &later).unwrap();
    assert!(
        matches!(answer, Err(ServiceError::RevisionConflict(_))),
        "{answer:?}"
    );
    assert_eq!(writes(&objects), Vec::<String>::new());

    // From where the grid draws it now, it goes.
    assert_eq!(starts(&plugin), ["2026-10-21T21:00:00Z"]);
    plugin.change_entry("calendar", &later).unwrap().unwrap();
    assert_eq!(writes(&objects).len(), 1);
}

#[test]
fn calendar_exports_upcoming_event_reminders_with_default_and_custom_triggers() {
    let Some((plugin, objects, _folders)) = with_dinner() else {
        return;
    };
    // Default timed event reminder fires 10 minutes before 2026-10-21T22:00:00Z.
    let reminders = plugin
        .upcoming_reminders("2026-10-21T21:00:00Z", "2026-10-22T00:00:00Z")
        .unwrap();
    assert_eq!(reminders.len(), 1, "{reminders:?}");
    assert_eq!(reminders[0].object, DINNER);
    assert_eq!(reminders[0].at, "2026-10-21T21:50:00Z");

    // Suppressing via reminder: none removes it from upcoming reminders.
    elsewhere(&objects, |event| {
        event.properties = event.properties.replace('}', r#","reminder":"none"}"#);
    });
    let suppressed = plugin
        .upcoming_reminders("2026-10-21T21:00:00Z", "2026-10-22T00:00:00Z")
        .unwrap();
    assert!(suppressed.is_empty(), "{suppressed:?}");
}
