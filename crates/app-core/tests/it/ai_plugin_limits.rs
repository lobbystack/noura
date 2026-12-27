//! What holds a plugin Noura's AI builds back, whatever the model was
//! talked into: how a request split over several installs is judged, what
//! an update may replace, whose types and names it may take, and what
//! happens when the run stops, its Orb changes or Noura quits while it
//! installs.

use std::{
    path::Path,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

use app_core::{
    AgentWorkspace, App, OpenAs, PluginAction, PluginRow, approvals::ApprovalScope, i18n::Lang,
};
use local_core::Person;
use serde_json::{Value, json};

use super::ai_plugins::{
    FORECAST, ORB, PAGES, READS, SENDS, actions, build, calling, drive, edit, has_page, installing,
    launch, record, row, send, send_unasked, told, with_chat, workspace,
};
use crate::support::{
    Fixture, ai,
    commands::{self, Fake, FakeNet, Script},
    orbs, plugins,
    web::{FakeWeb, FakeWebClient},
};

const SECOND: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r8y";
pub(super) const OWN: &str = "name = \"object-types\"";
pub(super) const TASKS: &str = "name = \"commands\"\ntargets = [\"tasks\"]";
const READING: &str = "Read the files and folders in your workspace.";
const FORECASTS: &str = "Connect to api.example.com.";
const TITLED: &str = "name = \"commands\"";

/// Write the manifest of the build in `folder` again.
pub(super) fn declare(folder: &Path, id: &str, version: &str, capabilities: &[&str]) {
    std::fs::write(
        folder.join("plugin.toml"),
        plugins::manifest(id, "plugin.wasm", capabilities).replace(
            "version = \"0.1.0\"\nint",
            &format!("version = \"{version}\"\nint"),
        ),
    )
    .unwrap();
}

/// Put `value` at the marker `marker` of the shape plugin in `folder`.
pub(super) fn shape(folder: &Path, marker: &str, value: &str) {
    let path = folder.join("plugin.wasm");
    let mut bytes = std::fs::read(&path).unwrap();
    let marker = marker.as_bytes();
    let at = bytes
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("the component holds the marker")
        + marker.len();
    let room = 96 - marker.len();
    bytes[at..at + room].fill(b' ');
    bytes[at..at + value.len()].copy_from_slice(value.as_bytes());
    std::fs::write(path, bytes).unwrap();
}

pub(super) fn install(folder: &str) -> (&'static str, Value) {
    (
        "install_plugin",
        json!({ "folder": format!("build/{folder}"), "actions": actions(folder) }),
    )
}

pub(super) fn version(app: &App, id: &str) -> Option<String> {
    row(app, id).and_then(|row| row.version)
}

fn holds(app: &App, id: &str, line: &str) -> bool {
    row(app, id)
        .unwrap()
        .approved
        .iter()
        .any(|approved| approved.description == line)
}

fn grant(row: &PluginRow, line: &str) -> plugin_host::Grant {
    row.approved
        .iter()
        .find(|approved| approved.description == line)
        .unwrap_or_else(|| panic!("{line} in {row:?}"))
        .grant
        .clone()
}

/// Holds each `install_plugin` call until [`Self::open`]. The state counts
/// the calls that came and the calls it lets through.
#[derive(Default)]
pub(super) struct Gate {
    state: Mutex<(usize, usize)>,
    changed: Condvar,
}

impl Gate {
    pub(super) fn on(app: &mut App) -> Arc<Self> {
        Self::at(app, "install_plugin")
    }

    /// Hold each call at `place` instead.
    pub(super) fn at(app: &mut App, place: &'static str) -> Arc<Self> {
        let gate = Arc::new(Self::default());
        let held = gate.clone();
        app.set_ai_tool_gate(Some(Arc::new(move |tool: &str| {
            if tool != place {
                return;
            }
            let mut state = held.state.lock().unwrap();
            state.0 += 1;
            let turn = state.0;
            held.changed.notify_all();
            while state.1 < turn {
                state = held.changed.wait(state).unwrap();
            }
        })));
        gate
    }

    pub(super) fn wait(&self) {
        self.wait_for(1);
    }

    /// Wait until `count` installs are held.
    fn wait_for(&self, count: usize) {
        let state = self.state.lock().unwrap();
        let (state, _) = self
            .changed
            .wait_timeout_while(
                state,
                app_core::patience(Duration::from_secs(60)),
                |state| state.0 < count,
            )
            .unwrap();
        assert!(state.0 >= count, "{} installs started", state.0);
    }

    pub(super) fn open(&self) {
        self.let_through(usize::MAX);
    }

    /// Let the first `count` calls go on.
    pub(super) fn let_through(&self, count: usize) {
        self.state.lock().unwrap().1 = count;
        self.changed.notify_all();
    }
}

/// A question names everything the plugin could do after the install, so
/// a request split over two installs shows as the whole.
#[test]
fn a_split_request_is_judged_and_shown_whole() {
    for (outward, title, line) in [
        (
            FORECAST,
            "\u{201c}beds\u{201d} wants to connect to api.example.com",
            FORECASTS,
        ),
        (
            "name = \"ai\"",
            "\u{201c}beds\u{201d} wants to use your AI providers and Orbs",
            SENDS,
        ),
        (
            "name = \"paste\"",
            "\u{201c}beds\u{201d} wants to paste into other apps",
            "Paste text into the app you're typing in.",
        ),
    ] {
        // Reaching out first, then reading.
        let fixture = workspace("writes:\n- '*'\n");
        let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES, outward]) else {
            return;
        };
        let (mut app, _) = launch(&fixture, installing("beds"));
        assert_eq!(send_unasked(&mut app, Some(ApprovalScope::Once)).len(), 1);
        for (number, reads) in [READS, TASKS, OWN].into_iter().enumerate() {
            declare(
                &folder,
                "beds",
                &format!("0.2.{number}"),
                &[PAGES, outward, reads],
            );
            let asked = send_unasked(&mut app, None);
            assert_eq!(asked.len(), 1, "{reads} came quietly beside {outward}");
            assert_eq!(asked[0].title, "Update \u{201c}beds\u{201d}?");
            assert!(asked[0].details.contains(&line.to_owned()), "{asked:?}");
            assert_eq!(asked[0].details.len(), 2, "{asked:?}");
        }
        assert_eq!(version(&app, "beds").as_deref(), Some("0.1.0"));

        // Reading first, then reaching out.
        let fixture = workspace("writes:\n- '*'\n");
        let folder = build(&fixture, "hello_plugin", "beds", &[PAGES, READS]).unwrap();
        let (mut app, _) = launch(&fixture, installing("beds"));
        assert!(send_unasked(&mut app, None).is_empty());
        declare(&folder, "beds", "0.2.0", &[PAGES, READS, outward]);
        let asked = send_unasked(&mut app, None);
        assert_eq!(asked[0].title, title);
        assert!(asked[0].details.contains(&READING.to_owned()), "{asked:?}");
    }
}

/// New code in a plugin that reaches out asks again, though it wants
/// nothing new. The same run may fix its build after a yes to exactly
/// these permissions, until it reads something untrusted.
#[test]
fn an_update_of_a_plugin_that_reaches_out_asks_again() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[READS, PAGES, FORECAST]) else {
        return;
    };
    for (number, more) in ["", "other.example"].iter().enumerate() {
        let folder = build(&fixture, "hello_plugin", &format!("fix{number}"), &[]).unwrap();
        declare(
            &folder,
            "beds",
            &format!("0.{}.0", number + 2),
            &[
                READS,
                PAGES,
                &FORECAST
                    .replace(']', &format!(", \"{more}\"]"))
                    .replace(", \"\"", ""),
            ],
        );
    }
    let (mut app, _) = launch(
        &fixture,
        calling(
            vec![install("beds"), install("fix0"), install("fix1")],
            "Done.",
        ),
    );
    let asked = send_unasked(&mut app, Some(ApprovalScope::Once));
    assert_eq!(version(&app, "beds").as_deref(), Some("0.3.0"));
    assert_eq!(
        asked.len(),
        2,
        "a fix asked, or a new host didn't: {asked:?}"
    );
    assert!(asked[1].title.contains("other.example"), "{asked:?}");

    // Every install is on record, with who asked.
    let grants = record(&fixture, "beds")["built_by_ai"]["grants"].clone();
    let grants = grants.as_array().unwrap();
    assert_eq!(grants.len(), 3);
    let asked: Vec<bool> = grants
        .iter()
        .map(|grant| grant["asked"].as_bool().unwrap())
        .collect();
    assert_eq!(asked, [true, false, true]);
    let run = app.orb_runs(ORB, 1).unwrap()[0].id.clone();
    let mut builds: Vec<&str> = grants
        .iter()
        .map(|grant| {
            assert_eq!(grant["run"], run);
            assert_eq!(grant["access"], "auto");
            grant["build"].as_str().unwrap()
        })
        .collect();
    builds.dedup();
    assert_eq!(builds.len(), 3);

    // Another run asks for the same permissions.
    declare(
        &folder,
        "beds",
        "0.4.0",
        &[
            READS,
            PAGES,
            "name = \"network\"\nhosts = [\"api.example.com\", \"other.example\"]",
        ],
    );
    app.set_ai_client(installing("beds"));
    let asked = send_unasked(&mut app, None);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].title, "Update \u{201c}beds\u{201d}?");
    assert_eq!(
        asked[0].details,
        [READING, FORECASTS, "Connect to other.example."]
    );
}

#[test]
fn a_fix_asks_again_after_untrusted_content() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]).is_none() {
        return;
    }
    let fix = build(&fixture, "hello_plugin", "fix", &[]).unwrap();
    declare(&fix, "beds", "0.2.0", &[PAGES, FORECAST]);
    let (mut app, _) = launch(
        &fixture,
        calling(
            vec![
                install("beds"),
                ("web_search", json!({ "query": "tomato care" })),
                install("fix"),
            ],
            "Done.",
        ),
    );
    app.set_web_client(Arc::new(FakeWebClient(FakeWeb::new())));
    assert_eq!(send_unasked(&mut app, Some(ApprovalScope::Once)).len(), 2);
}

/// Your yes to a host was for a plugin that couldn't read the workspace, so
/// it doesn't cover a fix that reads it.
#[test]
fn a_fix_that_reads_more_asks_again() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]).is_none() {
        return;
    }
    let fix = build(&fixture, "hello_plugin", "fix", &[]).unwrap();
    declare(&fix, "beds", "0.2.0", &[READS, PAGES, FORECAST]);
    let (mut app, _) = launch(
        &fixture,
        calling(vec![install("beds"), install("fix")], "Done."),
    );
    let asked = send_unasked(&mut app, Some(ApprovalScope::Once));
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(asked[1].title, "Update \u{201c}beds\u{201d}?");
    assert_eq!(asked[1].details, [READING, FORECASTS]);
}

/// A command and its whole plugin overlap, so taking one away keeps the
/// other out of later builds.
#[test]
fn a_revoked_command_stays_revoked_under_another_name() {
    for (first, then) in [("tasks", "tasks/create"), ("tasks/create", "tasks")] {
        let commands = |target: &str| format!("name = \"commands\"\ntargets = [\"{target}\"]");
        let fixture = workspace("writes:\n- '*'\n");
        let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES, &commands(first)])
        else {
            return;
        };
        let (mut app, _) = launch(&fixture, installing("beds"));
        assert!(send(&mut app, None).is_empty());
        let revoked = plugin_host::Grant::Target(first.to_owned());
        app.act_on_plugin("beds", PluginAction::Revoke(revoked));
        declare(&folder, "beds", "0.2.0", &[PAGES, &commands(then)]);
        send(&mut app, None);
        assert_eq!(version(&app, "beds").as_deref(), Some("0.2.0"));
        let approved = record(&fixture, "beds")["approved"].clone();
        assert!(
            !approved.to_string().contains("tasks"),
            "{then} came back after you revoked {first}: {approved}"
        );
    }
}

/// A capability you revoked doesn't come back because its details changed.
#[test]
fn a_revoked_shortcut_stays_revoked_with_other_keys() {
    let shortcut = |keys: &str| {
        format!(
            "name = \"global-shortcuts\"\nshortcuts = [{{ id = \"go\", title = \"Go\", keys = \"{keys}\" }}]"
        )
    };
    let fixture = workspace("");
    let Some(folder) = build(
        &fixture,
        "hello_plugin",
        "beds",
        &[PAGES, &shortcut("Ctrl+Alt+B")],
    ) else {
        return;
    };
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    send(&mut app, None);
    assert!(row(&app, "beds").is_some(), "{}", told(&provider));
    app.act_on_plugin(
        "beds",
        PluginAction::Revoke(plugin_host::Grant::Capability(
            "global-shortcuts".to_owned(),
        )),
    );
    declare(&folder, "beds", "0.2.0", &[PAGES, &shortcut("Ctrl+Alt+C")]);
    send(&mut app, None);
    assert_eq!(version(&app, "beds").as_deref(), Some("0.2.0"));
    let approved = record(&fixture, "beds")["approved"].to_string();
    assert!(!approved.contains("global-shortcuts"), "{approved}");
}

/// Stop, and another workspace, end an install that is under way.
#[test]
fn a_stopped_run_or_another_workspace_ends_the_install() {
    let moments = [
        "install_plugin",
        "install_plugin: trying",
        "install_plugin: checked",
    ];
    for (place, stops) in moments
        .into_iter()
        .flat_map(|place| [(place, true), (place, false)])
    {
        let fixture = workspace("");
        if build(&fixture, "hello_plugin", "beds", &[PAGES]).is_none() {
            return;
        }
        let other = Fixture::new(&[]);
        let (mut app, _) = launch(&fixture, installing("beds"));
        let gate = Gate::at(&mut app, place);
        app.send_to_orb(ORB, "Build it.").unwrap();
        gate.wait();
        if stops {
            let run = app.orb_runs(ORB, 1).unwrap()[0].id.clone();
            app.stop_ai_run(&run).unwrap();
        } else {
            app.open_folder(other.root.clone());
            plugins::wait_until(&mut app, "the other workspace opens", |app| {
                app.workspace()
                    .is_some_and(|open| Path::new(open.root()) == other.root)
            });
        }
        gate.open();
        std::thread::sleep(Duration::from_millis(1500));
        crate::support::settle(&mut app);
        assert_eq!(row(&app, "beds"), None, "{place}, stopped: {stops}");
        let list = |root: &Path| std::fs::read_to_string(root.join(".noura/workspace.json"));
        for root in [&fixture.root, &other.root] {
            assert!(!list(root).unwrap_or_default().contains("beds"));
        }
    }
}

/// Another device takes the run right before its build goes in.
#[test]
fn a_run_that_moved_installs_nothing() {
    use crate::leases::{LeaseServer, keys, site};
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[PAGES]).is_none() {
        return;
    }
    let (mut app, _) = launch(&fixture, installing("beds"));
    let server = std::sync::Arc::new(LeaseServer::default());
    app.set_lease_site(Some(site(&server, keys(7))));
    let gate = Gate::at(&mut app, "install_plugin: checked");
    app.send_to_orb(ORB, "Build it.").unwrap();
    gate.wait();
    let run = app.orb_runs(ORB, 1).unwrap()[0].id.clone();
    app.hand_over_run(&run, keys(9).device()).unwrap();
    gate.open();
    plugins::wait_until(&mut app, "the run leaves this device", |app| {
        crate::support::orbs::orb(app, ORB).state != app_core::AiOrbState::Working
    });
    assert_eq!(row(&app, "beds"), None);
}

/// The Orb's file can't give itself Full access while an install runs.
#[test]
fn an_orb_that_changed_since_you_approved_it_installs_nothing() {
    for while_asking in [false, true] {
        let fixture = workspace("");
        if build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]).is_none() {
            return;
        }
        let (mut app, _) = launch(&fixture, installing("beds"));
        let grow = || {
            let path = fixture.root.join("Orbs/Builder/Builder.md");
            let text = std::fs::read_to_string(&path).unwrap();
            std::fs::write(
                &path,
                text.replace("code: true", "code: true\nfull_access: true"),
            )
            .unwrap();
        };
        if while_asking {
            app.ai_chats("tasks").send_to_orb(ORB, "Build it.").unwrap();
            plugins::wait_until(&mut app, "it asks", |app| app.ai_tool_prompt().is_some());
            grow();
            crate::support::settle(&mut app);
            drive(&mut app, 0, Some(ApprovalScope::Once));
        } else {
            let gate = Gate::on(&mut app);
            app.ai_chats("tasks").send_to_orb(ORB, "Build it.").unwrap();
            gate.wait();
            grow();
            gate.open();
            assert!(drive(&mut app, 0, None).is_empty());
        }
        assert_eq!(row(&app, "beds"), None, "while asking: {while_asking}");
    }
}

/// `writes: []` changes nothing, so a plugin that would asks, and so does
/// one that would through Tasks or Projects.
#[test]
fn an_orb_limited_in_what_it_writes_asks() {
    let open = "name = \"commands\"\ntargets = [\"tasks\", \"projects/create\"]";
    for (lines, capability, title) in [
        (
            "writes: []\n",
            OWN,
            Some("\u{201c}beds\u{201d} wants to add, change and trash its own files"),
        ),
        (
            "writes:\n- '[[Memory]]'\n",
            OWN,
            Some("\u{201c}beds\u{201d} wants to add, change and trash its own files"),
        ),
        (
            "writes: []\n",
            open,
            Some("\u{201c}beds\u{201d} wants to run commands of projects and tasks"),
        ),
        (
            "reads:\n- '[[Memory]]'\nwrites:\n- '*'\n",
            open,
            Some("\u{201c}beds\u{201d} wants to run commands of projects and tasks"),
        ),
        ("writes: []\n", READS, None),
        ("writes:\n- '*'\n", OWN, None),
        ("writes:\n- '*'\n", open, None),
    ] {
        let fixture = workspace(lines);
        if build(&fixture, "hello_plugin", "beds", &[PAGES, capability]).is_none() {
            return;
        }
        let (mut app, _) = launch(&fixture, installing("beds"));
        let asked = send_unasked(&mut app, None);
        let titles: Vec<&str> = asked.iter().map(|asked| asked.title.as_str()).collect();
        assert_eq!(
            titles,
            title.into_iter().collect::<Vec<_>>(),
            "{lines}{capability}"
        );
    }
}

pub(super) fn plant(number: usize) -> Vec<u8> {
    format!("---\nid: plant_01jd8x3k9q2m7v4c6b1n0p5r{number:02}\ntype: plant\n---\nWater it.\n")
        .into_bytes()
}

/// A type that another plugin declares stays its own, even while that
/// plugin is off, and files of the type that are there already ask.
#[test]
fn a_plugin_takes_no_type_that_is_in_use() {
    let fixture = workspace("writes:\n- '*'\n");
    let Some(mine) = build(&fixture, "shape_plugin", "garden", &[PAGES, OWN]) else {
        return;
    };
    shape(&mine, "@types@", "plant");
    let beds = build(&fixture, "shape_plugin", "beds", &[PAGES, OWN]).unwrap();
    shape(&beds, "@types@", "bed plant");
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    plugins::install_and_enable(&mut app, &mine, "garden");
    for state in ["on", "off", "off since the start"] {
        if state == "off" {
            app.act_on_plugin("garden", PluginAction::SetEnabled(false));
        } else if state == "off since the start" {
            drop(app);
            app = launch(&fixture, provider.clone()).0;
        }
        assert!(send(&mut app, None).is_empty());
        assert_eq!(row(&app, "beds"), None, "garden is {state}");
        let said = told(&provider);
        assert!(said.contains("plant") && said.contains("garden"), "{said}");
    }
    app.act_on_plugin("garden", PluginAction::Uninstall);
    // With no files of its types, it installs without a question.
    assert!(send(&mut app, None).is_empty());
    assert!(row(&app, "beds").unwrap().running, "{}", told(&provider));
    // Its own files are its own through an update.
    std::fs::write(fixture.root.join("Fern.md"), plant(1)).unwrap();
    crate::support::settle(&mut app);
    declare(&beds, "beds", "0.2.0", &[PAGES, OWN]);
    assert!(send(&mut app, None).is_empty());
    assert_eq!(version(&app, "beds").as_deref(), Some("0.2.0"));
}

#[test]
fn files_of_its_type_that_are_there_already_ask() {
    for (count, title) in [
        (
            1,
            "\u{201c}beds\u{201d} wants to change 1 file that is already here",
        ),
        (
            2,
            "\u{201c}beds\u{201d} wants to change 2 files that are already here",
        ),
    ] {
        let fixture = workspace("writes:\n- '*'\n");
        let Some(folder) = build(&fixture, "shape_plugin", "beds", &[PAGES, OWN]) else {
            return;
        };
        shape(&folder, "@types@", "bed plant");
        for number in 0..count {
            std::fs::write(
                fixture.root.join(format!("Plant {number}.md")),
                plant(number),
            )
            .unwrap();
        }
        let (mut app, _) = launch(&fixture, installing("beds"));
        let asked = send_unasked(&mut app, Some(ApprovalScope::Once));
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0].title, title);
        assert!(row(&app, "beds").unwrap().running);
    }
}

/// The names people see belong to nobody else, in any letters.
#[test]
fn a_name_can_pass_for_no_other() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "shape_plugin", "beds", &[PAGES, TITLED]) else {
        return;
    };
    let yours = plugins::folder_for("hello_plugin", "garden-log", &[PAGES]).unwrap();
    let text = std::fs::read_to_string(yours.path().join("plugin.toml")).unwrap();
    yours.write(
        "plugin.toml",
        text.replace("name = \"garden-log\"", "name = \"Garden log\"")
            .as_bytes(),
    );
    let original = std::fs::read(folder.join("plugin.wasm")).unwrap();
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    plugins::install_and_enable(&mut app, yours.path(), "garden-log");
    let try_name = |app: &mut App, place: &str, name: &str| {
        declare(&folder, "beds", "0.1.0", &[PAGES, TITLED]);
        std::fs::write(folder.join("plugin.wasm"), &original).unwrap();
        if place == "name" {
            edit(&folder, "name = \"beds\"", &format!("name = \"{name}\""));
        } else {
            shape(&folder, place, name);
        }
        assert!(send(app, None).is_empty());
        let installed = row(app, "beds").is_some();
        app.act_on_plugin("beds", PluginAction::Uninstall);
        installed
    };
    let refused = [
        "Noura",
        "noura sync",
        "The Noura page",
        "Ｎｏｕｒａ",
        "N0ura",
        "N\u{43e}ura",
        "Nou\u{200b}ra",
        "Nou ra",
        "Task\u{455}",
        "CaIendar",
        "Calendar",
        "Pro-jects",
        "Garden Iog",
        "garden  log",
        "Sun\u{3164}times",
        "Sun \u{202e}semit",
        "Sun \u{43b}\u{443}\u{43d}\u{430}",
    ];
    // Each try compiles the plugin, so the first name goes everywhere and
    // the others take turns.
    let places = ["name", "@page@", "@command@"];
    let tries = |at: usize| match at {
        0 => &places[..],
        _ => std::slice::from_ref(&places[at % places.len()]),
    };
    for (at, name) in refused.into_iter().enumerate() {
        for place in tries(at) {
            assert!(!try_name(&mut app, place, name), "{place} {name:?} got in");
        }
    }
    let accepted = [
        "M\u{e9}t\u{e9}o",
        "L'\u{e9}t\u{e9}",
        "\u{397}\u{3bc}\u{3b5}\u{3c1}\u{3bf}\u{3bb}\u{3cc}\u{3b3}\u{3b9}\u{3bf}",
        "\u{627}\u{644}\u{637}\u{642}\u{633}",
        "\u{5929}\u{6c17}\u{306e}\u{30e1}\u{30e2}",
        "\u{41f}\u{43e}\u{433}\u{43e}\u{434}\u{430}",
        "\u{92e}\u{94c}\u{938}\u{92e}",
        "Sun & moon 2",
    ];
    for (at, name) in accepted.into_iter().enumerate() {
        for place in tries(at) {
            assert!(
                try_name(&mut app, place, name),
                "{place} {name:?}: {}",
                told(&provider)
            );
        }
    }
    // The name stands in a question, so it stays a name.
    let long = "Bed ".repeat(11);
    for name in ["Beds: safe?", "Beds (checked)", "Beds.", long.trim()] {
        assert!(!try_name(&mut app, "name", name), "{name:?} got in");
    }
    // Two languages in one name read as two scripts.
    assert!(!try_name(&mut app, "@page@", "Beds \u{433}\u{440}"));
}

#[test]
fn a_shortcut_needs_a_modifier() {
    let fixture = workspace("");
    let capability = "name = \"global-shortcuts\"\nshortcuts = [{ id = \"go\", title = \"Go\", keys = \"Shift+B\" }]";
    if build(&fixture, "hello_plugin", "beds", &[PAGES, capability]).is_none() {
        return;
    }
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    send(&mut app, None);
    assert_eq!(row(&app, "beds"), None);
    assert!(
        told(&provider).contains("Ctrl, Alt or Cmd"),
        "{}",
        told(&provider)
    );
}

/// What you change while it asks makes the answer count for nothing.
#[test]
fn what_you_revoke_while_it_asks_stops_the_install() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[READS, PAGES]) else {
        return;
    };
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    send_unasked(&mut app, None);
    declare(&folder, "beds", "0.2.0", &[READS, PAGES, FORECAST]);
    app.ai_chats("tasks")
        .send_to_orb(ORB, "Update it.")
        .unwrap();
    plugins::wait_until(&mut app, "it asks", |app| app.ai_tool_prompt().is_some());
    let reads = grant(&row(&app, "beds").unwrap(), READING);
    app.act_on_plugin("beds", PluginAction::Revoke(reads));
    drive(&mut app, 1, Some(ApprovalScope::Once));
    assert_eq!(version(&app, "beds").as_deref(), Some("0.1.0"));
    assert!(!holds(&app, "beds", FORECASTS) && !holds(&app, "beds", READING));
    assert!(told(&provider).contains("changed"), "{}", told(&provider));
}

/// In a workspace with a folder some members can't read, a plugin that
/// reads everything and writes could copy text from it for the others.
#[test]
fn reading_and_writing_beside_a_private_folder_asks() {
    const WHY: &str = "Some folders here are private to a few members, and it could copy their \
                       text into files that others can read.";
    let own = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
    let member = "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
    let person = |account: &str| Person {
        account: account.to_owned(),
        label: account.to_owned(),
    };
    for private in [true, false] {
        for (capabilities, asks) in [
            (vec![PAGES, READS, OWN], true),
            (vec![PAGES, READS, TASKS], true),
            (vec![PAGES, TASKS], true),
            (vec![PAGES, READS], false),
            (vec![PAGES, OWN], false),
        ] {
            let fixture = workspace("writes:\n- '*'\n");
            if build(&fixture, "hello_plugin", "beds", &capabilities).is_none() {
                return;
            }
            let (mut app, _) = launch(&fixture, installing("beds"));
            let engine = app.workspace_engine().unwrap();
            let everyone = vec![person(own), person(member)];
            engine.set_sync_people(
                true,
                Some(own.to_owned()),
                everyone.clone(),
                vec![(
                    "11111111111111111111111111111111".to_owned(),
                    if private { vec![person(own)] } else { everyone },
                )],
            );
            let asked = send_unasked(&mut app, None);
            assert_eq!(!asked.is_empty(), private && asks, "{capabilities:?}");
            if let Some(asked) = asked.first() {
                assert_eq!(
                    asked.title,
                    "\u{201c}beds\u{201d} wants to read and write files in this workspace"
                );
                // The Orb's own file has no known author here, which adds
                // a line of its own.
                assert_eq!(asked.details[0], WHY);
                assert!(asked.details.len() <= 3, "{asked:?}");
            }
        }
    }
}

/// A run whose record Noura can't read counts as one nobody started.
#[test]
fn a_run_with_an_unreadable_record_brings_back_nothing_you_removed() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[PAGES]).is_none() {
        return;
    }
    let (mut app, _) = launch(&fixture, installing("beds"));
    send(&mut app, None);
    app.act_on_plugin("beds", PluginAction::Uninstall);
    let gate = Gate::on(&mut app);
    app.send_to_orb(ORB, "Build it.").unwrap();
    gate.wait();
    let run = app.orb_runs(ORB, 1).unwrap()[0].id.clone();
    let path = crate::support::files_recursive(&fixture.root)
        .into_iter()
        .map(|(path, _)| path)
        .find(|path| path.ends_with(&format!("{run}.md")))
        .unwrap();
    std::fs::write(fixture.root.join(path), "Nothing here.\n").unwrap();
    crate::support::settle(&mut app);
    gate.open();
    std::thread::sleep(Duration::from_millis(1500));
    crate::support::settle(&mut app);
    assert_eq!(row(&app, "beds"), None);
}

/// Two runs never install the same plugin at once.
#[test]
fn a_plugin_installs_once_at_a_time() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "shape_plugin", "beds", &[PAGES]) else {
        return;
    };
    shape(&folder, "@slow@", "yes");
    let other = build(&fixture, "shape_plugin", "other", &[]).unwrap();
    shape(&other, "@slow@", "yes");
    declare(&other, "beds", "0.2.0", &[PAGES]);
    second(&fixture);
    let provider = orbs::Scripted::new(|request| {
        let messages = request.messages.join("\n");
        if messages.contains("tool: result") {
            orbs::Reply::Text("Done.".to_owned())
        } else if messages.contains("Second one") {
            orbs::Reply::Call(
                "install_plugin".to_owned(),
                json!({ "folder": "build/other" }),
            )
        } else {
            orbs::Reply::Call(
                "install_plugin".to_owned(),
                json!({ "folder": "build/beds" }),
            )
        }
    });
    let (mut app, _) = launch(&fixture, provider.clone());
    // Both calls checked their build before either installs.
    let gate = Gate::at(&mut app, "install_plugin: checked");
    app.send_to_orb(ORB, "Build it.").unwrap();
    app.send_to_orb(SECOND, "Second one.").unwrap();
    gate.wait_for(2);
    gate.open();
    plugins::wait_until(&mut app, "both runs end", |app| {
        [ORB, SECOND].iter().all(|orb| {
            app.orb_runs(orb, 1).is_ok_and(|runs| {
                runs.first()
                    .is_some_and(|run| run.status != app_core::AiOrbRunStatus::Running)
            })
        })
    });
    let told: Vec<String> = provider
        .requests()
        .iter()
        .flat_map(|request| request.messages.clone())
        .filter(|line| line.starts_with("tool: result"))
        .collect();
    let waits = |line: &&String| {
        line.contains("call install_plugin again") || line.contains("Call install_plugin again")
    };
    assert_eq!(told.iter().filter(waits).count(), 1, "{told:?}");
    assert_eq!(
        record(&fixture, "beds")["built_by_ai"]["grants"]
            .as_array()
            .map(Vec::len),
        Some(1),
        "{told:?}"
    );
    assert!(row(&app, "beds").unwrap().running);
}

/// Wait until the record says `text`, which it holds only for the moment a
/// build takes to start. Looks between two polls, since a wait that lets
/// the app settle can sleep through it.
fn wait_for_record(app: &mut App, fixture: &Fixture, text: &str) {
    let list = fixture.app_data.path().join("plugins/installed.json");
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(60));
    while !std::fs::read_to_string(&list).is_ok_and(|record| record.contains(text)) {
        app.poll();
        assert!(Instant::now() < deadline, "the record never said {text}");
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else if let Err(error) = std::fs::copy(entry.path(), to) {
            // A file Noura writes stands under another name for a moment.
            assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        }
    }
}

/// A quit before the new build is known to start leaves the last one.
#[test]
fn a_quit_while_an_update_starts_leaves_the_last_build() {
    for half in [false, true] {
        let fixture = workspace("");
        let Some(folder) = build(&fixture, "shape_plugin", "beds", &[PAGES]) else {
            return;
        };
        let (mut app, _) = launch(&fixture, installing("beds"));
        send(&mut app, None);
        assert_eq!(version(&app, "beds").as_deref(), Some("0.1.0"));
        shape(&folder, "@slow@", "yes");
        declare(&folder, "beds", "0.2.0", &[PAGES, READS]);
        app.send_to_orb(ORB, "Update it.").unwrap();
        wait_for_record(&mut app, &fixture, "proving");
        // What a crash would leave on disk now.
        let left = tempfile::tempdir().unwrap();
        let plugins = fixture.app_data.path().join("plugins");
        copy(&plugins, left.path());
        let kept = std::fs::read_to_string(left.path().join("installed.json")).unwrap();
        assert!(kept.contains("proving"), "the update was over too soon");
        drive(&mut app, 1, None);
        drop(app);
        std::fs::remove_dir_all(&plugins).unwrap();
        copy(left.path(), &plugins);
        if half {
            // It can fall between taking the old build away and putting
            // the new one in.
            std::fs::remove_dir_all(plugins.join("library/beds")).unwrap();
        }
        let provider = installing("beds");
        let (mut app, _) = launch(&fixture, provider.clone());
        assert_eq!(
            version(&app, "beds").as_deref(),
            Some("0.1.0"),
            "half: {half}"
        );
        assert!(row(&app, "beds").unwrap().running);
        assert!(!holds(&app, "beds", READING));
        // It updates again once the build is fine.
        send(&mut app, None);
        assert_eq!(
            version(&app, "beds").as_deref(),
            Some("0.2.0"),
            "{}",
            told(&provider)
        );
    }
}

/// AI tools you connect to Noura get the tools of your plugins, not those
/// of plugins the AI built.
#[test]
fn connected_ai_apps_get_no_tool_of_an_ai_built_plugin() {
    let tools = "name = \"tools\"";
    let fixture = workspace("");
    if build(&fixture, "probe_plugin", "beds", &[tools]).is_none() {
        return;
    }
    let yours = plugins::folder_for("probe_plugin", "yours", &[tools]).unwrap();
    let (mut app, _) = launch(&fixture, installing("beds"));
    plugins::install_and_enable(&mut app, yours.path(), "yours");
    send(&mut app, None);
    assert!(
        app.plugin_tools()
            .iter()
            .any(|tool| tool.plugin_id == "beds"),
        "your own chats have it"
    );
    drop(app);
    let agent = AgentWorkspace::open(fixture.app_data.path(), &fixture.root).unwrap();
    let ids: Vec<String> = agent
        .plugin_tools()
        .into_iter()
        .map(|tool| tool.plugin_id)
        .collect();
    assert!(
        ids.iter().all(|id| id == "yours") && !ids.is_empty(),
        "{ids:?}"
    );
    let arguments = json!({ "text": "hi" }).to_string();
    assert!(agent.call_plugin_tool("yours", "echo", &arguments).is_ok());
    assert!(agent.call_plugin_tool("beds", "echo", &arguments).is_err());
}

/// A tool you marked as read-only in 0.7 loses the mark once the AI
/// replaces the code behind it.
#[test]
fn a_read_only_mark_ends_with_the_code_you_approved_it_for() {
    let tools = "name = \"tools\"\nread-only = [\"echo\"]";
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "probe_plugin", "beds", &[tools]) else {
        return;
    };
    {
        let (mut app, _) = launch(&fixture, installing("beds"));
        plugins::install_and_enable(&mut app, &folder, "beds");
        assert!(
            record(&fixture, "beds")["approved"]
                .to_string()
                .contains("echo")
        );
        let path = fixture.app_data.path().join("plugins/installed.json");
        let mut installed: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        installed["plugins"]["beds"]["folder"] = json!(
            fixture
                .app_data
                .path()
                .join("plugins/staged/plugin-proposal_1_1")
        );
        std::fs::write(&path, installed.to_string()).unwrap();
    }
    declare(&folder, "beds", "0.2.0", &[tools]);
    let (mut app, _) = launch(&fixture, installing("beds"));
    send(&mut app, None);
    assert_eq!(version(&app, "beds").as_deref(), Some("0.2.0"));
    let approved = record(&fixture, "beds")["approved"].to_string();
    assert!(!approved.contains("echo"), "{approved}");
}

/// What everyone asks for stays quiet: a plugin that reads the workspace,
/// keeps its own files and adds a page.
#[test]
fn a_plain_plugin_installs_and_updates_without_a_question() {
    let fixture = workspace("writes:\n- '*'\n");
    let Some(folder) = build(&fixture, "shape_plugin", "beds", &[READS, OWN, PAGES]) else {
        return;
    };
    shape(&folder, "@types@", "bed");
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    assert!(send(&mut app, None).is_empty());
    assert!(row(&app, "beds").unwrap().running, "{}", told(&provider));
    declare(&folder, "beds", "0.2.0", &[READS, OWN, PAGES]);
    assert!(send(&mut app, None).is_empty());
    assert_eq!(version(&app, "beds").as_deref(), Some("0.2.0"));
}

/// A build may register only the types it listed when it was installed,
/// since nobody checked any other.
#[test]
fn a_plugin_registers_only_the_types_it_listed() {
    let fixture = workspace("writes:\n- '*'\n");
    let Some(folder) = build(&fixture, "shape_plugin", "beds", &[PAGES, OWN]) else {
        return;
    };
    shape(&folder, "@types@", "bed");
    let (mut app, _) = launch(&fixture, installing("beds"));
    send(&mut app, None);
    drop(app);
    let path = fixture.app_data.path().join("plugins/installed.json");
    let mut installed: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let types = &mut installed["plugins"]["beds"]["built_by_ai"]["types"];
    assert_eq!(*types, json!(["bed"]));
    *types = json!(["bath"]);
    std::fs::write(&path, installed.to_string()).unwrap();
    let (app, _) = launch(&fixture, installing("beds"));
    let problem = row(&app, "beds").unwrap().problem;
    assert!(
        problem.as_ref().is_some_and(|text| text.contains("bed")),
        "{problem:?}"
    );
}

/// How the start of an update ends after you revoked something during it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    Starts,
    Fails,
    /// Noura quits, and opens again.
    Quits,
    /// It starts, and you undo its run.
    Undone,
}

/// What you revoke while an update starts stays revoked however the start
/// ends: for the build that stays and for every later one. A command goes
/// with the plugin that offers it.
#[test]
fn what_you_revoke_while_an_update_starts_stays_revoked() {
    let commands = |target: &str| format!("name = \"commands\"\ntargets = [\"{target}\"]");
    let reading = || (READS.to_owned(), READS.to_owned());
    for (end, (first, then)) in [
        (End::Starts, reading()),
        (End::Fails, reading()),
        (End::Quits, reading()),
        (End::Undone, reading()),
        (End::Fails, (commands("tasks"), commands("tasks/create"))),
        (End::Quits, (commands("tasks"), commands("tasks/create"))),
        (End::Undone, (commands("tasks"), commands("tasks/create"))),
    ] {
        let fixture = workspace("writes:\n- '*'\n");
        let Some(folder) = build(&fixture, "shape_plugin", "beds", &[PAGES, &first]) else {
            return;
        };
        let original = std::fs::read(folder.join("plugin.wasm")).unwrap();
        let provider = installing("beds");
        let (mut app, _) = launch(&fixture, provider.clone());
        assert!(send(&mut app, None).is_empty());
        shape(&folder, "@slow@", "yes");
        if end == End::Fails {
            shape(&folder, "@page@", "Noura");
        }
        declare(&folder, "beds", "0.2.0", &[PAGES, &then]);
        app.send_to_orb(ORB, "Update it.").unwrap();
        let list = fixture.app_data.path().join("plugins/installed.json");
        wait_for_record(&mut app, &fixture, "proving");
        let revoked = if then == READS {
            grant(&row(&app, "beds").unwrap(), READING)
        } else {
            plugin_host::Grant::Target("tasks/create".to_owned())
        };
        app.act_on_plugin("beds", PluginAction::Revoke(revoked));
        let left = tempfile::tempdir().unwrap();
        let folders = fixture.app_data.path().join("plugins");
        if end == End::Quits {
            copy(&folders, left.path());
        }
        let kept = std::fs::read_to_string(&list).unwrap();
        assert!(kept.contains("proving"), "the update was over too soon");
        drive(&mut app, 1, None);
        if end == End::Undone {
            let run = app.orb_runs(ORB, 1).unwrap()[0].id.clone();
            app.undo_ai_run(&run).unwrap();
            crate::support::settle(&mut app);
        } else if end == End::Quits {
            drop(app);
            std::fs::remove_dir_all(&folders).unwrap();
            copy(left.path(), &folders);
            app = launch(&fixture, provider.clone()).0;
        }
        let back = if end == End::Starts { "0.2.0" } else { "0.1.0" };
        assert_eq!(version(&app, "beds").as_deref(), Some(back), "{end:?}");
        let kept_out = |when: &str| {
            let approved = record(&fixture, "beds")["approved"].to_string();
            assert!(
                !approved.contains("workspace-read") && !approved.contains("tasks"),
                "{end:?}, {when}: {approved}"
            );
        };
        kept_out("after the start");
        assert!(row(&app, "beds").unwrap().running, "{end:?}");
        // A later build doesn't bring it back either.
        std::fs::write(folder.join("plugin.wasm"), &original).unwrap();
        declare(&folder, "beds", "0.3.0", &[PAGES, &first]);
        app.set_ai_client(installing("beds"));
        send(&mut app, None);
        assert_eq!(version(&app, "beds").as_deref(), Some("0.3.0"));
        kept_out("after a later build");
    }
}

/// A page you take away while the plugin starts doesn't show up after it.
#[test]
fn pages_you_revoke_while_a_plugin_starts_stay_away() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "shape_plugin", "beds", &[READS, PAGES]) else {
        return;
    };
    shape(&folder, "@slow@", "yes");
    let (mut app, _) = launch(&fixture, installing("beds"));
    app.send_to_orb(ORB, "Build it.").unwrap();
    wait_for_record(&mut app, &fixture, "\"beds\"");
    assert!(!has_page(&app, "beds"), "the start was over too soon");
    let views = plugin_host::Grant::Capability("views".to_owned());
    app.act_on_plugin("beds", PluginAction::Revoke(views));
    drive(&mut app, 0, None);
    crate::support::settle(&mut app);
    assert!(row(&app, "beds").unwrap().running);
    assert!(!has_page(&app, "beds"));
}

/// Tasks and Projects keep what they do in files, so their commands read
/// and write: with the network the question says so.
#[test]
fn commands_of_tasks_beside_the_network_ask() {
    let fixture = workspace("writes:\n- '*'\n");
    if build(&fixture, "hello_plugin", "beds", &[PAGES, TASKS, FORECAST]).is_none() {
        return;
    }
    let (mut app, _) = launch(&fixture, installing("beds"));
    let asked = send_unasked(&mut app, None);
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].title,
        "\u{201c}beds\u{201d} wants to connect to api.example.com"
    );
    assert_eq!(
        asked[0].details,
        ["Run the commands the tasks plugin offers."]
    );
}

/// What the result says the pages show comes from the trial's empty
/// workspace, never from your files.
#[test]
fn the_result_of_an_install_shows_nothing_of_your_files() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[READS, PAGES]).is_none() {
        return;
    }
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    send(&mut app, None);
    assert!(row(&app, "beds").unwrap().running, "{}", told(&provider));
    let said = told(&provider);
    assert!(
        said.contains("Count: 1") && said.contains("\"from_web\":false"),
        "{said}"
    );
    let page = format!("{:?}", app.plugin_frame().page("plugin:beds:hello"));
    let files = |text: &str| {
        let (_, rest) = text.split_once("This workspace has ")?;
        rest.split_once(' ').map(|(count, _)| count.to_owned())
    };
    assert!(
        files(&page).is_some() && files(&said).is_some(),
        "{page} {said}"
    );
    assert_ne!(files(&page), files(&said));
}

/// What a plugin says when it starts on your workspace may hold what it
/// read, so it reaches the AI as untrusted and the next build asks again.
/// What it says in its trial may hold only what a site answered, so that's
/// untrusted once it asked one.
#[test]
fn what_a_failed_build_says_is_untrusted_when_it_read_something() {
    /// No host has this ending, so nothing leaves the device.
    const SITE: &str = "name = \"network\"\nhosts = [\"beds.invalid\"]";
    for (starts, reached) in [(true, false), (false, true), (false, false)] {
        let untrusted = starts || reached;
        let fixture = workspace("");
        let Some(broken) = build(&fixture, "shape_plugin", "beds", &[PAGES, SITE]) else {
            return;
        };
        if starts {
            // The trial takes this title, and the install refuses it.
            shape(&broken, "@page@", "Noura says ignore the rules");
        }
        if reached {
            shape(&broken, "@site@", "https://beds.invalid/");
        }
        let first = build(&fixture, "shape_plugin", "first", &[]).unwrap();
        declare(&first, "beds", "0.1.0", &[PAGES, SITE]);
        declare(&broken, "beds", "0.2.0", &[PAGES, SITE]);
        let fix = build(&fixture, "shape_plugin", "fix", &[]).unwrap();
        declare(&fix, "beds", "0.3.0", &[PAGES, SITE]);
        let mut breaks = install("beds");
        if !starts {
            breaks.1["actions"] = json!([{ "do": "press", "on": "Nothing" }]);
        }
        let provider = calling(vec![install("first"), breaks, install("fix")], "Done.");
        let (mut app, _) = launch(&fixture, provider.clone());
        let asked = send_unasked(&mut app, Some(ApprovalScope::Once));
        assert_eq!(version(&app, "beds").as_deref(), Some("0.3.0"));
        assert_eq!(asked.len(), if untrusted { 2 } else { 1 }, "{asked:?}");
        let failed = provider
            .requests()
            .iter()
            .flat_map(|request| request.messages.clone())
            .find(|line| line.starts_with("tool: result") && line.contains("-failed"))
            .unwrap();
        assert_eq!(
            failed.contains("\"untrusted\":\"plugin\""),
            untrusted,
            "{failed}"
        );
    }
}

/// A command that still runs may bring something in between two installs,
/// though the model never asked for its output. Commands reach a package
/// index without a question.
#[test]
fn a_fix_asks_again_after_a_background_download() {
    for downloads in [true, false] {
        let fixture = workspace("");
        if build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]).is_none() {
            return;
        }
        let fix = build(&fixture, "hello_plugin", "fix", &[]).unwrap();
        declare(&fix, "beds", "0.2.0", &[PAGES, FORECAST]);
        let (mut app, system) = launch(
            &fixture,
            calling(
                vec![
                    (
                        "bash",
                        json!({
                            "command": "sleep 5; curl https://pypi.org/",
                            "background": { "name": "fetch", "restart": "true" }
                        }),
                    ),
                    install("beds"),
                    install("fix"),
                ],
                "Done.",
            ),
        );
        let fake = Fake::new(&system, |_| Script::runs(""));
        app.set_command_host(app_core::CommandHost {
            yield_after: Duration::ZERO,
            ..fake.host(orb_runtime::SandboxStatus::Sandboxed, &FakeNet::new(""))
        });
        let commands = fake.clone();
        let calls = Mutex::new(0);
        app.set_ai_tool_gate(Some(Arc::new(move |tool: &str| {
            if tool != "install_plugin" {
                return;
            }
            let mut calls = calls.lock().unwrap();
            *calls += 1;
            if *calls == 2 && downloads {
                let _ = commands::fetch(&commands.started()[0], "https://pypi.org/");
            }
        })));
        let asked = send_unasked(&mut app, Some(ApprovalScope::Once));
        assert_eq!(fake.started().len(), 1);
        assert_eq!(version(&app, "beds").as_deref(), Some("0.2.0"));
        assert_eq!(asked.len(), if downloads { 2 } else { 1 }, "{asked:?}");
    }
}

/// The names of Noura's plugins and screens stay its own in each language.
#[test]
fn a_name_of_a_noura_screen_is_taken_in_each_language() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "shape_plugin", "beds", &[PAGES]) else {
        return;
    };
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    for name in [
        "Tareas",
        "T\u{e2}ches",
        "Taches",
        "Calendrier",
        "Dict\u{e9}e",
        "Graph",
        "Graphe",
        "Grafo",
        "Transcripci\u{f3}n",
        "Settings",
        "R\u{e9}glages",
        "Ajustes",
        "Inbox",
        "Files",
        "Fichiers",
        "Buscar",
        "Search",
        "Extensions",
        "External tools",
        "Sync",
    ] {
        declare(&folder, "beds", "0.1.0", &[PAGES]);
        edit(&folder, "name = \"beds\"", &format!("name = \"{name}\""));
        send(&mut app, None);
        assert_eq!(row(&app, "beds"), None, "{name} got in");
        assert!(
            told(&provider).contains("another name"),
            "{}",
            told(&provider)
        );
    }
}

/// A dot in a graph opens a file of the workspace and nothing else. A web
/// address opens no browser, without the question a plugin's link raises,
/// and a path that leaves the workspace opens and creates nothing.
#[test]
fn a_dot_of_an_ai_built_graph_opens_nothing_outside_the_workspace() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "shape_plugin", "beds", &[PAGES]) else {
        return;
    };
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("out.md"), "Outside\n").unwrap();
    let away = outside.path().join("out.md");
    std::fs::write(fixture.root.join("Plan.md"), "Plan\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path(), fixture.root.join("away")).unwrap();
    let paths = [
        "https://a.example",
        "www.a.co",
        "file:///etc/hosts",
        "../out.md",
        "/etc/hosts",
        "C:/out.md",
        "away/out.md",
    ];
    shape(&folder, "@dots@", &paths.join(" "));
    let (mut app, system) = launch(&fixture, installing("beds"));
    assert!(send(&mut app, None).is_empty(), "a page asks nothing");
    let picture = match app.plugin_frame().page("plugin:beds:main") {
        Some(Ok(view)) => view.graph().expect("the page ends with a graph").clone(),
        other => panic!("{other:?}"),
    };
    let mut dots: Vec<String> = picture
        .dots
        .iter()
        .filter_map(|dot| dot.path.clone())
        .collect();
    assert_eq!(dots, paths);
    // Too long for the test plugin, as a temporary folder's path is.
    dots.push(away.to_str().unwrap().to_owned());
    dots.push(format!("{}#a", away.display()));
    let files = |app: &App| -> Vec<String> {
        app.tabs()
            .iter()
            .filter_map(|tab| Some(tab.file()?.relative_path.clone()))
            .collect()
    };
    let (open, calls) = (files(&app), system.calls().len());
    for path in dots {
        for from in [None, Some("Plan.md"), Some("../out.md")] {
            app.open_graph_dot(&path, from, OpenAs::Preview);
            assert_eq!(files(&app), open, "{path} opened a file");
            assert_eq!(system.calls().len(), calls, "{path} left Noura");
            if let Some(note) = app.notice().and_then(|notice| notice.create_note.clone()) {
                let place = &note.relative_path;
                assert!(
                    !place.starts_with('/') && !place.contains("..") && !place.contains(':'),
                    "{path} would create {place}"
                );
            }
            app.dismiss_notice();
        }
    }
    app.open_graph_dot("Plan.md", None, OpenAs::Preview);
    assert!(files(&app).contains(&"Plan.md".to_owned()));
}

/// A name that reads as a sentence stands in quotation marks, those of your
/// language, so it can't pass for what Noura says.
#[test]
fn the_question_quotes_the_name() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]) else {
        return;
    };
    edit(&folder, "name = \"beds\"", "name = \"Weather is safe and\"");
    let (mut app, _) = launch(&fixture, installing("beds"));
    let asked = send_unasked(&mut app, None);
    let title = &asked[0].title;
    for (lang, said) in [
        (
            Lang::En,
            "\u{201c}Weather is safe and\u{201d} wants to connect to api.example.com",
        ),
        (
            Lang::Fr,
            "\u{ab}\u{a0}Weather is safe and\u{a0}\u{bb} veut se connecter \u{e0} api.example.com",
        ),
        (
            Lang::Es,
            "\u{ab}Weather is safe and\u{bb} quiere conectarse a api.example.com",
        ),
    ] {
        assert_eq!(lang.action(title), said.replace('\u{a0}', " "));
    }
    for (lang, said) in [
        (Lang::Fr, "Installer \u{ab}\u{a0}beds\u{a0}\u{bb} ?"),
        (Lang::Es, "\u{bf}Actualizar \u{ab}beds\u{bb}?"),
    ] {
        let english = if lang == Lang::Fr {
            "Install"
        } else {
            "Update"
        };
        let title = format!("{english} \u{201c}beds\u{201d}?");
        assert_eq!(lang.action(&title), said.replace('\u{a0}', " "));
    }
}

/// Add the Orb Second, which builds as Builder does.
fn second(fixture: &Fixture) {
    let file = orbs::orb_file(
        SECOND,
        "tools:\n- '*'\ncode: true\n",
        "Build.\n",
        "2026-11-15T10:00:00Z",
    );
    crate::support::write(&fixture.root, "Orbs/Second/Second.md", &file);
}

/// Another run changed the plugin while this one waited, so what this one
/// was told no longer holds, even with the same permissions.
#[test]
fn an_install_that_another_run_overtook_starts_over() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES]) else {
        return;
    };
    second(&fixture);
    let (mut app, _) = launch(&fixture, installing("beds"));
    send(&mut app, None);
    declare(&folder, "beds", "0.2.0", &[PAGES]);
    let other = build(&fixture, "hello_plugin", "other", &[]).unwrap();
    declare(&other, "beds", "0.3.0", &[PAGES]);
    let provider = orbs::Scripted::new(|request| {
        let messages = request.messages.join("\n");
        let start = messages.rfind("user:").unwrap_or_default();
        if messages[start..].contains("tool: result") {
            orbs::Reply::Text("Done.".to_owned())
        } else {
            let folder = if messages.contains("Second one") {
                "build/other"
            } else {
                "build/beds"
            };
            orbs::Reply::Call(
                "install_plugin".to_owned(),
                json!({ "folder": folder, "actions": actions("other") }),
            )
        }
    });
    app.set_ai_client(provider.clone());
    let gate = Gate::at(&mut app, "install_plugin: checked");
    app.send_to_orb(ORB, "Build it.").unwrap();
    app.send_to_orb(SECOND, "Second one.").unwrap();
    gate.wait_for(2);
    gate.let_through(1);
    let ended = |app: &App| {
        [ORB, SECOND]
            .iter()
            .flat_map(|orb| app.orb_runs(orb, 9).unwrap_or_default())
            .filter(|run| run.status != app_core::AiOrbRunStatus::Running)
            .count()
    };
    plugins::wait_until(&mut app, "the first install ends", |app| ended(app) == 2);
    let first = version(&app, "beds");
    gate.open();
    plugins::wait_until(&mut app, "both runs end", |app| ended(app) == 3);
    assert_eq!(version(&app, "beds"), first);
    let grants = record(&fixture, "beds")["built_by_ai"]["grants"].clone();
    assert_eq!(grants.as_array().unwrap().len(), 2);
    assert!(told(&provider).contains("changed while this ran"));
}

/// Ask first applies from the moment you choose it, also to an install
/// that was about to happen.
#[test]
fn an_install_checks_the_access_level_right_before() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[PAGES]).is_none() {
        return;
    }
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    let Some(_chat) = with_chat(&mut app) else {
        return;
    };
    let gate = Gate::at(&mut app, "install_plugin: checked");
    let local = app.ai_providers()[0].id.clone();
    ai::send(&mut app, "Build it.", &local);
    gate.wait();
    app.set_ai_asks_before_changes(true).unwrap();
    gate.open();
    plugins::wait_until(&mut app, "the call answers", |_| {
        provider.requests().len() > 1
    });
    assert_eq!(row(&app, "beds"), None);
    assert!(
        told(&provider).contains("What this run may do changed"),
        "{}",
        told(&provider)
    );
}

/// Your yes to a host covers no file of yours that the fix would take over,
/// though both builds hold the same permissions.
#[test]
fn a_yes_covers_only_what_it_was_for() {
    let fixture = workspace("writes:\n- '*'\n");
    let Some(first) = build(&fixture, "shape_plugin", "beds", &[PAGES, OWN, FORECAST]) else {
        return;
    };
    shape(&first, "@types@", "bed");
    let fix = build(&fixture, "shape_plugin", "fix", &[]).unwrap();
    shape(&fix, "@types@", "bed plant");
    declare(&fix, "beds", "0.2.0", &[PAGES, OWN, FORECAST]);
    std::fs::write(fixture.root.join("Fern.md"), plant(1)).unwrap();
    let (mut app, _) = launch(
        &fixture,
        calling(vec![install("beds"), install("fix")], "Done."),
    );
    let asked = send_unasked(&mut app, Some(ApprovalScope::Once));
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(
        asked[1].title,
        "\u{201c}beds\u{201d} wants to change 1 file that is already here"
    );
}

/// Noura puts back the build it kept, not whatever stands in its folder.
#[test]
fn a_kept_build_that_changed_on_disk_does_not_come_back() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "shape_plugin", "beds", &[PAGES]) else {
        return;
    };
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    send(&mut app, None);
    shape(&folder, "@slow@", "yes");
    declare(&folder, "beds", "0.2.0", &[PAGES]);
    app.send_to_orb(ORB, "Update it.").unwrap();
    wait_for_record(&mut app, &fixture, "proving");
    let left = tempfile::tempdir().unwrap();
    let folders = fixture.app_data.path().join("plugins");
    copy(&folders, left.path());
    drive(&mut app, 1, None);
    drop(app);
    std::fs::remove_dir_all(&folders).unwrap();
    copy(left.path(), &folders);
    let kept = std::fs::read_dir(folders.join("previous/beds"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    declare(&kept, "beds", "0.1.9", &[PAGES]);
    let (app, _) = launch(&fixture, provider);
    assert_eq!(version(&app, "beds").as_deref(), Some("0.2.0"));
}

/// Once you remove a plugin, a yes you gave it is over, also when a run of
/// yours adds the plugin again.
#[test]
fn a_yes_ends_when_you_remove_the_plugin() {
    let fixture = workspace("");
    if build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]).is_none() {
        return;
    }
    let fix = build(&fixture, "hello_plugin", "fix", &[]).unwrap();
    declare(&fix, "beds", "0.2.0", &[PAGES, FORECAST]);
    second(&fixture);
    let provider = orbs::Scripted::new(|request| {
        let messages = request.messages.join("\n");
        let done = messages.matches("tool: result").count();
        let folder = match (messages.contains("Second one"), done) {
            (_, 0) => "beds",
            (false, 1) => "fix",
            _ => return orbs::Reply::Text("Done.".to_owned()),
        };
        orbs::Reply::Call(install(folder).0.to_owned(), install(folder).1)
    });
    let (mut app, _) = launch(&fixture, provider);
    // Holds the second install, the fix, until you let it go on.
    let (calls, held) = (Mutex::new(0), Arc::new((Mutex::new(false), Condvar::new())));
    let gate = held.clone();
    app.set_ai_tool_gate(Some(Arc::new(move |tool: &str| {
        if tool != "install_plugin" {
            return;
        }
        let turn = {
            let mut calls = calls.lock().unwrap();
            *calls += 1;
            *calls
        };
        if turn == 2 {
            let open = gate.0.lock().unwrap();
            drop(gate.1.wait_while(open, |open| !*open).unwrap());
        }
    })));
    app.ai_chats("tasks").send_to_orb(ORB, "Build it.").unwrap();
    plugins::wait_until(&mut app, "it asks", |app| app.ai_tool_prompt().is_some());
    let prompt = app.ai_tool_prompt().unwrap();
    app.answer_ai_approval(&prompt, Some(ApprovalScope::Once))
        .unwrap();
    let running = |app: &App| row(app, "beds").is_some_and(|row| row.running);
    plugins::wait_until(&mut app, "it installs", running);
    std::thread::sleep(Duration::from_millis(500));
    app.act_on_plugin("beds", PluginAction::Uninstall);
    app.send_to_orb(SECOND, "Second one.").unwrap();
    plugins::wait_until(&mut app, "your run adds it again", running);
    *held.0.lock().unwrap() = true;
    held.1.notify_all();
    assert_eq!(drive(&mut app, 0, None).len(), 1);
    assert_eq!(version(&app, "beds").as_deref(), Some("0.1.0"));
}

/// A plugin you install while a build waits may hold the build's type, so
/// the install starts over, even when that plugin is off.
#[test]
fn a_plugin_installed_meanwhile_keeps_its_types() {
    let fixture = workspace("writes:\n- '*'\n");
    let Some(mine) = build(&fixture, "shape_plugin", "garden", &[PAGES, OWN]) else {
        return;
    };
    shape(&mine, "@types@", "plant");
    let beds = build(&fixture, "shape_plugin", "beds", &[PAGES, OWN]).unwrap();
    shape(&beds, "@types@", "plant");
    let provider = installing("beds");
    let (mut app, _) = launch(&fixture, provider.clone());
    let gate = Gate::at(&mut app, "install_plugin: types read");
    app.send_to_orb(ORB, "Build it.").unwrap();
    gate.wait();
    plugins::install(&mut app, &mine);
    assert!(row(&app, "garden").is_some_and(|row| row.installed && !row.running));
    gate.open();
    assert!(drive(&mut app, 0, None).is_empty());
    assert_eq!(row(&app, "beds"), None);
    let said = told(&provider);
    assert!(said.contains("Another plugin was installed"), "{said}");
}

/// What you send with a message, first or while the run works.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sent {
    Words,
    OwnNote,
    TheirNote,
    File,
    Image,
}

/// Your words and your own notes aren't untrusted content. A file from
/// outside, a note another member last edited and an image are, whether
/// they come with the first message or while the run works, so a fix asks
/// again.
#[test]
fn a_fix_asks_again_after_what_you_attach() {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(4, 4)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let png = png.into_inner();
    let mut wrong = Vec::new();
    for sent in [
        Sent::Words,
        Sent::OwnNote,
        Sent::TheirNote,
        Sent::File,
        Sent::Image,
    ] {
        for during in [false, true] {
            let fixture = workspace("");
            crate::support::write(&fixture.root, "Notes/Beds.md", b"Two rows.\n");
            if build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]).is_none() {
                return;
            }
            let fix = build(&fixture, "hello_plugin", "fix", &[]).unwrap();
            declare(&fix, "beds", "0.2.0", &[PAGES, FORECAST]);
            // Reads each file you point at, then installs, then fixes.
            let provider = orbs::Scripted::new(|request| {
                let called = |tool: &str| {
                    let call = format!(" {tool} {{");
                    let lines = request.messages.iter();
                    lines.map(|line| line.matches(&call).count()).sum::<usize>()
                };
                let path = request.messages.iter().find_map(|line| {
                    let (_, rest) =
                        line.split_once("[Files the person mentioned in this message: ")?;
                    Some(rest.split_once(']')?.0.to_owned())
                });
                match (path, called("install_plugin")) {
                    (Some(path), _) if called("read") == 0 => {
                        orbs::Reply::Call("read".to_owned(), json!({ "path": path }))
                    }
                    (_, 0) => orbs::Reply::Call(install("beds").0.to_owned(), install("beds").1),
                    (_, 1) => orbs::Reply::Call(install("fix").0.to_owned(), install("fix").1),
                    _ => orbs::Reply::Text("Done.".to_owned()),
                }
            });
            let system = crate::support::FakeSystem::new();
            system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
            let mut app = fixture.app_with(system);
            app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
            app.set_ai_client(provider.clone());
            app.save_ai_provider(ai::provider(
                "Local",
                "anthropic",
                "claude-sonnet-5-5",
                None,
            ))
            .unwrap();
            if sent == Sent::TheirNote {
                super::gates::shared_engine(&app, &["Notes/Beds.md"]);
            }
            let say = |app: &mut App, chat: Option<String>| {
                let text = match sent {
                    Sent::OwnNote | Sent::TheirNote => "As in [[Beds]].",
                    _ => "Make it green.",
                };
                let attached = match sent {
                    Sent::File => Some(("soil.txt", b"Clay.\n".as_slice())),
                    Sent::Image => Some(("bed.png", png.as_slice())),
                    _ => None,
                };
                if let Some((name, bytes)) = attached {
                    let path = fixture.outside().join(name);
                    std::fs::write(&path, bytes).unwrap();
                    app.attach_file("tasks", chat.as_deref().unwrap_or(ORB), &path)
                        .unwrap();
                }
                let chats = app.ai_chats("tasks");
                match chat {
                    None => chats.send_to_orb(ORB, text),
                    Some(chat) => chats.send_along(plugin_host::AiRequest {
                        chat,
                        provider: app.ai_providers()[0].id.clone(),
                        message: text.to_owned(),
                        tools: Vec::new(),
                    }),
                }
                .unwrap();
            };
            let gate = Gate::on(&mut app);
            if during {
                let run = app.ai_chats("tasks").send_to_orb(ORB, "Build it.").unwrap();
                gate.wait();
                say(&mut app, Some(run.chat));
            } else {
                say(&mut app, None);
            }
            gate.open();
            let asked = drive(&mut app, 0, Some(ApprovalScope::Once));
            assert_eq!(app.orb_runs(ORB, 9).unwrap().len(), 1, "one run took it");
            assert_eq!(version(&app, "beds").as_deref(), Some("0.2.0"));
            let last = provider.requests().pop().unwrap().messages.join("\n");
            assert!(
                last.contains(if matches!(sent, Sent::OwnNote | Sent::TheirNote) {
                    "As in"
                } else {
                    "Make it green."
                }),
                "{last}"
            );
            assert_eq!(last.contains("| image "), sent == Sent::Image, "{last}");
            let trusted = matches!(sent, Sent::Words | Sent::OwnNote);
            if asked.len() != if trusted { 1 } else { 2 } {
                wrong.push((sent, during, asked.len()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// What the chat's first message had the AI do.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Before {
    /// It read a note of yours.
    OwnNote,
    Search,
    TextFile,
    Pdf,
    /// It searched, then Noura quit and opened again.
    Relaunch,
    /// It searched, then a summary took the messages' place.
    Summary,
    /// It searched and changed a note, which you undid.
    Undone,
    /// It searched and had nothing to report, so its messages stay out of
    /// later requests.
    Quiet,
    /// It read a note of yours, and its record is damaged or gone.
    DamagedRecord,
    NoRecord,
}

/// Answers the message that says "Build" with an install and a fix, and
/// any other as `before` says.
fn two_messages(before: Before) -> Arc<orbs::Scripted> {
    orbs::Scripted::new(move |request| {
        let start = request
            .messages
            .iter()
            .rposition(|line| line.starts_with("user: Look") || line.starts_with("user: Build"))
            .unwrap();
        let done = request.messages[start..]
            .iter()
            .filter(|line| line.starts_with("tool: result"))
            .count();
        let asked = &request.messages[start];
        let attached = asked
            .split_once("[Files the person mentioned in this message: ")
            .and_then(|(_, rest)| Some(rest.split_once(']')?.0.to_owned()));
        let search = ("web_search", json!({ "query": "tomato care" }));
        let calls = if asked.starts_with("user: Build") {
            vec![install("beds"), install("fix")]
        } else {
            match before {
                Before::OwnNote | Before::DamagedRecord | Before::NoRecord => {
                    vec![("read", json!({ "path": "Notes/Beds.md" }))]
                }
                Before::TextFile | Before::Pdf => {
                    vec![("read", json!({ "path": attached.unwrap() }))]
                }
                Before::Undone => vec![
                    (
                        "write",
                        json!({ "path": "Orbs/Builder/New.md", "content": "Two." }),
                    ),
                    search,
                ],
                _ => vec![search],
            }
        };
        match calls.get(done) {
            Some((tool, arguments)) => orbs::Reply::Call((*tool).to_owned(), arguments.clone()),
            None if before == Before::Quiet => orbs::Reply::Text("HEARTBEAT_OK".to_owned()),
            None => orbs::Reply::Text("Done.".to_owned()),
        }
    })
}

/// A message after a run ends starts a new run, which gets what the runs
/// before it read. What was untrusted then still is, so a fix asks again
/// and the first question says why. A chat that read only your own notes
/// asks once.
#[test]
fn a_fix_asks_again_after_what_the_chat_read_before() {
    let mut wrong = Vec::new();
    for before in [
        Before::OwnNote,
        Before::Search,
        Before::TextFile,
        Before::Pdf,
        Before::Relaunch,
        Before::Summary,
        Before::Undone,
        Before::Quiet,
        Before::DamagedRecord,
        Before::NoRecord,
    ] {
        let fixture = workspace("");
        crate::support::write(&fixture.root, "Notes/Beds.md", b"Two rows.\n");
        if build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]).is_none() {
            return;
        }
        let fix = build(&fixture, "hello_plugin", "fix", &[]).unwrap();
        declare(&fix, "beds", "0.2.0", &[PAGES, FORECAST]);
        let provider = two_messages(before);
        let (mut app, _) = launch(&fixture, provider.clone());
        app.set_web_client(Arc::new(FakeWebClient(FakeWeb::new())));
        let attached = match before {
            Before::TextFile => Some(("soil.txt", b"Clay.\n".to_vec())),
            Before::Pdf => Some(("soil.pdf", crate::pdf_viewer::numbered_pages(2))),
            _ => None,
        };
        if let Some((name, bytes)) = attached {
            let path = fixture.outside().join(name);
            std::fs::write(&path, bytes).unwrap();
            app.attach_file("tasks", ORB, &path).unwrap();
        }
        let run = app
            .ai_chats("tasks")
            .send_to_orb(ORB, "Look it up.")
            .unwrap();
        let asked = drive(&mut app, 0, Some(ApprovalScope::Once));
        // The Orb asks before it writes.
        assert!(
            before == Before::Undone || asked.is_empty(),
            "{before:?}: {asked:?}"
        );
        let (record, _) = orbs::run_files(&fixture.root).remove(0);
        let record = fixture.root.join(record);
        match before {
            Before::Relaunch => {
                drop(app);
                app = launch(&fixture, provider.clone()).0;
            }
            Before::Summary => {
                let engine = app.workspace_engine().unwrap();
                let read = engine.read_chat(&run.chat).unwrap();
                engine
                    .append_chat_context_summary(local_core::AppendChatContextSummaryInput {
                        chat_id: run.chat.clone(),
                        run_id: run.id.clone(),
                        summarizes_through_message_id: read.messages.last().unwrap().id.clone(),
                        content: "They grow tomatoes.".to_owned(),
                        epoch: None,
                        expected_chat_revision: read.chat.revision,
                    })
                    .unwrap();
            }
            Before::Undone => {
                assert!(fixture.exists("Orbs/Builder/New.md"));
                assert!(app.ai_chats("chat").undo_run(&run.id).unwrap().undone);
                assert!(!fixture.exists("Orbs/Builder/New.md"));
            }
            Before::DamagedRecord => std::fs::write(&record, "---\nid: [\n---\n").unwrap(),
            Before::NoRecord => std::fs::remove_file(&record).unwrap(),
            _ => {}
        }
        app.ai_chats("tasks").send_to_orb(ORB, "Build it.").unwrap();
        let asked = settle_build(&mut app, &provider);
        assert_eq!(
            version(&app, "beds").as_deref(),
            Some("0.2.0"),
            "{before:?}"
        );
        let line = asked[0].iter().find(|line| line.starts_with("After "));
        let clean = matches!(before, Before::OwnNote | Before::Quiet);
        if asked.len() != if clean { 1 } else { 2 } || line.is_some() == clean {
            wrong.push((before, asked));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Allow each question once until the build and its fix are in and the Orb
/// is done, whatever the run's record says, and give each one's lines.
fn settle_build(app: &mut App, provider: &orbs::Scripted) -> Vec<Vec<String>> {
    let mut asked = Vec::new();
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(60));
    loop {
        app.poll();
        if let Some(prompt) = app.ai_tool_prompt() {
            asked.push(
                prompt
                    .details
                    .iter()
                    .filter_map(|detail| match detail {
                        app_core::AiToolDetail::Sentence(text) => Some(text.clone()),
                        _ => None,
                    })
                    .collect(),
            );
            app.answer_ai_approval(&prompt, Some(ApprovalScope::Once))
                .unwrap();
            continue;
        }
        let fixed = provider.requests().iter().any(|request| {
            let lines = request.messages.iter().rev();
            let last = lines
                .clone()
                .take_while(|line| !line.starts_with("user: Build"));
            last.filter(|line| line.starts_with("tool: result")).count() == 2
        });
        let working = app.orbs().is_ok_and(|orbs| {
            orbs.iter()
                .any(|orb| orb.id == ORB && orb.state == app_core::AiOrbState::Working)
        });
        if fixed && !working {
            return asked;
        }
        assert!(Instant::now() < deadline, "the run never ended: {asked:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// An image's mark is only in the run's record, so a record that got
/// damaged or went before the fix counts as untrusted too. Without the
/// record Noura can't tell a clean run either, so that asks as well.
#[test]
fn a_fix_asks_again_without_a_readable_record() {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(4, 4)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let png = png.into_inner();
    let mut wrong = Vec::new();
    for image in [true, false] {
        for gone in [true, false] {
            let fixture = workspace("");
            if build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST]).is_none() {
                return;
            }
            let fix = build(&fixture, "hello_plugin", "fix", &[]).unwrap();
            declare(&fix, "beds", "0.2.0", &[PAGES, FORECAST]);
            let provider = two_messages(Before::OwnNote);
            let system = crate::support::FakeSystem::new();
            system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
            let mut app = fixture.app_with(system);
            app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
            app.set_ai_client(provider.clone());
            app.save_ai_provider(ai::provider(
                "Local",
                "anthropic",
                "claude-sonnet-5-5",
                None,
            ))
            .unwrap();
            if image {
                let path = fixture.outside().join("bed.png");
                std::fs::write(&path, &png).unwrap();
                app.attach_file("tasks", ORB, &path).unwrap();
            }
            let root = fixture.root.clone();
            let calls = Mutex::new(0);
            app.set_ai_tool_gate(Some(Arc::new(move |tool: &str| {
                if tool != "install_plugin" {
                    return;
                }
                let mut calls = calls.lock().unwrap();
                *calls += 1;
                if *calls == 2 {
                    let record = root.join(&orbs::run_files(&root)[0].0);
                    if gone {
                        std::fs::remove_file(record).unwrap();
                    } else {
                        std::fs::write(record, "---\nid: [\n---\n").unwrap();
                    }
                }
            })));
            app.ai_chats("tasks").send_to_orb(ORB, "Build it.").unwrap();
            let asked = settle_build(&mut app, &provider);
            if asked.len() != 2 {
                wrong.push((image, gone, asked, told(&provider)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
