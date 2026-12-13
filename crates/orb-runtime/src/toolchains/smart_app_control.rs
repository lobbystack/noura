//! Smart App Control, which on Windows 11 lets only signed or reputable
//! programs and libraries load. The toolchains Noura picks for Windows are
//! signed, but a package with a native extension that isn't, such as some
//! Python wheels, fails to load while it's on. The runtime names that
//! cause instead of leaving a bare error.

/// Smart App Control's state on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmartAppControl {
    /// It blocks unsigned code.
    On,
    /// It watches and may turn itself on.
    Evaluation,
    Off,
    /// Not Windows, or the state couldn't be read.
    Unknown,
}

/// The reason a command's result gives when Smart App Control blocked a
/// file it loaded.
pub const BLOCKED_REASON: &str = "Windows Smart App Control blocked a file without a trusted signature, such as a package's native extension. Use a package without native code, or ask the person to turn Smart App Control off in Windows Security.";

/// Phrases Windows and Python print when Smart App Control, or another
/// application control policy, refuses to load a file: error 4551
/// (`ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION`).
const BLOCKED_PHRASES: &[&str] = &[
    "An Application Control policy has blocked this file",
    "Application Control policy has blocked",
    "0x800711C7",
    "0x800711c7",
    "[WinError 4551]",
];

/// Reads Smart App Control's state: `VerifiedAndReputablePolicyState` in
/// `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy`, 1 for on, 2 for
/// evaluation and 0 for off.
pub fn state() -> SmartAppControl {
    #[cfg(windows)]
    {
        match read_policy_state() {
            Some(1) => SmartAppControl::On,
            Some(2) => SmartAppControl::Evaluation,
            Some(0) => SmartAppControl::Off,
            _ => SmartAppControl::Unknown,
        }
    }
    #[cfg(not(windows))]
    SmartAppControl::Unknown
}

/// The reason for a failed command whose output shows an application
/// control block, when Smart App Control is on or evaluating. `None`
/// otherwise, so the command's own error stands.
pub fn explain(output: &str, state: SmartAppControl) -> Option<&'static str> {
    if !matches!(state, SmartAppControl::On | SmartAppControl::Evaluation) {
        return None;
    }
    BLOCKED_PHRASES
        .iter()
        .any(|phrase| output.contains(phrase))
        .then_some(BLOCKED_REASON)
}

#[cfg(windows)]
fn read_policy_state() -> Option<u32> {
    use windows_sys::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW,
    };
    let key: Vec<u16> = "SYSTEM\\CurrentControlSet\\Control\\CI\\Policy\0"
        .encode_utf16()
        .collect();
    let value: Vec<u16> = "VerifiedAndReputablePolicyState\0".encode_utf16().collect();
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: the key and value names end with NUL, and `data` holds the
    // DWORD the call writes, `size` bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut data).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blocked_load_names_smart_app_control_only_when_it_is_on() {
        let python = "ImportError: DLL load failed while importing _native: An Application Control policy has blocked this file.";
        assert_eq!(explain(python, SmartAppControl::On), Some(BLOCKED_REASON));
        assert_eq!(
            explain(python, SmartAppControl::Evaluation),
            Some(BLOCKED_REASON)
        );
        assert_eq!(explain(python, SmartAppControl::Off), None);
        assert_eq!(explain("ModuleNotFoundError: x", SmartAppControl::On), None);
    }
}
