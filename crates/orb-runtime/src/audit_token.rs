//! `proc_signal_with_audittoken` for a Mac older than 14.2, whose libproc
//! lacks it.
//!
//! `mxc-sdk` names the function in an `extern` block, so without this file
//! the whole app needs it to start, although only sandboxed commands call it
//! and `probe` refuses those before macOS 15. Rust can't mark a dependency's
//! import as weak. This definition takes the import's place in the binary and
//! looks for the system's function when it runs.

use std::ffi::{c_int, c_void};

/// Calls libproc's function of the same name, and returns `ENOSYS` where
/// there is none. Like that function, it returns an error number, or 0.
///
/// # Safety
///
/// `token` points to an `audit_token_t`.
#[unsafe(no_mangle)]
unsafe extern "C" fn proc_signal_with_audittoken(token: *mut c_void, signal: c_int) -> c_int {
    // SAFETY: the name is a C string. RTLD_NEXT skips this program's own
    // symbols, so the search never finds this function.
    let system = unsafe { libc::dlsym(libc::RTLD_NEXT, c"proc_signal_with_audittoken".as_ptr()) };
    if system.is_null() {
        return libc::ENOSYS;
    }
    // SAFETY: libproc.h declares the function with this signature.
    let system: unsafe extern "C" fn(*mut c_void, c_int) -> c_int =
        unsafe { std::mem::transmute(system) };
    // SAFETY: the caller passes a valid token.
    unsafe { system(token, signal) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reaches_the_systems_function() {
        // No process has this pid, which a token holds in its sixth number.
        let mut token = [0_u32; 8];
        token[5] = i32::MAX as u32;
        // SAFETY: the token has an audit_token_t's size and alignment.
        let error =
            unsafe { proc_signal_with_audittoken(token.as_mut_ptr().cast(), libc::SIGCONT) };
        assert_eq!(error, libc::ESRCH);
    }
}
