//! Fixed SSH command, explicit key and known_hosts; no new listener.
//! Ported from the former Python `wire`. The `ssh` process is injected (`run`): this crate
//! opens no connections.

use crate::hypr::strict_json;
use crate::model::Mode;
use crate::Blocked;
use serde_json::{json, Value};
use std::os::unix::fs::MetadataExt;

pub const COMMAND: &str = "dualdesk-preview-v1";
pub const LIMIT: usize = 8192;

/// `run(argv, stdin) -> (exit code, stdout)`.
pub type Runner<'a> = dyn FnMut(&[String], &str) -> Result<(i32, String), Blocked> + 'a;

pub fn decode(raw: &[u8]) -> Result<Value, Blocked> {
    if raw.len() > LIMIT {
        return Err(Blocked::new("message too large"));
    }
    strict_json(raw).map_err(|_| Blocked::new("invalid JSON message"))
}

fn re_host(h: &str) -> bool {
    let b = h.as_bytes();
    (1..=253).contains(&b.len())
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b'.' || *c == b'-')
}

fn re_user(u: &str) -> bool {
    let b = u.as_bytes();
    (1..=31).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0] == b'_')
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

pub fn ssh_args(cfg: &Value) -> Result<Vec<String>, Blocked> {
    let invalid = || Blocked::new("invalid peer settings");
    let obj = cfg.as_object().ok_or_else(invalid)?;
    let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["host", "identity", "known_hosts", "user"] || !obj.values().all(Value::is_string) {
        return Err(invalid());
    }
    let s = |k: &str| obj[k].as_str().unwrap_or_default();
    if !re_host(s("host")) || !re_user(s("user")) {
        return Err(Blocked::new("invalid peer address"));
    }
    for name in ["identity", "known_hosts"] {
        let p = s(name);
        let safe = p.starts_with('/')
            && p.len() > 1
            && p.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_./-".contains(&c));
        if !safe {
            return Err(Blocked::new(
                "use absolute SSH file paths without expansions",
            ));
        }
        let meta = std::fs::symlink_metadata(p)
            .map_err(|_| Blocked::new("unsafe identity or known_hosts file"))?;
        let mask = if name == "identity" { 0o077 } else { 0o022 };
        if !meta.is_file()
            || meta.uid() != rustix::process::getuid().as_raw()
            || meta.mode() & mask != 0
        {
            return Err(Blocked::new("unsafe identity or known_hosts file"));
        }
    }
    let options = [
        "BatchMode=yes".to_string(),
        "StrictHostKeyChecking=yes".into(),
        "UpdateHostKeys=no".into(),
        "IdentitiesOnly=yes".into(),
        "IdentityAgent=none".into(),
        "PreferredAuthentications=publickey".into(),
        "ClearAllForwardings=yes".into(),
        "ForwardAgent=no".into(),
        "ControlMaster=no".into(),
        "GlobalKnownHostsFile=/dev/null".into(),
        "ConnectTimeout=4".into(),
        "ConnectionAttempts=1".into(),
        format!("UserKnownHostsFile={}", s("known_hosts")),
    ];
    let mut args: Vec<String> = ["/usr/bin/ssh", "-F", "/dev/null", "-T", "-i"]
        .map(String::from)
        .to_vec();
    args.push(s("identity").into());
    for o in options {
        args.push("-o".into());
        args.push(o);
    }
    args.push(format!("{}@{}", s("user"), s("host")));
    args.push(COMMAND.into());
    Ok(args)
}

fn strict_int(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Number(n)) if !n.is_f64())
}

fn is_mode(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str)
        .is_some_and(|m| Mode::parse(m).is_ok())
}

/// Validates the coordinator receipt exactly as the former Python `wire.remote`.
pub fn check_receipt(msg: &Value, code: i32, data: &Value) -> Result<(), Blocked> {
    if !data.is_object() || data.get("hardware_confirmed") != Some(&Value::Bool(false)) {
        return Err(Blocked::new("invalid coordinator reply"));
    }
    if code != 0 {
        return Err(Blocked::new(
            "coordinator refused; check current profile and window",
        ));
    }
    let op = msg["op"].as_str().unwrap_or_default();
    let state = data.get("status").and_then(Value::as_str);
    let ok = match op {
        "status" | "simulate" | "event" => {
            let mut ok = data.get("source") == Some(&json!("synthetic"))
                && strict_int(data.get("revision"))
                && ((state == Some("simulated-verified") && is_mode(data.get("mode")))
                    || (op == "status"
                        && matches!(state, Some("empty" | "rolled-back" | "recovery-required"))
                        && data.get("mode").is_none_or(Value::is_null)));
            if op == "simulate" {
                ok = ok && data.get("mode") == msg.get("mode");
            }
            if op == "event" {
                ok = ok
                    && matches!(
                        data.get("action").and_then(Value::as_str),
                        Some("already-here" | "mouse-follow" | "follow-profile")
                    );
            }
            ok
        }
        "plan" => {
            state == Some("planned")
                && data.get("mode") == msg.get("mode")
                && data.get("applied") == Some(&Value::Bool(false))
        }
        "doctor" => state == Some("diagnostic") && data.get("live") == Some(&json!("blocked")),
        "window" => {
            data.get("source") == Some(&json!("synthetic"))
                && data.get("window").and_then(Value::as_str).is_some_and(|w| {
                    w.len() == 32
                        && w.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                })
        }
        _ => false,
    };
    if !ok {
        return Err(Blocked::new("unexpected coordinator receipt; check status"));
    }
    Ok(())
}

pub fn remote_with(cfg: &Value, msg: &Value, run: &mut Runner) -> Result<Value, Blocked> {
    let args = ssh_args(cfg)?;
    let input = serde_json::to_string(msg).map_err(|_| Blocked::new("cannot encode request"))?;
    let (code, stdout) = run(&args, &input)?;
    if code != 0 && code != 2 {
        return Err(Blocked::new(
            "SSH unavailable or outcome unknown; do not retry, query status",
        ));
    }
    let data = decode(stdout.as_bytes())?;
    check_receipt(msg, code, &data)?;
    Ok(data)
}
