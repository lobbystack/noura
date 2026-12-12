//! Plugin settings and sync (v1.md, Plugin settings; sync-v2.md §9, §13):
//! the workspace's settings in `.noura/settings` sync both ways like any
//! file, the rest of `.noura` and this device's settings never do, two
//! devices that create one plugin's settings end with one file holding
//! both, and a reader whose
//! path rule refuses a settings path, as Noura 0.4.7's does, keeps syncing.
//! A desktop that moves the settings of Noura 0.4 out of your folders hands
//! the workspace's to the other desktop and keeps Dictation's to itself.

use crate::support::wait_until;
use crate::sync_support;
use std::sync::Arc;

use app_core::{App, NoSystem, Screen};
use local_core::SyncedExpect;
use sync_support::{Pair, pair};

const CALENDAR: &str = ".noura/settings/calendar.yaml";

fn read(folder: &sync_support::Folder, relative: &str) -> Option<Vec<u8>> {
    std::fs::read(folder.path(relative)).ok()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn workspace_settings_sync_both_ways_and_nothing_else_under_noura_does() {
    let Pair {
        server: _server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = pair().await;
    // Calendar saves on the laptop, as the plugin host writes for it.
    a.engine
        .write_plugin_settings(
            "calendar",
            b"hidden_types:\n- task\n",
            &SyncedExpect::Absent,
        )
        .unwrap();
    // Neither the rest of `.noura` nor a dot file in the settings folder
    // syncs, and nor does this device's own settings folder.
    a.write(".noura/notes.yaml", b"local: true\n");
    a.write(".noura/settings/.DS_Store", b"finder");
    a.write(".noura/settings/old/calendar.yaml", b"nested: true\n");
    std::fs::create_dir_all(a.app_data.path().join("plugin-settings")).unwrap();
    std::fs::write(
        a.app_data.path().join("plugin-settings/dictation.yaml"),
        b"words:\n- Noura\n",
    )
    .unwrap();
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(
        read(&b, CALENDAR).as_deref(),
        Some(&b"hidden_types:\n- task\n"[..])
    );
    for absent in [
        ".noura/notes.yaml",
        ".noura/settings/.DS_Store",
        ".noura/settings/old/calendar.yaml",
    ] {
        assert!(!b.path(absent).exists(), "{absent}");
    }
    assert!(!b.app_data.path().join("plugin-settings").exists());
    assert!(
        sync_a.status().skipped.is_empty(),
        "{:?}",
        sync_a.status().skipped
    );

    // You edit the file by hand on the desktop, and the laptop gets it.
    b.write(CALENDAR, b"hidden_types: [task, project]\n");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(
        read(&a, CALENDAR).as_deref(),
        Some(&b"hidden_types: [task, project]\n"[..])
    );
    // The plugin's next save checks what it saw, so it never overwrites
    // the desktop's change.
    let stale = a.engine.write_plugin_settings(
        "calendar",
        b"hidden_types: []\n",
        &SyncedExpect::Revision(workspace_format::revision(b"hidden_types:\n- task\n")),
    );
    assert_eq!(stale.unwrap_err().code, "revision_conflict");

    // Deleting the settings deletes them on the other device.
    std::fs::remove_file(a.path(CALENDAR)).unwrap();
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert!(!b.path(CALENDAR).exists());
}

/// The files directly in `folder`'s settings folder, by name.
fn settings(folder: &sync_support::Folder) -> Vec<(String, Vec<u8>)> {
    let mut found: Vec<(String, Vec<u8>)> = std::fs::read_dir(folder.path(".noura/settings"))
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.file_type().unwrap().is_file())
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                std::fs::read(entry.path()).unwrap(),
            )
        })
        .collect();
    found.sort();
    found
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_devices_that_create_one_plugins_settings_end_with_one_file_holding_both() {
    let Pair {
        server: _server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = pair().await;
    a.write(CALENDAR, b"hidden_types: [task]\nview: week\n");
    b.write(
        CALENDAR,
        b"first_day: monday\nhidden_types: [project]\nview: month\n",
    );
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    // Sync settles the two files apart first: one yields its path.
    let names = |folder: &sync_support::Folder| -> Vec<String> {
        settings(folder).into_iter().map(|(name, _)| name).collect()
    };
    assert_eq!(names(&a), ["calendar (2).yaml", "calendar.yaml"]);

    for _ in 0..3 {
        sync_b
            .round(&mut desktop.service, 0)
            .await
            .expect("a round");
        sync_a.round(&mut service, 0).await.expect("a round");
    }
    // Both devices end with the plugin's file alone, holding each file's
    // keys and list items. The file that kept its path keeps its view.
    let laptop = settings(&a);
    assert_eq!(laptop, settings(&b));
    assert_eq!(names(&a), ["calendar.yaml"]);
    let merged = String::from_utf8(laptop[0].1.clone()).unwrap();
    assert!(
        [
            "first_day: monday\nhidden_types:\n- task\n- project\nview: week\n",
            "first_day: monday\nhidden_types:\n- project\n- task\nview: month\n",
        ]
        .contains(&merged.as_str()),
        "{merged}"
    );
    // The copy went to the trash, which keeps the view the file kept its
    // own over.
    fn files(dir: &std::path::Path, found: &mut Vec<Vec<u8>>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files(&path, found);
            } else {
                found.push(std::fs::read(path).unwrap());
            }
        }
    }
    let mut trashed = Vec::new();
    for folder in [&a, &b] {
        files(&folder.path(".noura/trash"), &mut trashed);
    }
    assert!(
        trashed
            .iter()
            .any(|bytes| bytes.starts_with(b"hidden_types: [task]")
                || bytes.starts_with(b"first_day: monday\nhidden_types: [project]")),
        "{trashed:?}"
    );
    assert_eq!(sync_a.status().conflicts, 0);
    assert_eq!(sync_b.status().conflicts, 0);

    // Nothing changes on later rounds.
    for _ in 0..2 {
        sync_a.round(&mut service, 0).await.expect("a round");
        sync_b
            .round(&mut desktop.service, 0)
            .await
            .expect("a round");
    }
    assert_eq!(settings(&a), laptop);
    assert_eq!(settings(&b), laptop);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reader_that_refuses_a_settings_path_keeps_syncing_everything_else() {
    let Pair {
        server: _server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = pair().await;
    // Noura 0.4.7 refuses `.noura/settings/calendar.yaml` exactly as this
    // build refuses `.noura/sync/calendar.yaml`: its path rule takes no
    // exception under `.noura`. The desktop signs such a path, as a newer
    // client signs a settings file, and the laptop reads it as 0.4.7 would.
    let rid = sync_b
        .sign_file_at_any_path(".noura/sync/calendar.yaml", b"hidden_types: [task]\n")
        .expect("signed");
    b.write("After.md", b"# After\n");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a
        .round(&mut service, 0)
        .await
        .expect("the record doesn't stop the round");
    assert!(!a.path(".noura/sync/calendar.yaml").exists());
    assert_eq!(a.files()["After.md"], b"# After\n");
    let unreadable = sync_a.unreadable();
    assert_eq!(unreadable.len(), 1);
    assert_eq!(unreadable[0].0, rid);
    assert_eq!(unreadable[0].1, desktop.id());

    // Later changes keep flowing both ways.
    a.write("Later.md", b"# Later\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(b.files()["Later.md"], b"# Later\n");
    b.write("After.md", b"# After, again\n");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(a.files()["After.md"], b"# After, again\n");
}

const LEGACY_CALENDAR: &[u8] = b"---\nid: calendar-settings_01jbcdefghjkmnpqrstvwxyz0a\n\
    type: calendar-settings\nhidden_types:\n- task\n---\n";
const LEGACY_DICTATION: &[u8] = b"---\nid: dictation-settings_01jbcdefghjkmnpqrstvwxyz0a\n\
    type: dictation-settings\nwords:\n- Noura\n---\n";

/// Open `folder` in a Noura window with `app_data`, as a desktop that
/// updated does, which moves the settings of Noura 0.4.
fn open_in_noura(folder: &std::path::Path, app_data: &std::path::Path) -> App {
    let mut app = App::launch_with(app_data, Arc::new(NoSystem));
    app.open_folder(folder.to_owned());
    wait_until(&mut app, "the workspace opens", |app| {
        !app.is_busy() && app.screen() == &Screen::Workspace
    });
    app
}

#[test]
fn a_desktop_that_moves_old_settings_hands_the_workspaces_to_the_other_and_keeps_its_own() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let Pair {
        server,
        proxy,
        laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = runtime.block_on(pair());
    // Both desktops hold the settings files of Noura 0.4.
    a.write("Calendars/Calendar settings.md", LEGACY_CALENDAR);
    a.write("Settings/Dictation.md", LEGACY_DICTATION);
    runtime
        .block_on(sync_a.round(&mut service, 0))
        .expect("a round");
    runtime
        .block_on(sync_b.round(&mut desktop.service, 0))
        .expect("a round");
    assert_eq!(b.files()["Settings/Dictation.md"], LEGACY_DICTATION);

    // The laptop updates and opens the workspace.
    let laptop_data = tempfile::tempdir().unwrap();
    let app = open_in_noura(a.dir.path(), laptop_data.path());
    assert!(!a.path("Calendars/Calendar settings.md").exists());
    assert!(!a.path("Settings").exists());
    assert_eq!(
        read(&a, CALENDAR).as_deref(),
        Some(&b"hidden_types:\n- task\n"[..])
    );
    assert_eq!(
        std::fs::read(laptop_data.path().join("plugin-settings/dictation.yaml")).unwrap(),
        b"words:\n- Noura\n"
    );
    drop(app);

    // Sync carries the workspace's settings and the moved files' deletes.
    runtime
        .block_on(sync_a.round(&mut service, 0))
        .expect("a round");
    runtime
        .block_on(sync_b.round(&mut desktop.service, 0))
        .expect("a round");
    assert_eq!(
        read(&b, CALENDAR).as_deref(),
        Some(&b"hidden_types:\n- task\n"[..])
    );
    assert!(!b.path("Calendars/Calendar settings.md").exists());
    assert!(!b.path("Settings").exists());

    // The desktop updates too: nothing is left to move, and Dictation's
    // settings stay the laptop's.
    let desktop_data = tempfile::tempdir().unwrap();
    let app = open_in_noura(b.dir.path(), desktop_data.path());
    assert_eq!(
        read(&b, CALENDAR).as_deref(),
        Some(&b"hidden_types:\n- task\n"[..])
    );
    assert!(!desktop_data.path().join("plugin-settings").exists());
    drop(app);
    assert_eq!(sync_a.status().conflicts, 0);
    assert_eq!(sync_b.status().conflicts, 0);

    drop(sync_b);
    drop(sync_a);
    runtime.block_on(async move {
        drop(desktop);
        drop(service);
        drop(laptop);
        drop(proxy);
        drop(server);
    });
}
