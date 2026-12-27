//! What the iOS app needs before and around [`crate::MobileApp::launch`]:
//! the diagnostic log, the folders iOS moved, and the workspaces to offer
//! when the last one can't open. Nothing here changes a workspace.

use std::path::{Component, Path, PathBuf};

/// What the log records. The graphics crates report every frame at `info`.
const LOG_FILTER: &str = "info,egui_wgpu=warn,wgpu_core=warn,wgpu_hal=warn,naga=warn";

/// The log file rotates at this size, and this many rotated files stay.
const LOG_FILE_BYTES: u64 = 1_000_000;
const LOG_FILES_KEPT: u64 = 3;

/// Start the diagnostic log in `app_data_path`, the same log the desktop
/// app keeps. The app calls this once per process, before it launches the
/// kernel. Returns whether the log is being written.
#[uniffi::export]
pub fn start_diagnostic_log(app_data_path: String) -> bool {
    use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

    let folder = app_core::log_folder(Path::new(&app_data_path));
    let file = logroller::LogRollerBuilder::new(folder.as_path(), Path::new(app_core::LOG_FILE))
        .rotation(logroller::Rotation::SizeBased(
            logroller::RotationSize::Bytes(LOG_FILE_BYTES),
        ))
        .max_keep_files(LOG_FILES_KEPT)
        .build();
    let Ok(file) = file else { return false };
    tracing_subscriber::registry()
        .with(EnvFilter::new(LOG_FILTER))
        .with(
            fmt::layer()
                .with_ansi(false)
                .with_writer(std::sync::Mutex::new(file)),
        )
        .try_init()
        .is_ok()
}

/// Record a problem the app met outside the kernel. `code` is a fixed word
/// in the app's source, never a name, a path or note text.
#[uniffi::export]
pub fn log_app_problem(code: String) {
    tracing::warn!(code = %code, "the app reported a problem");
}

/// The kernel's message `text` in `language`, a BCP 47 tag, naming this
/// device as an iPhone or iPad. Text the kernel didn't write stays as it is.
#[uniffi::export]
pub fn message_here(text: String, language: String) -> String {
    app_core::copy::message_here(
        app_core::Platform::Ios,
        app_core::i18n::Lang::from_tag(&language),
        &text,
    )
}

/// The report to share when Noura can't start, with names and paths
/// replaced, or `None` when the log has no entries.
#[uniffi::export]
pub fn startup_diagnostics(app_data_path: String) -> Option<String> {
    app_core::startup_report(Path::new(&app_data_path))
}

/// A workspace folder that is somewhere else now.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MovedFolder {
    pub from: String,
    pub to: String,
}

/// Point the saved workspace paths at their folders' new places, as their
/// bookmarks tell them. The app calls this before it launches the kernel.
#[uniffi::export]
pub fn move_workspaces(app_data_path: String, moved: Vec<MovedFolder>) {
    app_core::relocate_folders(Path::new(&app_data_path), &|saved| {
        moved
            .iter()
            .find(|folder| same_place(&folder.from, saved))
            .map(|folder| folder.to.clone())
    });
}

/// Whether two paths name one place. iOS writes `/private/var` as `/var`
/// too, and neither path may exist anymore.
fn same_place(left: &str, right: &str) -> bool {
    plain(Path::new(left)) == plain(Path::new(right))
}

fn plain(path: &Path) -> PathBuf {
    path.strip_prefix("/private")
        .map_or_else(|_| path.to_owned(), |rest| Path::new("/").join(rest))
}

/// Whether `folder` still is a workspace this device can reach.
#[uniffi::export]
pub fn is_workspace_there(folder_path: String) -> bool {
    holds_workspace(Path::new(&folder_path))
}

/// Whether `folder` is inside a workspace or has one somewhere in it. iOS may
/// not let the app look above a chosen folder, so a workspace in `known`
/// counts unless it's certain that its folder isn't one anymore.
pub(crate) fn overlaps_a_workspace(folder: &Path, known: &[PathBuf]) -> bool {
    // One the app may not look above keeps the name it came with.
    let real = |folder: &Path| plain(&folder.canonicalize().unwrap_or_else(|_| folder.to_owned()));
    let folder = real(folder);
    folder.ancestors().skip(1).any(holds_workspace)
        || known.iter().any(|root| {
            let root = real(root);
            root != folder
                && folder.starts_with(&root)
                && root.join(MANIFEST).try_exists().unwrap_or(true)
        })
        || has_workspace_in_it(&folder)
}

fn has_workspace_in_it(folder: &Path) -> bool {
    let mut waiting = vec![folder.to_owned()];
    while let Some(folder) = waiting.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            // A link leads out of the folder.
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) || entry.file_name() == ".noura" {
                continue;
            }
            if holds_workspace(&entry.path()) {
                return true;
            }
            waiting.push(entry.path());
        }
    }
    false
}

/// Point the saved workspace paths at the app's current Documents folder.
/// iOS moves an app's container when the app updates or a backup is
/// restored. A path changes only when nothing is left at the old one and
/// the same folder under `documents_path` holds a workspace.
#[uniffi::export]
pub fn relocate_workspaces(app_data_path: String, documents_path: String) {
    let documents = PathBuf::from(documents_path);
    app_core::relocate_folders(Path::new(&app_data_path), &|saved| {
        moved_to(saved, &documents)
    });
}

/// The names of the workspaces in the Documents folder, in order. For a
/// device whose recent list is gone while its workspaces aren't.
#[uniffi::export]
pub fn workspaces_in_documents(documents_path: String) -> Result<Vec<String>, crate::MobileError> {
    let unreadable = |error: std::io::Error| crate::MobileError::Core {
        code: "documents_unreadable".to_owned(),
        message: error.to_string(),
    };
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&documents_path).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        if holds_workspace(&entry.path())
            && let Ok(name) = entry.file_name().into_string()
        {
            names.push(name);
        }
    }
    names.sort_by_key(|name| name.to_lowercase());
    Ok(names)
}

const MANIFEST: &str = ".noura/workspace.yaml";

fn holds_workspace(folder: &Path) -> bool {
    folder.join(MANIFEST).is_file()
}

/// Where the folder `saved` is now, or `None` when its path still holds or
/// it isn't under this app's Documents folder.
fn moved_to(saved: &str, documents: &Path) -> Option<String> {
    let saved = Path::new(saved);
    if saved.exists() {
        return None;
    }
    // .../Containers/Data/Application/<container>/Documents/<folder>
    let mut parts = saved.components();
    parts.find(|part| part.as_os_str() == "Application")?;
    parts.next()?;
    if parts.next()?.as_os_str() != "Documents" {
        return None;
    }
    let rest = parts.as_path();
    if rest.as_os_str().is_empty()
        || !rest
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let folder = documents.join(rest);
    if !holds_workspace(&folder) {
        return None;
    }
    folder.to_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace(folder: &Path) {
        std::fs::create_dir_all(folder.join(".noura")).unwrap();
        std::fs::write(folder.join(".noura/workspace.yaml"), "").unwrap();
    }

    #[test]
    fn a_workspace_neither_holds_another_nor_sits_in_one() {
        let device = tempfile::tempdir().unwrap();
        let at = |path: &str| device.path().join(path);
        workspace(&at("Noura/Garden"));
        for plain in [
            "Noura/Garden/Notes/Deep",
            "Noura/Plain/Deep",
            "Elsewhere/Work",
        ] {
            std::fs::create_dir_all(at(plain)).unwrap();
        }

        assert!(overlaps_a_workspace(&at("Noura"), &[]));
        assert!(overlaps_a_workspace(&at("Noura/Garden/Notes/Deep"), &[]));
        assert!(!overlaps_a_workspace(&at("Noura/Plain"), &[]));
        assert!(!overlaps_a_workspace(
            &at("Noura/Garden"),
            &[at("Noura/Garden")]
        ));
        // Known once, and a plain folder now.
        assert!(!overlaps_a_workspace(
            &at("Elsewhere"),
            &[at("Elsewhere/Work")]
        ));
        assert!(!overlaps_a_workspace(
            &at("Elsewhere/Work"),
            &[at("Elsewhere")]
        ));
        assert!(!overlaps_a_workspace(&at("Noura/Plain"), &[at("Noura/Pl")]));

        // The app may not look into the folder above.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |mode| std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(at("Elsewhere"), mode(0o000)).unwrap();
            let refused = overlaps_a_workspace(&at("Elsewhere/Work"), &[at("Elsewhere")]);
            std::fs::set_permissions(at("Elsewhere"), mode(0o755)).unwrap();
            assert!(refused);
        }
    }

    #[test]
    fn a_moved_folder_is_found_under_either_name_of_its_path() {
        assert!(same_place(
            "/private/var/mobile/Garden",
            "/var/mobile/Garden"
        ));
        assert!(!same_place(
            "/private/var/mobile/Garden",
            "/var/mobile/Yard"
        ));
    }
}
