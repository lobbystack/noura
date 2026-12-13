//! Starts Chrome on Windows in a job object, on a private desktop, with
//! its two debugging pipes as inherited handles.
//!
//! Adapted from agent-browser's `cli/src/native/cdp/windows_process.rs`
//! (`vercel-labs/agent-browser` at `8e9f220d`, Apache-2.0); see
//! `docs/provenance/agent-browser.md`. Changes: the debugging pipes join
//! the inherited handles and `--remote-debugging-io-pipes` names them;
//! standard error goes to `NUL`; the desktop is always private, since the
//! controller always runs Chrome headless; windows-sys 0.61 handle types;
//! `kill` and `wait` take `&self` so a waiter thread and the controller
//! share the child.
//!
//! The job is assigned at creation, so no Chrome process escapes it, and
//! the handle list limits inheritance to the pipes and `NUL` even when
//! another thread starts a process at the same moment: a sandboxed
//! command can never inherit a debugging pipe.

use std::ffi::{OsStr, c_void};
use std::fs::OpenOptions;
use std::io;
use std::marker::PhantomData;
use std::mem::{size_of, size_of_val};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::System::JobObjects::{
    CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CREATEWINDOW, DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS,
    HDESK,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
    INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_JOB_LIST, PROCESS_INFORMATION,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, UpdateProcThreadAttribute, WaitForSingleObject,
};

use super::process::Pipes;

/// Chrome's main process, its job and its desktop. The job ends before
/// the desktop and process handles close.
pub(crate) struct Child {
    process: OwnedHandle,
    job: OwnedHandle,
    _desktop: Desktop,
    pid: u32,
}

// SAFETY: the handles are kernel object handles that any thread may use.
unsafe impl Send for Child {}
unsafe impl Sync for Child {}

struct Desktop(HDESK);

impl Drop for Desktop {
    fn drop(&mut self) {
        // SAFETY: our private desktop handle, never selected on a thread.
        unsafe { CloseDesktop(self.0) };
    }
}

impl Child {
    pub fn spawn(program: &Path, args: &[String]) -> io::Result<(Self, Pipes)> {
        // A full path, so CreateProcess's search rules never apply.
        let program = std::fs::canonicalize(program)?;
        let application = wide(program.as_os_str())?;

        let (chrome_reads, to_chrome) = io::pipe()?;
        let (from_chrome, chrome_writes) = io::pipe()?;
        let read_handle = inheritable(chrome_reads.as_raw_handle() as HANDLE)?;
        let write_handle = inheritable(chrome_writes.as_raw_handle() as HANDLE)?;

        let mut command_line = quoted(program.as_os_str())?;
        let io_pipes = format!(
            "--remote-debugging-io-pipes={},{}",
            raw(&read_handle) as usize,
            raw(&write_handle) as usize
        );
        for arg in std::iter::once(io_pipes.as_str()).chain(args.iter().map(String::as_str)) {
            command_line.push(b' ' as u16);
            command_line.extend(quoted(OsStr::new(arg))?);
        }
        command_line.push(0);

        // SAFETY: null attributes create an unnamed job no child inherits.
        let job = owned(unsafe { CreateJobObjectW(null(), null()) })?;
        // SAFETY: zeroed is a valid value of this plain C struct.
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: limits has the layout and size this class needs.
        check(unsafe {
            SetInformationJobObject(
                raw(&job),
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const c_void,
                size_of_val(&limits) as u32,
            )
        })?;

        // Headless Chrome can still create hidden windows, which some
        // versions let the desktop window manager draw on yours; a private
        // desktop holds them.
        let mut desktop_name = wide(OsStr::new(&format!(
            "noura-browser-{}-{}",
            std::process::id(),
            unique()
        )))?;
        // SAFETY: the name ends in NUL; the default DACL applies.
        let desktop = unsafe {
            CreateDesktopW(
                desktop_name.as_ptr(),
                null(),
                null(),
                0,
                DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS,
                null(),
            )
        };
        if desktop.is_null() {
            return Err(io::Error::last_os_error());
        }
        let desktop = Desktop(desktop);

        let null_file = OpenOptions::new().read(true).write(true).open("NUL")?;
        let null_handle = inheritable(null_file.as_raw_handle() as HANDLE)?;
        let handles = [raw(&null_handle), raw(&read_handle), raw(&write_handle)];
        let jobs = [raw(&job)];
        let mut attributes = AttributeList::new(2)?;
        attributes.add(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &handles)?;
        attributes.add(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;

        // SAFETY: zeroed is a valid value of this plain C struct.
        let mut startup: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
        startup.StartupInfo.cb = size_of_val(&startup) as u32;
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.StartupInfo.hStdInput = raw(&null_handle);
        startup.StartupInfo.hStdOutput = raw(&null_handle);
        startup.StartupInfo.hStdError = raw(&null_handle);
        startup.StartupInfo.lpDesktop = desktop_name.as_mut_ptr();
        startup.lpAttributeList = attributes.as_ptr();
        // SAFETY: zeroed is a valid value of this plain C struct.
        let mut info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: every string, attribute value and inherited handle lives
        // through the call. The job joins atomically with creation.
        check(unsafe {
            CreateProcessW(
                application.as_ptr(),
                command_line.as_mut_ptr(),
                null(),
                null(),
                1,
                EXTENDED_STARTUPINFO_PRESENT,
                null(),
                null(),
                &startup.StartupInfo,
                &mut info,
            )
        })?;
        // SAFETY: a successful CreateProcessW hands us these two handles.
        let process = unsafe { OwnedHandle::from_raw_handle(info.hProcess) };
        let _thread = unsafe { OwnedHandle::from_raw_handle(info.hThread) };
        // Chrome holds its own copies now; ours go, so the pipes close
        // when Chrome exits.
        drop((read_handle, write_handle, chrome_reads, chrome_writes));
        Ok((
            Self {
                process,
                job,
                _desktop: desktop,
                pid: info.dwProcessId,
            },
            Pipes {
                to_chrome,
                from_chrome,
            },
        ))
    }

    pub fn id(&self) -> u32 {
        self.pid
    }

    /// Ends every process in the job.
    pub fn kill(&self) -> io::Result<()> {
        // SAFETY: this job holds only the Chrome tree we started.
        check(unsafe { TerminateJobObject(raw(&self.job), 1) })
    }

    /// Waits for the main process to exit.
    pub fn wait(&self) -> io::Result<()> {
        // SAFETY: the process handle stays owned through the call.
        match unsafe { WaitForSingleObject(raw(&self.process), INFINITE) } {
            WAIT_OBJECT_0 => Ok(()),
            WAIT_TIMEOUT => Err(io::Error::other("timed out waiting for Chrome")),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.kill();
    }
}

/// Attribute storage must be aligned and outlive CreateProcessW.
struct AttributeList<'a>(Vec<usize>, PhantomData<&'a [HANDLE]>);

impl<'a> AttributeList<'a> {
    fn new(count: u32) -> io::Result<Self> {
        let mut bytes = 0;
        // SAFETY: the first call asks for the size.
        unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &mut bytes) };
        if bytes == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        // SAFETY: storage holds at least `bytes` bytes, aligned.
        check(unsafe {
            InitializeProcThreadAttributeList(storage.as_mut_ptr().cast(), count, 0, &mut bytes)
        })?;
        Ok(Self(storage, PhantomData))
    }

    fn as_ptr(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.0.as_mut_ptr().cast()
    }

    fn add(&mut self, key: u32, handles: &'a [HANDLE]) -> io::Result<()> {
        // SAFETY: the handle arrays outlive CreateProcessW.
        check(unsafe {
            UpdateProcThreadAttribute(
                self.as_ptr(),
                0,
                key as usize,
                handles.as_ptr().cast(),
                size_of_val(handles),
                null_mut(),
                null(),
            )
        })
    }
}

impl Drop for AttributeList<'_> {
    fn drop(&mut self) {
        // SAFETY: only initialized lists exist, and their storage lives.
        unsafe { DeleteProcThreadAttributeList(self.as_ptr()) };
    }
}

fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn check(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn raw(handle: &OwnedHandle) -> HANDLE {
    handle.as_raw_handle() as HANDLE
}

fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: only new, non-null handles reach here.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }
}

/// An inheritable copy of `handle`; the original stays uninheritable.
fn inheritable(handle: HANDLE) -> io::Result<OwnedHandle> {
    let mut duplicate: HANDLE = null_mut();
    // SAFETY: duplicates into our own process; ownership moves below.
    check(unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            handle,
            GetCurrentProcess(),
            &mut duplicate,
            0,
            1,
            DUPLICATE_SAME_ACCESS,
        )
    })?;
    owned(duplicate)
}

fn wide(value: &OsStr) -> io::Result<Vec<u16>> {
    let mut value: Vec<_> = value.encode_wide().collect();
    if value.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "NUL in a Chrome argument",
        ));
    }
    value.push(0);
    Ok(value)
}

/// Quotes one argument for Chrome's C runtime. Backslashes double only
/// before a quote or the closing quote, so paths keep their form.
fn quoted(value: &OsStr) -> io::Result<Vec<u16>> {
    let value = wide(value)?;
    let mut output = vec![b'"' as u16];
    let mut slashes = 0;
    for &ch in &value[..value.len() - 1] {
        if ch == b'\\' as u16 {
            slashes += 1;
            continue;
        }
        output.extend(std::iter::repeat_n(b'\\' as u16, slashes));
        if ch == b'"' as u16 {
            output.extend(std::iter::repeat_n(b'\\' as u16, slashes + 1));
        }
        output.push(ch);
        slashes = 0;
    }
    output.extend(std::iter::repeat_n(b'\\' as u16, slashes * 2));
    output.push(b'"' as u16);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::quoted;
    use std::ffi::OsStr;

    #[test]
    fn quotes_keep_paths_quotes_and_empty_arguments() {
        let text = |value: &str| String::from_utf16(&quoted(OsStr::new(value)).unwrap()).unwrap();
        assert_eq!(text(r"C:\Program Files\x"), r#""C:\Program Files\x""#);
        assert_eq!(text(r"C:\a\"), r#""C:\a\\""#);
        assert_eq!(text(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(text(""), r#""""#);
    }
}
