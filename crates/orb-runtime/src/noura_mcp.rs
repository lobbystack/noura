//! `noura-mcp`, the program a command calls tools with. It is a script for
//! the shell each system has, so it needs nothing installed: bash on macOS
//! and Linux, and Windows PowerShell on Windows. It sends its words, each
//! ended by a zero byte, to the bridge that `NOURA_MCP_URL` names, and turns
//! the answer's status into its exit code: 200 is 0, 400 is 2 and anything
//! else is 1, with the answer on standard error.

use std::io;
use std::path::{Path, PathBuf};

/// The script's file, which a command calls as `noura-mcp`.
const FILE: &str = if cfg!(windows) {
    "noura-mcp.ps1"
} else {
    "noura-mcp"
};

const SCRIPT: &str = if cfg!(windows) {
    include_str!("noura_mcp/noura-mcp.ps1")
} else {
    include_str!("noura_mcp/noura-mcp")
};

/// The folder that holds one command's `noura-mcp`, which goes with it.
#[derive(Debug)]
pub struct NouraMcp(PathBuf);

impl NouraMcp {
    /// Writes `noura-mcp` in a new folder inside `scratch`. No earlier
    /// command could put a program of its own beside it.
    pub fn stage(scratch: &Path) -> io::Result<Self> {
        let name = format!(".noura-bin-{}", uuid::Uuid::new_v4().simple());
        let staged = Self(scratch.join(name));
        std::fs::create_dir(&staged.0)?;
        let path = staged.0.join(FILE);
        std::fs::write(&path, SCRIPT)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(staged)
    }

    /// The folder to put on the command's `PATH`.
    pub fn folder(&self) -> &Path {
        &self.0
    }
}

impl Drop for NouraMcp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join(FILE));
        let _ = std::fs::remove_dir(&self.0);
    }
}
