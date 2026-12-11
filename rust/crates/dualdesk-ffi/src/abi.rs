//! The exported `extern "C"` functions. The only module of the crate allowed
//! to use `unsafe`: raw pointers cross the boundary here and nowhere else.
//!
//! Ownership: every non-null `*mut c_char` returned here was produced by
//! `CString::into_raw` and must go back through `dd_free_string` exactly once.
//! Panics never unwind into the caller: they are caught and reported as JSON
//! (or, if even that fails, as a null pointer).

use crate::{blocked, default_state_dir, plan, status_at};
use dualdesk_core::model::Mode;
use dualdesk_core::Blocked;
use serde_json::Value;
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr;

/// Runs `f` and returns its JSON as an owned C string. `Blocked` and panics
/// become the blocked shape; null only if encoding itself fails.
pub(crate) fn guarded(f: impl FnOnce() -> Result<Value, Blocked>) -> *mut c_char {
    catch_unwind(AssertUnwindSafe(|| {
        let v = match catch_unwind(AssertUnwindSafe(f)) {
            Ok(Ok(v)) => v,
            Ok(Err(b)) => blocked(&b.0),
            Err(_) => blocked("internal error in dualdesk-ffi"),
        };
        // serde_json escapes U+0000 as \u0000, so there is no interior NUL.
        CString::new(v.to_string()).map_or(ptr::null_mut(), CString::into_raw)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Borrows a C string argument. `Ok(None)` for null.
///
/// # Safety
/// `p` is null or points to a NUL-terminated string that stays valid and
/// unmodified for the duration of the call.
unsafe fn arg<'a>(p: *const c_char, what: &str) -> Result<Option<&'a str>, Blocked> {
    if p.is_null() {
        return Ok(None);
    }
    // SAFETY: non-null and NUL-terminated per this function's contract.
    let s = unsafe { CStr::from_ptr(p) };
    s.to_str()
        .map(Some)
        .map_err(|_| Blocked::new(format!("{what} is not valid UTF-8")))
}

/// Ledger status as JSON, same document as `dualdesk status`.
///
/// `state_dir` null means the CLI's default directory; otherwise it must be
/// an absolute UTF-8 path. Never touches hardware. Returns a string to free
/// with [`dd_free_string`]; null only on an encoding failure.
///
/// # Safety
/// `state_dir` is null or a valid NUL-terminated string for the whole call.
#[no_mangle]
pub unsafe extern "C" fn dd_status_json(state_dir: *const c_char) -> *mut c_char {
    guarded(|| {
        // SAFETY: forwarded from this function's contract.
        let dir = match unsafe { arg(state_dir, "state directory") }? {
            Some(d) => PathBuf::from(d),
            None => {
                default_state_dir(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"))?
            }
        };
        status_at(&dir)
    })
}

/// Plan for `mode` (`all-linux`, `all-mac` or `split`) as JSON, same
/// document as `dualdesk plan <mode>`. Pure: no file, device or network I/O.
/// Returns a string to free with [`dd_free_string`]; null only on an
/// encoding failure.
///
/// # Safety
/// `mode` is null or a valid NUL-terminated string for the whole call.
#[no_mangle]
pub unsafe extern "C" fn dd_plan_json(mode: *const c_char) -> *mut c_char {
    guarded(|| {
        // SAFETY: forwarded from this function's contract.
        let m = unsafe { arg(mode, "mode") }?
            .ok_or_else(|| Blocked::new("usage: <all-linux|all-mac|split>"))?;
        Ok(plan(Mode::parse(m)?))
    })
}

/// Releases a string returned by `dd_status_json` or `dd_plan_json`.
/// Null is a no-op.
///
/// # Safety
/// `s` is null or a pointer returned by this library that was not freed yet;
/// it must not be used after this call.
#[no_mangle]
pub unsafe extern "C" fn dd_free_string(s: *mut c_char) {
    if s.is_null() {
        return;
    }
    // Dropping a CString cannot panic, but never let one cross the boundary.
    let _ = catch_unwind(|| {
        // SAFETY: `s` came from `CString::into_raw` in `guarded` and is freed once.
        drop(unsafe { CString::from_raw(s) });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(p: *mut c_char) -> Value {
        assert!(!p.is_null());
        // SAFETY: `p` was just returned by `guarded`.
        let v = serde_json::from_slice(unsafe { CStr::from_ptr(p) }.to_bytes()).unwrap();
        // SAFETY: freed exactly once.
        unsafe { dd_free_string(p) };
        v
    }

    #[test]
    fn panics_become_blocked_json() {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let v = take(guarded(|| panic!("boom")));
        std::panic::set_hook(prev);
        assert_eq!(v["status"], "blocked");
        assert_eq!(v["hardware_confirmed"], false);
        assert_eq!(v["reason"], "internal error in dualdesk-ffi");
    }

    #[test]
    fn blocked_errors_keep_their_reason() {
        let v = take(guarded(|| Err(Blocked::new("coordinator busy"))));
        assert_eq!(v, blocked("coordinator busy"));
    }

    #[test]
    fn nul_in_content_is_escaped_not_truncated() {
        let v = take(guarded(|| Ok(serde_json::json!({"s": "a\u{0}b"}))));
        assert_eq!(v["s"], "a\u{0}b");
    }
}
