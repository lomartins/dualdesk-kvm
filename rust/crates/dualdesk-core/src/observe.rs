//! Read-only observation with an injected executor/inventory (ported from the former
//! Python `ddc` and `quartz`). There is no write function; this crate calls neither ddcutil nor
//! CoreGraphics: the shell supplies `run`/`inventory`, with consent.

use crate::Blocked;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelRow {
    pub id: u32,
    pub builtin: bool,
    pub vendor: u32,
    pub model: u32,
    pub serial: u32,
    pub active: bool,
    pub asleep: bool,
    pub wide: u64,
    pub high: u64,
}

pub type Route = (PathBuf, u64, String);

fn hex_sha256(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn full_digest(d: &str) -> bool {
    d.len() == 64
        && d.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn edid_ok(raw: &[u8]) -> bool {
    raw.len() >= 128
        && raw[..8] == [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00]
        && raw.len() == (1 + usize::from(raw[126])) * 128
        && raw
            .chunks(128)
            .all(|b| b.iter().map(|x| u32::from(*x)).sum::<u32>() % 256 == 0)
}

fn matches_pattern(name: &str, prefix: &str, mid: &str) -> bool {
    // card[0-9]+-DP-[0-9]+ / i2c-[0-9]+
    let Some(rest) = name.strip_prefix(prefix) else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if mid.is_empty() {
        return digits(rest);
    }
    match rest.split_once(mid) {
        Some((a, b)) => digits(a) && digits(b),
        None => false,
    }
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>, Blocked> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|_| Blocked::new("cannot list DRM connectors"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    v.sort();
    Ok(v)
}

fn name_of(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}

pub fn route(digest: &str, root: &Path) -> Result<Route, Blocked> {
    if !full_digest(digest) {
        return Err(Blocked::new("expected a private full EDID SHA-256"));
    }
    let mut found = Vec::new();
    for conn in entries(root)? {
        let n = name_of(&conn);
        if !(n.starts_with("card") && n.contains('-')) {
            continue;
        }
        let Ok(raw) = std::fs::read(conn.join("edid")) else {
            continue;
        };
        if hex_sha256(&raw) == digest {
            if !edid_ok(&raw) {
                return Err(Blocked::new("invalid EDID"));
            }
            found.push(conn);
        }
    }
    let [conn] = &found[..] else {
        return Err(Blocked::new(
            "need exactly one matching external DisplayPort connector",
        ));
    };
    if !matches_pattern(name_of(conn), "card", "-DP-") {
        return Err(Blocked::new(
            "need exactly one matching external DisplayPort connector",
        ));
    }
    let status = std::fs::read_to_string(conn.join("status"))
        .map_err(|_| Blocked::new("disconnected panel"))?;
    if status.trim() != "connected" {
        return Err(Blocked::new("disconnected panel"));
    }
    let mut buses = Vec::new();
    for p in entries(conn)? {
        let meta = std::fs::symlink_metadata(&p);
        if !matches_pattern(name_of(&p), "i2c-", "") || meta.map_or(true, |m| m.is_symlink()) {
            continue;
        }
        let label = std::fs::read_to_string(p.join("name")).unwrap_or_default();
        let aux = label
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|w| w.eq_ignore_ascii_case("aux"));
        if aux {
            buses.push(p);
        }
    }
    let [bus] = &buses[..] else {
        return Err(Blocked::new("missing or ambiguous direct AUX bus"));
    };
    let ino = std::fs::metadata(bus)
        .map_err(|_| Blocked::new("missing or ambiguous direct AUX bus"))?
        .ino();
    let resolved = std::fs::canonicalize(conn).map_err(|_| Blocked::new("disconnected panel"))?;
    Ok((resolved, ino, name_of(bus)[4..].to_string()))
}

pub fn ddc_input(
    digest: &str,
    root: &Path,
    run: &mut dyn FnMut(&[String]) -> Result<String, Blocked>,
) -> Result<u8, Blocked> {
    let before = route(digest, root)?;
    let argv: Vec<String> = [
        "/usr/bin/ddcutil",
        "--noconfig",
        "--disable-udf",
        "--disable-usb",
        "--bus",
        &before.2,
        "--brief",
        "getvcp",
        "60",
    ]
    .map(String::from)
    .to_vec();
    let out = run(&argv)?;
    if route(digest, root)? != before {
        return Err(Blocked::new("route changed during read"));
    }
    let bad = || Blocked::new("unexpected VCP 60 readback");
    let words: Vec<&str> = out.split_whitespace().collect();
    let out_lines = out.trim().lines().count();
    match words[..] {
        ["VCP", "60", "SNC", code] if out_lines == 1 => {
            let h = code.strip_prefix('x').ok_or_else(bad)?;
            if !(1..=2).contains(&h.len()) {
                return Err(bad());
            }
            u8::from_str_radix(h, 16).map_err(|_| bad())
        }
        _ => Err(bad()),
    }
}

pub fn quartz_panel(
    digest: &str,
    inventory: &mut dyn FnMut() -> Result<Vec<PanelRow>, Blocked>,
) -> Result<Value, Blocked> {
    if !full_digest(digest) {
        return Err(Blocked::new("expected fingerprint of vendor/model/serial"));
    }
    let rows = inventory()?;
    let fp = |r: &PanelRow| {
        let mut raw = Vec::with_capacity(12);
        for n in [r.vendor, r.model, r.serial] {
            raw.extend_from_slice(&n.to_be_bytes());
        }
        hex_sha256(&raw)
    };
    let found: Vec<&PanelRow> = rows
        .iter()
        .filter(|r| r.vendor != 0 && r.model != 0 && r.serial != 0 && fp(r) == digest)
        .collect();
    let refused = || Blocked::new("panel missing, internal, ambiguous or inventory changed");
    let [row] = found[..] else {
        return Err(refused());
    };
    if row.builtin || inventory()? != rows {
        return Err(refused());
    }
    Ok(json!({"active": row.active, "asleep": row.asleep, "pixels": [row.wide, row.high]}))
}
