//! CLI dispatch (ported from the former Python `__main__`). No path writes to
//! hardware: `apply` always blocks and the probes are read-only behind explicit consent.

use crate::handoff;
use crate::hidplan;
use crate::probe::Hooks;
use dualdesk_core::channels::VideoGate;
use dualdesk_core::drills;
use dualdesk_core::events;
use dualdesk_core::ledger::Ledger;
use dualdesk_core::model::{Mode, SIDES};
use dualdesk_core::observe;
use dualdesk_core::wire::{self, COMMAND, LIMIT};
use dualdesk_core::Blocked;
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};

pub const GATES: [&str; 4] = [
    "per-panel DDC write/read/return and image",
    "two-host layout detach/restore with internal unchanged",
    "host session, exclusive writer and assisted recovery",
    "device identity, paired channels and arrival verification",
];

#[derive(Default)]
struct Args {
    state_dir: Option<PathBuf>,
    config: Option<String>,
    peer: Option<String>,
    video_gate: Option<String>,
    op: Option<String>,
    pos: Vec<String>,
    consent: bool,
    digest: Option<String>,
    dry_run: bool,
    apply: bool,
    sysfs_root: Option<PathBuf>,
}

fn parse(argv: &[String]) -> Result<Args, Blocked> {
    let mut a = Args::default();
    let mut it = argv.iter();
    let usage = |m: &str| Blocked::new(format!("usage: {m}"));
    while let Some(x) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| usage(x));
        match x.as_str() {
            "--state-dir" if a.op.is_none() => a.state_dir = Some(PathBuf::from(val()?)),
            "--config" if a.op.is_none() => a.config = Some(val()?),
            "--peer" if a.op.is_none() => a.peer = Some(val()?),
            "--video-gate" => a.video_gate = Some(val()?),
            "--consent-read" => a.consent = true,
            "--edid-sha256" | "--display-sha256" => a.digest = Some(val()?),
            "--dry-run" if !a.dry_run => a.dry_run = true,
            "--apply" if !a.apply => a.apply = true,
            "--sysfs-root" => a.sysfs_root = Some(PathBuf::from(val()?)),
            s if s.starts_with('-') => return Err(usage(s)),
            s if a.op.is_none() => a.op = Some(s.to_string()),
            s => a.pos.push(s.to_string()),
        }
    }
    Ok(a)
}

fn read_limited(r: &mut dyn Read, limit: usize) -> Result<Vec<u8>, Blocked> {
    let mut buf = Vec::new();
    r.take(limit as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|_| Blocked::new("cannot read input"))?;
    Ok(buf)
}

fn load(path: Option<&str>) -> Result<Value, Blocked> {
    let path = path.ok_or_else(|| Blocked::new("provide an explicit private configuration"))?;
    let mut f = std::fs::File::open(path).map_err(|_| Blocked::new("cannot open configuration"))?;
    wire::decode(&read_limited(&mut f, LIMIT)?)
}

fn gate_of(v: Option<&Value>) -> Result<VideoGate, Blocked> {
    match v {
        None => Ok(VideoGate::Unknown),
        Some(v) => {
            serde_json::from_value(v.clone()).map_err(|_| Blocked::new("invalid video_gate"))
        }
    }
}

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

fn on_path(tool: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(tool).is_file()))
}

pub fn doctor() -> Value {
    let platform = match std::env::consts::OS {
        "macos" => "darwin",
        os => os,
    };
    json!({
        "status": "diagnostic",
        "platform": platform,
        "hardware_confirmed": false,
        "live": "blocked",
        "ddcutil_on_path": on_path("ddcutil"),
        "requirements": GATES,
        "io": "no device or endpoint queried",
        "hidpp": {"engine": "native 0x1814 codec (no Solaar)", "transport": "dualdesk-transport: Linux hidraw and macOS IOHID (IOKit) adapters; bench-simulated only, never run on hardware", "apply": "blocked: physical gate pending (docs/hid-transport.md)"},
        "video_gate": "precondition: no concurrent video writer must be proven; default fails closed",
    })
}

pub fn dispatch(msg: &Value, dir: &Path, config: Option<&str>) -> Result<Value, Blocked> {
    let obj = msg.as_object();
    let version_ok =
        matches!(msg.get("v"), Some(Value::Number(n)) if !n.is_f64() && n.as_u64() == Some(1));
    let Some(op) = obj
        .and_then(|_| msg.get("op"))
        .and_then(Value::as_str)
        .filter(|_| version_ok)
    else {
        return Err(Blocked::new("invalid RPC version or operation"));
    };
    let extra: &[&str] = match op {
        "plan" | "simulate" => &["mode"],
        "status" | "doctor" => &[],
        "window" => &["host", "boot"],
        "event" => &["envelope"],
        _ => return Err(Blocked::new("request outside protocol")),
    };
    let mut want: Vec<&str> = ["v", "op"].iter().chain(extra).copied().collect();
    want.sort_unstable();
    let mut have: Vec<&str> = obj
        .map(|o| o.keys().map(String::as_str).collect())
        .unwrap_or_default();
    have.sort_unstable();
    let mode = match msg.get("mode") {
        None => None,
        Some(m) => Some(
            m.as_str()
                .and_then(|m| Mode::parse(m).ok())
                .ok_or_else(|| Blocked::new("request outside protocol"))?,
        ),
    };
    if have != want {
        return Err(Blocked::new("request outside protocol"));
    }
    match (op, mode) {
        ("plan", Some(m)) => return Ok(plan(m)),
        ("doctor", _) => return Ok(doctor()),
        _ => {}
    }
    let mut ledger = Ledger::open(dir)?;
    match (op, mode) {
        ("status", _) => Ok(ledger.status()),
        ("simulate", Some(m)) => ledger.simulate(m),
        ("window", _) => {
            let cfg = load(config)?;
            let s = |k: &str| msg[k].as_str().unwrap_or_default().to_string();
            events::arm(
                &mut ledger,
                &cfg,
                &s("host"),
                &s("boot"),
                &events::system_clock()?,
            )
        }
        _ => {
            let cfg = load(config)?;
            let gate = gate_of(cfg.get("video_gate"))?;
            events::consume(
                &mut ledger,
                &cfg,
                &msg["envelope"],
                &events::system_clock()?,
                gate,
            )
        }
    }
}

/// Real `ssh` runner for `--peer` (explicit opt-in; not used by the tests).
fn ssh_runner(args: &[String], input: &str) -> Result<(i32, String), Blocked> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let unknown = || Blocked::new("SSH unavailable or outcome unknown; do not retry, query status");
    let mut child = Command::new(&args[0])
        .args(&args[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| unknown())?;
    child
        .stdin
        .take()
        .ok_or_else(unknown)?
        .write_all(input.as_bytes())
        .map_err(|_| unknown())?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    loop {
        if let Some(status) = child.try_wait().map_err(|_| unknown())? {
            let mut out = String::new();
            child
                .stdout
                .take()
                .ok_or_else(unknown)?
                .take(LIMIT as u64 + 1)
                .read_to_string(&mut out)
                .map_err(|_| unknown())?;
            return Ok((status.code().unwrap_or(-1), out));
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            return Err(unknown());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn mode_arg(a: &Args) -> Result<Mode, Blocked> {
    match &a.pos[..] {
        [m] => Mode::parse(m),
        _ => Err(Blocked::new("usage: <all-linux|all-mac|split>")),
    }
}

fn execute(a: &Args, stdin: &mut dyn Read, hooks: &mut Hooks) -> Result<(String, Value), Blocked> {
    let dir = a.state_dir.clone().unwrap_or_else(|| {
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
            });
        base.join("dualdesk-kvm")
    });
    let op = a.op.clone().unwrap_or_else(|| "plan".into());
    let result = match op.as_str() {
        "rpc" => {
            if a.peer.is_some()
                || std::env::var("SSH_ORIGINAL_COMMAND").ok().as_deref() != Some(COMMAND)
            {
                return Err(Blocked::new(
                    "restricted forced-command invocation required",
                ));
            }
            let msg = wire::decode(&read_limited(stdin, LIMIT)?)?;
            let r = dispatch(&msg, &dir, a.config.as_deref())?;
            return Ok((msg["op"].as_str().unwrap_or_default().to_string(), r));
        }
        "rehearse-failure" => {
            let (Some(sd), None) = (&a.state_dir, &a.peer) else {
                return Err(Blocked::new(
                    "use a new explicit local --state-dir for drills",
                ));
            };
            let [fault] = &a.pos[..] else {
                return Err(Blocked::new("usage: rehearse-failure <lost-ack|hotplug>"));
            };
            drills::rehearse(&mut Ledger::open(sd)?, fault)?
        }
        "apply" => {
            return Err(Blocked::new(
                "hardware apply unavailable; use plan or simulate",
            ))
        }
        "probe-layout" | "probe-input" => {
            if a.peer.is_some() || !a.consent {
                return Err(Blocked::new(if op == "probe-input" {
                    "local explicit consent required for a potentially visible GET"
                } else {
                    "local explicit consent required for inventory"
                }));
            }
            let Some(digest) = a.digest.as_deref() else {
                return Err(Blocked::new(if op == "probe-input" {
                    "usage: probe-input --edid-sha256 HEX --consent-read"
                } else {
                    "usage: probe-layout --display-sha256 HEX --consent-read"
                }));
            };
            if op == "probe-input" {
                let code = observe::ddc_input(digest, &hooks.drm_root, &mut *hooks.ddc)?;
                json!({
                    "status": "observed-input",
                    "input_code": code,
                    "source": "hardware-read-only",
                    "hardware_confirmed": false,
                })
            } else {
                let mut v = observe::quartz_panel(digest, &mut *hooks.inventory)?;
                v["status"] = json!("observed-layout");
                v["source"] = json!("hardware-read-only");
                v["hardware_confirmed"] = json!(false);
                v
            }
        }
        "handoff" => {
            let usage = "usage: handoff (--dry-run|--apply) <plan.json>";
            if a.dry_run == a.apply {
                return Err(Blocked::new(usage));
            }
            if a.apply {
                // before reading the plan: nothing is opened
                return Err(Blocked::new(hidplan::APPLY_BLOCKED));
            }
            let [file] = &a.pos[..] else {
                return Err(Blocked::new(usage));
            };
            let mut f =
                std::fs::File::open(file).map_err(|_| Blocked::new("cannot open handoff plan"))?;
            let plan = dualdesk_core::hypr::strict_json(&read_limited(&mut f, 1 << 16)?)
                .map_err(|_| Blocked::new("invalid handoff plan: not strict JSON"))?;
            hidplan::dry_run(&plan)?
        }
        "hid-list" => {
            if !a.pos.is_empty() || a.peer.is_some() {
                return Err(Blocked::new(
                    "usage: hid-list [--sysfs-root DIR | --consent-read]",
                ));
            }
            let root = match (&a.sysfs_root, a.consent) {
                (Some(r), _) => r.clone(),
                (None, true) => PathBuf::from("/sys"),
                (None, false) => {
                    return Err(Blocked::new(
                        "local explicit consent required: hid-list --consent-read reads /sys (never /dev)",
                    ))
                }
            };
            let nodes = dualdesk_transport::discovery::list(&root, Path::new("/dev"))
                .map_err(|e| Blocked::new(format!("hid discovery failed: {e:?}")))?;
            json!({
                "status": "listed",
                "sysfs_root": root,
                "nodes": nodes,
                "opened": [],
                "hardware_confirmed": false,
            })
        }
        "edge-replay" => {
            let [file] = &a.pos[..] else {
                return Err(Blocked::new(
                    "usage: edge-replay <input.json> [--video-gate G]",
                ));
            };
            let mut f =
                std::fs::File::open(file).map_err(|_| Blocked::new("cannot open replay input"))?;
            let input = dualdesk_core::hypr::strict_json(&read_limited(&mut f, 4 << 20)?)?;
            let gate = gate_of(a.video_gate.as_ref().map(|g| json!(g)).as_ref())?;
            let r = handoff::replay(&input, gate)?;
            let blocked = r.events.iter().any(|e| e["type"] == "blocked");
            let mut v =
                serde_json::to_value(r).map_err(|_| Blocked::new("cannot encode replay"))?;
            if blocked {
                v["status"] = json!("blocked-by-gate");
            }
            v
        }
        _ => {
            let mut msg = json!({"v": 1, "op": op});
            match op.as_str() {
                "plan" | "simulate" => {
                    msg["mode"] = json!(if a.op.is_none() {
                        Mode::Split
                    } else {
                        mode_arg(a)?
                    }
                    .as_str())
                }
                "window" => {
                    let [host, boot] = &a.pos[..] else {
                        return Err(Blocked::new("usage: window <linux|mac> <boot>"));
                    };
                    msg["host"] = json!(host);
                    msg["boot"] = json!(boot);
                }
                "event" => msg["envelope"] = wire::decode(&read_limited(stdin, LIMIT)?)?,
                "status" | "doctor" => {}
                other => return Err(Blocked::new(format!("unknown command {other}"))),
            }
            match &a.peer {
                Some(p) => wire::remote_with(&load(Some(p))?, &msg, &mut ssh_runner)?,
                None => dispatch(&msg, &dir, a.config.as_deref())?,
            }
        }
    };
    Ok((op, result))
}

/// Runs the CLI against the real system; returns (exit code, printed JSON).
pub fn run(argv: &[String], stdin: &mut dyn Read) -> (i32, Value) {
    run_with(argv, stdin, &mut Hooks::system())
}

/// Same as [`run`] with injectable probe hooks (tests use fakes).
pub fn run_with(argv: &[String], stdin: &mut dyn Read, hooks: &mut Hooks) -> (i32, Value) {
    match parse(argv).and_then(|a| execute(&a, stdin, hooks)) {
        Ok((op, result)) => {
            let st = result.get("status").and_then(Value::as_str);
            let fenced = matches!(
                st,
                Some("recovery-required" | "rolled-back" | "blocked-by-gate")
            ) && op != "status";
            (if fenced { 2 } else { 0 }, result)
        }
        Err(b) => (
            2,
            json!({"status": "blocked", "hardware_confirmed": false, "reason": b.0}),
        ),
    }
}
