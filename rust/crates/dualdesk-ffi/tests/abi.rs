//! Black-box tests of the C ABI: ownership round trips, null and invalid
//! input, and parity with the CLI's `status` and `plan` documents.
//! The ABI is unsafe by nature, so this test crate may use `unsafe` blocks.
#![allow(unsafe_code)]

use dualdesk_core::ledger::Ledger;
use dualdesk_core::model::Mode;
use dualdesk_ffi::{dd_free_string, dd_plan_json, dd_status_json};
use serde_json::{json, Value};
use std::ffi::{c_char, CStr, CString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Copies the returned JSON out and frees the Rust string (the Swift side
/// does exactly this).
fn take(p: *mut c_char) -> Value {
    assert!(
        !p.is_null(),
        "the ABI only returns null on encoding failure"
    );
    // SAFETY: `p` comes straight from the library and is not freed yet.
    let raw = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_owned();
    // SAFETY: freed exactly once, never used again.
    unsafe { dd_free_string(p) };
    serde_json::from_str(&raw).unwrap()
}

fn plan_of(mode: &str) -> Value {
    let c = CString::new(mode).unwrap();
    // SAFETY: valid NUL-terminated string for the whole call.
    take(unsafe { dd_plan_json(c.as_ptr()) })
}

fn status_of(dir: &Path) -> Value {
    let c = CString::new(dir.to_str().unwrap()).unwrap();
    // SAFETY: valid NUL-terminated string for the whole call.
    take(unsafe { dd_status_json(c.as_ptr()) })
}

fn cli_status(dir: &Path) -> Value {
    dualdesk_cli::cli::dispatch(&json!({"v": 1, "op": "status"}), dir, None).unwrap()
}

fn state() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("state");
    (tmp, dir)
}

#[test]
fn plan_matches_cli_for_every_mode() {
    for m in Mode::ALL {
        let v = plan_of(m.as_str());
        assert_eq!(v, dualdesk_cli::cli::plan(m), "{}", m.as_str());
        assert_eq!(v["live"], "blocked");
        assert_eq!(v["applied"], false);
        assert_eq!(v["hardware_confirmed"], false);
    }
}

#[test]
fn gates_match_cli() {
    assert_eq!(dualdesk_ffi::GATES, dualdesk_cli::cli::GATES);
}

#[test]
fn plan_rejects_null_unknown_and_invalid_utf8() {
    // SAFETY: null is an accepted argument.
    let v = take(unsafe { dd_plan_json(std::ptr::null()) });
    assert_eq!(v, dualdesk_ffi::blocked("usage: <all-linux|all-mac|split>"));

    assert_eq!(plan_of("apply"), dualdesk_ffi::blocked("unknown profile"));
    assert_eq!(plan_of(""), dualdesk_ffi::blocked("unknown profile"));
    assert_eq!(plan_of("Split"), dualdesk_ffi::blocked("unknown profile"));

    let bad = [0xffu8, 0xfe, 0];
    // SAFETY: NUL-terminated buffer alive for the whole call.
    let v = take(unsafe { dd_plan_json(bad.as_ptr().cast()) });
    assert_eq!(v, dualdesk_ffi::blocked("mode is not valid UTF-8"));
}

#[test]
fn fresh_status_matches_cli() {
    let (_tmp, dir) = state();
    let v = status_of(&dir);
    assert_eq!(v["status"], "empty");
    assert_eq!(v["mode"], Value::Null);
    assert_eq!(v["hardware_confirmed"], false);
    assert_eq!(v, cli_status(&dir));
    let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700, "created owner-only like the CLI");
}

#[test]
fn status_after_simulation_matches_cli() {
    for m in Mode::ALL {
        let (_tmp, dir) = state();
        Ledger::open(&dir).unwrap().simulate(m).unwrap();
        let v = status_of(&dir);
        assert_eq!(v["status"], "simulated-verified");
        assert_eq!(v["mode"], m.as_str());
        assert_eq!(v["source"], "synthetic");
        assert_eq!(v["hardware_confirmed"], false);
        assert_eq!(v, cli_status(&dir));
    }
}

#[test]
fn status_while_ledger_locked_is_blocked_not_waiting() {
    let (_tmp, dir) = state();
    let held = Ledger::open(&dir).unwrap();
    assert_eq!(status_of(&dir), dualdesk_ffi::blocked("coordinator busy"));
    drop(held);
    assert_eq!(status_of(&dir)["status"], "empty");
}

#[test]
fn status_rejects_relative_insecure_and_invalid_dirs() {
    assert_eq!(
        status_of(Path::new("rel/state")),
        dualdesk_ffi::blocked("state directory must be an absolute path")
    );
    assert!(!Path::new("rel").exists());

    let (_tmp, dir) = state();
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        status_of(&dir),
        dualdesk_ffi::blocked("use an owner-only (0700) state directory")
    );

    let (_tmp2, dir2) = state();
    std::fs::create_dir(&dir2).unwrap();
    std::fs::set_permissions(&dir2, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(dir2.join("preview.json"), b"{not json").unwrap();
    assert_eq!(
        status_of(&dir2),
        dualdesk_ffi::blocked("invalid preview ledger")
    );

    let bad = [b'/', 0xff, 0];
    // SAFETY: NUL-terminated buffer alive for the whole call.
    let v = take(unsafe { dd_status_json(bad.as_ptr().cast()) });
    assert_eq!(
        v,
        dualdesk_ffi::blocked("state directory is not valid UTF-8")
    );
}

#[test]
fn free_null_is_a_noop_and_round_trips_do_not_alias() {
    // SAFETY: null is accepted.
    unsafe { dd_free_string(std::ptr::null_mut()) };
    let a = CString::new("split").unwrap();
    // SAFETY: valid arguments; each pointer freed exactly once below.
    let (p, q) = unsafe { (dd_plan_json(a.as_ptr()), dd_plan_json(a.as_ptr())) };
    assert_ne!(p, q, "every call returns a fresh allocation");
    assert_eq!(take(p), take(q));
    for _ in 0..1000 {
        assert_eq!(plan_of("all-mac")["mode"], "all-mac");
    }
}

#[test]
fn calls_are_thread_safe() {
    let (_tmp, dir) = state();
    let _ = status_of(&dir);
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let dir = dir.clone();
            std::thread::spawn(move || {
                for _ in 0..50 {
                    let s = status_of(&dir)["status"].clone();
                    assert!(s == "empty" || s == "blocked", "{s}");
                    assert_eq!(plan_of("split")["status"], "planned");
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
}

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn header_declares_exactly_the_exported_symbols() {
    let h = std::fs::read_to_string(manifest().join("include/dualdesk.h")).unwrap();
    let mut decl: Vec<&str> = h
        .lines()
        .filter(|l| !l.trim_start().starts_with('*') && !l.trim_start().starts_with("/*"))
        .filter_map(|l| l.split('(').next())
        .filter_map(|l| l.split_whitespace().last())
        .map(|n| n.trim_start_matches('*'))
        .filter(|n| n.starts_with("dd_"))
        .collect();
    decl.sort_unstable();
    assert_eq!(decl, ["dd_free_string", "dd_plan_json", "dd_status_json"]);

    let src = std::fs::read_to_string(manifest().join("src/abi.rs")).unwrap();
    let mut exported: Vec<&str> = src
        .split("#[no_mangle]")
        .skip(1)
        .filter_map(|s| s.split("extern \"C\" fn ").nth(1))
        .filter_map(|s| s.split('(').next())
        .collect();
    exported.sort_unstable();
    assert_eq!(exported, decl);
}

#[test]
fn swift_copy_of_header_is_identical() {
    let ours = std::fs::read(manifest().join("include/dualdesk.h")).unwrap();
    let swift = manifest().join("../../../macos/Sources/CDualDesk/dualdesk.h");
    assert_eq!(
        std::fs::read(&swift).unwrap(),
        ours,
        "copy include/dualdesk.h to {}",
        swift.display()
    );
}

/// The Swift tests decode fixtures in macos/Tests/DualDeskKitTests/Fixtures.swift;
/// prove every one of them is exactly what this library returns.
#[test]
fn swift_fixtures_match_ffi_output() {
    let src = std::fs::read_to_string(
        manifest().join("../../../macos/Tests/DualDeskKitTests/Fixtures.swift"),
    )
    .unwrap();
    let fixtures: Vec<(&str, Value)> = src
        .lines()
        .filter_map(|l| l.trim().strip_prefix("static let "))
        .filter_map(|l| l.split_once(" = #\""))
        .map(|(name, rest)| {
            let body = rest.strip_suffix("\"#").expect("one-line raw string");
            (name, serde_json::from_str(body).expect(name))
        })
        .collect();
    assert_eq!(fixtures.len(), 10, "update this test when adding fixtures");

    let simulated = |m: Mode| {
        let (_tmp, dir) = state();
        Ledger::open(&dir).unwrap().simulate(m).unwrap();
        status_of(&dir)
    };
    let drilled = |fault: &str| {
        let (_tmp, dir) = state();
        dualdesk_core::drills::rehearse(&mut Ledger::open(&dir).unwrap(), fault).unwrap();
        status_of(&dir)
    };
    for (name, want) in fixtures {
        let got = match name {
            "planSplit" => plan_of("split"),
            "planAllMac" => plan_of("all-mac"),
            "planAllLinux" => plan_of("all-linux"),
            "blockedUnknownProfile" => plan_of("bogus"),
            "busy" => {
                let (_tmp, dir) = state();
                let _held = Ledger::open(&dir).unwrap();
                status_of(&dir)
            }
            "statusEmpty" => status_of(&state().1),
            "statusAllMac" => simulated(Mode::AllMac),
            "statusSplit" => simulated(Mode::Split),
            "statusRolledBack" => drilled("lost-ack"),
            "statusRecovery" => drilled("hotplug"),
            other => panic!("unknown Swift fixture {other}"),
        };
        assert_eq!(got, want, "Swift fixture {name} drifted from dualdesk-ffi");
    }
}
