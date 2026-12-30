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

#[cfg(target_os = "linux")]
pub(crate) mod linux {
    use std::io;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Mutex, PoisonError};
    use std::thread;

    type SpawnRequest = (Command, Sender<io::Result<Child>>);

    static SPAWNER: Mutex<Option<Sender<SpawnRequest>>> = Mutex::new(None);

    /// Spawn `command` from a process-lifetime thread with `PR_SET_PDEATHSIG`
    /// set to `SIGKILL`, so Linux ends the command if Noura crashes or is
    /// force-quit without triggering when a short-lived caller thread exits.
    pub(crate) fn spawn_with_pdeathsig(mut command: Command) -> io::Result<Child> {
        // SAFETY: `getpid` is always safe.
        let parent_pid = unsafe { libc::getpid() };
        // SAFETY: `prctl`, `getppid`, and `_exit` are async-signal-safe and
        // `parent_pid` is copied into the closure before fork.
        unsafe {
            command.pre_exec(move || {
                let rc = libc::prctl(
                    libc::PR_SET_PDEATHSIG,
                    libc::SIGKILL as libc::c_ulong,
                    0 as libc::c_ulong,
                    0 as libc::c_ulong,
                    0 as libc::c_ulong,
                );
                if rc != 0 {
                    return Err(io::Error::last_os_error());
                }
                if libc::getppid() != parent_pid {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
        let sender = spawner()?;
        let (reply, response) = mpsc::channel();
        if sender.send((command, reply)).is_err() {
            forget_spawner();
            return Err(io::Error::other("the command spawner thread stopped"));
        }
        response.recv().unwrap_or_else(|_| {
            forget_spawner();
            Err(io::Error::other(
                "the command spawner thread stopped before answering",
            ))
        })
    }

    fn spawner() -> io::Result<Sender<SpawnRequest>> {
        let mut slot = SPAWNER.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(sender) = slot.as_ref() {
            return Ok(sender.clone());
        }
        let (sender, requests) = mpsc::channel::<SpawnRequest>();
        thread::Builder::new()
            .name("orb-spawner".into())
            .spawn(move || {
                for (mut command, reply) in requests {
                    let result = command.spawn();
                    drop(command);
                    let _ = reply.send(result);
                }
            })
            .map_err(|error| io::Error::other(format!("couldn't start spawner thread: {error}")))?;
        *slot = Some(sender.clone());
        Ok(sender)
    }

    fn forget_spawner() {
        SPAWNER
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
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

        /// Puts the process behind `process` in the job. Processes it starts
        /// from then on join the job too.
        pub(crate) fn assign_handle(&self, process: HANDLE) -> io::Result<()> {
            // SAFETY: both handles are valid for the duration of the call.
            if unsafe { AssignProcessToJobObject(self.0, process) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }

        /// Puts the process with this ID in the job. Processes it starts
        /// from then on join the job too.
        pub(crate) fn assign_pid(&self, pid: u32) -> io::Result<()> {
            // SAFETY: OpenProcess returns null on failure, which is checked.
            let process = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
            if process.is_null() {
                return Err(io::Error::last_os_error());
            }
            let assigned = self.assign_handle(process);
            // SAFETY: `process` came from OpenProcess above.
            unsafe { CloseHandle(process) };
            assigned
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
