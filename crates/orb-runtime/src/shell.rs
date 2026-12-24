//! The shell a command runs in.

const NOURA_MCP: &str = include_str!("shell/noura-mcp.ps1");
const NPM: &str = include_str!("shell/npm.ps1");

/// The program and arguments that run `command` in the shell: `sh -c`,
/// or Windows PowerShell with the modules it doesn't load by itself in
/// the sandbox. `pip` runs as `python -m pip` where the toolchain gives
/// Python. `noura_mcp` says whether the command has [`crate::NouraMcp`].
///
/// On Windows, `noura-mcp`, `npm` and `npx` are functions in the text that
/// PowerShell gets. As script files, a policy could block them: Windows
/// runs none by default, and a Group Policy overrides `-ExecutionPolicy`.
pub fn shell(command: &str, python: bool, noura_mcp: bool) -> Vec<String> {
    if cfg!(windows) {
        let mut script = String::from(
            "Import-Module Microsoft.PowerShell.Management, Microsoft.PowerShell.Utility\n",
        );
        if python {
            script.push_str(
                "function python3 { python.exe @args }\n\
                 function pip { python.exe -m pip @args }\n\
                 function pip3 { python.exe -m pip @args }\n",
            );
        }
        if command.contains("npm") || command.contains("npx") {
            script.push_str(&code(NPM));
        }
        if noura_mcp {
            script.push_str(&code(NOURA_MCP));
        }
        script.push_str("$global:LASTEXITCODE = 0\n");
        script.push_str(command);
        script.push_str(
            "\nif (-not $?) { if ($LASTEXITCODE) { exit $LASTEXITCODE } else { exit 1 } }\n\
             exit $LASTEXITCODE",
        );
        vec![
            "powershell".to_owned(),
            "-NoProfile".to_owned(),
            "-NonInteractive".to_owned(),
            "-Command".to_owned(),
            script,
        ]
    } else {
        let script = if python {
            format!(
                "pip() {{ python3 -m pip \"$@\"; }}\npip3() {{ python3 -m pip \"$@\"; }}\n{command}"
            )
        } else {
            command.to_owned()
        };
        vec!["/bin/sh".to_owned(), "-c".to_owned(), script]
    }
}

/// `source` without its comments and indents: Windows limits the length of a
/// command line.
fn code(source: &str) -> String {
    source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .fold(String::new(), |code, line| code + line + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_functions_leave_room_for_the_command() {
        let functions = code(NOURA_MCP) + &code(NPM);
        assert!(functions.is_ascii());
        assert!(!functions.contains("\n#"));
        // Windows allows 32,767 characters.
        assert!(functions.len() < 5_000, "{}", functions.len());
    }
}
