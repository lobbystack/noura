//! `noura-mcp`, the program a command calls tools with. It needs nothing
//! installed: it is a bash script on macOS and Linux, and on Windows a
//! function that [`crate::shell`] gives PowerShell. It sends its words, each
//! ended by a zero byte, to the bridge that `NOURA_MCP_URL` names, and turns
//! the answer's status into its exit code: 200 is 0, 400 is 2 and anything
//! else is 1, with the answer on standard error.

use std::io;
use std::path::{Path, PathBuf};

/// One command's `noura-mcp`. The folder that holds the script goes with it.
#[derive(Debug)]
pub struct NouraMcp(Option<PathBuf>);

impl NouraMcp {
    /// Writes `noura-mcp` in a new folder inside `scratch`. No earlier
    /// command could put a program of its own beside it.
    #[cfg(unix)]
    pub fn stage(scratch: &Path) -> io::Result<Self> {
        use std::os::unix::fs::PermissionsExt;
        let folder = scratch.join(format!(".noura-bin-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir(&folder)?;
        let path = folder.join("noura-mcp");
        let staged = Self(Some(folder));
        std::fs::write(&path, include_str!("noura_mcp/noura-mcp"))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        Ok(staged)
    }

    /// Writes nothing: [`crate::shell`] gives PowerShell the function.
    #[cfg(not(unix))]
    pub fn stage(_scratch: &Path) -> io::Result<Self> {
        Ok(Self(None))
    }

    /// The folder to put on the command's `PATH`, when it needs one.
    pub fn folder(&self) -> Option<&Path> {
        self.0.as_deref()
    }
}

impl Drop for NouraMcp {
    fn drop(&mut self) {
        if let Some(folder) = &self.0 {
            let _ = std::fs::remove_file(folder.join("noura-mcp"));
            let _ = std::fs::remove_dir(folder);
        }
    }
}
