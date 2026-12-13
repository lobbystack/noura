//! Nested `AGENTS.md` files: a run loads the global file in Noura's app
//! data, then one per folder from the workspace's top down to the folder
//! it works in, each in the prompt as `<project_instructions path="…">`,
//! up to 32 KiB in all. `AGENTS.override.md` takes the place of
//! `AGENTS.md` at its own level. Noura reads them when the run starts, and
//! the chat records which ones it loaded.

use crate::support;
use std::sync::Arc;

use app_core::App;
use serde_json::json;
use support::{
    FakeSystem, Fixture,
    ai::{self, Request},
    orbs::{self, MEETINGS, Reply, Scripted},
};

/// The Meetings Orb, reading the Acme project in `Clients/Acme`, with
/// `files` beside it.
fn fixture(files: &[(&str, &[u8])]) -> Fixture {
    let mut all = orbs::meetings(&["noura__read"], &[], "2026-11-01T10:00:00Z");
    // The Orb reads only Acme's folder.
    let orb = String::from_utf8(all[0].1.clone())
        .unwrap()
        .replace("tools:", "reads:\n- '[[Acme]]'\ntools:");
    all[0].1 = orb.into_bytes();
    all.push((
        "Clients/Acme/Acme.md".to_owned(),
        b"# Acme\n\nThe launch.\n".to_vec(),
    ));
    for (path, bytes) in files {
        all.push(((*path).to_owned(), bytes.to_vec()));
    }
    let files: Vec<(&str, &[u8])> = all
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    Fixture::new(&files)
}

fn app_with(fixture: &Fixture, provider: Arc<Scripted>) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app
}

/// Run the Meetings Orb once and return the requests it sent.
fn run_once(fixture: &Fixture, provider: &Arc<Scripted>) -> (App, Vec<Request>) {
    let mut app = app_with(fixture, provider.clone());
    app.send_to_orb(MEETINGS, "Plan the launch.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    let requests = provider.requests();
    (app, requests)
}

/// The paths of the project instructions `request` carries, in order.
fn loaded(request: &Request) -> Vec<String> {
    request.system[0]
        .split("<project_instructions path=\"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap().to_owned())
        .collect()
}

/// The body of the project instructions for `path` in `request`.
fn body(request: &Request, path: &str) -> String {
    let open = format!("<project_instructions path=\"{path}\">\n");
    let start = request.system[0].find(&open).unwrap() + open.len();
    let end = start
        + request.system[0][start..]
            .find("\n</project_instructions>")
            .unwrap();
    request.system[0][start..end].to_owned()
}

/// The record of the files the run loaded, from the Orb's thread.
fn record(fixture: &Fixture) -> serde_json::Value {
    let files = ai::message_files(&fixture.root);
    let result = files
        .iter()
        .find(|text| {
            ai::frontmatter(text, "kind").as_deref() == Some("tool-result")
                && ai::frontmatter(text, "tool_name").as_deref() == Some("noura__instructions")
        })
        .expect("the thread records the files");
    serde_json::from_str(ai::body(result).trim()).unwrap()
}

fn says_noted() -> Arc<Scripted> {
    Scripted::new(|_| Reply::Text("Noted.".to_owned()))
}

#[test]
fn loads_root_to_working_folder() {
    let fixture = fixture(&[
        ("AGENTS.md", b"Write in French.\n"),
        ("Clients/AGENTS.md", b"Clients come first.\n"),
        ("Clients/Acme/AGENTS.md", b"Acme likes short emails.\n"),
        ("Clients/Other/AGENTS.md", b"Not on the path.\n"),
    ]);
    std::fs::write(fixture.app_data.path().join("AGENTS.md"), "Sign as Ana.\n").unwrap();
    let provider = says_noted();

    let (_app, asked) = run_once(&fixture, &provider);

    assert_eq!(
        loaded(&asked[0]),
        [
            "global",
            "AGENTS.md",
            "Clients/AGENTS.md",
            "Clients/Acme/AGENTS.md"
        ]
    );
    assert_eq!(body(&asked[0], "global"), "Sign as Ana.");
    assert_eq!(
        body(&asked[0], "Clients/Acme/AGENTS.md"),
        "Acme likes short emails."
    );
    assert!(
        orbs::section(&asked[0], "environment")
            .unwrap()
            .contains("Folder: Clients/Acme")
    );
    assert_eq!(
        record(&fixture),
        json!({
            "loaded": [
                { "path": "global" },
                { "path": "AGENTS.md" },
                { "path": "Clients/AGENTS.md" },
                { "path": "Clients/Acme/AGENTS.md" },
            ],
            "dropped": [],
        })
    );
    // The record never reaches the model.
    assert!(asked.iter().all(|request| {
        request
            .messages
            .iter()
            .all(|line| !line.contains("instructions"))
    }));
}

#[test]
fn override_replaces_one_level() {
    let fixture = fixture(&[
        ("AGENTS.md", b"Write in French.\n"),
        ("AGENTS.override.md", b"Write in English.\n"),
        ("Clients/AGENTS.md", b"Clients come first.\n"),
    ]);
    std::fs::write(fixture.app_data.path().join("AGENTS.md"), "Sign as Ana.\n").unwrap();
    std::fs::write(
        fixture.app_data.path().join("AGENTS.override.md"),
        "Sign as Bo.\n",
    )
    .unwrap();
    let provider = says_noted();

    let (_app, asked) = run_once(&fixture, &provider);

    assert_eq!(
        loaded(&asked[0]),
        ["global", "AGENTS.override.md", "Clients/AGENTS.md"]
    );
    assert_eq!(body(&asked[0], "global"), "Sign as Bo.");
    assert_eq!(body(&asked[0], "AGENTS.override.md"), "Write in English.");
}

#[test]
fn the_cap_keeps_the_root_first() {
    let long = "Keep it short. ".repeat(3_000);
    let fixture = fixture(&[
        ("AGENTS.md", b"Write in French.\n"),
        ("Clients/AGENTS.md", long.as_bytes()),
        ("Clients/Acme/AGENTS.md", b"Acme likes short emails.\n"),
    ]);
    let provider = says_noted();

    let (_app, asked) = run_once(&fixture, &provider);

    assert_eq!(loaded(&asked[0]), ["AGENTS.md", "Clients/AGENTS.md"]);
    assert_eq!(body(&asked[0], "AGENTS.md"), "Write in French.");
    let cut = body(&asked[0], "Clients/AGENTS.md");
    assert!(
        cut.ends_with("went past 32 KiB.]"),
        "{}",
        &cut[cut.len() - 80..]
    );
    assert!(cut.len() + "Write in French.".len() <= 32 * 1024);
    assert_eq!(
        record(&fixture),
        json!({
            "loaded": [
                { "path": "AGENTS.md" },
                { "path": "Clients/AGENTS.md", "cut": true },
            ],
            "dropped": ["Clients/Acme/AGENTS.md"],
        })
    );
}

#[test]
fn bad_files_are_skipped() {
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("AGENTS.md"), "From outside.\n").unwrap();
    // A folder outside the workspace never reaches a run through the
    // index; `ai::agents_md`'s own tests cover such a path.
    let cases: [(&str, &str); 4] = [
        ("missing", ""),
        ("empty", ""),
        ("symlink", "symlink_escape"),
        ("not UTF-8", "not_utf8"),
    ];
    for (case, code) in cases {
        let fixture = fixture(&[("AGENTS.md", b"Write in French.\n")]);
        let acme = fixture.root.join("Clients/Acme");
        match case {
            "empty" => std::fs::write(acme.join("AGENTS.md"), "  \n").unwrap(),
            "symlink" => {
                #[cfg(unix)]
                std::os::unix::fs::symlink(
                    outside.path().join("AGENTS.md"),
                    acme.join("AGENTS.md"),
                )
                .unwrap();
                #[cfg(not(unix))]
                continue;
            }
            "not UTF-8" => std::fs::write(acme.join("AGENTS.md"), [0xff, 0xfe, 0x41]).unwrap(),
            _ => {}
        }
        let log = support::logs::Capture::all();
        let provider = says_noted();

        let (_app, asked) = run_once(&fixture, &provider);

        assert_eq!(loaded(&asked[0]), ["AGENTS.md"], "{case}");
        let text = log.text();
        let refused = text.lines().any(|line| {
            line.contains("a run left out an AGENTS.md file") && line.contains("Clients/Acme")
        });
        if code.is_empty() {
            assert!(!refused, "{case}: {text}");
        } else {
            assert!(
                text.lines()
                    .any(|line| line.contains("a run left out an AGENTS.md file")
                        && line.contains(code)
                        && line.contains("Clients/Acme")),
                "{case}: {text}"
            );
        }
    }
}

#[test]
fn files_load_once_per_run() {
    let fixture = fixture(&[("AGENTS.md", b"Write in French.\n")]);
    let root = fixture.root.clone();
    // The model reads a note, and meanwhile someone edits AGENTS.md.
    let provider = Scripted::new(move |request| {
        if orbs::has_result(request) {
            Reply::Text("Noted.".to_owned())
        } else {
            std::fs::write(root.join("AGENTS.md"), "Write in German.\n").unwrap();
            Reply::Call("noura__read".to_owned(), json!({ "link": "Acme" }))
        }
    });
    let mut app = app_with(&fixture, provider.clone());
    app.send_to_orb(MEETINGS, "Plan the launch.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    let asked = provider.requests();
    assert_eq!(asked.len(), 2);
    assert_eq!(body(&asked[0], "AGENTS.md"), "Write in French.");
    assert_eq!(
        asked[1].system, asked[0].system,
        "the run keeps what it read"
    );

    // The next run reads the edit.
    app.send_to_orb(MEETINGS, "And now?").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 2);
    let asked = provider.requests();
    assert_eq!(asked.len(), 3);
    assert_eq!(body(&asked[2], "AGENTS.md"), "Write in German.");
}

#[test]
fn instructions_ignore_reads() {
    let fixture = fixture(&[("AGENTS.md", b"Write in French.\n")]);
    let provider = Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Noted.".to_owned())
        } else {
            Reply::Call("noura__read".to_owned(), json!({ "path": "AGENTS.md" }))
        }
    });
    let mut app = app_with(&fixture, provider.clone());
    app.send_to_orb(MEETINGS, "Read the rules.").unwrap();
    // A read outside the Orb's reads asks first, and you say no.
    let prompt = ai::tool_prompt(&mut app);
    assert_eq!(prompt.call, "call_1");
    app.answer_ai_tool(&prompt, false);
    orbs::wait_for_runs(&mut app, MEETINGS, 1);

    let asked = provider.requests();
    // The Orb's reads leave the file out of its read tool, but its
    // instructions still load.
    assert_eq!(loaded(&asked[0]), ["AGENTS.md"]);
    let refused = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(refused["denied"], true, "{refused}");
    assert!(refused.get("body").is_none(), "{refused}");
}
