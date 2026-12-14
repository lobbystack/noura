//! What the stage needs of single files: a stamp that changes whenever a
//! file's bytes do, its link count, a clone or copy that never follows a
//! symlink, and its BLAKE3 revision.

use std::fs::File;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// What changes whenever a file's bytes change: its size, its modification
/// time and, where the platform has one, its change time, which no
/// program can set back, and its file ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stamp {
    pub len: u64,
    /// Nanoseconds since 1970 on Unix, 100-nanosecond intervals since 1601
    /// on Windows.
    pub modified: i64,
    pub changed: i64,
    pub id: u64,
}

/// What kind of entry a path holds, without following a symlink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    File,
    Folder,
    Symlink,
    /// A device, a socket, a pipe or anything else.
    Other,
}

/// A file's stamp and link count.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Facts {
    pub kind: Kind,
    pub stamp: Stamp,
    pub links: u64,
}

/// The facts of `path`, without following a symlink there.
#[cfg(unix)]
pub(crate) fn facts(path: &Path) -> io::Result<Facts> {
    let metadata = std::fs::symlink_metadata(path)?;
    Ok(unix_facts(&metadata))
}

#[cfg(unix)]
fn unix_facts(metadata: &std::fs::Metadata) -> Facts {
    use std::os::unix::fs::MetadataExt;
    let kind = metadata.file_type();
    let kind = if kind.is_symlink() {
        Kind::Symlink
    } else if kind.is_dir() {
        Kind::Folder
    } else if kind.is_file() {
        Kind::File
    } else {
        Kind::Other
    };
    let nanos =
        |seconds: i64, nanos: i64| seconds.saturating_mul(1_000_000_000).saturating_add(nanos);
    Facts {
        kind,
        stamp: Stamp {
            len: metadata.len(),
            modified: nanos(metadata.mtime(), metadata.mtime_nsec()),
            changed: nanos(metadata.ctime(), metadata.ctime_nsec()),
            id: metadata.ino(),
        },
        links: metadata.nlink(),
    }
}

#[cfg(windows)]
pub(crate) fn facts(path: &Path) -> io::Result<Facts> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, FileBasicInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
    };
    let metadata = std::fs::symlink_metadata(path)?;
    let kind = metadata.file_type();
    let kind = if kind.is_symlink() {
        Kind::Symlink
    } else if kind.is_dir() {
        Kind::Folder
    } else if kind.is_file() {
        Kind::File
    } else {
        Kind::Other
    };
    // A reparse point that isn't a symlink, such as a junction, counts as
    // one: the stage never follows it.
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Ok(Facts {
            kind: Kind::Symlink,
            stamp: Stamp {
                len: 0,
                modified: 0,
                changed: 0,
                id: 0,
            },
            links: 1,
        });
    }
    if kind != Kind::File {
        return Ok(Facts {
            kind,
            stamp: Stamp {
                len: metadata.len(),
                modified: metadata.last_write_time() as i64,
                changed: 0,
                id: 0,
            },
            links: 1,
        });
    }
    let file = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let handle = file.as_raw_handle();
    // SAFETY: both calls write only into the structs they're given, which
    // are sized for them, and the handle stays open until `file` drops.
    let (info, basic) = unsafe {
        let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(handle, &mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut basic: FILE_BASIC_INFO = std::mem::zeroed();
        if GetFileInformationByHandleEx(
            handle,
            FileBasicInfo,
            (&mut basic as *mut FILE_BASIC_INFO).cast(),
            std::mem::size_of::<FILE_BASIC_INFO>() as u32,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        (info, basic)
    };
    Ok(Facts {
        kind,
        stamp: Stamp {
            len: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
            modified: basic.LastWriteTime,
            changed: basic.ChangeTime,
            id: (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        },
        links: u64::from(info.nNumberOfLinks),
    })
}

/// The BLAKE3 revision of the file at `path`, as the workspace format
/// writes it: lowercase hex.
pub(crate) fn revision(path: &Path) -> io::Result<String> {
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(File::open(path)?)?;
    Ok(hasher.finalize().to_hex().to_string())
}

/// Puts a clone of the regular file at `source` at `destination`, which
/// must not exist: an APFS clone on macOS, a reflink on Linux file systems
/// that have them, a block clone where Windows offers one, and a copy
/// otherwise. A symlink at `source` fails. Returns the source's stamp,
/// taken before the clone, so a later change to the source always shows.
pub(crate) fn clone_file(source: &Path, destination: &Path) -> io::Result<Stamp> {
    #[cfg(unix)]
    {
        unix_clone(source, destination)
    }
    #[cfg(windows)]
    {
        let before = facts(source)?;
        if before.kind != Kind::File {
            return Err(not_a_file());
        }
        if std::fs::symlink_metadata(destination).is_ok() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        // CopyFileExW block-clones on ReFS and Dev Drives.
        std::fs::copy(source, destination)?;
        Ok(before.stamp)
    }
}

fn not_a_file() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "not a regular file")
}

#[cfg(unix)]
fn unix_clone(source: &Path, destination: &Path) -> io::Result<Stamp> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(source)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(not_a_file());
    }
    let stamp = unix_facts(&metadata).stamp;
    #[cfg(target_os = "macos")]
    {
        use std::os::fd::AsRawFd;
        use std::os::unix::ffi::OsStrExt;
        let target = std::ffi::CString::new(destination.as_os_str().as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "a NUL in the path"))?;
        const CLONE_NOFOLLOW: u32 = 0x0001;
        // SAFETY: the descriptor is open, and the path is a valid C string.
        let cloned = unsafe {
            libc::fclonefileat(
                file.as_raw_fd(),
                libc::AT_FDCWD,
                target.as_ptr(),
                CLONE_NOFOLLOW,
            )
        };
        if cloned == 0 {
            return Ok(stamp);
        }
        let error = io::Error::last_os_error();
        // Another volume, or one without clones: copy instead.
        if !matches!(
            error.raw_os_error(),
            Some(libc::ENOTSUP | libc::EXDEV | libc::EOPNOTSUPP)
        ) {
            return Err(error);
        }
    }
    copy_from(file, &metadata, destination)?;
    Ok(stamp)
}

/// Copies the open `file` to the new file `destination`, with a reflink
/// first on Linux, and gives it the source's permissions.
#[cfg(unix)]
fn copy_from(mut file: File, metadata: &std::fs::Metadata, destination: &Path) -> io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mode = metadata.permissions().mode() & 0o7777;
    let mut target = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode | 0o200)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(destination)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        // FICLONE, _IOW(0x94, 9, int): a reflink on Btrfs, XFS and others.
        const FICLONE: libc::c_ulong = 0x4004_9409;
        // SAFETY: both descriptors are open; the call only shares extents.
        let cloned = unsafe { libc::ioctl(target.as_raw_fd(), FICLONE as _, file.as_raw_fd()) };
        if cloned == 0 {
            std::fs::set_permissions(destination, std::fs::Permissions::from_mode(mode))?;
            return Ok(());
        }
    }
    // std copies with copy_file_range on Linux, which reflinks too where
    // the file system can.
    io::copy(&mut file, &mut target)?;
    std::fs::set_permissions(destination, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}
