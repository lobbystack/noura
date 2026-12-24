//! Plugins compiled with the real compiler, from the starter and the
//! command in the guide the AI reads. `main.rs` leaves this module out on
//! Windows.

use std::{io::Write, path::PathBuf, sync::Arc};

use app_core::{App, CommandHost, PluginPlace};
use plugin_host::Event;
use serde_json::json;

use super::ai_plugins::{calling, launch, row, send, told, with_chat, workspace};
use crate::support::{Fixture, ai, orbs::Scripted, plugins};

/// The commands a model runs to build version `version` of a plugin that
/// counts how often you press its button, from the starter in
/// `$NOURA_DOCS`, as the guide says.
fn build_command(version: &str, extra: &str) -> String {
    format!(
        r#"set -e
mkdir -p "$NOURA_SCRATCH/counter/src" "$NOURA_SCRATCH/counter/dist"
cd "$NOURA_SCRATCH/counter"
cp -f "$NOURA_DOCS/examples/plugin-js/src/entry.js" "$NOURA_DOCS/plugins/js/"*.js src/
cat > plugin.toml <<'END'
id = "counter"
name = "Counter"
version = "{version}"
interface-version = "0.1.1"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
{extra}
END
cat > src/plugin.js <<'END'
import {{ draw, el }} from './tree.js';
let presses = 0;
// The engine has no TextDecoder, and a count isn't text.
const said = (text) => new TextDecoder().decode(new TextEncoder().encode(text));
export const view = {{
	pages: () => [{{ id: 'main', title: 'Counter' }}],
	render: () =>
		draw(
			el('root', 'panel', 'Counter {version}', [
				// A list among the children counts as the nodes it holds.
				[el('count', 'section', {{ title: said(`Pressed ${{presses}} times — été`), count: '0/1' }})],
				el('add', 'button', 'Add one'),
			]),
		),
	handleEvent: (page, event) => {{
		if (event.tag === 'pressed' && event.val === 'add') presses += 1;
	}},
}};
END
componentize-qjs --wit "$NOURA_DOCS/plugins/js/wit/plugin.wit" --world plugin \
  --js src/entry.js --module-root src --sync --stub-wasi --opt-size --output dist/plugin.wasm
"#
    )
}

/// The page of the plugin `counter`, in words.
fn counter(app: &App) -> String {
    format!("{:?}", app.plugin_frame().page("plugin:counter:main"))
}

/// The real plugin compiler, or none when this computer has none and
/// nothing requires it.
fn compiler() -> Option<PathBuf> {
    let Some(bin) = std::env::var_os("NOURA_TEST_COMPONENTIZE_QJS")
        .map(PathBuf::from)
        .filter(|path| path.is_file())
    else {
        let how = "run `npm ci` in sdk/typescript and set NOURA_TEST_COMPONENTIZE_QJS to its \
                   node_modules/.bin/componentize-qjs";
        let required = ["CI", "NOURA_REQUIRE_PLUGINS"].iter().any(|name| {
            std::env::var(name).is_ok_and(|value| !["", "0", "false"].contains(&value.as_str()))
        });
        assert!(!required, "this test compiled nothing: {how}");
        // Written past the test harness, which shows what a passing test
        // prints to nobody.
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED a real plugin build, which compiled nothing: {how}"
        );
        return None;
    };
    Some(bin)
}

/// Let the app's commands run the plugin compiler `bin`.
fn compile_with(app: &mut App, bin: &std::path::Path) {
    let tools = bin.parent().unwrap().to_owned();
    let packages = tools.parent().unwrap().to_owned();
    let host = CommandHost::system();
    let make = host.sandbox.clone();
    app.set_command_host(CommandHost {
        sandbox: Arc::new(move |policy, mode| {
            make(
                policy.with_path_entry(&tools).with_read_and_run(&packages),
                mode,
            )
        }),
        ..host
    });
}

/// The starter the guide points at, built by the guide's own commands: it
/// installs at once, and what you add and check is in ordinary files.
#[test]
fn the_guides_starter_builds_and_saves_what_you_add() {
    let Some(bin) = compiler() else {
        return;
    };
    let guide = include_str!("../../docs/plugins/README.md");
    let steps = guide
        .split("```sh\n")
        .find(|part| part.starts_with("set -e\n"))
        .and_then(|part| part.split("```").next())
        .expect("the guide's build command");
    let toml = include_str!("../../docs/examples/plugin-js/plugin.toml");
    let source = include_str!("../../docs/examples/plugin-js/src/plugin.js");
    let command = steps
        .replacen("...\n", toml, 1)
        .replacen("...\n", source, 1)
        .replace("bookmarks", "reading-list");
    let provider = calling(
        vec![
            // Twice, as after a try that failed: the copied files are
            // read-only.
            (
                "bash",
                json!({ "command": format!("{command}\n{command}") }),
            ),
            (
                "install_plugin",
                json!({
                    "folder": "$NOURA_SCRATCH/reading-list",
                    "actions": [
                        { "do": "type", "on": "Add a book", "text": "Emma" },
                        { "do": "check", "on": "Emma" },
                    ],
                }),
            ),
        ],
        "Done.",
    );
    let fixture = workspace("");
    let (mut app, system) = launch(&fixture, provider.clone());
    // It's still the 16th in Toronto.
    system.set_clock("2026-11-17T02:00:00Z", "America/Toronto");
    compile_with(&mut app, &bin);
    if with_chat(&mut app).is_none() {
        return;
    }
    let local = app.ai_providers()[0].id.clone();
    ai::send(&mut app, "Make me a reading list.", &local);
    let page = |app: &App| format!("{:?}", app.plugin_frame().page("plugin:reading-list:main"));
    plugins::wait_until(&mut app, "the page shows", |app| {
        page(app).contains("No books yet")
    });
    assert_eq!(
        app.plugin_frame().icon("plugin:reading-list:main"),
        Some(app_core::PageIcon::Book)
    );
    plugins::wait_until(&mut app, "the chat answers", |app| {
        ai::lines(app).iter().any(|line| line.contains("Done."))
    });
    // The trial's book stayed in its own workspace.
    let answer = told(&provider);
    for part in ["Item [x]", "Emma", "Finished: Today"] {
        assert!(answer.contains(part), "{answer}");
    }
    assert!(!fixture.root.join("Readings").exists());
    let place = PluginPlace::Page("plugin:reading-list:main".to_owned());
    app.send_plugin_event(
        &place,
        &Event::Changed(app_core::Field {
            node: "add".to_owned(),
            value: app_core::InputValue::Text("Dune".to_owned()),
        }),
    );
    plugins::wait_until(&mut app, "the book shows", |app| page(app).contains("Dune"));
    let file = fixture.root.join("Readings/Dune.md");
    let saved = || std::fs::read_to_string(&file).unwrap();
    let id = saved()
        .lines()
        .find_map(|line| line.strip_prefix("id: ").map(str::to_owned))
        .unwrap();
    app.send_plugin_event(
        &place,
        &Event::Checked(app_core::PluginCheck {
            node: "books".to_owned(),
            item: id,
            checked: true,
        }),
    );
    plugins::wait_until(&mut app, "the book is finished", |app| {
        page(app).contains("Finished: Today")
    });
    assert!(saved().contains("finished: 2026-11-16"), "{}", saved());
}

/// The starter with `from` replaced by `to`, compiled and installed by a
/// chat that types a book in it first.
fn changed_starter(
    bin: &std::path::Path,
    from: &str,
    to: &str,
) -> Option<(Fixture, App, Arc<Scripted>)> {
    let guide = include_str!("../../docs/plugins/README.md");
    let steps = guide
        .split("```sh\n")
        .find(|part| part.starts_with("set -e\n"))
        .and_then(|part| part.split("```").next())
        .expect("the guide's build command");
    let source = include_str!("../../docs/examples/plugin-js/src/plugin.js");
    assert!(source.contains(from));
    let command = steps
        .replacen(
            "...\n",
            include_str!("../../docs/examples/plugin-js/plugin.toml"),
            1,
        )
        .replacen("...\n", &source.replace(from, to), 1)
        .replace("bookmarks", "reading-list");
    let provider = calling(
        vec![
            ("bash", json!({ "command": command })),
            (
                "install_plugin",
                json!({
                    "folder": "$NOURA_SCRATCH/reading-list",
                    "actions": [{ "do": "type", "on": "Add a book", "text": "Emma" }],
                }),
            ),
        ],
        "Done.",
    );
    let fixture = workspace("");
    let (mut app, _) = launch(&fixture, provider.clone());
    compile_with(&mut app, bin);
    with_chat(&mut app)?;
    let local = app.ai_providers()[0].id.clone();
    ai::send(&mut app, "Make me a reading list.", &local);
    plugins::wait_until(&mut app, "the chat answers", |app| {
        ai::lines(app).iter().any(|line| line.contains("Done."))
    });
    Some((fixture, app, provider))
}

/// A page that draws while it's empty and fails with something in it never
/// reaches the person, and the model reads the plugin's own error.
#[test]
fn a_build_that_breaks_once_used_does_not_install() {
    let Some(bin) = compiler() else {
        return;
    };
    let Some((fixture, app, provider)) = changed_starter(
        &bin,
        "JSON.parse(object.properties).finished ?? undefined",
        "JSON.parse(object.properties).history.length",
    ) else {
        return;
    };
    let said = told(&provider);
    for part in [
        "nothing changed",
        "TypeError",
        "'length' of undefined",
        "Emma",
        "No books yet",
        "5 more tries",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(row(&app, "reading-list").is_none());
    assert!(!fixture.root.join("Readings").exists());
}

/// What an engine lacks is named before anything runs.
#[test]
fn a_build_that_needs_a_browser_is_refused_with_the_name() {
    let Some(bin) = compiler() else {
        return;
    };
    let Some((_fixture, app, provider)) = changed_starter(
        &bin,
        "trashObject(event.val.slice('trash-'.length));",
        "setTimeout(() => trashObject(event.val), 10);",
    ) else {
        return;
    };
    let said = told(&provider);
    assert!(said.contains("`setTimeout` (line "), "{said}");
    assert!(row(&app, "reading-list").is_none());
}

/// A chat and an Orb each write a plugin, compile it in the sandbox,
/// install it, and update it, and its page answers you each time. The
/// sandbox for commands isn't there on every Windows CI runs on.
#[test]
fn a_real_build_installs_works_and_updates() {
    let Some(bin) = compiler() else {
        return;
    };
    for by_orb in [false, true] {
        let fixture = workspace("");
        let build = |version: &str, extra: &str| {
            calling(
                vec![
                    ("bash", json!({ "command": build_command(version, extra) })),
                    (
                        "install_plugin",
                        json!({
                            "folder": "$NOURA_SCRATCH/counter",
                            "actions": [{ "do": "press", "on": "Add one" }],
                        }),
                    ),
                ],
                "Done.",
            )
        };
        let provider = build("0.1.0", "");
        let (mut app, _) = launch(&fixture, provider.clone());
        compile_with(&mut app, &bin);
        let chat = with_chat(&mut app);
        assert!(by_orb || chat.is_some(), "build the Chat plugin first");
        let run = |app: &mut App, version: &str, provider: &Arc<Scripted>| {
            app.set_ai_client(provider.clone());
            if by_orb {
                assert!(send(app, None).is_empty());
            } else {
                let local = app.ai_providers()[0].id.clone();
                ai::send(app, "Build it.", &local);
            }
            plugins::wait_until(app, "the install answers", |_| {
                let mut requests = provider.requests().into_iter();
                requests.any(|request| {
                    let results = request.messages.iter();
                    results
                        .filter(|line| line.starts_with("tool: result"))
                        .count()
                        == 2
                })
            });
            assert!(
                told(provider).contains("\"enabled\":true"),
                "{}",
                told(provider)
            );
            plugins::wait_until(app, "the page shows", |app| {
                counter(app).contains(&format!("Counter {version}"))
                    && counter(app).contains("Pressed 0 times — été (0/1)")
            });
            let place = PluginPlace::Page("plugin:counter:main".to_owned());
            app.send_plugin_event(&place, &Event::Pressed("add".to_owned()));
            plugins::wait_until(app, "it counts", |app| {
                counter(app).contains("Pressed 1 times")
            });
            assert!(row(app, "counter").unwrap().built_by_ai);
        };
        run(&mut app, "0.1.0", &provider);
        if !by_orb {
            plugins::wait_until(&mut app, "the first run ends", |app| {
                ai::lines(app).iter().any(|line| line.contains("Done."))
            });
        }
        assert!(
            told(&provider).contains("\"status\":\"installed\""),
            "{}",
            told(&provider)
        );
        run(&mut app, "0.2.0", &build("0.2.0", ""));
        assert_eq!(
            row(&app, "counter").unwrap().version.as_deref(),
            Some("0.2.0")
        );
    }
}

/// The guide's countdown, built as it stands: it counts down on its page
/// and asks for its notification, in the trial and once installed.
#[test]
fn the_guides_countdown_builds_and_draws_by_itself() {
    let Some(bin) = compiler() else {
        return;
    };
    let guide = include_str!("../../docs/plugins/README.md");
    let block = |language: &str, holds: &str| {
        guide
            .split(&format!("```{language}\n"))
            .skip(1)
            .filter_map(|part| part.split("```\n").next())
            .find(|part| part.contains(holds))
            .expect("the guide's block")
    };
    let toml = plugins::manifest(
        "tea",
        "dist/plugin.wasm",
        &["name = \"views\"", "name = \"notifications\""],
    );
    let command = block("sh", "set -e\n")
        .replacen("...\n", &toml, 1)
        .replacen("...\n", block("js", "notifyAfter({"), 1)
        .replace("bookmarks", "tea");
    let press = |on: &str| json!({ "do": "press", "on": on });
    let provider = calling(
        vec![
            ("bash", json!({ "command": command })),
            (
                "install_plugin",
                json!({
                    "folder": "$NOURA_SCRATCH/tea",
                    "actions": [press("Start"), press("Stop"), press("Start")],
                }),
            ),
        ],
        "Done.",
    );
    let fixture = workspace("");
    let (mut app, system) = launch(&fixture, provider.clone());
    system.set_clock("2026-11-17T02:00:00Z", "America/Toronto");
    compile_with(&mut app, &bin);
    if with_chat(&mut app).is_none() {
        return;
    }
    let local = app.ai_providers()[0].id.clone();
    ai::send(&mut app, "Make me a tea timer.", &local);
    let page = "plugin:tea:main";
    let shows = |app: &App| format!("{:?}", app.plugin_frame().page(page));
    plugins::wait_until(&mut app, "the page shows", |app| {
        shows(app).contains("# 4:00")
    });
    plugins::wait_until(&mut app, "the chat answers", |app| {
        ai::lines(app).iter().any(|line| line.contains("Done."))
    });
    assert!(told(&provider).contains("Stop"), "{}", told(&provider));
    assert_eq!(app.plugin_page_redraw(page), None);

    let start = Event::Pressed("start".to_owned());
    app.send_plugin_event(&PluginPlace::Page(page.to_owned()), &start);
    plugins::wait_until(&mut app, "it starts", |app| shows(app).contains("Stop"));
    system.set_clock("2026-11-17T02:00:01Z", "America/Toronto");
    plugins::wait_until(&mut app, "it counts down", |app| {
        app.plugin_page_redraw(page);
        shows(app).contains("# 3:59")
    });
    system.set_clock("2026-11-17T02:05:00Z", "America/Toronto");
    plugins::wait_until(&mut app, "it ends", |app| {
        app.plugin_page_redraw(page);
        shows(app).contains("Tea is ready")
    });
    assert_eq!(app.plugin_page_redraw(page), None);
}
