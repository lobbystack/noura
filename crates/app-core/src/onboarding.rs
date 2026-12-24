//! The dialog that creates a workspace or turns a plain folder into one:
//! its steps, what they hold, and whether a name and a place can be used.
//! It opens before any workspace, and over the open one from the workspace
//! switcher.
//!
//! Nothing here writes to disk. [`crate::App::finish_onboarding`] does, in
//! one write, once the last button is pressed.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
};

use crate::AppError;

/// Which step the dialog shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OnboardingStep {
    /// A new workspace, a folder or a recent workspace.
    #[default]
    Start,
    /// The new workspace's name and place.
    Create,
    /// The plugins, for a new workspace or for a plain folder.
    Plugins,
}

/// Whether a new workspace can go where the dialog says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum NewPlace {
    Free,
    /// The name is still empty.
    #[default]
    Unnamed,
    /// A folder has that name already. It can open instead.
    Taken,
    /// The name or the place can't be used, and why.
    Refused(String),
}

/// What the dialog holds.
#[derive(Default)]
pub struct Onboarding {
    pub(crate) step: OnboardingStep,
    pub(crate) name: String,
    /// The folder the new workspace's own folder goes in.
    pub(crate) parent: Option<PathBuf>,
    pub(crate) place: NewPlace,
    /// The plain folder that becomes a workspace, instead of a new one.
    pub(crate) folder: Option<PathBuf>,
    pub(crate) plugins: BTreeSet<String>,
    /// Why the last button's work failed.
    pub(crate) problem: Option<String>,
    pub(crate) check: Option<Check>,
}

/// A look at the disk on another thread, which a slow or missing drive
/// can hold up.
pub(crate) enum Check {
    /// Whether the new workspace can go where the dialog says. Continue
    /// waits for it when it's pressed first.
    Place {
        answer: Receiver<NewPlace>,
        going_on: bool,
    },
    /// What the chosen folder holds.
    Folder {
        folder: PathBuf,
        answer: Receiver<Result<FolderKind, AppError>>,
    },
}

/// What a folder someone chose holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderKind {
    Workspace,
    Plain,
}

impl Onboarding {
    pub fn step(&self) -> OnboardingStep {
        self.step
    }

    /// The new workspace's name, as typed.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn place(&self) -> &NewPlace {
        &self.place
    }

    /// Whether the plugins are for a folder that's there already, which
    /// Noura adds its `.noura` folder to.
    pub fn for_folder(&self) -> bool {
        self.folder.is_some()
    }

    pub fn has_plugin(&self, id: &str) -> bool {
        self.plugins.contains(id)
    }

    /// Why the workspace couldn't be created or set up.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Where the new workspace's folder goes.
    pub(crate) fn target(&self) -> Option<PathBuf> {
        Some(self.parent.as_ref()?.join(self.name.trim()))
    }

    /// Whether the disk still has to answer about a name or a folder.
    pub fn is_checking(&self) -> bool {
        self.check.is_some()
    }

    /// Whether a press waits for the disk.
    pub(crate) fn waits(&self) -> bool {
        matches!(
            self.check,
            Some(Check::Folder { .. } | Check::Place { going_on: true, .. })
        )
    }
}

/// What `name` alone says about a new workspace's place: `None` when only
/// the disk can tell.
pub(crate) fn check_name(name: &str) -> Option<NewPlace> {
    let name = name.trim();
    if name.is_empty() {
        return Some(NewPlace::Unnamed);
    }
    let refused = |why: &str| Some(NewPlace::Refused(why.to_owned()));
    if name.starts_with('.') || name.ends_with('.') {
        return refused("A name can't start or end with a period.");
    }
    let usable = workspace_format::normalize_file_name(name);
    let characters = name.chars().count();
    // Most file systems keep names of up to 255 bytes.
    if name.len() > 255 || characters > workspace_format::MAX_FILE_NAME_CHARS {
        return refused("That name is too long.");
    }
    if usable.chars().count() < characters {
        return refused("A name can't contain / \\ : * ? \" < > or |.");
    }
    if usable != name {
        return refused("Windows keeps that name for itself. Choose another.");
    }
    None
}

/// Whether a new folder can go at `target`. This only looks: it reads no
/// folder's contents, which macOS would ask about first in Documents, and
/// it creates nothing.
pub(crate) fn check_place(target: &Path) -> NewPlace {
    let refused = NewPlace::Refused;
    if std::fs::symlink_metadata(target).is_ok() {
        return if target.is_dir() {
            NewPlace::Taken
        } else {
            refused("A file with this name is already here.".to_owned())
        };
    }
    let Some(parent) = target.parent() else {
        return refused("Choose another location.".to_owned());
    };
    let Some(shown) = parent.to_str() else {
        return refused(AppError::unsupported_path().message);
    };
    match crate::workspace::check_folder(parent, shown) {
        Err(error) => refused(error.message),
        Ok(()) if !can_write(parent) => refused(cannot_save(shown)),
        Ok(()) => NewPlace::Free,
    }
}

pub(crate) fn cannot_save(folder: &str) -> String {
    format!("Noura can't save in {folder}. Choose another folder.")
}

/// Whether this account may add files to `folder`, as far as the system
/// says without a try.
#[cfg(unix)]
pub(crate) fn can_write(folder: &Path) -> bool {
    use rustix::fs::{Access, access};
    access(folder, Access::WRITE_OK | Access::EXEC_OK).is_ok()
}

/// Windows says only by a try, which waits for the last button.
#[cfg(not(unix))]
pub(crate) fn can_write(_folder: &Path) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_can_hold_accents_and_emoji_but_not_a_path() {
        for name in [
            "Été à Montréal",
            "Jardin 🌱",
            "日記",
            " Home ",
            "v1.2",
            "a & b",
        ] {
            assert_eq!(check_name(name), None, "{name}");
        }
        assert_eq!(check_name("  "), Some(NewPlace::Unnamed));
        let long = "🌱".repeat(70);
        for name in [
            "a/b", "a\\b", "a:b", "what?", "a|b", ".hidden", "..", "end.", "CON", "lpt1", &long,
        ] {
            assert!(
                matches!(check_name(name), Some(NewPlace::Refused(_))),
                "{name}"
            );
        }
    }

    #[test]
    fn a_place_is_free_taken_or_refused_and_stays_as_it_was() {
        let parent = tempfile::tempdir().unwrap();
        let at = |name: &str| check_place(&parent.path().join(name));
        std::fs::create_dir(parent.path().join("Home")).unwrap();
        std::fs::write(parent.path().join("File"), b"x").unwrap();
        assert_eq!(at("New"), NewPlace::Free);
        assert_eq!(at("Home"), NewPlace::Taken);
        assert!(matches!(at("File"), NewPlace::Refused(_)));
        assert!(matches!(at("Unplugged/New"), NewPlace::Refused(_)));
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_place_is_refused_before_any_try() {
        use std::os::unix::fs::PermissionsExt as _;
        let parent = tempfile::tempdir().unwrap();
        let locked = std::fs::Permissions::from_mode(0o555);
        std::fs::set_permissions(parent.path(), locked).unwrap();
        // An administrator may write anywhere.
        if std::fs::write(parent.path().join("try"), b"").is_err() {
            let place = check_place(&parent.path().join("New"));
            assert!(matches!(place, NewPlace::Refused(why) if why.contains("can't save")));
        }
        let open = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(parent.path(), open).unwrap();
    }
}
