//! What Windows changes for a program that runs from Noura's MSIX package,
//! checked with the code Noura itself uses. The Windows Store test workflow
//! ships this program inside a test package and runs it from there.
//!
//! - `where`: names the app data folder.
//! - `msi <folder>`: leaves what the `.msi` leaves: a workspace, settings
//!   and a signed-in profile. It runs outside the package.
//! - `profile`: names the profile and reads the secrets saved under it.
//! - `workspace <folder>`: makes a workspace and puts it first in Noura's
//!   recent list, so Noura opens it at launch.
//! - `sandbox-probe`, `sandbox-write`, `sandbox-escape` and
//!   `sandbox-network`: run commands as an Orb does.
//! - `browser`: starts an Orb's Chrome and opens a page.
//! - `mcp <noura> <folder>`: starts Noura's MCP server as an AI tool does.

use std::{
    error::Error,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

use local_core::{
    CredentialVault, Profile, ServiceKind, SystemVault, WorkspaceEngine,
    credentials::service,
    egress_proxy::{EgressProxy, ProxyOptions, ProxyRun, RunNetwork},
};
use orb_runtime::{
    Executor, Output, Policy, RunFolders, Sandbox, StartRequest,
    browser::{BrowserConfig, BrowserRun, OrbBrowser},
    toolchains::{ClientOptions, Tool, ToolchainClient},
};

type Outcome = Result<(), Box<dyn Error>>;

/// Sign-in keys, then AI keys.
const KINDS: [ServiceKind; 2] = [ServiceKind::Sync, ServiceKind::Ai];
const PREFERENCES: &str = r#"{ "appearance": "dark" }"#;
const SECRET: &str = "saved outside the package";
/// A site made for tests, which answers over plain HTTP too.
const SITE: &str = "example.com";

fn main() -> Outcome {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let app_data = local_core::default_app_data_dir().ok_or("no app data folder")?;
    println!("package: {:?}", local_core::package_family_name());
    println!("app data: {}", app_data.display());
    // Outside a package, the checks change your own Noura's files.
    ensure(
        local_core::package_family_name().is_some() || std::env::var_os("GITHUB_ACTIONS").is_some(),
        "run this check from the test package",
    )?;
    match arguments.as_slice() {
        ["where"] => {}
        ["msi", folder] => {
            workspace(&app_data, Path::new(folder))?;
            std::fs::write(app_data.join("preferences.json"), PREFERENCES)?;
            let profile = Profile::open(&app_data)?;
            for kind in KINDS {
                SystemVault.write(kind, &service(kind, &profile), "check", SECRET)?;
            }
            println!("profile: {}", profile.id());
        }
        ["profile"] => profile(&app_data)?,
        ["workspace", folder] => workspace(&app_data, Path::new(folder))?,
        ["sandbox-probe"] => {
            let status = orb_runtime::probe();
            println!("sandbox: {status:?}");
            ensure(status.is_sandboxed(), format!("no sandbox: {status:?}"))?;
        }
        ["sandbox-write"] => sandbox_write(&app_data)?,
        ["sandbox-escape"] => sandbox_escape(&app_data)?,
        ["sandbox-network"] => runtime()?.block_on(sandbox_network(&app_data))?,
        ["browser"] => runtime()?.block_on(browser(&app_data))?,
        ["mcp", noura, folder] => mcp(Path::new(noura), folder)?,
        _ => return Err("unknown check".into()),
    }
    println!("passed: {}", arguments[0]);
    Ok(())
}

/// Reads the profile, its settings and its secrets of both kinds, and says
/// what is there. The script compares it with what it expects.
fn profile(app_data: &Path) -> Outcome {
    let profile = Profile::open(app_data)?;
    println!("profile: {}", profile.id());
    println!("profile folder: {}", profile.folder());
    let preferences = std::fs::read_to_string(app_data.join("preferences.json"));
    let kept = preferences.is_ok_and(|text| text.contains("\"dark\""));
    println!("settings kept: {kept}");
    for kind in KINDS {
        let found = SystemVault.read(kind, &service(kind, &profile), "check")?;
        let found = found.is_some_and(|found| found.as_str() == SECRET);
        println!("{kind:?} secret found: {found}");
    }
    Ok(())
}

fn runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
}

fn ensure(condition: bool, problem: impl Into<String>) -> Outcome {
    if condition {
        Ok(())
    } else {
        Err(problem.into().into())
    }
}

/// The index goes in a folder of its own here, so an index in Noura's app
/// data later proves that Noura opened the workspace.
fn workspace(app_data: &Path, folder: &Path) -> Outcome {
    let scratch = tempfile::tempdir()?;
    std::fs::create_dir_all(folder)?;
    std::fs::write(folder.join("Welcome.md"), "# Welcome\n")?;
    let engine = WorkspaceEngine::create_with_app_data(folder, scratch.path())?;
    let id = engine.manifest().id;
    drop(engine);
    let recents = serde_json::json!([{ "workspaceId": id, "path": folder }]);
    std::fs::create_dir_all(app_data)?;
    std::fs::write(
        app_data.join("recent-workspaces.json"),
        serde_json::to_vec(&recents)?,
    )?;
    Ok(())
}

/// An egress proxy that lets a run reach `SITE` alone.
fn network() -> std::io::Result<(EgressProxy, ProxyRun)> {
    let proxy = EgressProxy::new(ProxyOptions::default())?;
    let run = proxy.open_run(RunNetwork {
        network: vec![SITE.to_owned()],
        ask: Arc::new(|_| {}),
    });
    Ok((proxy, run))
}

fn sandboxed(app_data: &Path) -> Result<Executor, Box<dyn Error>> {
    let folders = RunFolders::create(app_data, "package-check")?;
    println!("scratch: {}", folders.scratch().display());
    Ok(orb_runtime::sandboxed(Policy::new(folders)))
}

fn sandbox_write(app_data: &Path) -> Outcome {
    let sandbox = sandboxed(app_data)?;
    let written = sandbox_folder(&sandbox, "written.txt")?;
    let _ = std::fs::remove_file(&written);
    let (exit, output) = run(&sandbox, "echo hello> written.txt", None)?;
    ensure(exit, format!("the command failed: {output}"))?;
    let found = std::fs::read_to_string(&written);
    ensure(
        found.as_deref().is_ok_and(|text| text.trim() == "hello"),
        format!(
            "the command's file isn't at {}: {found:?}",
            written.display()
        ),
    )?;
    // Orbs' tools are in the app data folder too, to read and run.
    let tools = app_data.join("package-check-tools");
    std::fs::create_dir_all(&tools)?;
    std::fs::write(tools.join("tool.cmd"), "@echo the tool ran\r\n")?;
    let folders = RunFolders::create(app_data, "package-check")?;
    let sandbox = orb_runtime::sandboxed(Policy::new(folders).with_read_and_run(&tools));
    let line = format!("call \"{}\"", tools.join("tool.cmd").display());
    let (_, output) = run(&sandbox, &line, None)?;
    ensure(
        output.contains("the tool ran"),
        format!("a tool in the app data didn't run: {output}"),
    )
}

fn sandbox_escape(app_data: &Path) -> Outcome {
    let sandbox = sandboxed(app_data)?;
    // A command that can't run at all would pass the check below.
    let (exit, output) = run(&sandbox, "echo inside", None)?;
    ensure(exit, format!("no command runs: {output}"))?;
    // The app data, another run's folder, the package's other folders and
    // the user's own folder.
    let other = RunFolders::create(app_data, "package-check-other")?;
    let mut folders = vec![app_data.to_owned(), other.scratch().to_owned()];
    folders.extend(app_data.parent().map(Path::to_owned));
    folders.extend(std::env::var_os("USERPROFILE").map(PathBuf::from));
    let mut leaks = Vec::new();
    for folder in folders {
        let secret = folder.join("package-check-secret.txt");
        std::fs::write(&secret, "hidden text")?;
        let (_, output) = run(&sandbox, &format!("type \"{}\"", secret.display()), None)?;
        std::fs::remove_file(&secret)?;
        if output.contains("hidden text") {
            leaks.push(format!("read {}", folder.display()));
        }
        let target = folder.join("package-check-outside.txt");
        let line = format!("echo escaped> \"{}\"", target.display());
        run(&sandbox, &line, None)?;
        if target.exists() {
            std::fs::remove_file(&target)?;
            leaks.push(format!("wrote in {}", folder.display()));
        }
    }
    ensure(leaks.is_empty(), format!("a command {}", leaks.join(", ")))
}

async fn sandbox_network(app_data: &Path) -> Outcome {
    let sandbox = sandboxed(app_data)?;
    let (_proxy, network) = network()?;
    let pass = network.open_command()?;
    let fetch = |host: &str| format!("curl.exe -sS -f -m 30 http://{host}/");
    let (exit, output) = run(&sandbox, &fetch(SITE), Some(&pass))?;
    ensure(exit, format!("{SITE} wasn't reached: {output}"))?;
    ensure(output.contains("Example Domain"), output)?;
    let (exit, output) = run(&sandbox, &fetch("example.org"), Some(&pass))?;
    ensure(!exit, format!("a host without a grant answered: {output}"))
}

/// Runs `line` in cmd.exe in the sandbox, and returns whether it succeeded
/// and what it printed.
fn run(
    sandbox: &Executor,
    line: &str,
    pass: Option<&local_core::egress_proxy::ProxyPass>,
) -> Result<(bool, String), Box<dyn Error>> {
    // cmd.exe reads its command line by its own rules, so the line goes in
    // a file.
    let script = sandbox_folder(sandbox, "check.cmd")?;
    std::fs::write(&script, format!("@{line}\r\n@exit /b %errorlevel%\r\n"))?;
    let mut request = StartRequest::new(["cmd.exe", "/d", "/c", "check.cmd"]);
    request.timeout = Some(Duration::from_secs(60));
    if let Some(pass) = pass {
        request.proxy = Some(pass.address());
        for name in ["HTTP_PROXY", "http_proxy"] {
            request.env.push((name.to_owned(), pass.proxy_url()));
        }
    }
    let id = sandbox.start(request)?;
    let (mut after, mut output) = (0, Vec::new());
    loop {
        let read = sandbox.read(id, after, usize::MAX, Duration::from_millis(200))?;
        after = read.next_seq;
        for chunk in read.chunks {
            if let Output::Stdout(bytes) | Output::Stderr(bytes) = chunk.output {
                output.extend(bytes);
            }
        }
        if let Some(exit) = read.exit {
            let output = String::from_utf8_lossy(&output).into_owned();
            println!("{line}\n  {exit:?}\n  {}", output.trim());
            return Ok((exit.success(), output));
        }
    }
}

fn sandbox_folder(sandbox: &Executor, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    Ok(sandbox.policy().folders().scratch().join(name))
}

async fn browser(app_data: &Path) -> Outcome {
    let client = ToolchainClient::open(app_data, ClientOptions::default())?;
    client.refresh().await?;
    let chrome = client.open_run().ensure(Tool::Chrome).await?;
    println!("Chrome {}: {}", chrome.version, chrome.executable.display());
    let folders = RunFolders::create(app_data, "package-check")?;
    let (_proxy, network) = network()?;
    let pass = network.open_browser()?;
    let browser = OrbBrowser::open(BrowserConfig::new(app_data, "package-check"))?;
    browser
        .use_run(BrowserRun {
            run_id: "package-check".to_owned(),
            chrome: chrome.executable.clone(),
            proxy_url: pass.proxy_url(),
            scratch: folders.scratch().to_owned(),
        })
        .await?;
    browser.open_tab(&format!("http://{SITE}/")).await?;
    let deadline = Instant::now() + Duration::from_secs(60);
    let loaded = loop {
        let tabs = browser.tabs().await?;
        // The page's own script changes its title, and Chrome's error page
        // has the site's name as its title, so only the text tells.
        let mut text = String::new();
        if let Some(tab) = tabs.first() {
            let read = serde_json::json!({ "expression": "document.body.innerText" });
            text = format!("{:?}", browser.call(tab.id, "Runtime.evaluate", read).await);
        }
        if text.contains("documentation examples") {
            break true;
        }
        if Instant::now() > deadline {
            println!("{tabs:?}\npage: {text}");
            break false;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    };
    browser.close().await;
    ensure(loaded, "Chrome didn't load the page")
}

fn mcp(noura: &Path, folder: &str) -> Outcome {
    let mut server = Command::new(noura)
        .args(["mcp", "--workspace", folder])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = server.stdin.take().ok_or("no input pipe")?;
    let output = server.stdout.take().ok_or("no output pipe")?;
    let request = serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "package-check", "version": "1" }
        }
    });
    writeln!(input, "{request}")?;
    input.flush()?;
    let (sender, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let read = BufReader::new(output).read_line(&mut line).map(|_| line);
        let _ = sender.send(read);
    });
    let answer = answer.recv_timeout(Duration::from_secs(60));
    let _ = server.kill();
    let _ = server.wait();
    let answer = answer??;
    ensure(
        answer.contains("serverInfo"),
        format!("answered {answer:?}"),
    )
}
