//! Seam 3: each plugin's store has a memory cap and each call a deadline.
//! A plugin that loops forever, allocates past its cap or panics returns an
//! error to its caller while other plugins keep answering. Its next call
//! runs in a new store, and a plugin that keeps failing stops for the
//! session until you start it again. Reading a plugin's health never waits
//! for its call. Time spent waiting on the network or the disk doesn't
//! count toward the deadline, and a call that waits too long in all fails
//! naming the limit it passed.

use crate::support;
use std::{
    net::IpAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use local_core::{
    HostRequests, TransportRequest, TransportResponse, WebAccessFuture, WebAccessLimits,
    WebTransport,
};
use plugin_host::{
    Backend, Event, FAILURE_WINDOW, FileRead, Limits, MAX_FAILURES, ObjectTypes, PluginError,
    PluginHost, RunningPlugin, Services, Surface, WorkspacePath,
};
use support::plugins::{self, FakeObjects, FakeWorkspace};

const DEADLINE: Duration = Duration::from_millis(500);

fn limits() -> Limits {
    Limits {
        memory_bytes: 32 << 20,
        call_deadline: DEADLINE,
        ..Limits::default()
    }
}

fn misbehave() -> Option<(Arc<RunningPlugin>, [tempfile::TempDir; 2])> {
    let component = plugins::built("misbehave_plugin")?;
    Some(plugins::start(
        "misbehave",
        &component,
        &["name = \"views\"", "name = \"commands\""],
        Services::default(),
        limits(),
    ))
}

#[test]
fn a_plugin_that_loops_forever_stops_at_its_deadline_while_another_plugin_keeps_answering() {
    let (Some((looping, _folders)), Some(probe)) = (misbehave(), plugins::built("probe_plugin"))
    else {
        return;
    };
    let (other, _other_folders) = plugins::running(&probe, &["name = \"views\""], None);
    let started = Instant::now();

    let call = std::thread::spawn(move || looping.render("loop"));
    let mut answers = 0;
    while !call.is_finished() {
        let nodes = other.render("hello").expect("the other plugin answers");
        assert_eq!(plugins::texts(&nodes), ["Probe is running."]);
        answers += 1;
        std::thread::sleep(Duration::from_millis(20));
    }
    let result = call.join().unwrap();

    assert_eq!(result, Err(PluginError::Deadline { deadline: DEADLINE }));
    assert!(started.elapsed() >= DEADLINE, "{:?}", started.elapsed());
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    assert!(answers > 1, "the other plugin answered {answers} times");
}

/// A component whose start function loops forever, so any of its code
/// that runs shows.
const LOOPS_AT_START: &str = r#"
(component
  (core module $m
    (func $spin (loop $again (br $again)))
    (start $spin))
  (core instance $i (instantiate $m)))
"#;

#[test]
fn installing_and_starting_a_plugin_runs_none_of_its_code_until_its_first_call() {
    let component = wat::parse_str(LOOPS_AT_START).unwrap();
    let started = Instant::now();

    let (plugin, _folders) = plugins::start(
        "loops",
        &component,
        &["name = \"views\""],
        Services::default(),
        limits(),
    );

    // Compiling the component and copying files can take longer than the 500 ms
    // call deadline on a busy runner; proving install finished well within 10 s
    // still shows the infinite start function didn't run.
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "installing took {:?}",
        started.elapsed()
    );
    assert_eq!(plugin.health().recent_failures, 0);
    assert_eq!(
        plugin.pages(),
        Err(PluginError::Deadline { deadline: DEADLINE })
    );
}

/// A component built against a later version of the interface, whose clock
/// has a function this Noura doesn't.
const FROM_A_LATER_NOURA: &str = r#"
(component
  (import "noura:plugin/clock@0.1.2"
    (instance (export "next-eclipse" (func (result u64))))))
"#;

#[test]
fn a_plugin_that_uses_a_later_interface_says_so_at_its_first_call_and_stops() {
    let component = wat::parse_str(FROM_A_LATER_NOURA).unwrap();
    let (plugin, _folders) = plugins::start(
        "later",
        &component,
        &["name = \"views\""],
        Services::default(),
        limits(),
    );

    for call in 0..4 {
        let result = plugin.pages();
        assert!(
            matches!(result, Err(PluginError::NeedsNewerNoura(_))),
            "call {call}: {result:?}"
        );
    }
    let health = plugin.health();
    assert!(health.stopped && health.needs_newer_noura, "{health:?}");
    assert_eq!(health.recent_failures, 1, "it isn't tried again");
}

#[test]
fn a_plugin_that_allocates_past_its_cap_fails_with_the_cap() {
    let Some((plugin, _folders)) = misbehave() else {
        return;
    };

    let result = plugin.render("allocate");

    assert_eq!(
        result,
        Err(PluginError::MemoryCap {
            cap_bytes: 32 << 20
        })
    );
}

#[test]
fn a_plugin_that_panics_fails_and_its_next_call_runs_in_a_new_store() {
    let Some((plugin, _folders)) = misbehave() else {
        return;
    };

    let result = plugin.render("panic");

    assert!(matches!(result, Err(PluginError::Call(_))), "{result:?}");
    let nodes = plugin.render("misbehave").expect("a new store answers");
    assert_eq!(plugins::texts(&nodes), ["Still fine."]);
    assert_eq!(plugin.health().recent_failures, 1);
    assert!(!plugin.health().stopped);
}

#[test]
fn a_command_that_loops_returns_an_error_to_the_caller() {
    let Some((plugin, _folders)) = misbehave() else {
        return;
    };

    let result = plugin.run_command("loop", "");

    assert_eq!(result, Err(PluginError::Deadline { deadline: DEADLINE }));
}

#[test]
fn reading_a_plugins_health_doesnt_wait_for_its_call() {
    let Some((plugin, _folders)) = misbehave() else {
        return;
    };
    let looping = plugin.clone();
    let call = std::thread::spawn(move || looping.render("loop"));
    std::thread::sleep(DEADLINE / 5);

    let asked = Instant::now();
    let health = plugin.health();
    let took = asked.elapsed();

    assert!(
        !call.is_finished(),
        "the call ended before the health check"
    );
    assert!(took < DEADLINE / 5, "the health check took {took:?}");
    assert_eq!(health.recent_failures, 0);
    assert_eq!(
        call.join().unwrap(),
        Err(PluginError::Deadline { deadline: DEADLINE })
    );
    assert_eq!(plugin.health().recent_failures, 1);
}

#[test]
fn a_plugin_that_keeps_failing_stops_until_it_is_started_again() {
    let Some((plugin, _folders)) = misbehave() else {
        return;
    };

    for _ in 0..MAX_FAILURES {
        assert!(matches!(plugin.render("panic"), Err(PluginError::Call(_))));
    }

    assert!(plugin.health().stopped);
    assert_eq!(plugin.render("misbehave"), Err(PluginError::Stopped));
    assert_eq!(plugin.pages(), Err(PluginError::Stopped));

    plugin.restart();

    assert_eq!(
        plugins::texts(&plugin.render("misbehave").unwrap()),
        ["Still fine."]
    );
    assert_eq!(plugin.health().recent_failures, 0);
    assert!(FAILURE_WINDOW >= Duration::from_secs(10));
}

/// Answers every request after a pause longer than the call deadline.
struct SlowServer;

impl WebTransport for SlowServer {
    fn resolve<'a>(&'a self, _host: &'a str, _port: u16) -> WebAccessFuture<'a, Vec<IpAddr>> {
        Box::pin(async { Ok(vec!["93.184.215.14".parse().unwrap()]) })
    }

    fn send(&self, _request: TransportRequest) -> WebAccessFuture<'_, TransportResponse> {
        Box::pin(async {
            std::thread::sleep(DEADLINE * 3);
            Ok(TransportResponse {
                status: 200,
                headers: Vec::new(),
                body: b"late".to_vec(),
            })
        })
    }
}

/// The probe under `limits`, sending its requests to a [`SlowServer`].
fn slow_probe(probe: &[u8], limits: Limits) -> (Arc<RunningPlugin>, [tempfile::TempDir; 2]) {
    let requests = HostRequests::new(Arc::new(SlowServer), WebAccessLimits::default()).unwrap();
    plugins::start(
        "probe",
        probe,
        &[
            "name = \"views\"",
            "name = \"network\"\nhosts = [\"api.example.com\"]",
        ],
        Services {
            network: Some(Arc::new(requests)),
            ..Services::default()
        },
        limits,
    )
}

#[test]
fn time_spent_waiting_for_the_network_doesnt_count_toward_the_deadline() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (plugin, _folders) = slow_probe(&probe, limits());

    let nodes = plugin
        .render("fetch:https://api.example.com/slow")
        .expect("the call outlives its deadline while it waits");

    assert_eq!(
        plugins::texts(&nodes),
        ["status 200 url https://api.example.com/slow body late"]
    );
}

#[test]
fn time_spent_reading_and_writing_workspace_files_doesnt_count_toward_the_deadline() {
    let (Some(probe), Some(recipes)) = (
        plugins::built("probe_plugin"),
        plugins::built("recipes_plugin"),
    ) else {
        return;
    };
    // Each read and write takes three deadlines, as on a busy disk.
    let slow_disk = DEADLINE * 3;
    let workspace = Arc::new(FakeWorkspace {
        files: vec![FileRead {
            path: WorkspacePath::new("Plan.md").unwrap(),
            bytes: b"Grow tomatoes".to_vec(),
            revision: "rev-plan".into(),
        }],
        delay: slow_disk,
        ..FakeWorkspace::default()
    });
    let (reader, _reader_folders) = plugins::start(
        "probe",
        &probe,
        &["name = \"views\"", "name = \"workspace-read\""],
        Services {
            workspace: Some(workspace),
            ..Services::default()
        },
        limits(),
    );
    let types = ObjectTypes::new();
    let objects = Arc::new(FakeObjects {
        delay: slow_disk,
        ..FakeObjects::default()
    });
    let (writer, _writer_folders) = plugins::start(
        "recipes",
        &recipes,
        &["name = \"object-types\"", "name = \"views\""],
        Services {
            objects: Some(objects.clone()),
            types,
            ..Services::default()
        },
        limits(),
    );
    writer.register_object_types().unwrap();

    let read = reader
        .render("read-file:Plan.md")
        .expect("the read outlives the deadline while the disk works");
    writer
        .handle_event(
            "recipes",
            &Event::Pressed("create|recipe|Soup|-|{}|Simmer.".into()),
        )
        .expect("the write outlives the deadline while the disk works");

    assert_eq!(
        plugins::texts(&read),
        ["file Plan.md revision rev-plan text Grow tomatoes"]
    );
    assert_eq!(objects.calls(), ["create recipe Soup"]);
    let page = plugins::texts(&writer.render("recipes").unwrap());
    assert!(
        page.iter()
            .any(|line| line.contains("recipe_01jbcdefghjkmnpqrstvwxyz0a")),
        "{page:?}"
    );
    assert_eq!(reader.health().recent_failures, 0);
    assert_eq!(writer.health().recent_failures, 0);
}

#[test]
fn a_call_that_waits_past_its_whole_call_limit_fails_naming_that_limit() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    // The server answers after three deadlines, past the call's limit of
    // two, though the plugin's own work stays far under one.
    let max_call_time = DEADLINE * 2;
    let (plugin, _folders) = slow_probe(
        &probe,
        Limits {
            max_call_time,
            ..limits()
        },
    );

    let result = plugin.render("fetch:https://api.example.com/slow");

    assert_eq!(
        result,
        Err(PluginError::Deadline {
            deadline: max_call_time
        })
    );
}

/// A component whose start function traps immediately on instantiation.
const TRAPS_AT_START: &str = r#"
(component
  (core module $m
    (func $trap unreachable)
    (start $trap))
  (core instance $i (instantiate $m)))
"#;

#[test]
fn a_failing_render_surfaces_pass_counts_as_one_failure_until_three_passes_stop_the_plugin() {
    let component = wat::parse_str(TRAPS_AT_START).unwrap();
    let (plugin, _folders) = plugins::start(
        "traps",
        &component,
        &[
            "name = \"views\"",
            "name = \"inbox-sections\"",
            "name = \"settings\"",
        ],
        Services::default(),
        limits(),
    );
    let surfaces = [
        Surface::Page("main".into()),
        Surface::Sidebar("main".into()),
        Surface::InboxSection("inbox".into()),
        Surface::Settings,
    ];

    for pass in 1..=MAX_FAILURES {
        let drawn = plugin.render_surfaces(&surfaces);
        assert_eq!(drawn.len(), surfaces.len());
        assert!(
            drawn
                .iter()
                .all(|result| matches!(result, Err(PluginError::Instantiate(_)))),
            "pass {pass}: {drawn:?}"
        );
        let health = plugin.health();
        assert_eq!(health.recent_failures, pass, "pass {pass}: {health:?}");
        assert_eq!(
            health.stopped,
            pass == MAX_FAILURES,
            "pass {pass}: {health:?}"
        );
    }

    let after_stop = plugin.render_surfaces(&surfaces);
    assert_eq!(after_stop.len(), surfaces.len());
    assert!(
        after_stop
            .iter()
            .all(|result| matches!(result, Err(PluginError::Stopped))),
        "{after_stop:?}"
    );
    assert_eq!(plugin.health().recent_failures, MAX_FAILURES);
}

#[test]
fn render_surfaces_short_circuits_after_a_runtime_call_failure_and_reuses_linked_component() {
    let Some((plugin, _folders)) = misbehave() else {
        return;
    };
    let surfaces = [
        Surface::Page("panic".into()),
        Surface::Page("panic".into()),
        Surface::Page("panic".into()),
        Surface::Page("misbehave".into()),
    ];

    // One pass with multiple surfaces records only a single strike even when
    // the first surface traps, and subsequent passes can still recover or
    // accumulate strikes across separate passes.
    let drawn = plugin.render_surfaces(&surfaces);
    assert_eq!(drawn.len(), surfaces.len());
    assert!(
        drawn
            .iter()
            .all(|result| matches!(result, Err(PluginError::Call(_)))),
        "{drawn:?}"
    );
    assert_eq!(plugin.health().recent_failures, 1);
    assert!(!plugin.health().stopped);

    // Next call starts a fresh store reusing the cached pre-linked component.
    let nodes = plugin.render("misbehave").expect("a new store answers");
    assert_eq!(plugins::texts(&nodes), ["Still fine."]);
    assert_eq!(plugin.health().recent_failures, 1);
}

#[test]
fn plugin_host_uses_backend_limits_by_default_and_honors_with_limits() {
    let library = tempfile::tempdir().unwrap();
    let default_host = PluginHost::new(library.path()).unwrap();
    assert_eq!(
        default_host.limits(),
        Limits::for_backend(Backend::default_for_host())
    );

    let shared_host = PluginHost::shared(library.path()).unwrap();
    assert_eq!(
        shared_host.limits(),
        Limits::for_backend(Backend::default_for_host())
    );

    let custom = Limits {
        call_deadline: Duration::from_millis(250),
        ..Limits::default()
    };
    let custom_host = PluginHost::with_limits(library.path(), custom).unwrap();
    assert_eq!(custom_host.limits(), custom);
}
