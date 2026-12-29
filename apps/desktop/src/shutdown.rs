//! Clean shutdown when the system logs out or ends the session.
//!
//! On Unix (including Linux X11 and Wayland), a signal-safe self-pipe
//! catches `SIGTERM` and `SIGHUP` and wakes the event loop to quit and save
//! every open note and open field before exit.
//!
//! On Windows, winit does not handle `WM_QUERYENDSESSION` or
//! `WM_ENDSESSION`, so a window subclass on the main window flushes every
//! window's notes, open fields, and pending writes synchronously before
//! `WM_ENDSESSION` returns.

use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, OnceLock},
};

use app_core::PendingWrites;

use crate::windows::{QuitRequest, Windows};

/// Install the platform's logout and shutdown hook for the main window.
pub(crate) fn install(
    cc: &eframe::CreationContext<'_>,
    windows: &Rc<RefCell<Windows>>,
    quit: QuitRequest,
    writes: Arc<OnceLock<PendingWrites>>,
) {
    #[cfg(unix)]
    {
        let _ = (windows, writes);
        unix::install(cc.egui_ctx.clone(), quit);
    }
    #[cfg(target_os = "windows")]
    {
        let _ = quit;
        win::install(cc, Rc::downgrade(windows), writes);
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    let _ = (cc, windows, quit, writes);
}

#[cfg(unix)]
mod unix {
    use std::{
        io,
        os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
        sync::{
            Once,
            atomic::{AtomicI32, Ordering},
        },
        thread,
    };

    use eframe::egui;

    use crate::windows::QuitRequest;

    static SIGNAL_WRITE_FD: AtomicI32 = AtomicI32::new(-1);
    static INSTALLED: Once = Once::new();

    /// Async-signal-safe handler for `SIGTERM` and `SIGHUP`.
    extern "C" fn handle_signal(sig: libc::c_int) {
        let fd = SIGNAL_WRITE_FD.load(Ordering::Relaxed);
        if fd >= 0 {
            let byte = [sig as u8];
            // SAFETY: `write` on a non-blocking pipe FD is async-signal-safe.
            let _ = unsafe { libc::write(fd, byte.as_ptr().cast(), 1) };
        }
    }

    /// Create an `O_CLOEXEC` pipe whose write end is non-blocking so the
    /// signal handler can never block.
    fn make_pipe() -> io::Result<(OwnedFd, OwnedFd)> {
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: `fds` is a valid two-element array.
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `pipe` succeeded, so both descriptors are fresh and owned.
        let read = unsafe { OwnedFd::from_raw_fd(fds[0]) };
        let write = unsafe { OwnedFd::from_raw_fd(fds[1]) };
        set_cloexec(read.as_raw_fd())?;
        set_cloexec(write.as_raw_fd())?;
        set_nonblock(write.as_raw_fd())?;
        Ok((read, write))
    }

    fn set_cloexec(fd: RawFd) -> io::Result<()> {
        // SAFETY: `fd` is a valid open descriptor.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
        if flags < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `fd` is valid and `FD_CLOEXEC` is a standard flag.
        if unsafe { libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn set_nonblock(fd: RawFd) -> io::Result<()> {
        // SAFETY: `fd` is a valid open descriptor.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `fd` is valid and `O_NONBLOCK` is a standard flag.
        if unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Watch `read_fd` on a background thread and invoke `on_signal` each
    /// time a byte arrives, exiting once the write end closes.
    fn watch_pipe(
        read_fd: OwnedFd,
        on_signal: impl Fn() + Send + 'static,
    ) -> io::Result<thread::JoinHandle<()>> {
        thread::Builder::new()
            .name("noura-shutdown-signal".into())
            .spawn(move || {
                let mut byte = [0u8; 1];
                loop {
                    // SAFETY: `read_fd` is owned by this thread and `byte` is valid.
                    let n = unsafe { libc::read(read_fd.as_raw_fd(), byte.as_mut_ptr().cast(), 1) };
                    if n > 0 {
                        on_signal();
                    } else if n == 0 {
                        break;
                    } else {
                        let error = io::Error::last_os_error();
                        if error.kind() != io::ErrorKind::Interrupted {
                            break;
                        }
                    }
                }
            })
    }

    fn install_handler(signal: libc::c_int) -> io::Result<()> {
        // SAFETY: zero-initializing `sigaction` is valid on POSIX targets.
        let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
        action.sa_sigaction = handle_signal as *const () as usize;
        action.sa_flags = libc::SA_RESTART;
        // SAFETY: `sa_mask` is a valid `sigset_t`.
        unsafe { libc::sigemptyset(&raw mut action.sa_mask) };
        // SAFETY: `action` points to a valid `sigaction` struct.
        if unsafe { libc::sigaction(signal, &raw const action, std::ptr::null_mut()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub(super) fn install(ctx: egui::Context, quit: QuitRequest) {
        INSTALLED.call_once(|| {
            let (read_fd, write_fd) = match make_pipe() {
                Ok(pipe) => pipe,
                Err(error) => {
                    tracing::warn!(%error, "couldn't create shutdown signal pipe");
                    return;
                }
            };
            // Keep the write end open for the process lifetime so the signal
            // handler never writes to a closed descriptor.
            let write_raw = std::os::fd::IntoRawFd::into_raw_fd(write_fd);
            SIGNAL_WRITE_FD.store(write_raw, Ordering::SeqCst);
            if let Err(error) = watch_pipe(read_fd, move || {
                tracing::info!("received termination signal; saving before exit");
                quit.ask(&ctx);
            }) {
                tracing::warn!(%error, "couldn't start shutdown signal watcher");
                return;
            }
            for signal in [libc::SIGTERM, libc::SIGHUP] {
                if let Err(error) = install_handler(signal) {
                    tracing::warn!(%error, signal, "couldn't install shutdown signal handler");
                }
            }
        });
    }

    #[cfg(test)]
    mod tests {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };

        use super::*;

        #[test]
        fn pipe_watcher_triggers_callback_on_signal_byte() {
            let (read_fd, write_fd) = make_pipe().unwrap();
            let triggered = Arc::new(AtomicBool::new(false));
            let seen = Arc::clone(&triggered);
            let handle = watch_pipe(read_fd, move || {
                seen.store(true, Ordering::SeqCst);
            })
            .unwrap();

            let byte = [libc::SIGTERM as u8];
            // SAFETY: `write_fd` is a valid open pipe descriptor.
            let written = unsafe { libc::write(write_fd.as_raw_fd(), byte.as_ptr().cast(), 1) };
            assert_eq!(written, 1);
            drop(write_fd);

            handle.join().unwrap();
            assert!(triggered.load(Ordering::SeqCst));
        }
    }
}

#[cfg(target_os = "windows")]
mod win {
    use std::{
        cell::RefCell,
        rc::Weak,
        sync::{Arc, OnceLock},
        time::Duration,
    };

    use app_core::PendingWrites;
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{WM_ENDSESSION, WM_NCDESTROY, WM_QUERYENDSESSION},
        },
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    use crate::windows::Windows;

    /// Distinct subclass ID that does not collide with muda's (200 / 202).
    const SHUTDOWN_SUBCLASS_ID: usize = 0x4E4F_5552;

    /// How long `WM_ENDSESSION` waits for background writes to reach disk.
    const SESSION_END_WAIT: Duration = Duration::from_secs(4);

    struct SessionState {
        windows: Weak<RefCell<Windows>>,
        writes: Arc<OnceLock<PendingWrites>>,
    }

    pub(super) fn install(
        cc: &eframe::CreationContext<'_>,
        windows: Weak<RefCell<Windows>>,
        writes: Arc<OnceLock<PendingWrites>>,
    ) {
        let Ok(handle) = cc.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        let hwnd = handle.hwnd.get() as HWND;
        let state = Box::into_raw(Box::new(SessionState { windows, writes }));
        // SAFETY: `hwnd` is eframe's live main window on the main thread, and
        // `state` stays allocated until `WM_NCDESTROY` removes the subclass.
        let attached = unsafe {
            SetWindowSubclass(
                hwnd,
                Some(session_subclass_proc),
                SHUTDOWN_SUBCLASS_ID,
                state as usize,
            )
        };
        if attached == 0 {
            // SAFETY: `SetWindowSubclass` failed, so we still own `state`.
            unsafe { drop(Box::from_raw(state)) };
            tracing::warn!("couldn't install Windows session-end hook");
        }
    }

    unsafe extern "system" fn session_subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        uidsubclass: usize,
        dwrefdata: usize,
    ) -> LRESULT {
        match msg {
            WM_QUERYENDSESSION => 1,
            WM_ENDSESSION => {
                if wparam != 0 && dwrefdata != 0 {
                    tracing::info!("Windows session is ending; saving before exit");
                    // SAFETY: `dwrefdata` points to `SessionState` until `WM_NCDESTROY`.
                    let state = unsafe { &*(dwrefdata as *const SessionState) };
                    if let Some(windows) = state.windows.upgrade() {
                        if let Ok(mut windows) = windows.try_borrow_mut() {
                            windows.finish_exit();
                        } else {
                            tracing::warn!(
                                "Windows state was borrowed while handling WM_ENDSESSION"
                            );
                        }
                    }
                    if let Some(writes) = state.writes.get()
                        && !writes.wait_for_running(SESSION_END_WAIT)
                    {
                        tracing::error!("Windows session ended while a write was still running");
                    }
                }
                0
            }
            WM_NCDESTROY => {
                // SAFETY: detach our subclass before freeing `SessionState`.
                unsafe {
                    RemoveWindowSubclass(hwnd, Some(session_subclass_proc), uidsubclass);
                    if dwrefdata != 0 {
                        drop(Box::from_raw(dwrefdata as *mut SessionState));
                    }
                    DefSubclassProc(hwnd, msg, wparam, lparam)
                }
            }
            // SAFETY: forward all other messages down the subclass chain.
            _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
        }
    }
}
