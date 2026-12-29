//! The toolchain client against a local server and fixture manifests.

use std::time::Duration;

use orb_runtime::toolchains::{
    ArchiveFormat, Platform, Tool, ToolchainClient, ToolchainError, UNUSED_FOR,
};

use crate::fixtures::{self, FakeClock, Keys, Server};

fn python_path(tag: &str) -> String {
    format!("/{tag}/python3.tar.gz")
}

/// A download whose size or hash differs from the manifest is deleted and
/// never unpacked, and the run hears which toolchain is unavailable.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bad_download_never_unpacks() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    let manifest = fixtures::manifest(&server, 1, "a");
    server.publish(&manifest, &keys);
    let app_data = fixtures::app_data();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    client.refresh().await.unwrap();
    // The same size with one byte changed, then one byte more.
    let path = python_path("a");
    let original = server.get(&path);
    let mut changed = original.clone();
    let middle = changed.len() / 2;
    changed[middle] ^= 0xff;
    let mut longer = original.clone();
    longer.push(0);
    for bad in [changed, longer] {
        server.put(&path, bad);
        let run = client.open_run();
        let error = run.ensure(Tool::Python).await.unwrap_err();
        assert_eq!(error.code(), "toolchain_unavailable");
        assert!(
            matches!(&error, ToolchainError::Unavailable { tool: Tool::Python, reason } if reason.contains("didn't match")),
            "{error}"
        );
        assert!(fixtures::cache_entries(app_data.path()).is_empty());
        let downloads = app_data.path().join("toolchains").join(".downloads");
        assert_eq!(std::fs::read_dir(downloads).unwrap().count(), 0);
    }

    // The right bytes install.
    server.put(&path, original);
    let installed = client.open_run().ensure(Tool::Python).await.unwrap();
    assert!(installed.executable.is_file());
}

/// Two runs, and a second client on the same cache as another process
/// would have, asking for the same Python at once download and unpack it
/// once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn installs_are_shared() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    server.publish(&fixtures::manifest(&server, 1, "a"), &keys);
    let app_data = fixtures::app_data();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    let other = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    client.refresh().await.unwrap();
    other.refresh().await.unwrap();

    let (first, second, third) = (client.open_run(), client.open_run(), other.open_run());
    let (a, b, c) = tokio::join!(
        first.ensure(Tool::Python),
        second.ensure(Tool::Python),
        third.ensure(Tool::Python),
    );
    let (a, b, c) = (a.unwrap(), b.unwrap(), c.unwrap());
    assert_eq!(a.folder, b.folder);
    assert_eq!(a.folder, c.folder);
    assert_eq!(server.hits(&python_path("a")), 1);
    assert_eq!(
        fixtures::cache_entries(app_data.path()),
        std::slice::from_ref(&a.id)
    );
    assert_eq!(
        a.folder,
        app_data.path().join("toolchains").join(&a.id),
        "the cache names each toolchain by its BLAKE3 identity"
    );

    // Later runs use the cache without downloading.
    client.open_run().ensure(Tool::Python).await.unwrap();
    assert_eq!(server.hits(&python_path("a")), 1);
    // Only what a run asks for downloads.
    assert_eq!(server.hits("/a/node.tar.gz"), 0);
    assert_eq!(server.hits("/a/chrome.tar.gz"), 0);
}

/// Toolchains no run used for 30 days go; a toolchain an open run holds
/// stays, as does one used more recently.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn garbage_collection() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    server.publish(&fixtures::manifest(&server, 1, "a"), &keys);
    let app_data = fixtures::app_data();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    client.refresh().await.unwrap();

    let python = client.open_run().ensure(Tool::Python).await.unwrap();
    let holding = client.open_run();
    let node = holding.ensure(Tool::Node).await.unwrap();
    clock.advance(Duration::from_secs(5 * 24 * 3600));
    let chrome = client.open_run().ensure(Tool::Chrome).await.unwrap();

    // 29 days after Python's use: nothing goes.
    clock.advance(UNUSED_FOR.saturating_sub(Duration::from_secs(6 * 24 * 3600)));
    assert!(client.collect_garbage().unwrap().is_empty());

    // 31 days: Python goes; Node stays while its run holds it; Chrome,
    // used 26 days ago, stays.
    clock.advance(Duration::from_secs(2 * 24 * 3600));
    assert_eq!(
        client.collect_garbage().unwrap(),
        std::slice::from_ref(&python.id)
    );
    assert!(!python.folder.exists());
    assert!(node.folder.is_dir());
    assert!(chrome.folder.is_dir());

    // Once the run ends, Node goes too.
    drop(holding);
    assert_eq!(
        client.collect_garbage().unwrap(),
        std::slice::from_ref(&node.id)
    );
    assert!(chrome.folder.is_dir());

    // A run that needs Python again downloads it again.
    let again = client.open_run().ensure(Tool::Python).await.unwrap();
    assert!(again.executable.is_file());
    assert_eq!(server.hits(&python_path("a")), 2);
}

/// Offline, a run that needs a toolchain the device lacks gets
/// `toolchain_unavailable` naming it, while installed toolchains work.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn offline() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    server.publish(&fixtures::manifest(&server, 1, "a"), &keys);
    let app_data = fixtures::app_data();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    client.refresh().await.unwrap();
    client.open_run().ensure(Tool::Python).await.unwrap();
    drop(client);

    server.turn_off();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    assert!(client.refresh().await.is_err());
    assert_eq!(client.manifest().unwrap().version, 1);
    let run = client.open_run();
    let python = run.ensure(Tool::Python).await.unwrap();
    assert!(python.executable.is_file());
    let error = run.ensure(Tool::Node).await.unwrap_err();
    assert_eq!(error.code(), "toolchain_unavailable");
    assert!(
        matches!(
            error,
            ToolchainError::Unavailable {
                tool: Tool::Node,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(
        error.to_string().starts_with("Node isn't available"),
        "{error}"
    );

    // A device that never fetched a manifest gets the same answer.
    let fresh = fixtures::app_data();
    let client = ToolchainClient::open(fresh.path(), server.options(&keys, &clock)).unwrap();
    let error = client.open_run().ensure(Tool::Python).await.unwrap_err();
    assert!(
        matches!(
            error,
            ToolchainError::Unavailable {
                tool: Tool::Python,
                ..
            }
        ),
        "{error:?}"
    );
}

/// A run keeps the build it first used of each tool when a newer
/// manifest arrives, and reports the manifest and toolchain versions it
/// used, for its checkpoint.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn runs_report_what_they_used() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    server.publish(&fixtures::manifest(&server, 1, "a"), &keys);
    let app_data = fixtures::app_data();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    client.refresh().await.unwrap();

    let run = client.open_run();
    let before = run.ensure(Tool::Python).await.unwrap();
    server.publish(&fixtures::manifest(&server, 2, "b"), &keys);
    client.refresh().await.unwrap();
    let after = run.ensure(Tool::Python).await.unwrap();
    assert_eq!(before, after);
    let node = run.ensure(Tool::Node).await.unwrap();
    assert_eq!(node.version, "1.2.0");

    let used = run.used();
    assert_eq!(used.manifest_version, Some(2));
    assert_eq!(used.tools[&Tool::Python].version, "1.1.0");
    assert_eq!(used.tools[&Tool::Python].id, before.id);
    assert_eq!(used.tools[&Tool::Node].version, "1.2.0");
    // A new run takes the new build.
    let fresh = client.open_run().ensure(Tool::Python).await.unwrap();
    assert_eq!(fresh.version, "1.2.0");
    assert_ne!(fresh.id, before.id);
}

/// `prefetch` installs every toolchain of a platform, this one or
/// another.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn prefetch_installs_a_whole_platform() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    let mut manifest = fixtures::manifest(&server, 1, "a");
    let elsewhere = Platform::ALL
        .into_iter()
        .find(|platform| *platform != fixtures::platform())
        .unwrap();
    let tools = manifest.platforms[&fixtures::platform()].clone();
    manifest.platforms.insert(elsewhere, tools);
    server.publish(&manifest, &keys);
    let app_data = fixtures::app_data();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();

    let installed = client.prefetch(elsewhere).await.unwrap();
    assert_eq!(installed.len(), 3);
    assert!(installed.iter().all(|tool| tool.executable.is_file()));
    // The same builds serve this platform without downloading again.
    client.open_run().ensure(Tool::Node).await.unwrap();
    assert_eq!(server.hits("/a/node.tar.gz"), 1);
}

/// Windows' embeddable Python unpacks with pip beside it and its `._pth`
/// file opened to `site-packages`; zip archives keep their paths inside
/// the toolchain's folder.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn embeddable_python_gets_site_packages() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    let mut manifest = fixtures::manifest(&server, 1, "a");
    let embed = fixtures::zip(&[
        ("python.exe", b"MZ"),
        ("python313._pth", b"python313.zip\n.\n#import site\n"),
    ]);
    let pip = fixtures::zip(&[
        ("pip/__init__.py", b""),
        ("pip-1.0.dist-info/METADATA", b""),
    ]);
    let mut pip_part = fixtures::part(&server, "/pip.whl", pip, ArchiveFormat::Zip);
    pip_part.into = "Lib/site-packages".into();
    let python = manifest
        .platforms
        .get_mut(&fixtures::platform())
        .unwrap()
        .get_mut(&Tool::Python)
        .unwrap();
    python.executable = "python.exe".into();
    python.site_packages = Some("Lib/site-packages".into());
    python.parts = vec![
        fixtures::part(&server, "/embed.zip", embed, ArchiveFormat::Zip),
        pip_part,
    ];
    server.publish(&manifest, &keys);
    let app_data = fixtures::app_data();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    let installed = client.open_run().ensure(Tool::Python).await.unwrap();
    assert!(
        installed
            .folder
            .join("Lib/site-packages/pip/__init__.py")
            .is_file()
    );
    let pth = std::fs::read_to_string(installed.folder.join("python313._pth")).unwrap();
    assert_eq!(
        pth,
        "python313.zip\n.\n#import site\nLib\\site-packages\nimport site\n"
    );
}

/// An archive entry that leaves its folder fails the install.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn archives_stay_inside_their_folder() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    let mut manifest = fixtures::manifest(&server, 1, "a");
    let escape = fixtures::zip(&[("../escaped.txt", b"x"), ("python/bin/python3", b"x")]);
    let python = manifest
        .platforms
        .get_mut(&fixtures::platform())
        .unwrap()
        .get_mut(&Tool::Python)
        .unwrap();
    python.parts = vec![fixtures::part(
        &server,
        "/escape.zip",
        escape,
        ArchiveFormat::Zip,
    )];
    server.publish(&manifest, &keys);
    let app_data = fixtures::app_data();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    let error = client.open_run().ensure(Tool::Python).await.unwrap_err();
    assert_eq!(error.code(), "toolchain_unavailable");
    assert!(!app_data.path().join("escaped.txt").exists());
    assert!(
        !app_data
            .path()
            .join("toolchains")
            .join("escaped.txt")
            .exists()
    );
    assert!(fixtures::cache_entries(app_data.path()).is_empty());
}

/// A client in `app_data` of the manifest CI built, in the folder
/// `NOURA_TOOLCHAIN_TEST_MANIFEST`, with the server that serves it and
/// this computer's platform.
pub async fn published(app_data: &std::path::Path) -> (Server, ToolchainClient, Platform) {
    let folder = std::path::PathBuf::from(
        std::env::var("NOURA_TOOLCHAIN_TEST_MANIFEST")
            .expect("NOURA_TOOLCHAIN_TEST_MANIFEST names the manifest's folder"),
    );
    let server = Server::start();
    server.put(
        "/manifest.json",
        std::fs::read(folder.join("manifest.json")).unwrap(),
    );
    server.put(
        "/manifest.json.minisig",
        std::fs::read(folder.join("manifest.json.minisig")).unwrap(),
    );
    let public = std::fs::read_to_string(folder.join("manifest.pub")).unwrap();
    let options = orb_runtime::toolchains::ClientOptions {
        manifest_url: server.url("/manifest.json"),
        signature_url: server.url("/manifest.json.minisig"),
        public_key: Some(public),
        ..orb_runtime::toolchains::ClientOptions::default()
    };
    let platform = options.platform.expect("the manifest covers this computer");
    let client = ToolchainClient::open(app_data, options).unwrap();
    client.refresh().await.unwrap();
    (server, client, platform)
}

/// The pinned Chrome, Python and Node of this platform start from the
/// cache and print their versions. CI's toolchains workflow runs it with
/// a manifest it built and signed with a throwaway key, in the folder
/// `NOURA_TOOLCHAIN_TEST_MANIFEST`: `manifest.json`,
/// `manifest.json.minisig` and `manifest.pub`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "downloads the real toolchains"]
async fn each_platform_starts_its_tools() {
    let app_data = fixtures::app_data();
    let (_server, client, platform) = published(app_data.path()).await;
    let manifest = client.manifest().unwrap();
    let run = client.open_run();
    for (tool, toolchain) in &manifest.platforms[&platform] {
        let started = std::time::Instant::now();
        let installed = run.ensure(*tool).await.unwrap();
        println!(
            "{tool} {} installed in {:?}",
            installed.version,
            started.elapsed()
        );
        if *tool == Tool::ComponentizeQjs {
            // componentize-qjs 0.6.2 accepts --help rather than --version.
            let output = finished(
                tool.name(),
                std::process::Command::new(&installed.executable).arg("--help"),
            );
            assert!(output.status.success(), "{tool}: {output:?}");
            let help = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            println!("{tool}: {}", help.lines().next().unwrap_or_default());
            assert!(help.contains("componentize-qjs"), "{tool}: {help}");
            continue;
        }
        let printed = version_of(*tool, &installed.executable);
        println!("{tool}: {printed}");
        assert!(printed.contains(&toolchain.version), "{tool}: {printed}");
    }
    let chrome = run.ensure(Tool::Chrome).await.unwrap();
    // Emulated Chrome on Windows on Arm hangs now and then, so it gets a
    // second try with a new profile.
    let page = [
        app_data.path().join("chrome-profile"),
        app_data.path().join("chrome-profile-2"),
    ]
    .iter()
    .find_map(|profile| {
        let page = output_within(
            // The browser controller's flags keep Chrome out of the keychain.
            std::process::Command::new(&chrome.executable)
                .args(["--headless", "--disable-gpu", "--no-first-run"])
                .arg(format!("--user-data-dir={}", profile.display()))
                .args(orb_runtime::browser::CREDENTIAL_STORE_ARGS)
                .args(["--dump-dom", "data:text/html,<p>noura-headless</p>"]),
            TOOL_WAIT,
        );
        if page.is_none() {
            println!("headless Chrome hung for {TOOL_WAIT:?}");
        }
        page
    })
    .expect("headless Chrome hung twice");
    let dom = String::from_utf8_lossy(&page.stdout);
    println!("headless Chrome: {dom}");
    assert!(dom.contains("noura-headless"), "{page:?}");
    if platform.is_windows() {
        let python = run.ensure(Tool::Python).await.unwrap();
        let pip = finished(
            "pip",
            std::process::Command::new(&python.executable).args(["-m", "pip", "--version"]),
        );
        println!("pip: {}", String::from_utf8_lossy(&pip.stdout));
        assert!(pip.status.success(), "{pip:?}");
    }
    println!("used: {:?}", run.used());
}

/// The longest that a tool may take to answer. They take seconds, also under
/// emulation.
const TOOL_WAIT: Duration = Duration::from_secs(60);

/// What `command` prints until it ends. The test fails, naming `tool`, when
/// it takes longer than [`TOOL_WAIT`].
fn finished(tool: &str, command: &mut std::process::Command) -> std::process::Output {
    output_within(command, TOOL_WAIT).unwrap_or_else(|| panic!("{tool} hung for {TOOL_WAIT:?}"))
}

/// What `command` prints until it ends, or nothing when it takes longer than
/// `wait`: it's then killed with every process it started.
fn output_within(
    command: &mut std::process::Command,
    wait: Duration,
) -> Option<std::process::Output> {
    use std::process::Stdio;
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let root = child.id();
    let (sender, ended) = std::sync::mpsc::channel();
    // It reads both pipes. A process that survives the kill below can hold
    // them open, so nothing waits for this thread.
    std::thread::spawn(move || {
        let _ = sender.send(child.wait_with_output());
    });
    if let Ok(output) = ended.recv_timeout(wait) {
        return Some(output.unwrap());
    }
    let tree = crate::sites::process_tree(root);
    let system = sysinfo::System::new_all();
    for pid in tree {
        if let Some(process) = system.process(sysinfo::Pid::from_u32(pid)) {
            process.kill();
        }
    }
    None
}

/// A tool that hangs is killed with the processes it started, which here
/// hold its output open.
#[cfg(unix)]
#[test]
fn a_tool_that_hangs_is_killed_with_its_children() {
    let folder = tempfile::tempdir().unwrap();
    let child = folder.path().join("child");
    let script = format!("sleep 600 & echo $! > '{}'; wait", child.display());
    let started = std::time::Instant::now();
    let output = output_within(
        std::process::Command::new("/bin/sh").args(["-c", &script]),
        Duration::from_secs(2),
    );
    assert!(output.is_none());
    assert!(started.elapsed() < Duration::from_secs(30));
    let child: u32 = std::fs::read_to_string(child)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let gone = std::time::Instant::now() + Duration::from_secs(10);
    // The process that takes it over reaps it.
    while crate::sites::memory_of(&[child]).1 > 0 {
        assert!(std::time::Instant::now() < gone, "the child still runs");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// What a toolchain prints for its version. Chrome on Windows prints
/// nothing, so its file version stands in.
fn version_of(tool: Tool, executable: &std::path::Path) -> String {
    if tool == Tool::Chrome && cfg!(windows) {
        let output = finished(
            "powershell",
            std::process::Command::new("powershell").args([
                "-NoProfile",
                "-Command",
                &format!(
                    "(Get-Item -LiteralPath '{}').VersionInfo.ProductVersion",
                    executable.display()
                ),
            ]),
        );
        return String::from_utf8_lossy(&output.stdout).trim().to_owned();
    }
    let output = finished(
        tool.name(),
        std::process::Command::new(executable).arg("--version"),
    );
    assert!(output.status.success(), "{tool}: {output:?}");
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout).trim(),
        String::from_utf8_lossy(&output.stderr).trim()
    )
}
