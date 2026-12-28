//! Noura's folder of per-device state, and the Windows package this copy
//! may run from.
//!
//! The Microsoft Store installs Noura as an MSIX package. Windows sends
//! each new file a packaged app makes in AppData to a private overlay,
//! which it shows to that app alone at the usual path. Sandboxed commands
//! and other programs don't see those files, so a packaged Noura keeps its
//! state in the package's own folder, whose path is the same for everyone.
//!
//! The `.msi` keeps its state at the usual path. The Store copy takes a
//! copy of that folder the first time it runs, sign-in included, and then
//! the two go their own ways.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use crate::profile;

/// Where Noura keeps per-device state, such as indexes and the recent
/// list: the operating system's local app data folder, or the package's.
/// A packaged copy's first call brings the `.msi`'s state over.
///
/// `None` on iOS and Android, where the app passes its own container paths
/// to `App::launch_with`: `Application Support/Noura` on iOS and `filesDir`
/// on Android.
///
/// It panics in tests, which pass a temporary folder instead.
pub fn default_app_data_dir() -> Option<PathBuf> {
    if cfg!(any(target_os = "ios", target_os = "android")) {
        return None;
    }
    refuse_in_tests();
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let usual = directories::ProjectDirs::from("org", "noura", "Noura")?
                .data_local_dir()
                .to_owned();
            let Some(family) = package_family_name() else {
                return Some(usual);
            };
            let local = directories::BaseDirs::new()?.data_local_dir().to_owned();
            Some(packaged_app_data(&local, &usual, family))
        })
        .clone()
}

/// Whether [`default_app_data_dir`] panics in this build, as in every test.
/// Every crate whose tests can get there turns on `test-hooks`, for the
/// programs those tests start too. `package-check` is built with the tests'
/// features and needs the real folder.
pub const fn app_data_is_refused() -> bool {
    cfg!(all(
        any(test, feature = "test-hooks"),
        not(feature = "package-check")
    ))
}

/// Stops a test about to use this account's own Noura folders.
pub(crate) fn refuse_in_tests() {
    if app_data_is_refused() {
        panic!("a test must pass its own app data folder, not use this account's");
    }
}

/// The app data folder of a copy in the package `family`, where `local` is
/// the user's local AppData folder and `usual` is where the `.msi` keeps
/// its state.
fn packaged_app_data(local: &Path, usual: &Path, family: &str) -> PathBuf {
    // LocalCache stays out of Windows' own backups. The overlay is in
    // LocalCache\Local, so nothing but Noura makes this folder.
    let own = local
        .join("Packages")
        .join(family)
        .join("LocalCache")
        .join("Noura");
    if own.is_dir() {
        // A launch that stopped right after the copy left this undone.
        if let Err(error) = profile::retire(usual, &own) {
            tracing::warn!(%error, "the .msi's profile couldn't be marked as moved");
        }
        return own;
    }
    if !usual.is_dir() {
        return own;
    }
    match take_over(usual, &own) {
        Ok(()) => own,
        // Another launch finished first.
        Err(_) if own.is_dir() => own,
        // The `.msi`'s copy is running, or the disk is full. This launch
        // uses its folder, so it brings that copy forward, and the next
        // one tries again.
        Err(error) => {
            tracing::warn!(%error, "the .msi's app data couldn't be copied yet");
            usual.to_owned()
        }
    }
}

/// Copy the `.msi`'s state from `usual` to `own`, which appears complete or
/// not at all. The copy keeps the profile's ID, which its sign-in and keys
/// are saved under, and the `.msi` starts a new profile if it runs again:
/// two copies must never act as one sync device.
fn take_over(usual: &Path, own: &Path) -> io::Result<()> {
    let lock = match fs::OpenOptions::new()
        .write(true)
        .open(usual.join(INSTANCE_LOCK))
    {
        Ok(lock) => Some(lock),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    if let Some(lock) = &lock {
        fs2::FileExt::try_lock_exclusive(lock)?;
    }
    let part = own.with_extension(format!("part-{}", std::process::id()));
    if part.exists() {
        fs::remove_dir_all(&part)?;
    }
    let copied = copy_folder(usual, &part)
        .and_then(|()| profile::adopt(usual, &part, own))
        .and_then(|()| fs::rename(&part, own));
    if copied.is_err() {
        let _ = fs::remove_dir_all(&part);
    }
    copied?;
    profile::retire(usual, own)
}

const INSTANCE_LOCK: &str = "instance.lock";

/// Noura rebuilds or downloads these again, and a running MCP server can
/// hold an index open.
fn is_left_behind(name: &std::ffi::OsStr) -> bool {
    name == INSTANCE_LOCK
        || name == "toolchains"
        || name.to_string_lossy().starts_with("index.sqlite")
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if is_left_behind(&name) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_folder(&entry.path(), &to.join(name))?;
        } else if kind.is_file() {
            fs::copy(entry.path(), to.join(name))?;
        }
    }
    Ok(())
}

/// The family name of the MSIX package this process runs in, such as
/// `Noura_1a2b3c4d5e6f7`. `None` for every other copy of Noura.
pub fn package_family_name() -> Option<&'static str> {
    #[cfg(windows)]
    {
        static FAMILY: OnceLock<Option<String>> = OnceLock::new();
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
    use crate::Profile;

    #[test]
    #[should_panic(expected = "a test must pass its own app data folder")]
    fn no_test_gets_this_accounts_folder() {
        default_app_data_dir();
    }

    /// A crate's tests, examples and programs only refuse the folder when
    /// its manifest turns `test-hooks` on.
    #[test]
    fn every_crate_that_can_reach_the_folder_refuses_it_in_tests() {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut reaching = 0;
        for folder in ["apps", "crates"] {
            for entry in fs::read_dir(repository.join(folder)).unwrap() {
                let manifest = entry.unwrap().path().join("Cargo.toml");
                let Ok(text) = fs::read_to_string(&manifest) else {
                    continue;
                };
                let Some((_, dev)) = text.split_once("[dev-dependencies]") else {
                    assert!(!reaches(&text), "{}", manifest.display());
                    continue;
                };
                if reaches(&text) {
                    reaching += 1;
                    assert!(
                        dev.lines()
                            .any(|line| reaches(line) && line.contains("\"test-hooks\"")),
                        "{} needs local-core or app-core with test-hooks among its dev-dependencies",
                        manifest.display()
                    );
                }
            }
        }
        assert!(reaching >= 8, "only {reaching} crates found");
    }

    fn reaches(manifest: &str) -> bool {
        manifest
            .lines()
            .any(|line| line.starts_with("local-core = ") || line.starts_with("app-core = "))
    }

    struct Computer {
        local: tempfile::TempDir,
        usual: PathBuf,
        own: PathBuf,
    }

    impl Computer {
        fn new() -> Self {
            let local = tempfile::tempdir().unwrap();
            let usual = local.path().join("noura").join("Noura").join("data");
            let own = local.path().join("Packages/Noura_abc/LocalCache/Noura");
            Self { local, usual, own }
        }

        /// A computer where the `.msi` ran, and its profile's ID.
        fn with_msi() -> (Self, String) {
            let computer = Self::new();
            let id = computer.open_msi();
            let write = |path: &str| {
                let path = computer.usual.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, "the .msi's").unwrap();
            };
            write("preferences.json");
            write("workspaces/one/view-state.json");
            write("workspaces/one/index.sqlite-wal");
            write("toolchains/chrome/chrome.exe");
            write(INSTANCE_LOCK);
            (computer, id)
        }

        fn open_msi(&self) -> String {
            Profile::open(&self.usual).unwrap().id().to_owned()
        }

        /// Launch the Store copy, and return its folder.
        fn launch(&self) -> PathBuf {
            packaged_app_data(self.local.path(), &self.usual, "Noura_abc")
        }
    }

    #[test]
    fn a_new_store_install_uses_the_package_s_own_folder() {
        let computer = Computer::new();
        assert_eq!(computer.launch(), computer.own);
    }

    #[test]
    fn a_store_install_after_the_msi_keeps_its_settings_and_sign_in() {
        let (computer, id) = Computer::with_msi();
        for _ in 0..2 {
            assert_eq!(computer.launch(), computer.own);
            // The ID names every key in the credential store.
            assert_eq!(Profile::open(&computer.own).unwrap().id(), id);
        }
        for path in ["preferences.json", "workspaces/one/view-state.json"] {
            let copied = fs::read_to_string(computer.own.join(path)).unwrap();
            assert_eq!(copied, "the .msi's");
        }
        for path in [
            "workspaces/one/index.sqlite-wal",
            "toolchains",
            INSTANCE_LOCK,
        ] {
            assert!(!computer.own.join(path).exists(), "{path}");
        }
        // The `.msi` keeps its files.
        assert!(computer.usual.join("preferences.json").exists());
    }

    #[test]
    fn the_msi_s_copy_becomes_another_device() {
        let (computer, id) = Computer::with_msi();
        computer.launch();
        let theirs = computer.open_msi();
        assert_ne!(theirs, id);
        assert_eq!(computer.open_msi(), theirs);
        // Its later runs change nothing in the Store copy.
        assert_eq!(computer.launch(), computer.own);
        assert_eq!(Profile::open(&computer.own).unwrap().id(), id);
    }

    #[test]
    fn a_launch_that_stopped_after_the_copy_still_ends_with_one_owner() {
        let (computer, id) = Computer::with_msi();
        let before = fs::read(computer.usual.join(profile::PROFILE_FILE)).unwrap();
        computer.launch();
        fs::write(computer.usual.join(profile::PROFILE_FILE), before).unwrap();
        computer.launch();
        assert_ne!(computer.open_msi(), id);
        assert_eq!(Profile::open(&computer.own).unwrap().id(), id);
    }

    #[test]
    fn a_store_copy_installed_again_doesn_t_revive_the_old_device() {
        let (computer, id) = Computer::with_msi();
        computer.launch();
        fs::remove_dir_all(&computer.own).unwrap();
        assert_eq!(computer.launch(), computer.own);
        assert!(computer.own.join("preferences.json").exists());
        assert_ne!(Profile::open(&computer.own).unwrap().id(), id);
    }

    #[test]
    fn while_the_msi_s_copy_runs_the_store_copy_opens_its_folder() {
        let (computer, id) = Computer::with_msi();
        let lock = fs::File::open(computer.usual.join(INSTANCE_LOCK)).unwrap();
        fs2::FileExt::lock_exclusive(&lock).unwrap();
        assert_eq!(computer.launch(), computer.usual);
        assert_eq!(computer.open_msi(), id);
        drop(lock);
        assert_eq!(computer.launch(), computer.own);
        assert_eq!(Profile::open(&computer.own).unwrap().id(), id);
    }

    #[test]
    fn an_msi_installed_later_doesn_t_change_the_store_copy_s_folder() {
        let computer = Computer::new();
        fs::create_dir_all(&computer.own).unwrap();
        let id = Profile::open(&computer.own).unwrap().id().to_owned();
        let theirs = computer.open_msi();
        assert_eq!(computer.launch(), computer.own);
        assert_eq!(Profile::open(&computer.own).unwrap().id(), id);
        assert_eq!(computer.open_msi(), theirs);
    }
}
