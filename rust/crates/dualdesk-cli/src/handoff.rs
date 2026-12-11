//! Edge -> native ChangeHost (HID++ 0x1814 fn1), against an in-memory fake
//! transport only. Order: trigger -> video gate (fail closed) -> mouse ->
//! `mouse_to_keyboard_ms` -> keyboard. Success = frame sent; arrival
//! stays "unverified" until an external observation.

use dualdesk_core::channels::VideoGate;
use dualdesk_core::edge::{locate_edge, Detector, EdgeConfig};
use dualdesk_core::Blocked;
use dualdesk_hidpp::changehost::{Channel, Link};
use dualdesk_hidpp::fake::{FakeDevice, FakeTransport};
use dualdesk_hidpp::switch::{switch_host, SwitchOptions};
use serde::Serialize;
use serde_json::{json, Value};

pub const API: &str = "dualdesk-events/v1";
pub const MOUSE_TO_KEYBOARD_MS: u64 = 150;
/// Fixed slots of the fake receiver (as on the reference desk).
pub const FAKE_SLOTS: [(&str, u8, u16); 2] = [("mouse", 3, 0xB042), ("keyboard", 1, 0xB367)];
pub const FAKE_FEATURES: [u16; 3] = [0x0001, 0x0003, 0x1814];

#[derive(Debug, Clone, Serialize)]
pub struct Replay {
    pub api: &'static str,
    pub events: Vec<Value>,
    pub frames_sent: usize,
    pub hardware: &'static str,
    pub hardware_confirmed: bool,
}

fn sample(v: &Value) -> Result<(u64, i64, i64), Blocked> {
    let bad = || Blocked::new("samples must be [t_ms, x, y] integers");
    let a = v.as_array().filter(|a| a.len() == 3).ok_or_else(bad)?;
    let int = |i: usize| match &a[i] {
        Value::Number(n) if !n.is_f64() => n.as_i64().ok_or_else(bad),
        _ => Err(bad()),
    };
    Ok((u64::try_from(int(0)?).map_err(|_| bad())?, int(1)?, int(2)?))
}

pub fn replay(input: &Value, gate: VideoGate) -> Result<Replay, Blocked> {
    let cfg = EdgeConfig::load(&input["config"])?;
    let samples = input["samples"]
        .as_array()
        .filter(|s| s.len() <= 100_000)
        .ok_or_else(|| Blocked::new("samples must be a list"))?
        .iter()
        .map(sample)
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Replay {
        api: API,
        events: Vec::new(),
        frames_sent: 0,
        hardware: "none: in-memory fake transport",
        hardware_confirmed: false,
    };
    if let Some(reason) = cfg.inactive_reason() {
        out.events
            .push(json!({"type": "inactive", "reason": reason}));
        return Ok(out);
    }
    let mut dets = cfg
        .edges
        .iter()
        .map(|e| {
            Ok(Detector::new(
                e.clone(),
                locate_edge(e, &input["monitors"])?,
            ))
        })
        .collect::<Result<Vec<_>, Blocked>>()?;
    let mut t = FakeTransport::new();
    for (kind, slot, wpid) in FAKE_SLOTS {
        let dev = if kind == "mouse" {
            &cfg.mouse
        } else {
            &cfg.keyboard
        };
        let fake = FakeDevice::new(wpid, &FAKE_FEATURES, 3, dev.linux - 1);
        t = t.with_device(slot, fake);
    }
    for (ts, x, y) in samples {
        for d in dets.iter_mut() {
            if d.sample(ts, x, y)?.is_none() {
                continue;
            }
            out.events
                .push(json!({"type": "edge-fire", "edge": d.edge.id, "t_ms": ts, "target": "mac"}));
            if let Err(b) = gate.require() {
                out.events
                    .push(json!({"type": "blocked", "t_ms": ts, "reason": b.0, "gate": gate}));
                continue;
            }
            for (i, (kind, slot, _)) in FAKE_SLOTS.iter().enumerate() {
                let dev = if *kind == "mouse" {
                    &cfg.mouse
                } else {
                    &cfg.keyboard
                };
                let target = Channel::new(dev.mac).map_err(|e| Blocked::new(format!("{e:?}")))?;
                let before = t.sent.len();
                let at = ts + i as u64 * MOUSE_TO_KEYBOARD_MS;
                match switch_host(
                    &mut t,
                    Link::Receiver { slot: *slot },
                    target,
                    &SwitchOptions::default(),
                ) {
                    Ok(receipt) => out.events.push(json!({
                        "type": "change-host", "t_ms": at, "device": kind, "slot": slot,
                        "frame": t.sent.last(), "receipt": receipt,
                    })),
                    Err(e) => {
                        out.events.push(
                            json!({"type": "blocked", "t_ms": at, "device": kind, "error": e}),
                        );
                        out.frames_sent += t.sent.len() - before;
                        break;
                    }
                }
                out.frames_sent += t.sent.len() - before;
            }
        }
    }
    Ok(out)
}
