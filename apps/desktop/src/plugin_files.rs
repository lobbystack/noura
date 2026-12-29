//! The plugins Noura makes that download when you add them: which files
//! this build takes, and from where. Both are fixed when it's built, so
//! nothing on a computer can point a copy of Noura at other files.
//! `scripts/package-desktop.sh` passes the list that
//! `scripts/build-shipped-plugins.sh` wrote.

use std::path::Path;

use app_core::{DOWNLOADED_PLUGINS, PinnedArchive, PluginDownloads};

/// The size and SHA-256 of each file.
const FILES: Option<&str> = option_env!("NOURA_PLUGIN_FILES");

/// Another address on GitHub that holds the files, for a package that
/// tests them before their release exists.
const ADDRESS: Option<&str> = option_env!("NOURA_PLUGIN_DOWNLOADS");

/// The plugin files this build takes. A debug build that runs from the
/// repository, as `cargo run` does, takes them from the folder
/// `scripts/build-shipped-plugins.sh` writes.
pub fn downloads() -> Result<PluginDownloads, String> {
    let version = env!("CARGO_PKG_VERSION");
    if let Some(files) = FILES {
        return PluginDownloads::new(version, PinnedArchive::parse_list(files)?, ADDRESS);
    }
    if cfg!(debug_assertions) {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/plugin-downloads");
        return PluginDownloads::in_folder(version, &built);
    }
    Err("this build names no plugin files; build it with scripts/package-desktop.sh".to_owned())
}

/// The smoke run's line about these plugins: the name of each, or the error
/// of a copy that lacks one. With `folder`, the files in it must also be
/// the ones this build takes, and start.
pub fn downloads_line(folder: Option<&Path>) -> Result<String, String> {
    const TITLE: &str = "Plugin downloads";
    let downloads = downloads().map_err(|error| format!("{TITLE}: missing ({error})"))?;
    let problems = app_core::check_downloaded_plugins(&downloads, folder);
    crate::licenses::plugins_line(TITLE, &DOWNLOADED_PLUGINS, &problems)
}
