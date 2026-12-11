//! Keyboard arrival observation (legacy), preview only; no real binding.
//! Ported from the former Python `events` with an injectable clock.

use crate::channels::{ChannelMap, VideoGate};
use crate::ledger::Ledger;
use crate::model::{Host, Mode, Simulator};
use crate::Blocked;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Read;

pub const TTL: f64 = 5.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clock {
    pub wall: f64,
    pub mono: f64,
    /// sha256 do boot id do coordenador.
    pub local: String,
}

/// Real clock: wall, monotonic and local boot id (Linux). On macOS the boot
/// id comes from `kern.bootsessionuuid`, not ported yet: refuses.
pub fn system_clock() -> Result<Clock, Blocked> {
    if !cfg!(target_os = "linux") {
        return Err(Blocked::new("unsupported coordinator OS"));
    }
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .map_err(|_| Blocked::new("missing coordinator boot identity"))?;
    let boot = boot.trim();
    if boot.len() != 36 || !boot.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return Err(Blocked::new("missing coordinator boot identity"));
    }
    let wall = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| Blocked::new("clock before epoch"))?
        .as_secs_f64();
    let ts = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    let mono = ts.tv_sec as f64 + ts.tv_nsec as f64 / 1e9;
    Ok(Clock {
        wall,
        mono,
        local: hex_sha256(boot.as_bytes()),
    })
}

fn hex_sha256(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn token() -> Result<String, Blocked> {
    let mut raw = [0u8; 18];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut raw))
        .map_err(|_| Blocked::new("no entropy source"))?;
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    Ok(raw
        .chunks(3)
        .flat_map(|c| {
            let n = u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]);
            [18, 12, 6, 0].map(|s| A[(n >> s & 63) as usize] as char)
        })
        .collect())
}

fn channels(cfg: &Value) -> Result<ChannelMap, Blocked> {
    if cfg.get("enabled") != Some(&Value::Bool(true)) {
        return Err(Blocked::new("arrival hook disabled"));
    }
    ChannelMap::from_value(cfg.get("channels").unwrap_or(&Value::Null))
}

fn strict_u64(v: &Value) -> Option<u64> {
    match v {
        Value::Number(n) if !n.is_f64() => n.as_u64(),
        _ => None,
    }
}

pub fn arm(
    ledger: &mut Ledger,
    cfg: &Value,
    host: &str,
    boot: &str,
    clock: &Clock,
) -> Result<Value, Blocked> {
    let c = channels(cfg)?;
    let boot_ok = (1..=64).contains(&boot.len())
        && boot
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
    if ledger.status()["mode"].is_null() || Host::parse(host).is_err() || !boot_ok {
        return Err(Blocked::new(
            "verified preview profile and known source session required",
        ));
    }
    let token = token()?;
    ledger.data.window = json!({
        "token": token,
        "host": host,
        "boot": boot,
        "local": clock.local,
        "wall": clock.wall,
        "mono": clock.mono,
        "rev": ledger.data.rev,
        "channels": c,
    });
    ledger.save()?;
    Ok(json!({
        "window": token,
        "ttl_seconds": TTL as u64,
        "source": "synthetic",
        "hardware_confirmed": false,
    }))
}

fn with_action(mut status: Value, action: &str) -> Value {
    status["action"] = json!(action);
    status
}

pub fn consume(
    ledger: &mut Ledger,
    cfg: &Value,
    msg: &Value,
    clock: &Clock,
    video: VideoGate,
) -> Result<Value, Blocked> {
    let c = channels(cfg)?;
    let w = ledger.data.window.clone();
    let mode = ledger.status()["mode"].as_str().map(String::from);
    let stale = || Blocked::new("stale or mismatched window");
    let num = |v: &Value| v.as_f64().ok_or_else(stale);
    let keys_ok = msg.as_object().is_some_and(|m| {
        let mut k: Vec<&str> = m.keys().map(String::as_str).collect();
        k.sort_unstable();
        k == ["boot", "event", "seq", "ts", "window"]
    });
    if mode.is_none() || !w.is_object() || !keys_ok {
        return Err(stale());
    }
    let (w_wall, w_mono) = (num(&w["wall"])?, num(&w["mono"])?);
    if msg["window"] != w["token"]
        || msg["boot"] != w["boot"]
        || w["local"] != json!(clock.local)
        || w["channels"] != json!(c)
        || w["rev"] != json!(ledger.data.rev)
        || !(0.0..TTL).contains(&(clock.mono - w_mono))
        || !(0.0..TTL).contains(&(clock.wall - w_wall))
    {
        return Err(stale());
    }
    let host = Host::parse(w["host"].as_str().unwrap_or_default())?;
    let source = format!(
        "{}:{}",
        host.as_str(),
        w["boot"].as_str().unwrap_or_default()
    );
    let (ts, seq, ev) = (&msg["ts"], &msg["seq"], &msg["event"]);
    let seen = ledger
        .data
        .seen
        .get(&source)
        .and_then(strict_u64)
        .unwrap_or(0);
    let untrusted = || Blocked::new("untrusted, old or repeated arrival");
    let ts_f = ts
        .as_f64()
        .filter(|t| t.is_finite())
        .ok_or_else(untrusted)?;
    let seq_n = strict_u64(seq).ok_or_else(untrusted)?;
    let fresh = w_wall <= ts_f
        && ts_f <= clock.wall
        && (1..=i64::MAX as u64).contains(&seq_n)
        && seq_n > seen
        && ev.is_object();
    if !fresh
        || ev["type"] != "kb_arrived"
        || ev["host"] != host.as_str()
        || ev.get("seq").is_some_and(|s| s != seq)
        || ev.get("ts").is_some_and(|t| t != ts)
    {
        return Err(untrusted());
    }
    for (field, map) in [("kb_channel", c.keyboard), ("mouse_channel", c.mouse)] {
        if strict_u64(&ev[field]) != Some(u64::from(map.get(host))) {
            return Err(Blocked::new("unknown channel; no fallback"));
        }
    }
    // Fail-closed precondition, before consuming the sequence or the window.
    video.require()?;
    ledger.data.seen.insert(source, json!(seq_n));
    ledger.data.window = Value::Null;
    if ledger.data.world["keyboard"] == host.as_str() {
        ledger.save()?;
        return Ok(with_action(ledger.status(), "already-here"));
    }
    if mode.as_deref() != Some("split") {
        let total = if host == Host::Mac {
            Mode::AllMac
        } else {
            Mode::AllLinux
        };
        let model: &crate::ledger::Model = &|w| Box::new(Simulator::with_world(w));
        let st = ledger.simulate_with(total, Some(host), model)?;
        return Ok(with_action(st, "follow-profile"));
    }
    // Split: the arrival observes the keyboard; the mouse follows through its own channel.
    // No video path here; the gate above covers the legacy writer.
    ledger.begin()?;
    ledger.data.world["keyboard"] = json!(host.as_str());
    ledger.data.world["mouse"] = json!(host.as_str());
    ledger.data.status = "simulated-verified".into();
    ledger.data.mode = Some("split".into());
    ledger.data.last = Some(json!({"action": "mouse-follow", "channel": c.mouse.get(host)}));
    ledger.save()?;
    Ok(with_action(ledger.status(), "mouse-follow"))
}
