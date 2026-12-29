//! The operating system's file IDs, by which sync knows a file that moved
//! (docs/workspace-format/sync-v2.md §9). An ID has to stay one file's:
//!
//! - macOS reports an inode number that APFS never gives to another file.
//! - Linux hands the number of a deleted file to the next new one, so its ID
//!   takes in when the file was created too.
//! - On Windows an ID takes a call of its own for each file, so sync asks
//!   for them only while it needs them.
//!
//! A volume that isn't known for IDs that last, such as FAT, exFAT or a
//! network folder, reports none: its numbers can be made up, change at each
//! mount or go to another file.

use super::*;

/// What this engine reads of the file IDs.
#[derive(Default)]
pub(super) struct FileIds {
    /// Whether sync needs them.
    wanted: AtomicBool,
    /// Whether the IDs of each device last, as this look found them.
    #[cfg(unix)]
    devices: Mutex<HashMap<u64, bool>>,
    /// Test hook: behaves as another platform does.
    #[cfg(any(test, feature = "test-hooks"))]
    stand_in: Mutex<Option<StandIn>>,
    /// Test hook: the inode numbers Linux would have given these files, by
    /// the ones they have.
    #[cfg(all(unix, any(test, feature = "test-hooks")))]
    reused: Mutex<HashMap<u64, u64>>,
    /// Test hook: a file whose bytes are only in the cloud.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(super) online_only: Mutex<Option<String>>,
    /// Test hook: a path the system says nothing about for now.
    #[cfg(any(test, feature = "test-hooks"))]
    no_answer: Mutex<Option<String>>,
    /// Test hook: what happens as sync's walk lists a path.
    #[cfg(any(test, feature = "test-hooks"))]
    pub(super) on_listed: Mutex<Option<OnListed>>,
    /// Test hook: a path whose file ID the system doesn't tell for now.
    #[cfg(any(test, feature = "test-hooks"))]
    no_id: Mutex<Option<PathBuf>>,
}

/// Told each path that sync's walk lists.
#[cfg(any(test, feature = "test-hooks"))]
type OnListed = Box<dyn FnMut(&str) + Send>;

/// The ID of the file that has the inode `number` and was created at `born`,
/// which tells it from an earlier file with that number.
#[cfg(any(target_os = "linux", all(unix, any(test, feature = "test-hooks"))))]
fn with_creation(number: u64, born: std::time::SystemTime) -> Option<u64> {
    let born = born.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos() as u64;
    // Two numbers or two times never give one ID alone.
    Some(number ^ born.wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

/// A platform whose file IDs a test stands in for.
#[cfg(any(test, feature = "test-hooks"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandIn {
    /// Windows: an ID only while sync asks for them.
    OnRequest,
    /// A volume whose IDs don't last, such as FAT and some network drives.
    Never,
    /// Linux, with the inode numbers a test gave out again.
    Linux,
}

/// Whether a file on the volume of `path` keeps its inode number.
#[cfg(unix)]
fn numbers_last(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut volume = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: `path` ends with NUL, and both outlive the call.
    if unsafe { libc::statfs(path.as_ptr(), volume.as_mut_ptr()) } != 0 {
        return false;
    }
    // SAFETY: the call succeeded, and zeroes are a valid `statfs` anyway.
    let volume = unsafe { volume.assume_init() };
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        let name = volume.f_fstypename.iter().map(|byte| *byte as u8);
        let name: Vec<u8> = name.take_while(|byte| *byte != 0).collect();
        matches!(name.as_slice(), b"apfs" | b"hfs")
    }
    #[cfg(target_os = "linux")]
    {
        // ext2 to ext4, Btrfs, XFS, F2FS, ZFS, bcachefs and tmpfs.
        const KNOWN: [u32; 7] = [
            0xef53,
            0x9123_683e,
            0x5846_5342,
            0xf2f5_2010,
            0x2fc1_2fc1,
            0xca45_1a4e,
            0x0102_1994,
        ];
        KNOWN.contains(&(volume.f_type as u32))
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "linux")))]
    {
        let _ = volume;
        false
    }
}

impl WorkspaceEngine {
    /// Says whether sync needs file IDs, which cost a call for each file on
    /// Windows. Returns whether that is new. Sync calls this before each
    /// look, since another volume can be there by then.
    pub fn want_file_ids(&self, wanted: bool) -> bool {
        #[cfg(unix)]
        if let Ok(mut devices) = self.file_ids.devices.lock() {
            devices.clear();
        }
        !self.file_ids.wanted.swap(wanted, Ordering::Relaxed) && wanted
    }

    /// Whether the volume of the file at `path` gives IDs that last.
    #[cfg(unix)]
    fn trusts_numbers(&self, path: &Path, metadata: &std::fs::Metadata) -> bool {
        use std::os::unix::fs::MetadataExt;
        self.file_ids.devices.lock().is_ok_and(|mut devices| {
            *devices
                .entry(metadata.dev())
                .or_insert_with(|| numbers_last(path))
        })
    }

    /// The file ID of the file at `path`, or `None` when the volume has none
    /// that lasts or, on Windows, while sync doesn't need them.
    pub fn file_id(&self, path: &Path, metadata: &std::fs::Metadata) -> Option<u64> {
        #[cfg(any(test, feature = "test-hooks"))]
        if self.file_ids.no_id.lock().ok()?.as_deref() == Some(path) {
            return None;
        }
        #[cfg(any(test, feature = "test-hooks"))]
        match *self.file_ids.stand_in.lock().ok()? {
            Some(StandIn::Never) => return None,
            Some(StandIn::OnRequest) if !self.file_ids.wanted.load(Ordering::Relaxed) => {
                return None;
            }
            #[cfg(unix)]
            Some(StandIn::Linux) => {
                use std::os::unix::fs::MetadataExt;
                let number = metadata.ino();
                let reused = self.file_ids.reused.lock().ok()?;
                let number = reused.get(&number).copied().unwrap_or(number);
                return with_creation(number, metadata.created().ok()?);
            }
            _ => {}
        }
        #[cfg(unix)]
        if !self.trusts_numbers(path, metadata) {
            return None;
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::MetadataExt;
            with_creation(metadata.ino(), metadata.created().ok()?)
        }
        #[cfg(all(unix, not(target_os = "linux")))]
        {
            use std::os::unix::fs::MetadataExt;
            Some(metadata.ino())
        }
        #[cfg(windows)]
        {
            let _ = metadata;
            if !self.file_ids.wanted.load(Ordering::Relaxed) {
                return None;
            }
            windows::file_id(path)
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (path, metadata);
            None
        }
    }

    /// Those of `ids` that no file has any more, wherever it went on the
    /// workspace's volume. Linux tells only the administrator, so there none
    /// is.
    pub fn gone_file_ids(&self, ids: &[u64]) -> Vec<u64> {
        #[cfg(any(test, feature = "test-hooks"))]
        if self
            .file_ids
            .stand_in
            .lock()
            .expect("the test hook")
            .is_some()
        {
            return Vec::new();
        }
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::MetadataExt;
            // This path reaches any file by its number.
            let find = |device: u64, id: u64| {
                std::fs::symlink_metadata(format!("/.vol/{device}/{id}")).map(|file| file.ino())
            };
            let Ok(root) = std::fs::metadata(&self.root) else {
                return Vec::new();
            };
            let mut devices: BTreeSet<u64> = BTreeSet::from([root.dev()]);
            if let Ok(seen) = self.file_ids.devices.lock() {
                devices.extend(seen.keys());
            }
            if find(root.dev(), root.ino()).ok() != Some(root.ino()) {
                return Vec::new();
            }
            let gone = |id: u64| {
                let missing = std::io::ErrorKind::NotFound;
                let mut devices = devices.iter();
                devices.all(|device| find(*device, id).is_err_and(|e| e.kind() == missing))
            };
            ids.iter().copied().filter(|id| gone(*id)).collect()
        }
        #[cfg(windows)]
        {
            windows::gone(&self.root, ids)
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let _ = ids;
            Vec::new()
        }
    }

    /// Test hook: reports file IDs as `platform` does.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn stand_in_file_ids(&self, platform: Option<StandIn>) {
        *self.file_ids.stand_in.lock().expect("the test hook") = platform;
    }

    /// Test hook: [`Self::read_synced`] finds the file at `relative` only in
    /// the cloud.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn stand_in_online_only(&self, relative: Option<&str>) {
        let mut online_only = self.file_ids.online_only.lock().expect("the test hook");
        *online_only = relative.map(str::to_owned);
    }

    /// Test hook: calls `hook` with each path as sync's walk lists it.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn on_listed(&self, hook: impl FnMut(&str) + Send + 'static) {
        *self.file_ids.on_listed.lock().expect("the test hook") = Some(Box::new(hook));
    }

    /// Test hook: sync's checks of `relative` fail, as Windows does for a
    /// path whose file or folder is on its way out.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn stand_in_no_answer(&self, relative: Option<&str>) {
        let mut no_answer = self.file_ids.no_answer.lock().expect("the test hook");
        *no_answer = relative.map(str::to_owned);
    }

    /// Test hook: the file at `relative` has no ID for now.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn stand_in_no_id(&self, relative: Option<&str>) {
        let mut no_id = self.file_ids.no_id.lock().expect("the test hook");
        *no_id = relative.map(|relative| self.root.join(relative));
    }

    /// Whether [`Self::stand_in_no_answer`] names `relative`.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn gives_no_answer(&self, relative: &str) -> bool {
        let no_answer = self.file_ids.no_answer.lock().expect("the test hook");
        no_answer.as_deref() == Some(relative)
    }

    /// Test hook: gives the file at `path` the inode number `number`, as
    /// Linux does with a deleted file's.
    #[cfg(all(unix, any(test, feature = "test-hooks")))]
    pub fn reuse_inode(&self, path: &Path, number: u64) {
        use std::os::unix::fs::MetadataExt;
        let file = std::fs::symlink_metadata(path).expect("a file");
        let mut reused = self.file_ids.reused.lock().expect("the test hook");
        reused.insert(file.ino(), number);
    }
}

#[cfg(windows)]
mod windows {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_INVALID_PARAMETER, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_ID_DESCRIPTOR, FILE_ID_DESCRIPTOR_0, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, FileIdType, GetFileInformationByHandle,
        GetVolumeInformationByHandleW, OpenFileById,
    };

    /// `FILE_SUPPORTS_OPEN_BY_FILE_ID`: the volume finds a file by its ID,
    /// so the ID lasts as long as the file. NTFS and ReFS say so, FAT and
    /// exFAT don't.
    const OPENS_BY_ID: u32 = 0x0100_0000;

    /// The ID of the file at `path`, from its volume's serial number and its
    /// index there. The open reads attributes only and shares everything, so
    /// it never keeps another app from the file.
    pub(super) fn file_id(path: &Path) -> Option<u64> {
        let file = std::fs::OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
            .ok()?;
        let handle = file.as_raw_handle();
        let mut flags = 0u32;
        // SAFETY: `file` keeps the handle open, `flags` outlives the call,
        // and the call takes null for each value the caller doesn't want.
        let known = unsafe {
            GetVolumeInformationByHandleW(
                handle,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut flags,
                std::ptr::null_mut(),
                0,
            )
        };
        if known == 0 || flags & OPENS_BY_ID == 0 {
            return None;
        }
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: `file` keeps the handle open and `info` outlives the call.
        if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 {
            return None;
        }
        let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
        // A volume without an index for the file says 0, or all ones when
        // its own is longer, as on ReFS.
        if index == 0 || index == u64::MAX {
            return None;
        }
        Some(index ^ volume(&info))
    }

    /// What an ID takes in of its volume: two files of one volume never
    /// share an ID, and those of two volumes hardly ever do.
    fn volume(info: &BY_HANDLE_FILE_INFORMATION) -> u64 {
        u64::from(info.dwVolumeSerialNumber).wrapping_mul(0x9e37_79b9_7f4a_7c15)
    }

    /// Those of `ids` that no file on the volume of the folder `root` has.
    pub(super) fn gone(root: &Path, ids: &[u64]) -> Vec<u64> {
        let folder = std::fs::OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(root);
        let Ok(folder) = folder else {
            return Vec::new();
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: `folder` keeps the handle open and `info` outlives the
        // call.
        if unsafe { GetFileInformationByHandle(folder.as_raw_handle(), &mut info) } == 0 {
            return Vec::new();
        }
        let missing = |id: u64| {
            let file = FILE_ID_DESCRIPTOR {
                dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32,
                Type: FileIdType,
                Anonymous: FILE_ID_DESCRIPTOR_0 {
                    FileId: (id ^ volume(&info)) as i64,
                },
            };
            // SAFETY: `folder` keeps the volume's handle open, `file`
            // outlives the call, and no security attributes are allowed.
            let handle = unsafe {
                OpenFileById(
                    folder.as_raw_handle(),
                    &file,
                    FILE_READ_ATTRIBUTES,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    std::ptr::null(),
                    FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                )
            };
            if handle == INVALID_HANDLE_VALUE {
                // The volume knows no such ID. Anything else, such as a
                // file you may not open, says nothing.
                let error = std::io::Error::last_os_error().raw_os_error();
                return error == Some(ERROR_INVALID_PARAMETER as i32)
                    || error == Some(ERROR_FILE_NOT_FOUND as i32);
            }
            // SAFETY: the call above opened it, and nothing else has it.
            unsafe { CloseHandle(handle) };
            false
        };
        // A folder that isn't found by its own ID proves nothing about others.
        let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
        if missing(index ^ volume(&info)) {
            return Vec::new();
        }
        ids.iter().copied().filter(|id| missing(*id)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save that replaces the file gives it the ID of the new one, and a
    /// rename or an edit in place keeps it.
    #[test]
    fn a_file_keeps_its_id_until_another_one_replaces_it() {
        let root = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let engine = WorkspaceEngine::create_with_app_data(root.path(), data.path()).unwrap();
        engine.want_file_ids(true);
        let at = |name: &str| root.path().join(name);
        let id = |name: &str| {
            let metadata = std::fs::symlink_metadata(at(name)).unwrap();
            engine.file_id(&at(name), &metadata).expect("an ID")
        };
        std::fs::write(at("a.txt"), "one").unwrap();
        std::fs::write(at("b.txt"), "two").unwrap();
        let (first, second) = (id("a.txt"), id("b.txt"));
        assert_ne!(first, second);
        std::fs::write(at("a.txt"), "edited").unwrap();
        assert_eq!(id("a.txt"), first);
        // Reading an ID shares the file with an app that has it open.
        let open = std::fs::File::options()
            .write(true)
            .open(at("a.txt"))
            .unwrap();
        assert_eq!(id("a.txt"), first);
        drop(open);
        std::fs::rename(at("a.txt"), at("moved.txt")).unwrap();
        assert_eq!(id("moved.txt"), first);
        std::fs::rename(at("b.txt"), at("moved.txt")).unwrap();
        assert_eq!(id("moved.txt"), second);
        std::fs::write(at("new.txt"), "three").unwrap();
        std::fs::remove_file(at("moved.txt")).unwrap();
        std::fs::rename(at("new.txt"), at("moved.txt")).unwrap();
        assert_ne!(id("moved.txt"), second);
    }

    /// Only a file that is gone for good is: one that moved, also out of the
    /// workspace, still has its ID.
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn a_file_id_is_gone_once_its_file_is() {
        let root = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let away = tempfile::tempdir().unwrap();
        let engine = WorkspaceEngine::create_with_app_data(root.path(), data.path()).unwrap();
        engine.want_file_ids(true);
        let mut ids = Vec::new();
        for name in [
            "stays.txt",
            "moves.txt",
            "leaves.txt",
            "saved.txt",
            "goes.txt",
        ] {
            let at = root.path().join(name);
            std::fs::write(&at, name).unwrap();
            let metadata = std::fs::symlink_metadata(&at).unwrap();
            ids.push(engine.file_id(&at, &metadata).expect("an ID"));
        }
        assert!(engine.gone_file_ids(&ids).is_empty());
        let at = |name: &str| root.path().join(name);
        std::fs::rename(at("moves.txt"), at("moved.txt")).unwrap();
        std::fs::rename(at("leaves.txt"), away.path().join("left.txt")).unwrap();
        std::fs::write(at("new.txt"), "new").unwrap();
        std::fs::rename(at("new.txt"), at("saved.txt")).unwrap();
        std::fs::remove_file(at("goes.txt")).unwrap();
        assert_eq!(engine.gone_file_ids(&ids), ids[3..]);
    }

    /// The numbers of an exFAT volume are made up.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_volume_without_inodes_reports_no_id() {
        let run = |arguments: &[&std::ffi::OsStr]| {
            let done = std::process::Command::new("/usr/bin/hdiutil")
                .args(arguments)
                .output()
                .expect("hdiutil runs");
            assert!(done.status.success(), "{done:?}");
        };
        /// Detaches the image however the test ends.
        struct Mounted(PathBuf);
        impl Drop for Mounted {
            fn drop(&mut self) {
                let mut detach = std::process::Command::new("/usr/bin/hdiutil");
                let _ = detach.args(["detach", "-force"]).arg(&self.0).output();
            }
        }
        let folder = tempfile::tempdir().unwrap();
        let image = folder.path().join("stick.dmg");
        let mount = folder.path().join("stick");
        std::fs::create_dir(&mount).unwrap();
        let words =
            |words: &str| -> Vec<std::ffi::OsString> { words.split(' ').map(Into::into).collect() };
        let mut create = words("create -size 20m -fs ExFAT -volname NouraTest");
        create.push(image.clone().into());
        run(&create
            .iter()
            .map(|word| word.as_os_str())
            .collect::<Vec<_>>());
        let mut attach = words("attach -nobrowse -mountpoint");
        attach.extend([mount.clone().into(), image.into()]);
        run(&attach
            .iter()
            .map(|word| word.as_os_str())
            .collect::<Vec<_>>());
        let mounted = Mounted(mount);
        let data = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let engine = WorkspaceEngine::create_with_app_data(root.path(), data.path()).unwrap();
        engine.want_file_ids(true);
        let id = |path: &Path| {
            std::fs::write(path, "text").unwrap();
            engine.file_id(path, &std::fs::symlink_metadata(path).unwrap())
        };
        assert_eq!(id(&mounted.0.join("a.txt")), None);
        assert!(id(&root.path().join("a.txt")).is_some());
    }

    /// `ReplaceFileW`, which many Windows apps save with, leaves the ID of
    /// the file that came in, and the backup keeps the old one.
    #[cfg(windows)]
    #[test]
    fn a_replaced_file_takes_the_id_of_the_new_one() {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;

        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        std::fs::write(at("a.txt"), "old").unwrap();
        std::fs::write(at("a.tmp"), "new").unwrap();
        let old = super::windows::file_id(&at("a.txt")).expect("an ID");
        let new = super::windows::file_id(&at("a.tmp")).expect("an ID");
        let wide =
            |name: &str| -> Vec<u16> { at(name).as_os_str().encode_wide().chain([0]).collect() };
        let (into, from, backup) = (wide("a.txt"), wide("a.tmp"), wide("a.bak"));
        // SAFETY: the three paths end with NUL and outlive the call.
        let replaced = unsafe {
            ReplaceFileW(
                into.as_ptr(),
                from.as_ptr(),
                backup.as_ptr(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert_ne!(replaced, 0);
        assert_eq!(super::windows::file_id(&at("a.txt")), Some(new));
        assert_eq!(super::windows::file_id(&at("a.bak")), Some(old));
    }
}
