//! Process groups on Unix and job objects on Windows.

#[cfg(unix)]
pub(crate) mod unix {
    use std::io;

    /// Sends `signal` to the process group `group`. A group that's gone
    /// already counts as success.
    pub(crate) fn signal_group(group: u32, signal: i32) -> io::Result<()> {
        let Ok(group) = libc::pid_t::try_from(group) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "bad process group",
            ));
        };
        if group <= 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "bad process group",
            ));
        }
        // SAFETY: kill only sends a signal; a negative pid names a group.
        let result = unsafe { libc::kill(-group, signal) };
        if result == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            Ok(())
        } else {
            Err(error)
        }
    }

    /// The shell words that run `program` with `args`, quoted for
    /// `/bin/sh`, as `exec` so the program keeps the shell's process.
    pub(crate) fn exec_line(program: &str, args: &[String]) -> String {
        let mut line = String::from("exec ");
        line.push_str(&quote(program));
        for arg in args {
            line.push(' ');
            line.push_str(&quote(arg));
        }
        line
    }

    fn quote(word: &str) -> String {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

#[cfg(windows)]
pub(crate) mod windows {
    use std::io;

    /// The family name of the MSIX package this process runs in, if any.
    pub fn package_family_name() -> Option<String> {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;

        // Windows allows 64 characters and a null.
        let mut name = [0u16; 65];
        let mut length = name.len() as u32;
        // SAFETY: the buffer holds `length` UTF-16 units.
        let read = unsafe { GetCurrentPackageFamilyName(&mut length, name.as_mut_ptr()) };
        if read != ERROR_SUCCESS {
            return None;
        }
        let end = name.iter().position(|&unit| unit == 0)?;
        String::from_utf16(&name[..end]).ok()
    }

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_JOB_MEMORY,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
    };

    /// A job object that ends its processes when Noura closes it, with an
    /// optional cap on their committed memory.
    pub(crate) struct Job(HANDLE);

    // SAFETY: a job handle may be used from any thread.
    unsafe impl Send for Job {}

    impl Job {
        pub(crate) fn new(memory: Option<u64>) -> io::Result<Self> {
            // SAFETY: no name and default security; the handle is checked.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self(handle);
            // SAFETY: an all-zero JOBOBJECT_EXTENDED_LIMIT_INFORMATION is valid.
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if let Some(memory) = memory {
                info.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_JOB_MEMORY;
                info.JobMemoryLimit = usize::try_from(memory).unwrap_or(usize::MAX);
            }
            // SAFETY: `info` is the structure this information class takes.
            let ok = unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&raw const info).cast(),
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }

        /// Puts the process with this ID in the job. Processes it starts
        /// from then on join the job too.
        pub(crate) fn assign_pid(&self, pid: u32) -> io::Result<()> {
            // SAFETY: OpenProcess returns null on failure, which is checked.
            let process = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
            if process.is_null() {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: both handles are valid; the process handle closes after.
            let ok = unsafe { AssignProcessToJobObject(self.0, process) };
            let error = io::Error::last_os_error();
            // SAFETY: `process` came from OpenProcess above.
            unsafe { CloseHandle(process) };
            if ok == 0 { Err(error) } else { Ok(()) }
        }

        pub(crate) fn terminate(&self) -> io::Result<()> {
            // SAFETY: the job handle is valid until drop.
            if unsafe { TerminateJobObject(self.0, 1) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle came from CreateJobObjectW and closes once.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// One command line for `CreateProcessW`, quoted as the Microsoft C
    /// runtime parses it.
    pub(crate) fn command_line(program: &str, args: &[String]) -> String {
        let mut line = String::new();
        for (index, word) in std::iter::once(program)
            .chain(args.iter().map(String::as_str))
            .enumerate()
        {
            if index > 0 {
                line.push(' ');
            }
            quote_into(&mut line, word);
        }
        line
    }

    fn quote_into(line: &mut String, word: &str) {
        if !word.is_empty() && !word.contains([' ', '\t', '\n', '\u{b}', '"']) {
            line.push_str(word);
            return;
        }
        line.push('"');
        let mut backslashes = 0;
        for c in word.chars() {
            match c {
                '\\' => backslashes += 1,
                '"' => {
                    line.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                    line.push('"');
                    backslashes = 0;
                }
                _ => {
                    line.extend(std::iter::repeat_n('\\', backslashes));
                    line.push(c);
                    backslashes = 0;
                }
            }
        }
        line.extend(std::iter::repeat_n('\\', backslashes * 2));
        line.push('"');
    }
}
