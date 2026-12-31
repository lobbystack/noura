//! The home folder a copy of Noura runs with: emptied before each start, and
//! filled with the workspace a journey begins from.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde_json::json;

/// Every plugin Noura offers.
pub const PLUGINS: [&str; 8] = [
    "calendar",
    "chat",
    "dictation",
    "graph",
    "orbs",
    "projects",
    "tasks",
    "transcription",
];

/// The folder name of a workspace the tests write.
const WORKSPACE: &str = "Garden";

pub struct Home {
    folder: PathBuf,
    /// The plugin files people download, and the version they belong to.
    plugins: PathBuf,
    version: String,
    /// Files to lay over Noura's own, to see that the tests find a fault.
    over: Option<PathBuf>,
}

impl Home {
    /// Refuses a folder without a `.throwaway` file, so the tests never empty
    /// a home someone uses.
    pub fn new(
        folder: PathBuf,
        plugins: PathBuf,
        version: String,
        over: Option<PathBuf>,
    ) -> Result<Self, String> {
        if !folder.join(".throwaway").exists() {
            return Err(format!(
                "{} has no .throwaway file, so it may be someone's home folder.",
                folder.display()
            ));
        }
        Ok(Self {
            folder,
            plugins,
            version,
            over,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn documents(&self) -> PathBuf {
        self.folder.join("Documents")
    }

    /// Where [`Self::workspace`] writes.
    pub fn workspace_folder(&self) -> PathBuf {
        self.documents().join(WORKSPACE)
    }

    pub fn log(&self) -> PathBuf {
        self.app_data().join("logs/noura.log")
    }

    fn app_data(&self) -> PathBuf {
        self.folder.join(if cfg!(target_os = "macos") {
            "Library/Application Support/org.noura.Noura"
        } else if cfg!(target_os = "windows") {
            "AppData/Local/noura/Noura/data"
        } else {
            ".local/share/noura"
        })
    }

    /// Forget every workspace, plugin and choice, as on a new computer. The
    /// plugin files are there already, since a release that isn't public yet
    /// has none to download.
    pub fn empty(&self) -> io::Result<()> {
        self.clear(false)
    }

    /// Empty the home. `keep_plugins` leaves the ones Noura already compiled,
    /// which takes longer than anything else a start does.
    fn clear(&self, keep_plugins: bool) -> io::Result<()> {
        let plugins = self.app_data().join("plugins");
        let kept = self.folder.join("kept-plugins");
        if keep_plugins && plugins.exists() {
            fs::rename(&plugins, &kept)?;
        }
        let app_data = self.app_data();
        if app_data.exists() {
            fs::remove_dir_all(&app_data)?;
        }
        fs::create_dir_all(&app_data)?;
        clear_documents(&self.documents())?;
        if kept.exists() {
            fs::rename(&kept, &plugins)?;
        }
        let downloads = self
            .app_data()
            .join("plugins/downloads")
            .join(&self.version);
        fs::create_dir_all(&downloads)?;
        for file in fs::read_dir(&self.plugins)? {
            let file = file?;
            if file.path().extension().is_some_and(|kind| kind == "zip") {
                fs::copy(file.path(), downloads.join(file.file_name()))?;
            }
        }
        match &self.over {
            Some(over) => copy(over, &self.app_data()),
            None => Ok(()),
        }
    }

    /// Empty the home, then write a workspace with `plugins` on and `files` in
    /// it, which Noura opens at its next start.
    pub fn workspace(&self, plugins: &[&str], files: &[(&str, &str)]) -> io::Result<()> {
        const ID: &str = "workspace_01kdc7w4m2q8v5x1z9b3n6da1y";
        self.clear(true)?;
        let folder = self.workspace_folder();
        fs::create_dir_all(folder.join(".noura"))?;
        let plugins: String = plugins.iter().map(|id| format!("- {id}\n")).collect();
        let plugins = if plugins.is_empty() {
            " []\n".to_owned()
        } else {
            format!("\n{plugins}")
        };
        fs::write(
            folder.join(".noura/workspace.yaml"),
            format!(
                "id: {ID}\nformat_version: 1\ncreated: 2026-08-02T14:00:00Z\n\
                 updated: 2026-08-02T14:00:00Z\nenabled_plugins:{plugins}ignore: []\n"
            ),
        )?;
        for (path, text) in files {
            let path = folder.join(path);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, text)?;
        }
        fs::write(
            self.app_data().join("recent-workspaces.json"),
            json!([{ "workspaceId": ID, "path": folder }]).to_string(),
        )
    }

    /// Choose a theme and a language, as Settings saves them.
    pub fn choose(&self, appearance: &str, language: &str) -> io::Result<()> {
        fs::write(
            self.app_data().join("preferences.json"),
            json!({ "appearance": appearance, "language": language }).to_string(),
        )
    }
}

/// Clear workspaces inside `documents`. On Windows, `USERPROFILE\Documents`
/// contains protected system junctions (`My Music`, `My Pictures`, `My Videos`)
/// that fail `remove_dir_all` with Access Denied, so remove only Noura's own
/// workspace folders there.
fn clear_documents(documents: &Path) -> io::Result<()> {
    if cfg!(target_os = "windows") {
        clear_noura_workspaces(documents)
    } else {
        if documents.exists() {
            fs::remove_dir_all(documents)?;
        }
        fs::create_dir_all(documents)
    }
}

/// Remove Noura workspace directories inside `documents` without touching
/// symlinks, Windows reparse-point junctions, or unrelated folders.
fn clear_noura_workspaces(documents: &Path) -> io::Result<()> {
    fs::create_dir_all(documents)?;
    for entry in fs::read_dir(documents)? {
        let entry = entry?;
        let path = entry.path();
        if is_noura_workspace_dir(&path) {
            fs::remove_dir_all(&path)?;
        }
    }
    Ok(())
}

fn is_noura_workspace_dir(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & (FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return false;
        }
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name == WORKSPACE || name == "My workspace" || path.join(".noura").is_dir()
}

/// Copy everything in `from` into `to`, over what's there.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for file in fs::read_dir(from)? {
        let file = file?;
        let to = to.join(file.file_name());
        if file.file_type()?.is_dir() {
            copy(&file.path(), &to)?;
        } else {
            fs::copy(file.path(), to)?;
        }
    }
    Ok(())
}

/// A home for the installed app on a computer CI throws away.
pub fn throwaway(out: &Path) -> Result<PathBuf, String> {
    let said = |error: io::Error| error.to_string();
    // Windows finds a person's folders without reading the environment.
    let folder = match std::env::var_os("USERPROFILE") {
        Some(profile) if cfg!(target_os = "windows") => PathBuf::from(profile),
        _ => out.with_file_name("finished-app-home"),
    };
    fs::create_dir_all(&folder).map_err(said)?;
    fs::write(folder.join(".throwaway"), "").map_err(said)?;
    #[cfg(target_os = "macos")]
    keychain(&folder)?;
    // Without this file, a program on Linux finds no Documents folder.
    if cfg!(target_os = "linux") {
        fs::create_dir_all(folder.join(".config")).map_err(said)?;
        let folders = "XDG_DOCUMENTS_DIR=\"$HOME/Documents\"\n";
        fs::write(folder.join(".config/user-dirs.dirs"), folders).map_err(said)?;
    }
    Ok(folder)
}

/// macOS asks for a keychain in a home that has none.
#[cfg(target_os = "macos")]
fn keychain(home: &Path) -> Result<(), String> {
    let file = home.join("Library/Keychains/noura.keychain-db");
    for folder in ["Library/Keychains", "Library/Preferences"] {
        fs::create_dir_all(home.join(folder)).map_err(|error| error.to_string())?;
    }
    for arguments in [
        &["create-keychain", "-p", "test"][..],
        &["default-keychain", "-s"],
        &["list-keychains", "-s"],
        &["unlock-keychain", "-p", "test"],
        &["set-keychain-settings"],
    ] {
        if arguments[0] == "create-keychain" && file.exists() {
            continue;
        }
        let status = std::process::Command::new("security")
            .env("HOME", home)
            .args(arguments)
            .arg(&file)
            .status();
        if !status.is_ok_and(|status| status.success()) {
            return Err(format!("security {} failed", arguments[0]));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_noura_workspaces_removes_only_noura_folders() {
        let root =
            std::env::temp_dir().join(format!("finished-app-home-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let docs = root.join("Documents");
        fs::create_dir_all(docs.join("Garden/.noura")).unwrap();
        fs::create_dir_all(docs.join("My workspace")).unwrap();
        fs::create_dir_all(docs.join("Mon espace/.noura")).unwrap();
        fs::create_dir_all(docs.join("WindowsPowerShell")).unwrap();
        fs::write(docs.join("desktop.ini"), "[.ShellClassInfo]\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(docs.join("WindowsPowerShell"), docs.join("My Pictures"))
            .unwrap();

        clear_noura_workspaces(&docs).unwrap();

        assert!(!docs.join("Garden").exists());
        assert!(!docs.join("My workspace").exists());
        assert!(!docs.join("Mon espace").exists());
        assert!(docs.join("WindowsPowerShell").exists());
        assert!(docs.join("desktop.ini").exists());
        #[cfg(unix)]
        assert!(fs::symlink_metadata(docs.join("My Pictures")).is_ok());

        let _ = fs::remove_dir_all(&root);
    }
}
