//! `dualdesk wayle status` through the real binary with a fake `kvm-switch`
//! on a private PATH. `toggle` is deliberately not executed here (it would
//! move hardware with a real daemon); its selection logic is unit-tested.

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

/// Serialises tests: executing a just-written script races with forks in
/// sibling test threads (ETXTBSY).
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn wayle(path: &std::path::Path, args: &[&str]) -> (i32, String, String) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let o = Command::new(env!("CARGO_BIN_EXE_dualdesk"))
        .arg("wayle")
        .args(args)
        .env("PATH", path)
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

fn fake_switch(body: &str) -> tempfile::TempDir {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("kvm-switch");
    std::fs::write(&f, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    d
}

#[test]
fn status_prints_the_three_keys_for_each_state() {
    for (reply, alt, text) in [
        (
            r#"{"kb_location":"linux","mouse_where":"linux"}"#,
            "linux",
            "PC",
        ),
        (r#"{"kb_location":"mac","mouse_where":"mac"}"#, "mac", "Mac"),
        (
            r#"{"kb_location":"mac","mouse_where":"linux"}"#,
            "split",
            "Misto",
        ),
    ] {
        let d = fake_switch(&format!("[ \"$1\" = status ] && echo '{reply}'"));
        let (code, out, _) = wayle(d.path(), &["status"]);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            (code, v["alt"].clone(), v["text"].clone()),
            (0, json!(alt), json!(text))
        );
        assert_eq!(v.as_object().unwrap().len(), 3);
    }
}

#[test]
fn status_is_the_default_verb_and_never_calls_anything_but_status() {
    let log = tempfile::tempdir().unwrap();
    let marker = log.path().join("calls");
    let d = fake_switch(&format!(
        "echo \"$@\" >> {}\necho '{{\"kb_location\":\"linux\",\"mouse_where\":\"linux\"}}'",
        marker.display()
    ));
    let (code, out, _) = wayle(d.path(), &[]);
    assert_eq!(code, 0);
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["alt"], "linux");
    assert_eq!(std::fs::read_to_string(marker).unwrap(), "status\n");
}

#[test]
fn missing_or_failing_daemon_is_unknown_with_exit_zero() {
    let empty = tempfile::tempdir().unwrap();
    let (code, out, _) = wayle(empty.path(), &["status"]);
    assert_eq!(code, 0);
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["alt"],
        "unknown"
    );
    let d = fake_switch("exit 3");
    let (code, out, _) = wayle(d.path(), &["status"]);
    assert_eq!(
        (
            code,
            serde_json::from_str::<Value>(&out).unwrap()["text"].clone()
        ),
        (0, json!("?"))
    );
}

#[test]
fn unknown_verb_is_usage_error_64_on_stderr() {
    let d = fake_switch("exit 0");
    let (code, out, err) = wayle(d.path(), &["frobnicate"]);
    assert_eq!((code, out.as_str()), (64, ""));
    assert!(err.contains("usage"));
    assert_eq!(wayle(d.path(), &["status", "extra"]).0, 64);
}
