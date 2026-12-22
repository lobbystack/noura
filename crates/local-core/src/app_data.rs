//! Noura's folder of per-device state, and the Windows package this copy
//! may run from.
//!
//! The Microsoft Store installs Noura as an MSIX package. Windows gives a
//! packaged app a private copy of any new folder it makes in AppData, and
//! shows it to that app at the usual path. Sandboxed commands and other
//! programs don't see it there, so a packaged Noura uses the private
//! folder's own path, which is the same for everyone.

use std::path::{Path, PathBuf};

/// Where Noura keeps per-device state, such as indexes and the recent
/// list: the operating system's local app data folder, or the package's.
pub fn default_app_data_dir() -> Option<PathBuf> {
    let usual = directories::ProjectDirs::from("org", "noura", "Noura")?
        .data_local_dir()
        .to_owned();
    let Some(family) = package_family_name() else {
        return Some(usual);
    };
    let local = directories::BaseDirs::new()?.data_local_dir().to_owned();
    Some(packaged_app_data(&local, &usual, family))
}

/// The app data folder of a copy in the package `family`, where `local` is
/// the user's local AppData folder and `usual` is where a copy without a
/// package keeps its state. A computer that ran the `.msi` first keeps
/// that folder, which Windows doesn't redirect because it exists.
fn packaged_app_data(local: &Path, usual: &Path, family: &str) -> PathBuf {
    let inside = usual.strip_prefix(local).unwrap_or(Path::new("Noura"));
    let own = local
        .join("Packages")
        .join(family)
        .join("LocalCache")
        .join("Local")
        .join(inside);
    // The package's folder comes first: once it holds this copy's state,
    // an `.msi` installed later doesn't take it over.
    if !own.is_dir() && usual.is_dir() {
        usual.to_owned()
    } else {
        own
    }
}

/// The family name of the MSIX package this process runs in, such as
/// `Noura_1a2b3c4d5e6f7`. `None` for every other copy of Noura.
pub fn package_family_name() -> Option<&'static str> {
    #[cfg(windows)]
    {
        static FAMILY: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        FAMILY.get_or_init(read_package_family_name).as_deref()
    }
    #[cfg(not(windows))]
    None
}

#[cfg(windows)]
fn read_package_family_name() -> Option<String> {
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;

    let mut length = 0;
    // SAFETY: a null buffer of length 0 asks for the length. A process
    // without a package gets APPMODEL_ERROR_NO_PACKAGE instead.
    let asked = unsafe { GetCurrentPackageFamilyName(&mut length, std::ptr::null_mut()) };
    if asked != ERROR_INSUFFICIENT_BUFFER {
        return None;
    }
    let mut name = vec![0u16; length as usize];
    // SAFETY: the buffer holds `length` UTF-16 units.
    let read = unsafe { GetCurrentPackageFamilyName(&mut length, name.as_mut_ptr()) };
    if read != ERROR_SUCCESS {
        return None;
    }
    let end = name.iter().position(|&unit| unit == 0)?;
    String::from_utf16(&name[..end]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_store_install_uses_the_package_s_own_folder() {
        let local = tempfile::tempdir().unwrap();
        let usual = local.path().join("noura").join("Noura").join("data");
        let own = local
            .path()
            .join("Packages/Noura_abc/LocalCache/Local/noura/Noura/data");
        assert_eq!(packaged_app_data(local.path(), &usual, "Noura_abc"), own);
    }

    #[test]
    fn a_store_install_after_the_msi_keeps_its_folder() {
        let local = tempfile::tempdir().unwrap();
        let usual = local.path().join("noura").join("Noura").join("data");
        std::fs::create_dir_all(&usual).unwrap();
        assert_eq!(packaged_app_data(local.path(), &usual, "Noura_abc"), usual);
    }

    #[test]
    fn an_msi_installed_later_doesn_t_move_the_store_copy_s_folder() {
        let local = tempfile::tempdir().unwrap();
        let usual = local.path().join("noura").join("Noura").join("data");
        let own = packaged_app_data(local.path(), &usual, "Noura_abc");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::create_dir_all(&usual).unwrap();
        assert_eq!(packaged_app_data(local.path(), &usual, "Noura_abc"), own);
    }
}
