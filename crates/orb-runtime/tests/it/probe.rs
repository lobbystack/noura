//! The probe's answers, with the operating system's version and the
//! user-namespace trial behind a test seam.

use orb_runtime::{HostChecks, OsVersion, Reason, SandboxStatus, probe_with, windows_supported};

struct Host {
    os: OsVersion,
    user_namespaces: Result<(), String>,
    sandbox: Result<(), String>,
}

impl HostChecks for Host {
    fn os_version(&self) -> OsVersion {
        self.os
    }
    fn user_namespaces(&self) -> Result<(), String> {
        self.user_namespaces.clone()
    }
    fn sandbox_check(&self) -> Result<(), String> {
        self.sandbox.clone()
    }
}

fn host(os: OsVersion) -> Host {
    Host {
        os,
        user_namespaces: Ok(()),
        sandbox: Ok(()),
    }
}

fn reason(host: &Host) -> Option<Reason> {
    match probe_with(host) {
        SandboxStatus::Sandboxed => None,
        SandboxStatus::Unavailable(unavailable) => {
            assert!(!unavailable.detail.is_empty());
            Some(unavailable.reason)
        }
    }
}

#[test]
fn reasons() {
    let windows = |build, revision| host(OsVersion::Windows { build, revision });
    // Windows 10 and Windows 11 before 24H2's update 9278.
    assert_eq!(reason(&windows(19045, 5000)), Some(Reason::WindowsTooOld));
    assert_eq!(reason(&windows(22631, 9999)), Some(Reason::WindowsTooOld));
    assert_eq!(reason(&windows(26100, 9277)), Some(Reason::WindowsTooOld));
    assert_eq!(reason(&windows(26100, 9278)), None);
    assert_eq!(reason(&windows(26200, 9278)), None);
    assert_eq!(reason(&windows(26300, 9549)), Some(Reason::WindowsTooOld));
    assert_eq!(reason(&windows(28000, 2804)), None);

    // macOS before 15.
    let macos = |major| host(OsVersion::Macos { major, minor: 0 });
    assert_eq!(reason(&macos(14)), Some(Reason::MacosTooOld));
    assert_eq!(reason(&macos(15)), None);
    assert_eq!(reason(&macos(27)), None);

    // Linux without unprivileged user namespaces.
    let mut linux = host(OsVersion::Linux);
    linux.user_namespaces = Err("bwrap: setting up uid map: Permission denied".into());
    assert_eq!(reason(&linux), Some(Reason::NoUserNamespaces));

    // A failed mxc-sdk check, on any system.
    for os in [
        OsVersion::Linux,
        OsVersion::Macos {
            major: 26,
            minor: 0,
        },
        OsVersion::Windows {
            build: 26100,
            revision: 9300,
        },
    ] {
        let mut failing = host(os);
        failing.sandbox = Err("slirp4netns isn't installed".into());
        assert_eq!(reason(&failing), Some(Reason::SandboxCheckFailed));
    }

    // A system mxc-sdk doesn't cover.
    assert_eq!(
        reason(&host(OsVersion::Other)),
        Some(Reason::UnsupportedSystem)
    );
}

#[test]
fn windows_builds() {
    assert!(!windows_supported(22000, 0));
    assert!(windows_supported(26100, 9278));
    assert!(windows_supported(26150, 1));
    assert!(windows_supported(29000, 1));
}

/// The real probe on this computer matches what CI expects of the runner.
#[test]
fn this_computer_matches_the_expectation() {
    let status = crate::support::status();
    eprintln!("probe() on this computer: {status:?}");
    match crate::support::expectation().as_deref() {
        Some("sandboxed") => assert!(status.is_sandboxed(), "{status:?}"),
        Some("unavailable") => assert!(!status.is_sandboxed(), "{status:?}"),
        Some(other) => panic!("NOURA_SANDBOX_EXPECTED is {other:?}"),
        None => {}
    }
}
