//! 1:1 port of the former tests/test_cli.py, tests/test_rehearsal.py and the round trip of
//! tests/test_wire_roundtrip.py, running the real `dualdesk` binary.

use dualdesk_core::ledger::Ledger;
use dualdesk_core::wire::{remote_with, COMMAND};
use serde_json::{json, Value};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_dualdesk");

struct Run {
    code: i32,
    out: Value,
}

fn invoke_in(state: &Path, args: &[&str], data: Option<&str>, env: &[(&str, &str)]) -> Run {
    let mut c = Command::new(BIN);
    c.arg("--state-dir").arg(state).args(args);
    c.env_remove("SSH_ORIGINAL_COMMAND");
    for (k, v) in env {
        c.env(k, v);
    }
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(data.unwrap_or("").as_bytes()).unwrap();
    }
    let o = child.wait_with_output().unwrap();
    let text = String::from_utf8(o.stdout).unwrap();
    Run {
        code: o.status.code().unwrap_or(-1),
        out: serde_json::from_str(&text).unwrap_or_else(|_| panic!("not JSON: {text:?}")),
    }
}

struct Cli {
    _tmp: tempfile::TempDir,
    path: PathBuf,
}

impl Cli {
    fn new() -> Cli {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("state");
        Cli { _tmp: tmp, path }
    }
    fn invoke(&self, args: &[&str]) -> Run {
        invoke_in(&self.path, args, None, &[])
    }
    fn rpc(&self, req: &Value, cmd: &str) -> Run {
        invoke_in(
            &self.path,
            &["rpc"],
            Some(&req.to_string()),
            &[("SSH_ORIGINAL_COMMAND", cmd)],
        )
    }
}

// ---- test_cli.py --------------------------------------------------------------

#[test]
fn plan_is_default_and_writes_nothing() {
    let c = Cli::new();
    for args in [vec![], vec!["plan", "all-linux"], vec!["plan", "all-mac"]] {
        let p = c.invoke(&args);
        assert_eq!(p.code, 0);
        assert_eq!(p.out["hardware_confirmed"], false);
        assert_eq!(p.out["status"], "planned");
        assert!(!c.path.exists());
    }
}

#[test]
fn doctor_and_apply_never_write() {
    let c = Cli::new();
    let p = c.invoke(&["doctor"]);
    assert_eq!(p.code, 0);
    assert_eq!(p.out["live"], "blocked");
    let p = c.invoke(&["apply", "split"]);
    assert_eq!(p.code, 2);
    assert_eq!(p.out["status"], "blocked");
    assert!(!c.path.exists());
}

#[test]
fn coordinator_stdio_and_local_cli_share_single_ledger() {
    let c = Cli::new();
    let req = json!({"v": 1, "op": "simulate", "mode": "split"});
    let p = c.rpc(&req, COMMAND);
    assert_eq!(p.code, 0);
    assert_eq!(p.out["mode"], "split");
    let status = c.invoke(&["status"]).out;
    assert_eq!(status, c.rpc(&json!({"v": 1, "op": "status"}), COMMAND).out);
    let mut extra = req.clone();
    extra["command"] = json!("anything");
    let mut odd = req.clone();
    odd["mode"] = json!("unexpected");
    for bad in [json!({"v": 1, "op": "apply", "mode": "split"}), extra, odd] {
        assert_eq!(c.rpc(&bad, COMMAND).code, 2, "{bad}");
    }
    assert_eq!(c.rpc(&req, "other").code, 2);
}

#[test]
fn mac_probe_needs_explicit_local_consent() {
    let p = Cli::new().invoke(&["probe-layout", "--display-sha256", &"00".repeat(32)]);
    assert_eq!(p.code, 2);
    assert!(p.out["reason"].as_str().unwrap().contains("consent"));
}

#[test]
fn unconsented_probe_fails_before_hardware() {
    let p = Cli::new().invoke(&["probe-input", "--edid-sha256", &"00".repeat(32)]);
    assert_eq!(p.code, 2);
    assert!(p.out["reason"].as_str().unwrap().contains("consent"));
}

// ---- test_rehearsal.py ----------------------------------------------------------

#[test]
fn two_faults_fence_persistent_state_and_do_not_claim_partial_success() {
    let t = tempfile::tempdir().unwrap();
    for (fault, expected) in [
        ("lost-ack", "rolled-back"),
        ("hotplug", "recovery-required"),
    ] {
        let dir = t.path().join(fault);
        let p = invoke_in(&dir, &["rehearse-failure", fault], None, &[]);
        assert_eq!(p.code, 2, "{fault}");
        let result = p.out;
        assert_eq!(result["status"], expected);
        assert!(result["mode"].is_null());
        assert_eq!(result["hardware_confirmed"], false);
        let status = invoke_in(&dir, &["status"], None, &[]).out;
        assert_eq!(status, result);
        let restored = status["last"]["restored"].as_array().unwrap();
        if fault == "lost-ack" {
            assert!(restored.contains(&json!("left.input")));
        } else {
            assert!(restored.is_empty());
        }
        assert_eq!(invoke_in(&dir, &["simulate", "split"], None, &[]).code, 2);
        assert_eq!(
            invoke_in(&dir, &["rehearse-failure", fault], None, &[]).code,
            2
        );
        assert_eq!(invoke_in(&dir, &["status"], None, &[]).out, result);
    }
}

// ---- test_wire_roundtrip.py: cliente -> canal stdio -> coordenador ----------

#[test]
fn client_to_server_and_recovery_status() {
    let t = tempfile::tempdir().unwrap();
    let state = t.path().join("ledger");
    let (k, h) = (t.path().join("id"), t.path().join("known_hosts"));
    for p in [&k, &h] {
        std::fs::write(p, "").unwrap();
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let cfg = json!({"host": "desk.example.invalid", "user": "preview",
                     "identity": k.to_str().unwrap(), "known_hosts": h.to_str().unwrap()});
    let st = state.clone();
    let mut channel = move |args: &[String], input: &str| {
        assert_eq!(args.last().unwrap(), COMMAND);
        let r = invoke_in(
            &st,
            &["rpc"],
            Some(input),
            &[("SSH_ORIGINAL_COMMAND", COMMAND)],
        );
        Ok((r.code, r.out.to_string()))
    };
    let result = remote_with(
        &cfg,
        &json!({"v": 1, "op": "simulate", "mode": "split"}),
        &mut channel,
    )
    .unwrap();
    assert_eq!(result["mode"], "split");
    {
        let mut local = Ledger::open(&state).unwrap();
        assert_eq!(local.status(), result);
        local.begin().unwrap();
    }
    let st = remote_with(&cfg, &json!({"v": 1, "op": "status"}), &mut channel).unwrap();
    assert_eq!(st["status"], "recovery-required");
}
