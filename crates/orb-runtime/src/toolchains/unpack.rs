//! Unpacks a checked download into a toolchain's folder. Every path stays
//! inside that folder: absolute paths, `..` and symlinks that point
//! outside fail the whole unpack.

use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Component, Path, PathBuf};

use super::manifest::ArchiveFormat;

/// Unpacks `archive` into `destination`, which exists.
pub(crate) fn unpack(archive: &Path, format: ArchiveFormat, destination: &Path) -> io::Result<()> {
    match format {
        ArchiveFormat::Zip => unzip(archive, destination),
        ArchiveFormat::TarGz => untar(archive, destination),
    }
}

fn unsafe_entry(name: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("the archive entry {name} leaves its folder"),
    )
}

/// A relative path of plain names, or `None`.
fn enclosed(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(name) => out.push(name),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Whether a symlink at `link` (relative to the folder) pointing at
/// `target` stays inside the folder.
fn link_stays_inside(link: &Path, target: &Path) -> bool {
    if target.is_absolute() || target.has_root() {
        return false;
    }
    let mut depth: usize = link.components().count().saturating_sub(1);
    for component in target.components() {
        match component {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => match depth.checked_sub(1) {
                Some(up) => depth = up,
                None => return false,
            },
            _ => return false,
        }
    }
    true
}

fn unzip(archive: &Path, destination: &Path) -> io::Result<()> {
    let mut zip =
        zip::ZipArchive::new(BufReader::new(File::open(archive)?)).map_err(io::Error::other)?;
    // Symlinks come last, so no file is ever written through one.
    let mut links: Vec<(PathBuf, PathBuf)> = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(io::Error::other)?;
        let name = entry
            .name()
            .map(|name| name.into_owned())
            .unwrap_or_default();
        let relative = entry
            .enclosed_name()
            .and_then(|path| enclosed(&path))
            .ok_or_else(|| unsafe_entry(&name))?;
        let path = destination.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&path)?;
            continue;
        }
        if entry.is_symlink() {
            let mut target = String::new();
            io::Read::read_to_string(&mut entry, &mut target)?;
            let target = PathBuf::from(target);
            if !link_stays_inside(&relative, &target) {
                return Err(unsafe_entry(&name));
            }
            links.push((relative, target));
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = File::create(&path)?;
        io::copy(&mut entry, &mut file)?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(mode & 0o755))?;
        }
    }
    for (relative, target) in links {
        make_link(destination, &relative, &target)?;
    }
    Ok(())
}

fn untar(archive: &Path, destination: &Path) -> io::Result<()> {
    let gz = flate2::read::GzDecoder::new(BufReader::new(File::open(archive)?));
    let mut tar = tar::Archive::new(gz);
    tar.set_preserve_permissions(false);
    tar.set_preserve_mtime(false);
    tar.set_unpack_xattrs(false);
    let mut links: Vec<(PathBuf, PathBuf)> = Vec::new();
    for entry in tar.entries()? {
        let mut entry = entry?;
        let header_path = entry.path()?.into_owned();
        let relative = enclosed(&header_path).ok_or_else(|| unsafe_entry(header_path.display()))?;
        let kind = entry.header().entry_type();
        let path = destination.join(&relative);
        if kind.is_dir() {
            fs::create_dir_all(&path)?;
        } else if kind.is_symlink() {
            let target = entry
                .link_name()?
                .ok_or_else(|| unsafe_entry(header_path.display()))?
                .into_owned();
            if !link_stays_inside(&relative, &target) {
                return Err(unsafe_entry(header_path.display()));
            }
            links.push((relative, target));
        } else if kind.is_hard_link() {
            let target = entry
                .link_name()?
                .ok_or_else(|| unsafe_entry(header_path.display()))?;
            let target = enclosed(&target).ok_or_else(|| unsafe_entry(header_path.display()))?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(destination.join(target), &path)?;
        } else if kind.is_file() || kind == tar::EntryType::Continuous {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut file = File::create(&path)?;
            io::copy(&mut entry, &mut file)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = entry.header().mode()? & 0o755;
                fs::set_permissions(&path, fs::Permissions::from_mode(mode))?;
            }
        }
        // Device files, FIFOs and other kinds have no place in a toolchain.
    }
    for (relative, target) in links {
        make_link(destination, &relative, &target)?;
    }
    Ok(())
}

#[cfg(unix)]
fn make_link(destination: &Path, relative: &Path, target: &Path) -> io::Result<()> {
    let path = destination.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    std::os::unix::fs::symlink(target, path)
}

/// Windows toolchains carry no symlinks; one fails the unpack rather than
/// needing a privilege Noura doesn't have.
#[cfg(not(unix))]
fn make_link(_destination: &Path, relative: &Path, _target: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("the archive holds a symlink, {}", relative.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_must_stay_inside() {
        let ok = |link: &str, target: &str| link_stays_inside(Path::new(link), Path::new(target));
        assert!(ok("a/b/link", "../c"));
        assert!(ok("a/link", "b/c"));
        assert!(ok("link", "c"));
        assert!(!ok("link", "../c"));
        assert!(!ok("a/link", "../../c"));
        assert!(!ok("a/link", "/etc/passwd"));
    }

    #[test]
    fn enclosed_paths_have_plain_names() {
        assert_eq!(enclosed(Path::new("a/./b")), Some(PathBuf::from("a/b")));
        assert_eq!(enclosed(Path::new("../a")), None);
        assert_eq!(enclosed(Path::new("/a")), None);
        assert_eq!(enclosed(Path::new("")), None);
    }
}
