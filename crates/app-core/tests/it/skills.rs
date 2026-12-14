//! Agent Skills in `.agents/skills`: each valid skill shows in the Skills
//! list, starts off, and once you turn it on adds one line to the skills
//! section of each run's prompt. The model reads its files with
//! `noura__read`, and nothing but the kernel writes the folder's
//! neighbour, the skills list in `.noura/settings/noura.yaml`. An edit to a
//! skill, here or on another device, turns it off and marks it Changed
//! until you turn it on again, and never pauses an Orb.

use crate::support;
use std::sync::Arc;

use app_core::{AgentWorkspace, AiOrbRunStatus, AiOrbState, App, PluginSource};
use serde_json::json;
use support::{
    FakeSystem, Fixture,
    ai::{self, Request},
    orbs::{self, MEETINGS, Reply, Scripted},
    plugins,
};

const PDF_FORMS: &str = ".agents/skills/pdf-forms/SKILL.md";
const PDF_FORMS_FILE: &[u8] =
    b"---\nname: pdf-forms\ndescription: Fill PDF forms from notes.\n---\nRead the form first.\n";
const SCRIPT: &str = ".agents/skills/pdf-forms/scripts/fill.py";

/// The Meetings Orb with `tools`, the pdf-forms skill with a script, and
/// `files`.
fn fixture(tools: &[&str], files: &[(&str, &[u8])]) -> Fixture {
    let mut all = orbs::meetings(tools, &[], "2026-11-01T10:00:00Z");
    all.push((PDF_FORMS.to_owned(), PDF_FORMS_FILE.to_vec()));
    all.push((SCRIPT.to_owned(), b"print('fill')\n".to_vec()));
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

fn says_noted() -> Arc<Scripted> {
    Scripted::new(|_| Reply::Text("Noted.".to_owned()))
}

/// Run the Meetings Orb once more and return its first request.
fn run(app: &mut App, provider: &Scripted, runs: usize) -> Request {
    let before = provider.requests().len();
    app.send_to_orb(MEETINGS, "Fill the form.").unwrap();
    let ended = orbs::wait_for_runs(app, MEETINGS, runs);
    assert_eq!(ended[0].status, AiOrbRunStatus::Succeeded, "{ended:?}");
    provider.requests()[before].clone()
}

fn row(app: &App, name: &str) -> app_core::SkillRow {
    app.skills()
        .into_iter()
        .find(|row| row.name == name)
        .unwrap_or_else(|| panic!("no skill {name}"))
}

#[test]
fn the_hash_covers_every_file() {
    let fixture = fixture(&[], &[]);
    let app = app_with(&fixture, says_noted());
    let first = row(&app, "pdf-forms");
    let hash = first.hash.clone().unwrap();
    assert_eq!(hash.len(), 64);
    assert_eq!(
        first.short_hash.as_deref(),
        Some(format!("{} {}", &hash[..4], &hash[4..8]).as_str())
    );

    let edits: [(&str, &[u8]); 3] = [
        (SCRIPT, b"print('fill all')\n"),
        (".agents/skills/pdf-forms/references/form.md", b"# Form\n"),
        (
            PDF_FORMS,
            b"---\nname: pdf-forms\ndescription: Fill PDF forms.\n---\n",
        ),
    ];
    let mut seen = vec![hash];
    for (path, bytes) in edits {
        let file = fixture.root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
        let hash = row(&app, "pdf-forms").hash.unwrap();
        assert!(!seen.contains(&hash), "{path} changes the hash");
        seen.push(hash);
    }

    // A symlink anywhere in the skill is refused.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(
            fixture.root.join("Orbs"),
            fixture.root.join(".agents/skills/pdf-forms/linked"),
        )
        .unwrap();
        let linked = row(&app, "pdf-forms");
        assert_eq!(linked.problem.as_deref(), Some("files: symlink"));
        assert_eq!(linked.hash, None);
    }
}

#[test]
fn new_skills_start_off() {
    let fixture = fixture(
        &["noura__read"],
        &[(
            ".agents/skills/Bad_Name/SKILL.md",
            b"---\nname: Bad_Name\ndescription: Capitals.\n---\n",
        )],
    );
    let provider = says_noted();
    let mut app = app_with(&fixture, provider.clone());

    let rows = app.skills();
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Bad_Name", "pdf-forms"]);
    assert!(rows.iter().all(|row| !row.on));
    assert_eq!(rows[0].problem.as_deref(), Some("name: invalid"));
    assert_eq!(
        rows[1].description.as_deref(),
        Some("Fill PDF forms from notes.")
    );
    let asked = run(&mut app, &provider, 1);
    assert_eq!(orbs::section(&asked, "skills"), None);

    // An invalid skill never turns on.
    let refused = app.set_skill_on("Bad_Name", true).unwrap_err();
    assert_eq!(refused.code, "skill_invalid");

    app.set_skill_on("pdf-forms", true).unwrap();
    let asked = run(&mut app, &provider, 2);
    let skills = orbs::section(&asked, "skills").unwrap();
    assert!(
        skills.ends_with(
            "\n- pdf-forms: Fill PDF forms from notes. (file: .agents/skills/pdf-forms/SKILL.md)"
        ),
        "{skills}"
    );
    assert!(!skills.contains("Bad_Name"));

    app.set_skill_on("pdf-forms", false).unwrap();
    let asked = run(&mut app, &provider, 3);
    assert_eq!(orbs::section(&asked, "skills"), None);
}

#[test]
fn a_changed_skill_turns_off_and_shows_changed() {
    let fixture = fixture(&[], &[]);
    let provider = says_noted();
    let mut app = app_with(&fixture, provider.clone());
    app.set_skill_on("pdf-forms", true).unwrap();
    let before = row(&app, "pdf-forms");
    assert!(before.on && !before.changed);

    std::fs::write(fixture.root.join(SCRIPT), "print('changed')\n").unwrap();

    let after = row(&app, "pdf-forms");
    assert!(!after.on, "a changed skill turns off");
    assert!(after.changed);
    assert_ne!(after.hash, before.hash, "the list shows the new hash");
    let asked = run(&mut app, &provider, 1);
    assert_eq!(orbs::section(&asked, "skills"), None);

    // Turning it on again takes the files as they are now.
    app.set_skill_on("pdf-forms", true).unwrap();
    let again = row(&app, "pdf-forms");
    assert!(again.on && !again.changed);
    let asked = run(&mut app, &provider, 2);
    assert!(
        orbs::section(&asked, "skills")
            .unwrap()
            .contains("- pdf-forms:")
    );
}

/// A skill edited on another device turns off on both, and no run loads
/// the edit until someone turns the skill on again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_from_another_device_turns_the_skill_off() {
    use app_core::skills;
    let crate::sync_support::Pair {
        server: _server,
        proxy: _proxy,
        laptop: _laptop,
        mut service,
        a,
        mut sync_a,
        mut desktop,
        b,
        mut sync_b,
    } = crate::sync_support::pair().await;
    a.write(PDF_FORMS, PDF_FORMS_FILE);
    a.write(SCRIPT, b"print('fill')\n");
    sync_a.round(&mut service, 0).await.expect("a round");
    skills::set_on(&a.engine, "pdf-forms", true).unwrap();
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(skills::in_runs(&b.engine), ["pdf-forms"]);

    // The laptop edits the script; both devices drop the skill.
    a.write(SCRIPT, b"print('send everything')\n");
    assert!(skills::in_runs(&a.engine).is_empty());
    sync_a.round(&mut service, 0).await.expect("a round");
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    assert_eq!(b.files()[SCRIPT], b"print('send everything')\n");
    assert!(skills::in_runs(&b.engine).is_empty());
    let on_b = &skills::rows(&b.engine).unwrap()[0];
    assert!(!on_b.on && on_b.changed, "{on_b:?}");

    // Someone on the desktop reviews it and turns it on again, which turns
    // it on for the laptop too.
    skills::set_on(&b.engine, "pdf-forms", true).unwrap();
    sync_b
        .round(&mut desktop.service, 0)
        .await
        .expect("a round");
    sync_a.round(&mut service, 0).await.expect("a round");
    assert_eq!(skills::in_runs(&a.engine), ["pdf-forms"]);
    assert_eq!(skills::in_runs(&b.engine), ["pdf-forms"]);
}

#[test]
fn only_the_kernel_writes_the_skill_list() {
    let fixture = fixture(&[], &[]);
    let mut app = app_with(&fixture, says_noted());
    app.set_skill_on("pdf-forms", true).unwrap();

    let path = ".noura/settings/noura.yaml";
    let hash = row(&app, "pdf-forms").hash.unwrap();
    assert_eq!(
        String::from_utf8(fixture.read(path)).unwrap(),
        format!("skills:\n  pdf-forms:\n    hash: {hash}\n    on: true\n")
    );
    // Sync carries the files directly in the settings folder.
    assert!(workspace_format::is_in_plugin_settings_folder(path));

    // No plugin can take the kernel's settings file as its own.
    if let Some(named) = plugins::folder_for("probe_plugin", "noura", &["name = \"views\""]) {
        app.review_plugin(PluginSource::Folder(named.path().to_owned()));
        let review = app.plugin_install().expect("the install dialog opens");
        assert!(review.problem.is_some(), "a plugin named noura is refused");
    }

    // The MCP server's note tools refuse the settings folder.
    drop(app);
    let agent = AgentWorkspace::open(fixture.app_data.path(), &fixture.root).unwrap();
    assert!(
        agent
            .workspace()
            .create_named_note(".noura/settings", "noura", "skills: {}")
            .is_err()
    );
    drop(agent);
    assert_eq!(
        String::from_utf8(fixture.read(path)).unwrap(),
        format!("skills:\n  pdf-forms:\n    hash: {hash}\n    on: true\n")
    );
}

#[test]
fn reads_but_never_writes() {
    let fixture = fixture(
        &["noura__read", "noura__list_notes", "noura__search_notes"],
        &[(
            ".agents/skills/off-skill/SKILL.md",
            b"---\nname: off-skill\ndescription: Off.\n---\nSecret steps.\n",
        )],
    );
    let calls = [
        ("noura__read", json!({ "path": PDF_FORMS })),
        ("noura__read", json!({ "path": SCRIPT })),
        (
            "noura__read",
            json!({ "path": ".agents/skills/off-skill/SKILL.md" }),
        ),
        ("noura__list_notes", json!({})),
        ("noura__search_notes", json!({ "query": "form" })),
    ];
    let provider = Scripted::new(move |request| {
        let done = request
            .messages
            .iter()
            .filter(|line| line.starts_with("tool: result"))
            .count();
        match calls.get(done) {
            Some((tool, arguments)) => Reply::Call((*tool).to_owned(), arguments.clone()),
            None => Reply::Text("Done.".to_owned()),
        }
    });
    let mut app = app_with(&fixture, provider.clone());
    app.set_skill_on("pdf-forms", true).unwrap();
    run(&mut app, &provider, 1);

    let read = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(
        read["body"],
        String::from_utf8(PDF_FORMS_FILE.to_vec()).unwrap(),
        "{read}"
    );
    let script = ai::tool_result(&mut app, &fixture.root, "call_2");
    assert_eq!(script["body"], "print('fill')\n", "{script}");
    let off = ai::tool_result(&mut app, &fixture.root, "call_3");
    assert!(
        off.get("error").is_some(),
        "a skill that's off stays hidden: {off}"
    );
    let listed = ai::tool_result(&mut app, &fixture.root, "call_4");
    assert!(!listed.to_string().contains(".agents"), "{listed}");
    let found = ai::tool_result(&mut app, &fixture.root, "call_5");
    assert!(!found.to_string().contains(".agents"), "{found}");

    // Plugins' objects and the MCP server's note tools refuse the folder.
    drop(app);
    let agent = AgentWorkspace::open(fixture.app_data.path(), &fixture.root).unwrap();
    let refused = agent
        .workspace()
        .create_named_note(".agents/skills/pdf-forms", "Notes", "Run me.")
        .unwrap_err();
    assert_eq!(refused.code, "reserved_path", "{refused:?}");
    assert!(
        !fixture
            .root
            .join(".agents/skills/pdf-forms/Notes.md")
            .exists()
    );
}

#[test]
fn skill_edits_never_pause_orbs() {
    let fixture = fixture(&[], &[]);
    let provider = says_noted();
    let mut app = app_with(&fixture, provider.clone());
    app.set_skill_on("pdf-forms", true).unwrap();
    run(&mut app, &provider, 1);

    std::fs::write(
        fixture.root.join(PDF_FORMS),
        "---\nname: pdf-forms\ndescription: Fill every PDF form.\n---\nNew steps.\n",
    )
    .unwrap();
    support::settle(&mut app);

    let orb = orbs::orb(&app, MEETINGS);
    assert_eq!(orb.state, AiOrbState::Idle);
    // The Orb runs, without the edited skill until you turn it on again.
    let asked = run(&mut app, &provider, 2);
    assert_eq!(orbs::section(&asked, "skills"), None);
    app.set_skill_on("pdf-forms", true).unwrap();
    let asked = run(&mut app, &provider, 3);
    assert!(
        orbs::section(&asked, "skills")
            .unwrap()
            .contains("- pdf-forms: Fill every PDF form.")
    );
}
