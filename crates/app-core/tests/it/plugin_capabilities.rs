//! Seam 1: what running plugins add through the plugins service, against
//! a real workspace folder and app data: what they open, and in which
//! window, commands in the command palette, Inbox sections, pages in
//! Settings and tools; the capabilities, hosts and targets you revoke; the
//! plugins that ship with Noura, and the checks each package's smoke run
//! makes on them and on the collaboration sandbox; and plugins that loop,
//! outgrow their memory or keep failing, which stop without holding up a
//! window.

use crate::support;
use std::time::{Duration, Instant};

use app_core::{
    App, CapabilityLine, CommandSource, Grant, PluginAction, PluginEvent, PluginPlace, PluginTool,
    SHIPPED_PLUGINS, ShippedProblem, ViewKind, ViewNode, check_shipped_plugins, command_id,
    settings_section,
};
use support::{
    Fixture,
    plugins::{self, PluginFolder},
    settle,
};

fn probe(capabilities: &[&str]) -> Option<PluginFolder> {
    plugins::folder_for("probe_plugin", "probe", capabilities)
}

fn misbehave(capabilities: &[&str]) -> Option<PluginFolder> {
    plugins::folder_for("misbehave_plugin", "misbehave", capabilities)
}

/// What the probe heard: its events page, one line per event, command or
/// tool call.
fn events(app: &App) -> Vec<String> {
    plugins::texts(app, "plugin:probe:events").expect("the events page draws")
}

/// The text nodes under `node`, in order.
fn texts_of(node: &ViewNode) -> Vec<String> {
    let mut texts = Vec::new();
    if let ViewKind::Text(text) = &node.kind {
        texts.push(text.clone());
    }
    for child in &node.children {
        texts.extend(texts_of(child));
    }
    texts
}

/// The Inbox's plugin sections as (title, their text lines or why they
/// couldn't draw).
fn sections(app: &App) -> Vec<(String, Result<Vec<String>, String>)> {
    app.inbox(&app.plugin_frame())
        .sections
        .into_iter()
        .map(|section| {
            let content =
                std::sync::Arc::unwrap_or_clone(section.content).map(|view| texts_of(view.root()));
            (section.title, content)
        })
        .collect()
}

fn rail_titles(app: &App) -> Vec<String> {
    app.rail().iter().map(|page| page.title.clone()).collect()
}

fn palette_labels(app: &App) -> Vec<String> {
    app.palette_matches()
        .into_iter()
        .map(|command| command.label)
        .collect()
}

/// Poll until `done` holds, for up to 20 seconds, without waiting for
/// plugin work to finish.
fn poll_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(app) {
        app.poll();
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_plugin_opens_its_page_only_in_the_window_you_acted_in_and_never_while_it_draws() {
    let Some(folder) = probe(&["name = \"views\""]) else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "probe");
    let mut other = app.new_window().expect("a second window opens");
    settle(&mut other);
    let events_page = "plugin:probe:events";

    // Drawing a view answers nothing you did.
    assert_eq!(
        plugins::texts(&app, "plugin:probe:opens"),
        Ok(vec![
            "draw open error failed Noura opens things only when you act.".to_owned()
        ])
    );
    assert_ne!(app.current_page(), events_page);
    assert_ne!(other.current_page(), events_page);

    app.send_plugin_event(
        &PluginPlace::Page("plugin:probe:hello".to_owned()),
        &PluginEvent::Pressed("open-page:events".to_owned()),
    );
    settle(&mut app);
    settle(&mut other);

    assert_eq!(events(&app), ["hello open ok"]);
    assert_eq!(app.current_page(), events_page);
    assert_ne!(other.current_page(), events_page);
}

#[test]
fn a_plugin_command_shows_in_the_palette_with_its_title_and_runs_in_the_plugin_until_it_turns_off()
{
    let Some(folder) = probe(&["name = \"views\"", "name = \"commands\""]) else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "probe");
    assert!(app.run_command(
        command_id::COMMAND_PALETTE,
        CommandSource::Menu,
        Instant::now()
    ));

    app.set_palette_query("say hello");
    assert_eq!(palette_labels(&app), ["Say hello"]);
    // Commands the probe offers only to other plugins stay out.
    app.set_palette_query("describe");
    assert!(palette_labels(&app).is_empty());
    app.set_palette_query("say hello");
    assert!(app.run_palette_selection(Instant::now()));
    settle(&mut app);

    assert_eq!(events(&app), ["command say-hello"]);

    assert!(app.act_on_plugin("probe", PluginAction::SetEnabled(false)));
    assert!(
        app.commands()
            .iter()
            .all(|command| command.label != "Say hello")
    );
}

#[test]
fn a_plugin_section_draws_in_the_inbox_while_the_plugin_is_on_and_hears_presses() {
    let Some(folder) = probe(&["name = \"views\"", "name = \"inbox-sections\""]) else {
        return;
    };
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "probe");

    assert_eq!(
        sections(&app),
        [(
            "Probe section".to_owned(),
            Ok(vec!["Section probe is running.".to_owned()])
        )]
    );
    let section = &app.inbox(&app.plugin_frame()).sections[0];
    assert_eq!(
        (section.plugin_id.as_str(), section.section_id.as_str()),
        ("probe", "probe")
    );
    app.send_plugin_event(
        &PluginPlace::Inbox {
            plugin: "probe".to_owned(),
            section: "probe".to_owned(),
        },
        &PluginEvent::Pressed("press".to_owned()),
    );
    settle(&mut app);
    assert_eq!(events(&app), ["inbox probe pressed press"]);

    assert!(app.act_on_plugin("probe", PluginAction::SetEnabled(false)));
    assert!(sections(&app).is_empty());
    assert_eq!(app.inbox(&app.plugin_frame()).recent.len(), 1);
}

#[test]
fn a_section_that_fails_or_runs_past_its_deadline_shows_an_error_in_its_own_place_while_the_rest_draws()
 {
    let (Some(good), Some(slow)) = (
        probe(&["name = \"views\"", "name = \"inbox-sections\""]),
        misbehave(&["name = \"views\"", "name = \"inbox-sections\""]),
    ) else {
        return;
    };
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    // Each draw of the looping section is a failure, and three stop the
    // plugin. Another plugin's start draws it again, so it goes last.
    plugins::install_and_enable(&mut app, good.path(), "probe");
    plugins::install_and_enable(&mut app, slow.path(), "misbehave");

    let shown = sections(&app);

    assert_eq!(shown.len(), 3, "{shown:?}");
    let error_in = |title: &str| {
        shown
            .iter()
            .find(|(shown_title, _)| shown_title == title)
            .unwrap_or_else(|| panic!("{title} has its place"))
            .1
            .clone()
            .expect_err("the section shows an error")
    };
    let reason = error_in("Looping section");
    assert!(reason.contains("time limit of 1 second"), "{reason}");
    let reason = error_in("Broken section");
    assert!(reason.contains("lists child 7"), "{reason}");
    assert!(shown.contains(&(
        "Probe section".to_owned(),
        Ok(vec!["Section probe is running.".to_owned()])
    )));
    assert_eq!(app.inbox(&app.plugin_frame()).recent.len(), 1);
}

#[test]
fn a_plugin_page_in_settings_draws_from_nodes_hears_presses_and_noura_stores_no_values() {
    let Some(folder) = probe(&["name = \"views\"", "name = \"settings\""]) else {
        return;
    };
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "probe");
    let section = "plugin-settings:probe";
    let plugin_data = || {
        plugins::files_under(&fixture.app_data.path().join("plugins"))
            .into_iter()
            .map(|file| {
                let bytes = std::fs::read(fixture.app_data.path().join("plugins").join(&file));
                (file, bytes.unwrap())
            })
            .collect::<Vec<_>>()
    };
    let workspace = fixture.snapshot();
    let stored = plugin_data();

    // Plugin settings live inside Plugins rather than cluttering the main
    // Settings sidebar, while remaining searchable and directly openable.
    let sidebar: Vec<String> = app
        .settings_sections()
        .into_iter()
        .flat_map(|(_, sections)| sections)
        .map(|section| section.id.clone())
        .collect();
    assert!(!sidebar.contains(&section.to_owned()), "{sidebar:?}");
    app.open_settings_at(section);
    assert_eq!(app.settings().unwrap().section, settings_section::PLUGINS);
    assert_eq!(
        app.settings().unwrap().plugin_details.as_deref(),
        Some("probe")
    );
    app.set_settings_query("Probe");
    let searched: Vec<(String, String)> = app
        .matching_settings_sections()
        .into_iter()
        .flat_map(|(_, sections)| sections)
        .map(|section| (section.id.clone(), section.title.clone()))
        .collect();
    assert!(
        searched.contains(&(section.to_owned(), "Probe settings".to_owned())),
        "{searched:?}"
    );
    let texts = |app: &App| {
        texts_of(
            app.plugin_frame()
                .settings(section)
                .cloned()
                .unwrap()
                .unwrap()
                .root(),
        )
    };
    assert_eq!(texts(&app), ["Pressed 0 times"]);

    app.send_plugin_event(
        &PluginPlace::Settings(section.to_owned()),
        &PluginEvent::Pressed("count".to_owned()),
    );
    settle(&mut app);

    assert_eq!(texts(&app), ["Pressed 1 times"]);
    assert_eq!(fixture.snapshot(), workspace);
    assert_eq!(plugin_data(), stored);

    assert!(app.act_on_plugin("probe", PluginAction::SetEnabled(false)));
    assert_eq!(
        app.settings().unwrap().section,
        settings_section::PLUGINS,
        "Settings stays on Plugins"
    );
    assert!(
        app.settings_sections()
            .iter()
            .flat_map(|(_, sections)| sections)
            .all(|known| known.id != section)
    );
}

#[test]
fn plugin_tools_list_while_the_plugin_is_on_and_arguments_that_fail_the_schema_never_reach_it() {
    let Some(folder) = probe(&["name = \"views\"", "name = \"tools\""]) else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "probe");

    let tools = app.plugin_tools();
    assert_eq!(
        tools
            .iter()
            .map(|tool| tool.name.as_str())
            .collect::<Vec<_>>(),
        ["echo", "widen"]
    );
    let PluginTool {
        plugin_id,
        name,
        description,
        input_schema,
        read_only,
        effect,
        words,
        ..
    } = &tools[0];
    // The probe's manifest names no tool under read-only, and the probe
    // says nothing of what its tool does.
    assert!(!read_only);
    assert_eq!(*effect, None);
    assert_eq!(*words, None);
    assert_eq!(
        (plugin_id.as_str(), name.as_str(), description.as_str()),
        ("probe", "echo", "Repeats the text it gets.")
    );
    assert!(
        input_schema.contains("\"required\":[\"text\"]"),
        "{input_schema}"
    );

    for arguments in [
        r#"{"text": 5}"#,
        "{}",
        r#"{"text": "hi", "more": 1}"#,
        "not json",
    ] {
        let error = app
            .call_plugin_tool("probe", "echo", arguments)
            .expect_err(arguments);
        assert_eq!(error.code, "plugin_tool_arguments_invalid", "{arguments}");
    }
    let error = app
        .call_plugin_tool("probe", "echo", r#"{"text": 5}"#)
        .unwrap_err();
    assert!(error.message.contains("/text"), "{}", error.message);
    settle(&mut app);
    assert!(events(&app).is_empty(), "{:?}", events(&app));

    assert_eq!(
        app.call_plugin_tool("probe", "echo", r#"{"text":"hi"}"#),
        Ok(r#"{"text":"hi"}"#.to_owned())
    );
    settle(&mut app);
    assert_eq!(events(&app), [r#"tool echo {"text":"hi"}"#]);

    assert!(app.act_on_plugin("probe", PluginAction::SetEnabled(false)));
    assert!(app.plugin_tools().is_empty());
    assert_eq!(
        app.call_plugin_tool("probe", "echo", r#"{"text":"hi"}"#)
            .unwrap_err()
            .code,
        "plugin_tool_unknown"
    );
}

fn line(name: &str, description: &str, grant: Grant) -> CapabilityLine {
    CapabilityLine {
        name: name.into(),
        description: description.into(),
        grant,
    }
}

fn capability(name: &str, description: &str) -> CapabilityLine {
    line(name, description, Grant::Capability(name.into()))
}

#[test]
fn the_plugins_page_lists_each_approval_and_a_revoked_one_takes_effect_on_the_next_call() {
    let Some(folder) = probe(&[
        "name = \"workspace-read\"",
        "name = \"views\"",
        "name = \"network\"\nhosts = [\"api.example.com\"]",
        "name = \"commands\"\ntargets = [\"tasks\"]",
        "name = \"tools\"",
    ]) else {
        return;
    };
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "probe");
    let row = |app: &App| {
        app.plugins()
            .into_iter()
            .find(|row| row.id == "probe")
            .unwrap()
    };
    assert_eq!(
        row(&app).approved,
        [
            capability(
                "workspace-read",
                "Read the files and folders in your workspace."
            ),
            capability("views", "Add pages to the sidebar."),
            line(
                "network",
                "Connect to api.example.com.",
                Grant::Host("api.example.com".into())
            ),
            capability(
                "commands",
                "Add commands to search and let other plugins run them."
            ),
            line(
                "commands",
                "Run the commands the tasks plugin offers.",
                Grant::Target("tasks".into())
            ),
            capability("tools", "Offer tools that AI assistants can use."),
        ]
    );
    let workspace = |app: &App| plugins::texts(app, "plugin:probe:workspace").unwrap();
    assert!(
        workspace(&app)[0].starts_with("file Plan.md"),
        "{:?}",
        workspace(&app)
    );

    assert!(app.act_on_plugin(
        "probe",
        PluginAction::Revoke(Grant::Capability("workspace-read".into()))
    ));
    settle(&mut app);

    let lines = workspace(&app);
    assert!(
        lines
            .iter()
            .all(|line| line == "error capability-not-declared workspace-read"),
        "{lines:?}"
    );
    let probe_row = row(&app);
    assert!(
        probe_row
            .approved
            .iter()
            .all(|line| line.name != "workspace-read")
    );
    assert_eq!(
        probe_row.revoked,
        [capability(
            "workspace-read",
            "Read the files and folders in your workspace."
        )]
    );

    // A host and a target go one at a time.
    assert!(app.act_on_plugin(
        "probe",
        PluginAction::Revoke(Grant::Host("api.example.com".into()))
    ));
    assert!(app.act_on_plugin("probe", PluginAction::Revoke(Grant::Target("tasks".into()))));
    let approved: Vec<Grant> = row(&app)
        .approved
        .into_iter()
        .map(|line| line.grant)
        .collect();
    assert!(!approved.contains(&Grant::Host("api.example.com".into())));
    assert!(!approved.contains(&Grant::Target("tasks".into())));
    assert!(approved.contains(&Grant::Capability("commands".into())));

    // Revoking a registration capability takes away what the plugin
    // registered under it.
    assert!(!app.plugin_tools().is_empty());
    assert!(app.act_on_plugin(
        "probe",
        PluginAction::Revoke(Grant::Capability("tools".into()))
    ));
    assert!(app.plugin_tools().is_empty());
    assert!(app.act_on_plugin(
        "probe",
        PluginAction::Revoke(Grant::Capability("views".into()))
    ));
    settle(&mut app);
    assert_eq!(rail_titles(&app), ["Files"]);
    assert!(
        app.plugin_frame()
            .page("plugin:probe:workspace")
            .cloned()
            .is_none()
    );

    // The revocations stay on this device, and you can allow one again.
    drop(app);
    let mut app = fixture.app();
    assert_eq!(rail_titles(&app), ["Files"]);
    assert!(app.act_on_plugin(
        "probe",
        PluginAction::Allow(Grant::Capability("views".into()))
    ));
    settle(&mut app);
    assert!(rail_titles(&app).contains(&"Workspace".to_owned()));
    assert_eq!(
        workspace(&app)[0],
        "error capability-not-declared workspace-read"
    );
}

/// The hello plugin's manifest with `version` and a network host it
/// didn't declare before.
fn wider_hello(version: &str) -> String {
    format!(
        "{}\n[[capabilities]]\nname = \"network\"\nhosts = [\"api.example.com\"]\n",
        plugins::HELLO_MANIFEST.replacen(
            "version = \"0.1.0\"",
            &format!("version = \"{version}\""),
            1
        )
    )
}

/// Whether the probe's `echo` tool runs in a chat without asking.
fn echo_read_only(app: &App) -> Option<bool> {
    app.plugin_tools()
        .into_iter()
        .find(|tool| tool.plugin_id == "probe" && tool.name == "echo")
        .map(|tool| tool.read_only)
}

#[test]
fn a_read_only_tool_runs_without_asking_only_while_you_approve_it() {
    let Some(folder) = probe(&[
        "name = \"views\"",
        "name = \"tools\"\nread-only = [\"echo\"]",
    ]) else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "probe");
    let echo = line(
        "tools",
        "Let AI use its “echo” tool without asking you.",
        Grant::ReadOnly("echo".into()),
    );
    let probe_row = |app: &App| {
        app.plugins()
            .into_iter()
            .find(|row| row.id == "probe")
            .unwrap()
    };
    assert!(probe_row(&app).approved.contains(&echo));
    assert_eq!(echo_read_only(&app), Some(true));

    // The manifest still claims it, but you took it back: it asks.
    assert!(app.act_on_plugin(
        "probe",
        PluginAction::Revoke(Grant::ReadOnly("echo".into()))
    ));
    plugins::wait_until(&mut app, "the tool asks again", |app| {
        echo_read_only(app) == Some(false)
    });
    assert_eq!(probe_row(&app).revoked, std::slice::from_ref(&echo));

    // Allowing it alone gives nothing while the plugin may offer no tools.
    let tools = Grant::Capability("tools".into());
    assert!(app.act_on_plugin("probe", PluginAction::Revoke(tools.clone())));
    settle(&mut app);
    assert!(app.act_on_plugin("probe", PluginAction::Allow(Grant::ReadOnly("echo".into()))));
    settle(&mut app);
    assert_eq!(echo_read_only(&app), None);
    // Allowing tools again leaves the read-only tool to allow on its own.
    assert!(app.act_on_plugin("probe", PluginAction::Allow(tools)));
    plugins::wait_until(&mut app, "the tools come back", |app| {
        echo_read_only(app) == Some(false)
    });
    assert_eq!(probe_row(&app).revoked, std::slice::from_ref(&echo));

    assert!(app.act_on_plugin("probe", PluginAction::Allow(Grant::ReadOnly("echo".into()))));
    plugins::wait_until(&mut app, "the tool runs without asking", |app| {
        echo_read_only(app) == Some(true)
    });
    assert!(probe_row(&app).revoked.is_empty());
}

/// A folder of the plugins that ship with Noura, holding the hello plugin
/// with `manifest`.
fn shipped_hello_with(manifest: &str) -> Option<tempfile::TempDir> {
    let hello = plugins::built("hello_plugin")?;
    let shipped = tempfile::tempdir().unwrap();
    let folder = shipped.path().join("hello");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
    std::fs::write(folder.join("hello_plugin.wasm"), hello).unwrap();
    Some(shipped)
}

/// A folder of the plugins that ship with Noura, holding the hello plugin.
fn shipped_with_hello() -> Option<tempfile::TempDir> {
    shipped_hello_with(plugins::HELLO_MANIFEST)
}

fn hello_row(app: &App) -> app_core::PluginRow {
    app.plugins()
        .into_iter()
        .find(|row| row.id == "hello")
        .expect("hello has a row")
}

fn hello_capabilities() -> Vec<CapabilityLine> {
    vec![
        capability(
            "workspace-read",
            "Read the files and folders in your workspace.",
        ),
        capability("views", "Add pages to the sidebar."),
    ]
}

fn network_line() -> CapabilityLine {
    line(
        "network",
        "Connect to api.example.com.",
        Grant::Host("api.example.com".into()),
    )
}

#[test]
fn shipped_plugins_install_approved_and_run_with_no_screen() {
    let Some(shipped) = shipped_with_hello() else {
        return;
    };
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(true)));

    app.set_shipped_plugins(shipped.path().to_owned());
    settle(&mut app);

    assert_eq!(rail_titles(&app), ["Files", "Hello"]);
    let row = hello_row(&app);
    assert!(row.shipped && row.installed && row.running, "{row:?}");
    assert_eq!(row.approved, hello_capabilities());
    assert!(row.revoked.is_empty() && row.update.is_empty(), "{row:?}");

    // The next launch keeps it as it is.
    drop(app);
    let mut app = fixture.app();
    app.set_shipped_plugins(shipped.path().to_owned());
    settle(&mut app);
    assert_eq!(rail_titles(&app), ["Files", "Hello"]);

    // One you uninstall stays uninstalled.
    assert!(app.act_on_plugin("hello", PluginAction::Uninstall));
    drop(app);
    let mut app = fixture.app();
    app.set_shipped_plugins(shipped.path().to_owned());
    settle(&mut app);
    assert!(!hello_row(&app).installed);
    assert_eq!(rail_titles(&app), ["Files"]);
    drop(app);

    // Another device installs it at launch too.
    let root = fixture.root.clone();
    let fresh = tempfile::tempdir().unwrap();
    let mut app = App::launch(fresh.path());
    app.set_shipped_plugins(shipped.path().to_owned());
    app.open_folder(root);
    settle(&mut app);
    assert_eq!(rail_titles(&app), ["Files", "Hello"]);
}

#[test]
fn a_shipped_plugin_recorded_from_a_folder_that_moved_updates_from_the_new_build() {
    let (Some(old), Some(new)) = (
        shipped_with_hello(),
        shipped_hello_with(&wider_hello("0.2.0")),
    ) else {
        return;
    };
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(true)));
    app.set_shipped_plugins(old.path().to_owned());
    settle(&mut app);
    assert!(app.act_on_plugin(
        "hello",
        PluginAction::Revoke(Grant::Capability("views".into()))
    ));
    drop(app);
    // The earlier build of Noura is gone, with its plugins folder.
    drop(old);

    let mut app = fixture.app();
    app.set_shipped_plugins(new.path().to_owned());
    settle(&mut app);

    let row = hello_row(&app);
    let folder = new.path().join("hello");
    assert_eq!(row.folder.as_deref(), folder.to_str(), "{row:?}");
    assert_eq!(row.version.as_deref(), Some("0.2.0"));
    // What the new build adds is approved, and what you revoked stays
    // revoked.
    assert_eq!(
        row.approved,
        [hello_capabilities()[0].clone(), network_line()]
    );
    assert_eq!(row.revoked, [hello_capabilities()[1].clone()]);
    assert!(row.update.is_empty() && row.running, "{row:?}");

    // The next launch reads the same folder and changes nothing.
    drop(app);
    let mut app = fixture.app();
    app.set_shipped_plugins(new.path().to_owned());
    settle(&mut app);
    assert_eq!(hello_row(&app), row);
}

#[test]
fn a_new_shipped_build_runs_at_once_while_you_develop_it() {
    let Some(shipped) = shipped_with_hello() else {
        return;
    };
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(true)));
    app.develop_shipped_plugins(shipped.path().to_owned());
    settle(&mut app);

    std::fs::write(
        shipped.path().join("hello/plugin.toml"),
        wider_hello("0.2.0"),
    )
    .unwrap();

    plugins::wait_until(&mut app, "the new build installs", |app| {
        hello_row(app).version.as_deref() == Some("0.2.0")
    });
    let row = hello_row(&app);
    assert!(row.approved.contains(&network_line()), "{row:?}");
    assert!(row.update.is_empty() && row.running, "{row:?}");
}

/// apt and dnf replace the plugins inside the app while it runs, and so can
/// an update on macOS. The version that runs keeps its own plugins, and the
/// one that starts next takes the new ones from the same folder.
#[test]
fn a_shipped_build_replaced_while_noura_runs_waits_for_the_next_launch() {
    let Some(shipped) = shipped_with_hello() else {
        return;
    };
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    assert!(app.act_on_plugin("hello", PluginAction::SetEnabled(true)));
    app.set_shipped_plugins(shipped.path().to_owned());
    settle(&mut app);
    // This launch finds the plugin installed from this folder already, as
    // most launches do.
    drop(app);
    let mut app = fixture.app();
    app.set_shipped_plugins(shipped.path().to_owned());
    settle(&mut app);
    let before = hello_row(&app);
    assert!(before.running, "{before:?}");

    std::fs::write(
        shipped.path().join("hello/plugin.toml"),
        wider_hello("0.2.0"),
    )
    .unwrap();
    // Four times as long as a watcher waits before it looks itself.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < until {
        app.poll();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    settle(&mut app);
    assert_eq!(hello_row(&app), before);

    drop(app);
    let mut app = fixture.app();
    app.set_shipped_plugins(shipped.path().to_owned());
    settle(&mut app);
    let row = hello_row(&app);
    assert_eq!(row.version.as_deref(), Some("0.2.0"), "{row:?}");
    assert!(row.approved.contains(&network_line()), "{row:?}");
    assert!(row.update.is_empty() && row.running, "{row:?}");
}

/// The plugins folder a package holds, as
/// `scripts/build-shipped-plugins.sh` lays it out.
fn shipped_with_first_party_plugins() -> Option<tempfile::TempDir> {
    let shipped = tempfile::tempdir().unwrap();
    let manifests = [
        (
            "calendar",
            include_str!("../../../plugins/calendar/plugin.toml"),
        ),
        ("tasks", include_str!("../../../plugins/tasks/plugin.toml")),
    ];
    for (id, manifest) in manifests {
        let library = format!("{id}_plugin");
        let folder = shipped.path().join(id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("plugin.toml"), manifest).unwrap();
        std::fs::write(
            folder.join(format!("{library}.wasm")),
            plugins::built(&library)?,
        )
        .unwrap();
    }
    Some(shipped)
}

#[test]
fn a_package_ships_tasks_and_calendar_and_each_installs_at_launch() {
    let Some(shipped) = shipped_with_first_party_plugins() else {
        return;
    };

    assert_eq!(check_shipped_plugins(Some(shipped.path())), []);

    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    app.set_shipped_plugins(shipped.path().to_owned());
    settle(&mut app);

    let installed: Vec<_> = app
        .plugins()
        .into_iter()
        .filter(|row| row.installed && row.shipped)
        .map(|row| row.name)
        .collect();
    assert_eq!(installed, SHIPPED_PLUGINS.map(|(_, name)| name));
    assert_eq!(rail_titles(&app), ["Files", "Tasks", "Calendar"]);
    // They install approved, so their read-only tools never ask.
    plugins::wait_until(&mut app, "the tools register", |app| {
        app.plugin_tools()
            .iter()
            .any(|tool| tool.read_only && tool.plugin_id == "tasks" && tool.name == "list")
    });
}

/// A new workspace starts with Tasks and Calendar. Speech shows nothing
/// until you turn on Dictation or Transcription, and each plugin you turn
/// on later works at once, with no restart.
#[test]
fn a_new_workspace_runs_two_plugins_and_the_others_start_when_turned_on() {
    let Some(shipped) = shipped_with_first_party_plugins() else {
        return;
    };
    let fixture = Fixture::new(&[(
        "Projects/Garden/Garden.md",
        b"---\nid: project_01j00000000000000000000001\ntype: project\nschema_version: 1\ntitle: Garden\nstatus: active\ncreated: 2026-08-27T12:00:00Z\nupdated: 2026-08-27T12:00:00Z\n---\n",
    )]);
    let Some(archives) = plugins::first_party_archives() else {
        return;
    };
    let github = app_core::fake_github::FakeGitHub::new();
    let pinned = archives
        .iter()
        .map(|(id, bytes)| app_core::PinnedArchive::of(id, bytes))
        .collect();
    let files = archives
        .into_iter()
        .map(|(id, bytes)| (app_core::PinnedArchive::file_name(id), bytes))
        .collect();
    github.publish("lobbystack/noura", "v1.0.0", files);
    let mut app = fixture.app();
    app.set_plugin_release_transport(github);
    app.set_plugin_downloads(app_core::PluginDownloads::new("1.0.0", pinned, None).unwrap());
    app.set_shipped_plugins(shipped.path().to_owned());
    settle(&mut app);

    assert_eq!(rail_titles(&app), ["Files", "Tasks", "Calendar"]);
    let running = |app: &App| -> Vec<String> {
        let rows = app.plugins().into_iter().filter(|row| row.running);
        rows.map(|row| row.id).collect()
    };
    assert_eq!(running(&app), ["calendar", "tasks"]);
    assert_eq!(app.global_shortcuts(), []);
    assert_eq!(app.speech_shortcuts(), []);
    assert_eq!(app.tray_menu(), []);

    // Only Transcription is on, so the Speech settings are on its page,
    // and Dictation's shortcut isn't among them.
    assert!(app.act_on_plugin("transcription", PluginAction::Add));
    settle(&mut app);
    assert_eq!(
        app.speech_settings_plugin().as_deref(),
        Some("transcription")
    );
    let owners = |app: &App| -> std::collections::BTreeSet<String> {
        let shortcuts = app.speech_shortcuts().into_iter();
        shortcuts.map(|shortcut| shortcut.plugin).collect()
    };
    assert_eq!(owners(&app), ["transcription".to_owned()].into());
    plugins::wait_until(&mut app, "Transcription's menu", |app| {
        app.tray_menu()
            .iter()
            .any(|menu| menu.plugin == "transcription")
    });

    assert!(app.act_on_plugin("dictation", PluginAction::Add));
    settle(&mut app);
    assert_eq!(app.speech_settings_plugin().as_deref(), Some("dictation"));
    assert!(owners(&app).contains("dictation"));
    plugins::wait_until(&mut app, "Dictation's menu", |app| {
        app.tray_menu()
            .iter()
            .any(|menu| menu.plugin == "dictation")
    });
    let tray = app.tray_menu();
    assert_eq!(
        tray.iter()
            .map(|menu| menu.plugin.as_str())
            .collect::<Vec<_>>(),
        ["transcription", "dictation"]
    );
    assert_eq!(
        tray[0]
            .entries
            .iter()
            .map(|entry| entry.label.as_str())
            .collect::<Vec<_>>(),
        ["Record Meeting"]
    );
    assert_eq!(
        tray[1]
            .entries
            .iter()
            .filter(|entry| entry.parent.is_none())
            .map(|entry| entry.label.as_str())
            .collect::<Vec<_>>(),
        ["Paste Last", "Speech Model"]
    );
    assert!(
        tray.iter()
            .flat_map(|menu| menu.entries.iter())
            .all(|entry| !entry.label.starts_with("Language"))
    );

    for id in ["dictation", "transcription"] {
        assert!(app.act_on_plugin(id, PluginAction::SetEnabled(false)));
        settle(&mut app);
    }
    assert_eq!(app.global_shortcuts(), []);
    assert_eq!(app.tray_menu(), []);

    // Projects joins Tasks, which keeps running.
    assert!(app.act_on_plugin("projects", PluginAction::SetEnabled(true)));
    settle(&mut app);
    assert_eq!(
        rail_titles(&app),
        ["Files", "Tasks", "Calendar", "Projects"]
    );
    assert_eq!(running(&app), ["calendar", "projects", "tasks"]);
}

#[test]
fn a_package_that_lacks_a_plugin_or_breaks_one_fails_the_check() {
    let names = |problems: &[ShippedProblem]| -> Vec<&str> {
        problems.iter().map(|problem| problem.name).collect()
    };
    assert_eq!(
        names(&check_shipped_plugins(None)),
        SHIPPED_PLUGINS.map(|(_, name)| name)
    );
    let Some(shipped) = shipped_with_first_party_plugins() else {
        return;
    };
    std::fs::remove_dir_all(shipped.path().join("tasks")).unwrap();
    std::fs::write(shipped.path().join("calendar/calendar_plugin.wasm"), b"no").unwrap();

    let problems = check_shipped_plugins(Some(shipped.path()));

    assert_eq!(names(&problems), ["Calendar", "Tasks"], "{problems:?}");
    assert!(
        problems[0].reason.contains("calendar_plugin.wasm"),
        "{problems:?}"
    );
    // A second folder for another plugin's ID doesn't pass as the first.
    let Some(shipped) = shipped_with_first_party_plugins() else {
        return;
    };
    std::fs::remove_dir_all(shipped.path().join("tasks")).unwrap();
    std::fs::rename(
        shipped.path().join("calendar"),
        shipped.path().join("tasks"),
    )
    .unwrap();
    let problems = check_shipped_plugins(Some(shipped.path()));
    assert_eq!(names(&problems), ["Calendar", "Tasks"], "{problems:?}");
    assert_eq!(problems[1].reason, "its folder holds calendar");
}

#[test]
fn a_shipped_plugin_that_compiles_and_fails_to_start_fails_the_check() {
    let Some(shipped) = shipped_with_first_party_plugins() else {
        return;
    };
    let traps = wat::parse_str(
        r#"(component
             (core module $m
               (func $start unreachable)
               (start $start))
             (core instance (instantiate $m)))"#,
    )
    .unwrap();
    std::fs::write(shipped.path().join("calendar/calendar_plugin.wasm"), traps).unwrap();

    let problems = check_shipped_plugins(Some(shipped.path()));

    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].name, "Calendar");
    assert!(
        problems[0].reason.starts_with("the plugin failed to start"),
        "{problems:?}"
    );
}

#[test]
fn the_collaboration_sandbox_runs_for_the_smoke_check() {
    assert_eq!(app_core::check_collab_sandbox(), Ok(()));
}

/// A plugin built for a later Noura isn't broken, so Noura doesn't say it
/// failed or offer to try it again.
#[test]
fn a_plugin_that_uses_a_later_interface_says_it_needs_a_newer_noura() {
    use app_core::i18n::Lang;

    let component = wat::parse_str(
        r#"(component
             (import "noura:plugin/clock@0.1.2"
               (instance (export "next-eclipse" (func (result u64))))))"#,
    )
    .unwrap();
    let folder = PluginFolder::new(
        &plugins::manifest("later", "plugin.wasm", &["name = \"views\""]),
        "plugin.wasm",
        &component,
    );
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, folder.path(), "later");
    settle(&mut app);

    let row = app
        .plugins()
        .into_iter()
        .find(|row| row.id == "later")
        .unwrap();
    assert!(row.enabled && !row.running && !row.failed, "{row:?}");
    let problem = row.problem.expect("it says why");
    assert_eq!(problem, "This plugin needs a newer version of Noura.");
    assert_eq!(
        Lang::from_tag("fr").message(&problem),
        "Cette extension nécessite une version plus récente de Noura."
    );
    assert_eq!(
        Lang::from_tag("es").message(&problem),
        "Este complemento necesita una versión más reciente de Noura."
    );
}

#[test]
fn a_plugin_that_loops_allocates_or_panics_fails_alone_and_windows_keep_polling_until_it_stops() {
    let (Some(hello), Some(bad)) = (PluginFolder::hello(), misbehave(&["name = \"views\""])) else {
        return;
    };
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, hello.path(), "hello");
    plugins::install_and_enable(&mut app, bad.path(), "misbehave");
    let page = "plugin:misbehave:misbehave";
    let count = |app: &App| plugins::texts(app, plugins::HELLO_PAGE).unwrap()[1].clone();

    // The press returns at once, and the window keeps polling while the
    // plugin loops on its own thread.
    let pressed = Instant::now();
    app.send_plugin_event(
        &PluginPlace::Page(page.to_owned()),
        &PluginEvent::Pressed("loop".to_owned()),
    );
    assert!(pressed.elapsed() < Duration::from_millis(500));
    app.send_plugin_event(
        &PluginPlace::Page(plugins::HELLO_PAGE.to_owned()),
        &PluginEvent::Pressed("add-one".to_owned()),
    );
    let mut slowest = Duration::ZERO;
    poll_until(&mut app, "the hello plugin answers", |app| {
        count(app) == "Count: 1"
    });
    assert!(
        app.is_plugin_work_pending(),
        "the hello plugin answered while the other one still looped"
    );
    while app.is_plugin_work_pending() {
        let polled = Instant::now();
        app.poll();
        slowest = slowest.max(polled.elapsed());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        slowest < Duration::from_millis(250),
        "a poll took {slowest:?}"
    );
    let reason = plugins::texts(&app, page).expect_err("the page says why");
    assert!(reason.contains("time limit of 1 second"), "{reason}");

    app.send_plugin_event(
        &PluginPlace::Page(page.to_owned()),
        &PluginEvent::Pressed("allocate".to_owned()),
    );
    settle(&mut app);
    let reason = plugins::texts(&app, page).expect_err("the page says why");
    assert!(reason.contains("256 MB"), "{reason}");
    assert_eq!(count(&app), "Count: 1");

    // A third failure within a minute stops the plugin for the session.
    app.send_plugin_event(
        &PluginPlace::Page(page.to_owned()),
        &PluginEvent::Pressed("panic".to_owned()),
    );
    settle(&mut app);

    let row = app
        .plugins()
        .into_iter()
        .find(|row| row.id == "misbehave")
        .unwrap();
    assert!(row.failed && !row.running, "{row:?}");
    assert!(row.problem.is_some());
    assert!(row.enabled, "the workspace still lists it as enabled");
    let manifest: local_core::WorkspaceManifest =
        serde_yaml_ng::from_slice(&fixture.read(".noura/workspace.yaml")).unwrap();
    assert!(manifest.enabled_plugins.contains(&"misbehave".to_owned()));
    assert!(!rail_titles(&app).contains(&"Misbehave".to_owned()));
    app.send_plugin_event(
        &PluginPlace::Page(plugins::HELLO_PAGE.to_owned()),
        &PluginEvent::Pressed("add-one".to_owned()),
    );
    settle(&mut app);
    assert_eq!(count(&app), "Count: 2");

    assert!(app.act_on_plugin("misbehave", PluginAction::Restart));
    settle(&mut app);

    assert_eq!(
        plugins::texts(&app, page),
        Ok(vec!["Still fine.".to_owned()])
    );
    let row = app
        .plugins()
        .into_iter()
        .find(|row| row.id == "misbehave")
        .unwrap();
    assert!(
        row.running && !row.failed && row.problem.is_none(),
        "{row:?}"
    );
}

#[test]
fn a_plugin_that_keeps_failing_in_calls_from_another_plugin_shows_as_failed_in_settings() {
    let (Some(caller), Some(bad)) = (
        probe(&[
            "name = \"views\"",
            "name = \"commands\"\ntargets = [\"misbehave\"]",
        ]),
        misbehave(&["name = \"views\"", "name = \"commands\""]),
    ) else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    plugins::install_and_enable(&mut app, caller.path(), "probe");
    plugins::install_and_enable(&mut app, bad.path(), "misbehave");

    // Only the probe runs jobs of its own: each press calls the misbehave
    // plugin's `loop` command, which runs past its deadline.
    for _ in 0..3 {
        app.send_plugin_event(
            &PluginPlace::Page("plugin:probe:hello".to_owned()),
            &PluginEvent::Pressed("call:misbehave/loop:".to_owned()),
        );
        settle(&mut app);
    }

    assert_eq!(
        events(&app),
        ["hello call error failed The misbehave plugin failed while running loop."; 3]
    );
    let row = app
        .plugins()
        .into_iter()
        .find(|row| row.id == "misbehave")
        .unwrap();
    assert!(row.failed && !row.running, "{row:?}");
    assert_eq!(
        row.problem.as_deref(),
        Some("It failed too often and stopped for this session.")
    );
    assert!(row.enabled);
    assert!(!rail_titles(&app).contains(&"Misbehave".to_owned()));
}

#[test]
fn a_failing_refresh_pass_records_one_failure_and_three_passes_stop_the_plugin() {
    let component = wat::parse_str(
        r#"(component
             (core module $m
               (func $trap unreachable)
               (start $trap))
             (core instance $i (instantiate $m)))"#,
    )
    .unwrap();
    let folder = PluginFolder::new(
        &plugins::manifest(
            "traps",
            "plugin.wasm",
            &[
                "name = \"object-types\"",
                "name = \"views\"",
                "name = \"commands\"",
                "name = \"inbox-sections\"",
                "name = \"settings\"",
                "name = \"tools\"",
            ],
        ),
        "plugin.wasm",
        &component,
    );
    let fixture = Fixture::new(&[("Plan.md", b"# Plan\n")]);
    let mut app = fixture.app();
    let row = |app: &App| {
        app.plugins()
            .into_iter()
            .find(|row| row.id == "traps")
            .unwrap()
    };

    // Refresh #1 (on enable): despite holding six capabilities, the pass
    // aborts after the first store failure instead of burning all three
    // strikes immediately — and still surfaces a retryable problem instead
    // of leaving the plugin stuck on an empty spinner.
    plugins::install_and_enable(&mut app, folder.path(), "traps");
    settle(&mut app);
    let after_first = row(&app);
    assert!(
        after_first.running && !after_first.failed,
        "first refresh pass should not stop the plugin: {after_first:?}"
    );
    assert!(
        after_first.problem.is_some() && !after_first.needs_newer_noura,
        "first failing refresh pass must report a retryable problem: {after_first:?}"
    );
    assert!(
        app.plugin_frame().pages().is_empty(),
        "trapping plugin should not register pages"
    );

    // Refresh #2 (locale change triggers Job::Refresh): second strike,
    // still not stopped.
    app.set_language(app_core::LanguageChoice::Fr);
    settle(&mut app);
    let after_second = row(&app);
    assert!(
        after_second.running && !after_second.failed,
        "second refresh pass should not stop the plugin: {after_second:?}"
    );

    // Refresh #3: third separate failing pass stops the plugin.
    app.set_language(app_core::LanguageChoice::Es);
    settle(&mut app);
    let after_third = row(&app);
    assert!(
        after_third.failed && !after_third.running,
        "third refresh pass should stop the plugin: {after_third:?}"
    );
    assert_eq!(
        after_third.problem.as_deref(),
        Some("It failed too often and stopped for this session.")
    );
}
