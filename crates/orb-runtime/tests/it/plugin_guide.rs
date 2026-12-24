//! The guide Noura's AI builds plugins from, followed on each platform.
//!
//! CI's toolchains workflow runs it with the real plugin compiler, from a
//! manifest it built and signed, in the shell and the sandbox an Orb's
//! commands get. The commands come from the guide itself.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use orb_runtime::toolchains::Tool;
use orb_runtime::{Policy, RunFolders, Sandbox, StartRequest};
use plugin_host::{
    NewObject, ObjectChanges, ObjectRecord, PluginHost, ServiceError, Services, WorkspaceObjects,
    WorkspacePath,
};

use crate::support::{self, Finished};
use crate::toolchains::published;

const DOCS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../app-core/docs");
const WIT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../plugin-sdk/wit/plugin.wit");

/// The guide's command in this computer's shell that contains `part`.
fn command(guide: &str, part: &str) -> String {
    let shell = if cfg!(windows) { "powershell" } else { "sh" };
    guide
        .split(&format!("```{shell}\n"))
        .skip(1)
        .filter_map(|text| text.split("```").next())
        .find(|text| text.contains(part))
        .unwrap_or_else(|| panic!("the guide has no {shell} command with {part}"))
        .to_owned()
}

/// Copies the files of `from` into `to`, read-only as Noura's docs are.
fn copy_docs(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_docs(&entry.path(), &target);
        } else {
            std::fs::write(&target, std::fs::read(entry.path()).unwrap()).unwrap();
            read_only(&target);
        }
    }
}

fn read_only(path: &Path) {
    let mut permissions = std::fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(path, permissions).unwrap();
}

/// A workspace with no files.
struct Empty;

fn none<T>() -> Result<T, ServiceError> {
    Err(ServiceError::Failed("This workspace is empty.".to_owned()))
}

impl WorkspaceObjects for Empty {
    fn create(&self, _: NewObject) -> Result<ObjectRecord, ServiceError> {
        none()
    }
    fn get(&self, _: &str) -> Result<ObjectRecord, ServiceError> {
        none()
    }
    fn list(&self, _: &str) -> Result<Vec<ObjectRecord>, ServiceError> {
        Ok(Vec::new())
    }
    fn update(&self, _: &str, _: &str, _: ObjectChanges) -> Result<ObjectRecord, ServiceError> {
        none()
    }
    fn move_to(&self, _: &str, _: &str, _: &WorkspacePath) -> Result<ObjectRecord, ServiceError> {
        none()
    }
    fn delete(&self, _: &str, _: &str) -> Result<(), ServiceError> {
        none()
    }
}

/// The guide's commands read the starter and compile it, twice in a row,
/// in folders whose path has a space and an accent, and its page draws.
/// Runs without the sandbox where CI expects none.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "downloads the real plugin compiler"]
async fn the_guide_builds_the_starter() {
    let temporary = support::app_data();
    let app_data = temporary.path.join("Zoé Côté").join("Noura data");
    std::fs::create_dir_all(&app_data).unwrap();
    let docs = app_data.join("docs").join("1");
    copy_docs(Path::new(DOCS), &docs);
    let wit = docs.join("plugins/js/wit/plugin.wit");
    std::fs::create_dir_all(wit.parent().unwrap()).unwrap();
    std::fs::write(&wit, std::fs::read(WIT).unwrap()).unwrap();
    read_only(&wit);

    let (_server, client, _) = published(&app_data).await;
    let run = client.open_run();
    let compiler = run.ensure(Tool::ComponentizeQjs).await.unwrap();
    let policy = || {
        Policy::new(RunFolders::create(&app_data, "run-1").unwrap())
            .with_read_and_run(client.cache())
            .with_path_entry(compiler.executable.parent().unwrap())
            .with_docs_dir(&docs)
    };
    let sandbox = support::sandbox(policy()).unwrap_or_else(|| orb_runtime::full_access(policy()));
    let guide = std::fs::read_to_string(Path::new(DOCS).join("plugins/README.md")).unwrap();
    let follow = |command: &str| -> Finished {
        let argv = orb_runtime::shell(command, false, false);
        let id = sandbox.start(StartRequest::new(argv)).unwrap();
        let finished = support::finish(&sandbox, id, Duration::from_secs(300));
        assert!(
            finished.exit.success(),
            "{:?}\n{}\n{}\nfrom\n{command}",
            finished.exit,
            finished.stdout,
            finished.stderr
        );
        finished
    };

    let starter = follow(&command(&guide, "examples/plugin-js/plugin.toml"));
    for part in ["Reading list", "No books yet", "export function draw"] {
        assert!(starter.stdout.contains(part), "{}", starter.stdout);
    }

    let read = |path: &str| std::fs::read_to_string(Path::new(DOCS).join(path)).unwrap();
    // An accent, to see that the files are UTF-8 without a byte order mark.
    let source =
        read("examples/plugin-js/src/plugin.js").replace("No books yet", "Pas encore lu, été");
    let build = command(&guide, "--stub-wasi")
        .replacen("...\n", &read("examples/plugin-js/plugin.toml"), 1)
        .replacen("...\n", &source, 1);
    follow(&build);
    follow(&build);

    let folder = sandbox.policy().folders().scratch().join("bookmarks");
    assert_eq!(
        std::fs::read_to_string(folder.join("src/plugin.js"))
            .unwrap()
            .trim_end(),
        source.trim_end()
    );
    let host = PluginHost::new(app_data.join("plugins")).unwrap();
    let built = host.inspect_built(&folder).unwrap();
    let plugin = host.trial(
        &built,
        &built.manifest().capabilities,
        Services {
            objects: Some(Arc::new(Empty)),
            ..Services::default()
        },
    );
    let registered = plugin.register_object_types().unwrap();
    assert!(
        !registered.is_empty() && registered.iter().all(|(_, result)| result.is_ok()),
        "{registered:?}"
    );
    let page = format!("{:?}", plugin.render("main").unwrap());
    assert!(page.contains("Pas encore lu, été"), "{page}");

    // A failed build says so, whatever the shell does after it.
    let broken = build.replacen("export const view", "export const view view", 1);
    let argv = orb_runtime::shell(&format!("{broken}\necho went-on"), false, false);
    let id = sandbox.start(StartRequest::new(argv)).unwrap();
    let finished = support::finish(&sandbox, id, Duration::from_secs(300));
    assert!(!finished.exit.success(), "{finished:?}");
    assert!(!finished.stdout.contains("went-on"), "{finished:?}");
}
