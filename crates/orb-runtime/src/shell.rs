//! The shell a command runs in.

/// The program and arguments that run `command` in the shell: `sh -c`,
/// or Windows PowerShell with the modules it doesn't load by itself in
/// the sandbox. `pip` runs as `python -m pip` where the toolchain gives
/// Python.
pub fn shell(command: &str, python: bool) -> Vec<String> {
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
            // Windows runs no script file by default, and `noura-mcp`, `npm`
            // and `npx` are script files. This covers the one command.
            "-ExecutionPolicy".to_owned(),
            "Bypass".to_owned(),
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
