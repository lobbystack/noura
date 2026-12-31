//! A running copy of Noura, used as a person uses it: through its window, by
//! the names its controls tell a screen reader.

use std::{
    path::PathBuf,
    process::{Child, Command},
    thread::sleep,
    time::{Duration, Instant},
};

use xa11y::{App, AppExt as _, Element, InputSim, Key, ScrollDelta, TreeNode};

use crate::home::Home;
#[cfg(target_os = "macos")]
use crate::quiet::{self, Quiet};
#[cfg(target_os = "macos")]
use std::sync::Arc;

/// How long to wait for something to show. A plugin compiles the first time
/// it starts, which takes a slow computer a while.
const PATIENCE: Duration = Duration::from_secs(20);

/// How long to wait for Noura's first window on launch. Cold starts under
/// software rendering on CI VMs can take longer than an in-app wait.
const STARTUP_PATIENCE: Duration = Duration::from_secs(60);

/// Where a window's edge, or a dialog's, may cover a control.
const EDGE: i32 = 36;

/// Words that never belong on a screen that works, in English and French.
const TROUBLE: [&str; 7] = [
    "Noura can\u{2019}t show this",
    "Noura ne peut pas afficher ceci",
    "The plugin failed",
    "failed to start",
    "failed too often",
    "Noura couldn't",
    "Noura couldn\u{2019}t",
];

pub type Result<T = ()> = std::result::Result<T, String>;

/// How to start the copy.
pub enum Start {
    /// A test copy on someone's own Mac, whose `start.sh` gives it a home
    /// and a keychain of its own.
    #[cfg(target_os = "macos")]
    Copy(PathBuf),
    /// The installed app, on a computer CI throws away.
    Installed(PathBuf),
}

pub struct Noura {
    pub home: Home,
    /// The second since 1970 Noura believes it starts at, for pictures.
    pub clock: Option<u64>,
    start: Start,
    running: Option<Running>,
}

struct Running {
    app: App,
    pid: u32,
    input: InputSim,
    child: Option<Child>,
    #[cfg(target_os = "macos")]
    quiet: Option<Arc<Quiet>>,
}

impl Noura {
    pub fn new(start: Start, home: Home) -> Self {
        Self {
            home,
            clock: None,
            start,
            running: None,
        }
    }

    /// Start Noura and wait for its first window.
    pub fn open(&mut self) -> Result {
        let running = match &self.start {
            #[cfg(target_os = "macos")]
            Start::Copy(folder) => {
                let program = format!("^{}/[^/]*[.]app/Contents/MacOS/noura", folder.display());
                if pid_of(&program).is_some() {
                    return Err(format!("{} already runs. Quit it first.", folder.display()));
                }
                let (library, pipe) = quiet::prepare(self.home.folder())?;
                let status = Command::new("sh")
                    .arg(folder.join("start.sh"))
                    .arg("-g")
                    .args([
                        "--env",
                        &format!("DYLD_INSERT_LIBRARIES={}", library.display()),
                    ])
                    .args(["--env", &format!("NOURA_QUIET={}", pipe.display())])
                    .args(match self.clock {
                        Some(clock) => vec!["--env".to_owned(), format!("NOURA_CLOCK={clock}")],
                        None => Vec::new(),
                    })
                    .status()
                    .map_err(|error| error.to_string())?;
                if !status.success() {
                    return Err("start.sh failed".to_owned());
                }
                let pid = until("the copy to start", || pid_of(&program))?;
                let ready = (|| -> Result<Running> {
                    let quiet = Arc::new(Quiet::new(&pipe).map_err(said)?);
                    let app = wait_for_window(pid, &mut None)?;
                    Ok(Running {
                        app,
                        pid,
                        input: InputSim::new(quiet.clone()),
                        child: None,
                        quiet: Some(quiet),
                    })
                })();
                match ready {
                    Ok(running) => running,
                    Err(error) => {
                        signal(pid, "-TERM");
                        return Err(error);
                    }
                }
            }
            Start::Installed(program) => {
                let home = self.home.folder();
                let mut command = Command::new(program);
                command
                    .env("HOME", home)
                    .env("CFFIXED_USER_HOME", home)
                    .env("RUST_LOG", "info");
                for folder in ["DATA", "CONFIG", "CACHE", "STATE"] {
                    command.env_remove(format!("XDG_{folder}_HOME"));
                }
                if let Some(clock) = self.clock
                    && cfg!(target_os = "linux")
                {
                    // The Ubuntu package libfaketime.
                    const LIBRARY: &str = "/usr/lib/x86_64-linux-gnu/faketime/libfaketimeMT.so.1";
                    if !std::path::Path::new(LIBRARY).exists() {
                        return Err(format!("The pictures need {LIBRARY}."));
                    }
                    command
                        .env("LD_PRELOAD", LIBRARY)
                        .env("FAKETIME_FMT", "%s")
                        .env("FAKETIME", format!("@{clock}"))
                        .env("FAKETIME_DONT_FAKE_MONOTONIC", "1")
                        .env("NO_FAKE_STAT", "1");
                }
                let mut child = Some(command.spawn().map_err(|error| error.to_string())?);
                let pid = child.as_ref().expect("just spawned").id();
                let ready = (|| -> Result<Running> {
                    let app = wait_for_window(pid, &mut child)?;
                    let input = xa11y::input_sim().map_err(said)?;
                    Ok(Running {
                        app,
                        pid,
                        input,
                        child: child.take(),
                        #[cfg(target_os = "macos")]
                        quiet: None,
                    })
                })();
                match ready {
                    Ok(running) => running,
                    Err(error) => {
                        if let Some(mut process) = child {
                            let _ = process.kill();
                            let _ = process.wait();
                        }
                        return Err(error);
                    }
                }
            }
        };
        self.running = Some(running);
        #[cfg(target_os = "windows")]
        {
            // GitHub Actions' Windows virtual display is 1024x768, which clips
            // Noura's default window unless it moves inside the display and fits.
            if let Ok(window) = self.window() {
                let _ = window.move_to(16, 16);
                let _ = window.resize_to(980, 700);
            }
        }
        Ok(())
    }

    pub fn is_open(&self) -> bool {
        self.running.is_some()
    }

    /// Quit as a person does, so Noura saves what it must.
    pub fn quit(&mut self) -> Result {
        let Some(mut running) = self.running.take() else {
            return Ok(());
        };
        #[cfg(target_os = "macos")]
        match &running.quiet {
            Some(quiet) => quiet.quit(),
            None => running.input.keyboard().chord(Key::Char('q'), &[Key::Meta]),
        }
        .map_err(said)?;
        #[cfg(not(target_os = "macos"))]
        {
            if running
                .input
                .keyboard()
                .chord(Key::Char('q'), &[Key::Ctrl])
                .is_err()
            {
                running.app.locator("window").close().map_err(said)?;
            }
        }
        let gone = until("Noura to quit", || (!running.runs()).then_some(()));
        if gone.is_err() {
            running.end();
        }
        gone
    }

    pub fn restart(&mut self) -> Result {
        self.quit()?;
        self.open()
    }

    fn running(&self) -> &Running {
        self.running.as_ref().expect("a journey opens Noura first")
    }

    #[cfg(target_os = "macos")]
    pub fn pid(&self) -> u32 {
        self.running().pid
    }

    /// The largest window.
    pub fn window(&self) -> Result<Element> {
        let windows = self.running().app.windows().map_err(said)?;
        windows
            .into_iter()
            .max_by_key(|window| window.bounds.map_or(0, |bounds| bounds.height))
            .ok_or_else(|| "Noura has no window.".to_owned())
    }

    pub fn resize(&self, (width, height): (u32, u32)) -> Result {
        let resized = self.window()?.resize_to(width, height);
        #[cfg(target_os = "linux")]
        if resized.is_err() {
            let pid = self.running().pid.to_string();
            let search = Command::new("xdotool")
                .args(["search", "--sync", "--onlyvisible", "--pid", &pid])
                .output()
                .map_err(|error| format!("xdotool search failed: {error}"))?;
            if !search.status.success() {
                return Err(format!("xdotool search exited with {}", search.status));
            }
            let stdout = String::from_utf8_lossy(&search.stdout);
            let window_id = stdout
                .lines()
                .map(str::trim)
                .rfind(|line| !line.is_empty())
                .ok_or_else(|| format!("xdotool search found no visible window for pid {pid}"))?;
            let status = Command::new("xdotool")
                .args([
                    "windowsize",
                    "--sync",
                    window_id,
                    &width.to_string(),
                    &height.to_string(),
                ])
                .status()
                .map_err(|error| format!("xdotool windowsize failed: {error}"))?;
            if status.success() {
                return Ok(());
            }
            return Err(format!("xdotool windowsize exited with {status}"));
        }
        resized.map_err(said)
    }

    /// Everything a screen reader finds in the window, as text.
    pub fn read(&self) -> Result<String> {
        self.running().app.dump(None).map_err(said)
    }

    /// Wait until `selector` shows, such as `button[name='New Orb']`.
    pub fn see(&self, selector: &str) -> Result<Element> {
        let locator = self.running().app.locator(selector);
        until(selector, || {
            let found = locator.element().ok()?;
            found
                .bounds
                .is_some_and(|bounds| bounds.width > 0)
                .then_some(found)
        })
    }

    /// Wait until the workspace's file at `path` holds `words`.
    pub fn file_holds(&self, path: &str, words: &str) -> Result {
        let file = self.home.workspace_folder().join(path);
        until(&format!("{path} to hold {words:?}"), || {
            let text = std::fs::read_to_string(&file).ok()?;
            text.contains(words).then_some(())
        })
        .map_err(|problem| {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            format!("{problem} It holds {text:?}.")
        })
    }

    /// Wait until nothing changes on screen, then list what's directly inside
    /// `role` `name`, each as its role and name.
    pub fn inside(&self, role: &str, name: &str) -> Result<Vec<String>> {
        self.settle()?;
        let tree = self.running().app.tree(None).map_err(said)?;
        let found = find(&tree, role, name).ok_or(format!("There is no {role} {name}."))?;
        let children = found.children.iter();
        Ok(children
            .map(|node| format!("{} {}", node.role, node.name.as_deref().unwrap_or_default()))
            .collect())
    }

    /// The names of everything `selector` finds now.
    pub fn names(&self, selector: &str) -> Result<Vec<String>> {
        let found = self
            .running()
            .app
            .locator(selector)
            .elements()
            .map_err(said)?;
        Ok(found
            .iter()
            .map(|each| each.name.clone().unwrap_or_default())
            .collect())
    }

    /// Wait until the window reads the same for a moment, then check that it
    /// reports no error.
    pub fn settle(&self) -> Result {
        const MOMENT: Duration = Duration::from_millis(400);
        let mut last = (String::new(), Instant::now());
        until("the window to settle", || {
            let read = self.read().ok()?;
            if read != last.0 {
                last = (read, Instant::now());
            }
            (last.1.elapsed() > MOMENT).then_some(())
        })?;
        self.no_trouble()
    }

    /// Click the middle of `selector` with the pointer, then check that
    /// nothing on screen reports an error.
    pub fn click(&self, selector: &str) -> Result {
        self.click_nth(selector, 1)
    }

    /// Click the `nth` thing `selector` finds, counted from 1.
    pub fn click_nth(&self, selector: &str, nth: usize) -> Result {
        let locator = self.running().app.locator(selector);
        let shown = self.window()?.bounds.ok_or("The window has no place.")?;
        let mut last = None;
        // A click aims at the middle, so wait until it stops moving.
        let target = until(&format!("{selector} {nth}"), || {
            let found = locator.elements().ok()?.into_iter().nth(nth - 1)?;
            let bounds = found.bounds.filter(|bounds| bounds.width > 0)?;
            // The rest of a long page waits below the window's edge.
            let middle = bounds.y + bounds.height as i32 / 2 - shown.y;
            let still = last == Some(bounds);
            last = Some(bounds);
            let turn = if middle > shown.height as i32 - EDGE {
                3
            } else if middle < EDGE && still {
                -3
            } else {
                0
            };
            if turn != 0 {
                let page = (
                    bounds.x + bounds.width as i32 / 2,
                    shown.y + shown.height as i32 / 2,
                );
                let wheel = ScrollDelta { dx: 0, dy: turn };
                let _ = self.running().input.mouse().scroll(page, wheel);
                return None;
            }
            still.then_some(found)
        })?;
        self.running().input.mouse().click(&target).map_err(said)?;
        sleep(Duration::from_millis(150));
        self.no_trouble()
    }

    pub fn type_text(&self, text: &str) -> Result {
        self.running()
            .input
            .keyboard()
            .type_text(text)
            .map_err(said)
    }

    pub fn press(&self, key: Key) -> Result {
        self.running().input.keyboard().press(key).map_err(said)
    }

    /// Press `key` with the key shortcuts go by: Command on a Mac, Control
    /// elsewhere.
    pub fn shortcut(&self, key: char) -> Result {
        let held = if cfg!(target_os = "macos") {
            Key::Meta
        } else {
            Key::Ctrl
        };
        self.hold(&[held], Key::Char(key))
    }

    /// Select the word before the caret.
    pub fn select_word(&self) -> Result {
        let word = if cfg!(target_os = "macos") {
            Key::Alt
        } else {
            Key::Ctrl
        };
        self.hold(&[word, Key::Shift], Key::ArrowLeft)
    }

    fn hold(&self, held: &[Key], key: Key) -> Result {
        let keyboard = self.running().input.keyboard();
        keyboard.chord(key, held).map_err(said)
    }

    /// Move the pointer out of the window's controls, so nothing is hovered.
    pub fn rest_pointer(&self) -> Result {
        let bounds = self.window()?.bounds.ok_or("The window has no place.")?;
        let edge = (
            bounds.x + bounds.width as i32 / 2,
            bounds.y + bounds.height as i32 - 3,
        );
        self.running().input.mouse().move_to(edge).map_err(said)
    }

    /// Fail when anything on screen reports an error, wherever it is.
    pub fn no_trouble(&self) -> Result {
        let tree = self.running().app.tree(None).map_err(said)?;
        match trouble(&tree) {
            Some(words) => Err(format!("The screen reports an error: {words}")),
            None => Ok(()),
        }
    }
}

impl Drop for Noura {
    fn drop(&mut self) {
        if let Some(running) = &mut self.running {
            running.end();
        }
    }
}

impl Running {
    fn runs(&mut self) -> bool {
        match &mut self.child {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => signal(self.pid, "-0"),
        }
    }

    /// End the copy this started, and no other.
    fn end(&mut self) {
        match &mut self.child {
            Some(child) => {
                let _ = child.kill();
                let _ = child.wait();
            }
            None => {
                signal(self.pid, "-TERM");
                let _ = until("Noura to end", || (!signal(self.pid, "-0")).then_some(()));
            }
        }
    }
}

/// The first alert or error text in `node`.
fn trouble(node: &TreeNode) -> Option<String> {
    let words = [&node.name, &node.value].into_iter().flatten();
    let words: Vec<&str> = words.map(String::as_str).collect();
    let bad = node.role == "alert"
        || words
            .iter()
            .any(|text| TROUBLE.iter().any(|bad| text.contains(bad)));
    if bad {
        return Some(words.join(" "));
    }
    node.children.iter().find_map(trouble)
}

fn find<'a>(node: &'a TreeNode, role: &str, name: &str) -> Option<&'a TreeNode> {
    if node.role == role && node.name.as_deref() == Some(name) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| find(child, role, name))
}

/// Wait until `pid` registers an accessibility app with at least one window.
/// Retries transient startup timeouts (such as AT-SPI `ATSPI_METHOD_TIMEOUT`
/// or Windows `IsHungAppWindow` while the first frame initializes) instead of
/// aborting on the first slow probe.
fn wait_for_window(pid: u32, child: &mut Option<Child>) -> Result<App> {
    let start = Instant::now();
    loop {
        if let Some(process) = child.as_mut() {
            match process.try_wait() {
                Ok(Some(status)) => {
                    return Err(format!("Noura exited before opening a window ({status})."));
                }
                Ok(None) => {}
                Err(error) => {
                    return Err(format!("Could not check Noura process: {error}"));
                }
            }
        } else if !signal(pid, "-0") {
            return Err("Noura exited before opening a window.".to_owned());
        }
        let last_error = match App::by_pid(pid, Duration::ZERO) {
            Ok(app) => match app.windows() {
                Ok(windows) if !windows.is_empty() => return Ok(app),
                Ok(_) => "the app registered with no windows yet".to_owned(),
                Err(error) => error.to_string(),
            },
            Err(error) => error.to_string(),
        };
        if start.elapsed() > STARTUP_PATIENCE {
            return Err(format!(
                "Waited {} s for the first window. Last error: {last_error}",
                STARTUP_PATIENCE.as_secs()
            ));
        }
        sleep(Duration::from_millis(100));
    }
}

/// Ask `ask` until it answers.
pub fn until<T>(what: &str, mut ask: impl FnMut() -> Option<T>) -> Result<T> {
    let start = Instant::now();
    loop {
        if let Some(answer) = ask() {
            return Ok(answer);
        }
        if start.elapsed() > PATIENCE {
            return Err(format!("Waited {} s for {what}.", PATIENCE.as_secs()));
        }
        sleep(Duration::from_millis(40));
    }
}

fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn signal(pid: u32, signal: &str) -> bool {
    Command::new("kill")
        .args([signal, &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(target_os = "macos")]
fn pid_of(program: &str) -> Option<u32> {
    let found = Command::new("pgrep").args(["-f", program]).output().ok()?;
    String::from_utf8(found.stdout)
        .ok()?
        .lines()
        .next()?
        .parse()
        .ok()
}
