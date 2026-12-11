//! `dualdesk handoff`: plano de troca de host HID++ a partir de um arquivo
//! explícito. `--dry-run` só imprime (dispositivo, slot, canal, quadros em
//! hexadecimal) e nunca abre nada; `--apply` está bloqueado até o gate físico
//! documentado em docs/hid-transport.md.

use crate::handoff::MOUSE_TO_KEYBOARD_MS;
use dualdesk_core::Blocked;
use dualdesk_hidpp::changehost::{
    get_feature, get_host_info, set_current_host, Channel, Link, FEATURE_CHANGE_HOST,
};
use dualdesk_hidpp::frame::Frame;
use dualdesk_hidpp::switch::SwitchOptions;
use serde_json::{json, Map, Value};

pub const API: &str = "dualdesk-handoff/v1";
pub const APPLY_BLOCKED: &str = "handoff --apply blocked: physical gate not passed \
(assisted window in docs/hid-transport.md not yet recorded); nothing was opened";
/// Ordem fixa: mouse primeiro (o cursor chega antes do teclado).
const ORDER: [&str; 2] = ["mouse", "keyboard"];

fn bad(m: impl Into<String>) -> Blocked {
    Blocked::new(format!("invalid handoff plan: {}", m.into()))
}

fn only_keys(o: &Map<String, Value>, allowed: &[&str], what: &str) -> Result<(), Blocked> {
    match o.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(k) => Err(bad(format!("unknown key {what}.{k}"))),
        None => Ok(()),
    }
}

fn small(v: &Value, range: std::ops::RangeInclusive<u64>, what: &str) -> Result<u8, Blocked> {
    v.as_u64()
        .filter(|n| range.contains(n))
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(|| bad(format!("{what} out of range")))
}

fn hex(raw: &[u8], index_unknown: bool) -> String {
    raw.iter()
        .enumerate()
        .map(|(i, b)| {
            if index_unknown && i == 2 {
                "??".to_string()
            } else {
                format!("{b:02X}")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn encoded(f: Result<Frame, impl std::fmt::Debug>) -> Result<Vec<u8>, Blocked> {
    f.map_err(|e| bad(format!("{e:?}")))?
        .encode()
        .map_err(|e| bad(format!("{e:?}")))
}

/// Valida o plano e devolve o JSON do dry-run. Função pura: não lê nem abre nada.
pub fn dry_run(plan: &Value) -> Result<Value, Blocked> {
    let o = plan.as_object().ok_or_else(|| bad("not an object"))?;
    only_keys(
        o,
        &["version", "target", "receiver_path", "devices"],
        "plan",
    )?;
    if o.get("version") != Some(&json!(1)) {
        return Err(bad("version must be 1"));
    }
    let target = match o.get("target").and_then(Value::as_str) {
        Some(t @ ("linux" | "mac")) => t,
        _ => return Err(bad("target must be linux or mac")),
    };
    let receiver = match o.get("receiver_path") {
        None | Some(Value::Null) => Value::Null,
        Some(Value::String(p)) if p.starts_with('/') && !p.split('/').any(|c| c == "..") => {
            json!(p)
        }
        Some(_) => return Err(bad("receiver_path must be an absolute path")),
    };
    let devices = o
        .get("devices")
        .and_then(Value::as_object)
        .ok_or_else(|| bad("devices missing"))?;
    only_keys(devices, &ORDER, "devices")?;
    if devices.is_empty() {
        return Err(bad("no devices"));
    }
    let swid = SwitchOptions::default().swid;
    let mut steps = Vec::new();
    for name in ORDER {
        let Some(d) = devices.get(name) else {
            continue;
        };
        let d = d
            .as_object()
            .ok_or_else(|| bad(format!("{name} not an object")))?;
        only_keys(d, &["slot", "wpid", "channels", "change_host_index"], name)?;
        let slot = small(&d["slot"], 1..=6, &format!("{name}.slot"))?;
        let wpid = d
            .get("wpid")
            .and_then(Value::as_str)
            .filter(|w| w.len() == 4 && w.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| bad(format!("{name}.wpid must be 4 hex digits")))?
            .to_ascii_uppercase();
        let channels = d
            .get("channels")
            .and_then(Value::as_object)
            .ok_or_else(|| bad(format!("{name}.channels missing")))?;
        only_keys(channels, &["linux", "mac"], &format!("{name}.channels"))?;
        let channel = Channel::new(small(
            &channels[target],
            1..=3,
            &format!("{name}.channels.{target}"),
        )?)
        .map_err(|e| bad(format!("{e:?}")))?;
        let known = match d.get("change_host_index") {
            None => None,
            Some(v) => Some(small(v, 1..=255, &format!("{name}.change_host_index"))?),
        };
        let index = known.unwrap_or(0);
        let link = Link::Receiver { slot };
        let frames = [
            (
                "get-feature",
                encoded(get_feature(link, swid, FEATURE_CHANGE_HOST))?,
                false,
                "expected",
            ),
            (
                "get-host-info",
                encoded(get_host_info(link, index, swid))?,
                known.is_none(),
                "expected",
            ),
            (
                "set-current-host",
                encoded(set_current_host(link, index, swid, channel))?,
                known.is_none(),
                "none",
            ),
        ];
        steps.push(json!({
            "device": name,
            "wpid": wpid,
            "slot": slot,
            "channel": channel.get(),
            "host_index": channel.host_index(),
            "delay_ms": if steps.is_empty() { 0 } else { MOUSE_TO_KEYBOARD_MS },
            "change_host_index": known,
            "frames": frames.iter().map(|(stage, raw, unknown, reply)| json!({
                "stage": stage, "hex": hex(raw, *unknown), "reply": reply,
            })).collect::<Vec<_>>(),
        }));
    }
    Ok(json!({
        "api": API,
        "status": "dry-run",
        "target": target,
        "receiver_path": receiver,
        "steps": steps,
        "opened": [],
        "frames_sent": 0,
        "hardware_confirmed": false,
        "arrival": "unverified",
        "apply": "blocked: physical gate pending (docs/hid-transport.md)",
    }))
}
