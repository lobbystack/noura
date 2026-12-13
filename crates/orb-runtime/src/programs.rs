//! The programs a run starts. A move to another device lists them, so the
//! confirmation can say which programs the other device needs (ticket 31).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Finds the program `argv0` names: a path with a separator resolves
/// against `cwd`, a bare name against `path`, with `PATHEXT` on Windows.
pub fn resolve_program(argv0: &str, path: &[PathBuf], cwd: &Path) -> Option<PathBuf> {
    let named = Path::new(argv0);
    if named.components().count() > 1 || named.is_absolute() {
        let candidate = if named.is_absolute() {
            named.to_path_buf()
        } else {
            cwd.join(named)
        };
        return executable(&candidate);
    }
    path.iter()
        .find_map(|folder| executable(&folder.join(argv0)))
}

#[cfg(unix)]
fn executable(candidate: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let metadata = std::fs::metadata(candidate).ok()?;
    (metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .then(|| candidate.to_path_buf())
}

#[cfg(windows)]
fn executable(candidate: &Path) -> Option<PathBuf> {
    if candidate.extension().is_some() && candidate.is_file() {
        return Some(candidate.to_path_buf());
    }
    let extensions = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    extensions
        .split(';')
        .filter(|extension| !extension.is_empty())
        .map(|extension| {
            let mut name = candidate.as_os_str().to_owned();
            name.push(extension.to_ascii_lowercase());
            PathBuf::from(name)
        })
        .find(|path| path.is_file())
}

/// The programs one run started, each once, in the order of first start.
#[derive(Debug, Default)]
pub struct ProgramRecord {
    programs: Mutex<Vec<PathBuf>>,
}

impl ProgramRecord {
    pub fn record(&self, program: &Path) {
        let mut programs = self.programs.lock().unwrap_or_else(|e| e.into_inner());
        if !programs.iter().any(|known| known == program) {
            programs.push(program.to_path_buf());
        }
    }

    pub fn list(&self) -> Vec<PathBuf> {
        self.programs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}
