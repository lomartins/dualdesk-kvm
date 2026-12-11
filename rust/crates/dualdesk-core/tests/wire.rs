//! Port of the former tests/test_ssh.py and the CLI-free part of tests/test_wire_roundtrip.py.

use dualdesk_core::wire::{remote_with, ssh_args, COMMAND};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;

fn peer() -> (tempfile::TempDir, Value) {
    let t = tempfile::tempdir().unwrap();
    let k = t.path().join("identity");
    let kh = t.path().join("hosts");
    for p in [&k, &kh] {
        std::fs::write(p, "").unwrap();
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let cfg = json!({
        "host": "desk.example.invalid", "user": "preview",
        "identity": k.to_str().unwrap(), "known_hosts": kh.to_str().unwrap(),
    });
    (t, cfg)
}

#[test]
fn explicit_identity_pin_and_fixed_command() {
    let (t, cfg) = peer();
    let args = ssh_args(&cfg).unwrap();
    assert_eq!(args.last().unwrap(), "dualdesk-preview-v1");
    for opt in [
        "StrictHostKeyChecking=yes",
        "IdentitiesOnly=yes",
        "BatchMode=yes",
        "ClearAllForwardings=yes",
    ] {
        assert!(args.iter().any(|a| a == opt), "{opt}");
    }
    let with = |k: &str, v: &str| {
        let mut c = cfg.clone();
        c[k] = json!(v);
        c
    };
    for bad in [
        with("host", "-Fbad"),
        with("user", "any;command"),
        with("known_hosts", "/dev/null"),
        with("command", "other"),
    ] {
        assert!(ssh_args(&bad).is_err(), "{bad}");
    }
    std::fs::set_permissions(
        t.path().join("identity"),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    assert!(ssh_args(&cfg).is_err());
}

#[test]
fn mismatched_receipts_not_accepted() {
    let (_t, cfg) = peer();
    let request = json!({"v": 1, "op": "simulate", "mode": "all-mac"});
    for reply in [
        json!({}),
        json!({"hardware_confirmed": false}),
        json!({"status": "simulated-verified", "mode": "split", "source": "synthetic", "hardware_confirmed": false}),
    ] {
        let out = reply.to_string();
        let r = remote_with(&cfg, &request, &mut |args, _input| {
            assert_eq!(args.last().unwrap(), COMMAND);
            Ok((0, out.clone()))
        });
        assert!(r.is_err(), "{reply}");
    }
}

#[test]
fn real_openssh_parses_restricted_arguments_offline() {
    if !std::path::Path::new("/usr/bin/ssh").exists() {
        eprintln!("skip: OpenSSH client not installed");
        return;
    }
    let (_t, cfg) = peer();
    let mut cmd = ssh_args(&cfg).unwrap();
    cmd.insert(1, "-G".into()); // prints the effective configuration and exits; no connection
    let out = std::process::Command::new(&cmd[0])
        .args(&cmd[1..])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap().to_lowercase();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.contains(&"batchmode yes"));
    assert!(lines.contains(&"clearallforwardings yes"));
    assert!(
        lines.contains(&"stricthostkeychecking true")
            || lines.contains(&"stricthostkeychecking yes")
    );
}
