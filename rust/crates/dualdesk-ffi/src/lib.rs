//! Tiny C ABI over `dualdesk-core` for the macOS menu bar app (SwiftUI).
//!
//! Three symbols, all declared in `include/dualdesk.h`:
//!
//! - `dd_status_json(state_dir)`: the ledger status, same JSON as `dualdesk status`;
//! - `dd_plan_json(mode)`: the plan for a mode, same JSON as `dualdesk plan <mode>`;
//! - `dd_free_string(s)`: releases a string returned by the two above.
//!
//! Every result is a UTF-8 JSON object owned by Rust. Failures (bad input, a
//! busy or invalid ledger, even a panic) come back as the CLI's blocked shape,
//! `{"status":"blocked","hardware_confirmed":false,"reason":...}`, so the
//! caller has a single decoding path. Nothing here touches hardware: this
//! crate depends on `dualdesk-core` only, never on the HID transport, and
//! there is no `apply` entry point.

use dualdesk_core::ledger::Ledger;
use dualdesk_core::model::{Mode, SIDES};
use dualdesk_core::Blocked;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[allow(unsafe_code)]
mod abi;

pub use abi::{dd_free_string, dd_plan_json, dd_status_json};

/// Physical gates that keep `apply` blocked. Mirrors `dualdesk_cli::cli::GATES`
/// (a parity test fails if they drift); duplicated so that the app's static
/// library does not pull the CLI and its HID transport in.
pub const GATES: [&str; 4] = [
    "per-panel DDC write/read/return and image",
    "two-host layout detach/restore with internal unchanged",
    "host session, exclusive writer and assisted recovery",
    "device identity, paired channels and arrival verification",
];

/// The plan for `mode`, identical to `dualdesk plan <mode>` (pure, no I/O).
pub fn plan(mode: Mode) -> Value {
    let (l, r) = mode.hosts();
    json!({
        "status": "planned",
        "mode": mode.as_str(),
        "hardware_confirmed": false,
        "live": "blocked",
        "applied": false,
        "external_owners": {SIDES[0]: l.as_str(), SIDES[1]: r.as_str()},
        "layouts": "owner only",
        "internal": "untouched",
        "peripherals": if mode == Mode::Split { "preserve" } else { l.as_str() },
        "requirements": GATES,
    })
}

/// The CLI's default state directory: `$XDG_STATE_HOME/dualdesk-kvm`, else
/// `$HOME/.local/state/dualdesk-kvm`. Unlike the CLI, a result that is not an
/// absolute path is refused: a GUI app's working directory is `/`.
pub fn default_state_dir(
    xdg_state_home: Option<OsString>,
    home: Option<OsString>,
) -> Result<PathBuf, Blocked> {
    let base = match xdg_state_home {
        Some(x) => PathBuf::from(x),
        None => PathBuf::from(home.unwrap_or_default()).join(".local/state"),
    };
    let dir = base.join("dualdesk-kvm");
    if dir.is_absolute() {
        Ok(dir)
    } else {
        Err(Blocked::new(
            "cannot locate the state directory (HOME unset)",
        ))
    }
}

/// Ledger status of `dir`, identical to `dualdesk --state-dir <dir> status`.
/// Like the CLI, this creates an owner-only directory when it is missing and
/// holds the ledger lock only while reading.
pub fn status_at(dir: &Path) -> Result<Value, Blocked> {
    if !dir.is_absolute() {
        return Err(Blocked::new("state directory must be an absolute path"));
    }
    Ok(Ledger::open(dir)?.status())
}

/// The blocked shape printed by the CLI on any refusal.
pub fn blocked(reason: &str) -> Value {
    json!({"status": "blocked", "hardware_confirmed": false, "reason": reason})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_dir_prefers_xdg_then_home() {
        let d = default_state_dir(Some("/x/state".into()), Some("/home/u".into())).unwrap();
        assert_eq!(d, PathBuf::from("/x/state/dualdesk-kvm"));
        let d = default_state_dir(None, Some("/Users/u".into())).unwrap();
        assert_eq!(d, PathBuf::from("/Users/u/.local/state/dualdesk-kvm"));
    }

    #[test]
    fn default_dir_refuses_relative_results() {
        assert!(default_state_dir(None, None).is_err());
        assert!(default_state_dir(Some("rel".into()), None).is_err());
    }

    #[test]
    fn relative_status_dir_is_refused_before_any_io() {
        let e = status_at(Path::new("relative/state")).unwrap_err();
        assert_eq!(e.0, "state directory must be an absolute path");
        assert!(!Path::new("relative").exists());
    }
}
