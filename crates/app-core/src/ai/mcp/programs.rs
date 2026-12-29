//! Finds the programs that start local MCP servers. An app opened from the
//! Dock, Finder or a menu gets a `PATH` with the system's folders only, so
//! Noura asks your shell for the one your terminal has. That covers
//! Homebrew and version managers such as nvm, mise, Volta and fnm, with the
//! version you chose in them.

use std::{path::PathBuf, sync::OnceLock};

/// The folders of your shell's `PATH`, once it answered. None of them when
/// Noura has a terminal's own `PATH` already, or the shell didn't answer.
static SHELL: OnceLock<Vec<PathBuf>> = OnceLock::new();

/// Wait until the shell answered, which takes [`shell::PATIENCE`] at most.
pub(super) fn wait() {
    SHELL.get_or_init(shell::folders);
}

/// Ask the shell on a thread of its own, once, and then run `then`.
pub(super) fn look_up(then: impl FnOnce() + Send + 'static) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("shell-path".into())
            .spawn(|| {
                wait();
                then();
            });
    });
}

/// The program that `command` starts, as [`find`] gives it, or none while
/// the shell still has to answer, since that can change which one it is.
pub(super) fn find_now(command: &str) -> Option<PathBuf> {
    SHELL.get().and_then(|_| find(command))
}

#[cfg(not(unix))]
mod shell {
    /// Windows gives every app the same `PATH`.
    pub(super) fn folders() -> Vec<std::path::PathBuf> {
        Vec::new()
    }
}

#[cfg(unix)]
mod shell {
    use std::{
        io::Read as _,
        os::unix::process::CommandExt as _,
        path::{Path, PathBuf},
        process::{Command, Stdio},
        sync::mpsc,
        time::Duration,
    };

    /// How long the shell has to start and answer.
    const PATIENCE: Duration = Duration::from_secs(5);
    const MARK: &str = "noura-path";

    pub(super) fn folders() -> Vec<PathBuf> {
        // A terminal sets TERM, and its `PATH` is the shell's own.
        if std::env::var_os("TERM").is_some() {
            return Vec::new();
        }
        let shell = std::env::var_os("SHELL").map_or_else(
            || {
                PathBuf::from(if cfg!(target_os = "macos") {
                    "/bin/zsh"
                } else {
                    "/bin/bash"
                })
            },
            PathBuf::from,
        );
        ask(&shell, PATIENCE)
    }

    /// The `PATH` that `shell` has once it read its startup files, as in a
    /// new terminal window.
    pub(super) fn ask(shell: &Path, patience: Duration) -> Vec<PathBuf> {
        let known = ["zsh", "bash", "fish"];
        let name = shell.file_name().and_then(|name| name.to_str());
        if !shell.is_absolute() || !name.is_some_and(|name| known.contains(&name)) {
            return Vec::new();
        }
        let mut command = Command::new(shell);
        // Startup files can print anything, so a mark says where to read.
        command
            .args(["-i", "-l", "-c"])
            .arg(format!("echo; echo {MARK}; /usr/bin/printenv PATH"))
            // Oh My Zsh would ask whether to update.
            .env("DISABLE_AUTO_UPDATE", "true")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0);
        if let Some(home) = super::home() {
            command.current_dir(home);
        }
        let Ok(mut child) = command.spawn() else {
            return Vec::new();
        };
        let Some(mut stdout) = child.stdout.take() else {
            return Vec::new();
        };
        let (send, answer) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("shell-path-read".into())
            .spawn(move || {
                let mut bytes = Vec::new();
                let mut chunk = [0_u8; 4096];
                // A program the startup files leave running can hold the
                // pipe open, so the answer's own line ends the wait.
                while let Ok(read) = stdout.read(&mut chunk) {
                    bytes.extend_from_slice(&chunk[..read]);
                    let found = path_in(&bytes);
                    if found.is_some() || read == 0 || bytes.len() > 1024 * 1024 {
                        let _ = send.send(found.unwrap_or_default());
                        return;
                    }
                }
            });
        let folders = answer.recv_timeout(patience).unwrap_or_else(|_| {
            tracing::warn!("the shell didn't give its PATH in time");
            Vec::new()
        });
        // The shell has nothing left to do, and one that hangs goes too.
        if let Some(leader) = i32::try_from(child.id())
            .ok()
            .and_then(rustix::process::Pid::from_raw)
        {
            let _ = rustix::process::kill_process_group(leader, rustix::process::Signal::KILL);
        }
        let _ = child.wait();
        folders
    }

    /// The folders on the whole line after the last mark in `output`.
    fn path_in(output: &[u8]) -> Option<Vec<PathBuf>> {
        let output = String::from_utf8_lossy(output);
        let (_, after) = output.rsplit_once(&format!("\n{MARK}\n"))?;
        let (line, _) = after.split_once('\n')?;
        Some(std::env::split_paths(line).collect())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A `bash` that does what `script` says in place of a real one.
        fn fake(folder: &Path, script: &str) -> PathBuf {
            use std::os::unix::fs::PermissionsExt as _;
            let path = folder.join("bash");
            std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        #[test]
        fn the_shells_path_is_read_past_what_its_startup_files_print() {
            let folder = tempfile::tempdir().unwrap();
            let patience = crate::patience(Duration::from_secs(10));
            let chatty = fake(
                folder.path(),
                "echo Welcome; PATH=/one/bin:/two/bin; export PATH; sleep 60 & eval \"$4\"",
            );
            let started = std::time::Instant::now();
            assert_eq!(
                ask(&chatty, patience),
                [PathBuf::from("/one/bin"), PathBuf::from("/two/bin")]
            );
            assert!(
                started.elapsed() < patience,
                "the job it left holds nothing up"
            );
        }

        #[test]
        fn a_shell_that_hangs_or_isnt_one_gives_nothing() {
            let folder = tempfile::tempdir().unwrap();
            let hangs = fake(folder.path(), "sleep 60");
            assert!(ask(&hangs, Duration::from_millis(200)).is_empty());
            assert!(ask(Path::new("/usr/bin/true"), Duration::from_secs(1)).is_empty());
            assert!(ask(Path::new("bash"), Duration::from_secs(1)).is_empty());
        }
    }
}

pub(super) fn home() -> Option<PathBuf> {
    Some(directories::UserDirs::new()?.home_dir().to_owned())
}

/// Where Noura looks for a local server's program: your shell's `PATH`,
/// Noura's own, then the folders where people install such programs.
fn search_folders() -> Vec<PathBuf> {
    let mut folders = SHELL.get().cloned().unwrap_or_default();
    if let Some(path) = std::env::var_os("PATH") {
        folders.extend(std::env::split_paths(&path));
    }
    if let Some(home) = home() {
        for folder in [
            ".local/bin",
            ".cargo/bin",
            ".bun/bin",
            ".deno/bin",
            ".volta/bin",
            ".local/share/mise/shims",
            ".asdf/shims",
        ] {
            folders.push(home.join(folder));
        }
        // nvm keeps each version in a folder of its own: the newest first.
        let mut versions: Vec<(Vec<u64>, PathBuf)> =
            std::fs::read_dir(home.join(".nvm/versions/node"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let version = name
                        .trim_start_matches('v')
                        .split('.')
                        .map(|part| part.parse().unwrap_or(0))
                        .collect();
                    (version, entry.path().join("bin"))
                })
                .collect();
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        folders.extend(versions.into_iter().map(|(_, folder)| folder));
    }
    if cfg!(target_os = "macos") {
        folders.push("/opt/homebrew/bin".into());
    }
    if cfg!(unix) {
        folders.push("/usr/local/bin".into());
        folders.push("/usr/bin".into());
        folders.push("/bin".into());
    }
    // A relative folder would run whatever the current folder holds.
    folders.retain(|folder| folder.is_absolute());
    let mut seen = std::collections::HashSet::new();
    folders.retain(|folder| seen.insert(folder.clone()));
    folders
}

pub(super) fn search_path() -> std::ffi::OsString {
    std::env::join_paths(search_folders()).unwrap_or_default()
}

/// The program that `command` starts, as a full path, or none when this
/// computer has none by that name.
pub(super) fn find(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix("~/") {
        return runnable(home()?.join(rest));
    }
    let named = PathBuf::from(command);
    if named.is_absolute() {
        return runnable(named);
    }
    // A name only: `./run` means nothing without a folder to start from.
    if command.contains(['/', '\\']) {
        return None;
    }
    search_folders()
        .into_iter()
        .find_map(|folder| runnable(folder.join(command)))
}

#[cfg(unix)]
fn runnable(path: PathBuf) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let found = std::fs::metadata(&path).ok()?;
    (found.is_file() && found.permissions().mode() & 0o111 != 0).then_some(path)
}

#[cfg(not(unix))]
fn runnable(path: PathBuf) -> Option<PathBuf> {
    if path.is_file() && path.extension().is_some() {
        return Some(path);
    }
    ["exe", "cmd", "bat"].into_iter().find_map(|extension| {
        let mut name = path.clone().into_os_string();
        name.push(".");
        name.push(extension);
        let path = PathBuf::from(name);
        path.is_file().then_some(path)
    })
}
