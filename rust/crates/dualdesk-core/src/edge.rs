//! Edge trigger: strict config, Hyprland layout geometry and the
//! touch+dwell detector (ported from the former Python `edge`, 60533b1).
//!
//! Honest semantics: the IPC only gives the (already clamped) cursor position.
//! "Fire" = came from the interior, entered the strip and stayed `dwell_ms` with
//! continuous samples. It does not measure outward pressure; a cursor resting on the edge
//! never fires. Time is injected (ms of a monotonic clock).

use crate::Blocked;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub id: String,
    pub monitor: String,
    pub side: Side,
    pub target: String,
    pub band_px: i64,
    pub rearm_px: i64,
    pub dwell_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub kind: String,
    pub serial: String,
    pub linux: u8,
    pub mac: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeConfig {
    pub profile: String,
    pub edges: Vec<Edge>,
    pub mouse: Device,
    pub keyboard: Device,
}

fn int_in(v: Option<&Value>, lo: i64, hi: i64, what: &str) -> Result<i64, Blocked> {
    match v {
        Some(Value::Number(n)) if !n.is_f64() => n
            .as_i64()
            .filter(|x| (lo..=hi).contains(x))
            .ok_or_else(|| Blocked::new(format!("{what} must be an integer in [{lo}, {hi}]"))),
        _ => Err(Blocked::new(format!(
            "{what} must be an integer in [{lo}, {hi}]"
        ))),
    }
}

fn keys<'a>(
    v: &'a Value,
    required: &[&str],
    optional: &[&str],
    what: &str,
) -> Result<&'a serde_json::Map<String, Value>, Blocked> {
    let obj = v
        .as_object()
        .ok_or_else(|| Blocked::new(format!("{what} must be an object")))?;
    let ok = required.iter().all(|k| obj.contains_key(*k))
        && obj
            .keys()
            .all(|k| required.contains(&k.as_str()) || optional.contains(&k.as_str()));
    if !ok {
        return Err(Blocked::new(format!("{what}: unexpected or missing keys")));
    }
    Ok(obj)
}

fn text<'a>(v: &'a Value, what: &str) -> Result<&'a str, Blocked> {
    v.as_str()
        .ok_or_else(|| Blocked::new(format!("{what} must be a string")))
}

fn device(devices: &serde_json::Map<String, Value>, kind: &str) -> Result<Device, Blocked> {
    let d = keys(&devices[kind], &["serial", "kind", "channels"], &[], kind)?;
    if d["kind"] != kind {
        return Err(Blocked::new(format!("{kind}: kind mismatch")));
    }
    let serial = text(&d["serial"], "serial")?;
    if serial.len() != 8
        || !serial
            .chars()
            .all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c))
    {
        return Err(Blocked::new(format!(
            "{kind}: serial must be 8 uppercase hex digits"
        )));
    }
    let ch = keys(&d["channels"], &["linux", "mac"], &[], "channels")?;
    let linux = int_in(ch.get("linux"), 1, 3, "channels.linux")? as u8;
    let mac = int_in(ch.get("mac"), 1, 3, "channels.mac")? as u8;
    if linux == mac {
        return Err(Blocked::new(format!(
            "{kind}: linux and mac channels must differ"
        )));
    }
    Ok(Device {
        kind: kind.into(),
        serial: serial.into(),
        linux,
        mac,
    })
}

fn side_of(v: &Value) -> Result<Side, Blocked> {
    serde_json::from_value(v.clone())
        .map_err(|_| Blocked::new("edge side must be left/right/top/bottom"))
}

impl EdgeConfig {
    pub fn load(raw: &Value) -> Result<EdgeConfig, Blocked> {
        let c = keys(
            raw,
            &["version", "profile", "edges", "devices"],
            &[],
            "config",
        )?;
        if int_in(c.get("version"), 1, 1, "version").is_err() {
            return Err(Blocked::new("unsupported edge config version"));
        }
        let profile = match c["profile"].as_str() {
            Some(p @ ("split" | "full")) => p.to_string(),
            _ => return Err(Blocked::new("profile must be split or full")),
        };
        let devices = keys(&c["devices"], &["mouse", "keyboard"], &[], "devices")?;
        let mouse = device(devices, "mouse")?;
        let keyboard = device(devices, "keyboard")?;
        if mouse.serial == keyboard.serial {
            return Err(Blocked::new("mouse and keyboard need distinct serials"));
        }
        let list = c["edges"]
            .as_array()
            .filter(|l| l.len() <= 4)
            .ok_or_else(|| Blocked::new("edges must be a list with at most 4 entries"))?;
        let mut edges: Vec<Edge> = Vec::new();
        for e in list {
            let e = keys(
                e,
                &["id", "monitor", "side", "target"],
                &["band_px", "rearm_px", "dwell_ms"],
                "edge",
            )?;
            let id = text(&e["id"], "edge id")?;
            if !(1..=40).contains(&id.len())
                || !id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                return Err(Blocked::new("edge id must match [a-z0-9-]{1,40}"));
            }
            let monitor = text(&e["monitor"], "edge monitor")?;
            if !(1..=128).contains(&monitor.chars().count()) {
                return Err(Blocked::new(
                    "edge monitor must be the exact Hyprland description",
                ));
            }
            let side = side_of(&e["side"])?;
            if e["target"] != "mac" {
                return Err(Blocked::new("Linux edges can only hand off to mac"));
            }
            let opt = |k: &str, d: i64| e.get(k).cloned().unwrap_or(Value::from(d));
            edges.push(Edge {
                id: id.into(),
                monitor: monitor.into(),
                side,
                target: "mac".into(),
                band_px: int_in(Some(&opt("band_px", 2)), 1, 8, "band_px")?,
                rearm_px: int_in(Some(&opt("rearm_px", 64)), 16, 400, "rearm_px")?,
                dwell_ms: int_in(Some(&opt("dwell_ms", 350)), 150, 2000, "dwell_ms")? as u64,
            });
        }
        let mut ids: Vec<&str> = edges.iter().map(|e| e.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != edges.len() {
            return Err(Blocked::new("duplicate edge id"));
        }
        Ok(EdgeConfig {
            profile,
            edges,
            mouse,
            keyboard,
        })
    }

    pub fn active(&self) -> bool {
        self.profile == "split" && !self.edges.is_empty()
    }

    pub fn inactive_reason(&self) -> Option<&'static str> {
        if self.profile == "full" {
            Some("perfil full: o KVM atual continua dono da troca; borda desabilitada")
        } else if self.edges.is_empty() {
            Some("nenhuma borda configurada (padrão)")
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Geometry {
    pub side: Side,
    pub line: i64,
    pub lo: i64,
    pub hi: i64,
    /// x0, y0, x1, y1 (borda final exclusiva)
    pub rect: (i64, i64, i64, i64),
    pub fingerprint: String,
}

type Rect = (i64, i64, i64, i64);

struct Mon<'a> {
    raw: &'a serde_json::Map<String, Value>,
    description: &'a str,
    disabled: bool,
    rect: Rect,
}

fn rect(m: &Value) -> Result<Mon<'_>, Blocked> {
    let required = [
        "name",
        "description",
        "x",
        "y",
        "width",
        "height",
        "scale",
        "transform",
        "disabled",
    ];
    let obj = m
        .as_object()
        .ok_or_else(|| Blocked::new("monitor must be an object"))?;
    if !required.iter().all(|k| obj.contains_key(*k)) {
        return Err(Blocked::new("monitor: unexpected or missing keys"));
    }
    let int = |k: &str| match &obj[k] {
        Value::Number(n) if !n.is_f64() => n
            .as_i64()
            .ok_or_else(|| Blocked::new("monitor geometry must be integers")),
        _ => Err(Blocked::new("monitor geometry must be integers")),
    };
    let (x, y, w, h, tr) = (
        int("x")?,
        int("y")?,
        int("width")?,
        int("height")?,
        int("transform")?,
    );
    let scale = match &obj["scale"] {
        Value::Number(n) => n.as_f64(),
        _ => None,
    };
    let invalid = || Blocked::new("invalid monitor entry");
    let disabled = obj["disabled"].as_bool().ok_or_else(invalid)?;
    let description = obj["description"].as_str().ok_or_else(invalid)?;
    obj["name"].as_str().ok_or_else(invalid)?;
    let scale = scale
        .filter(|s| s.is_finite() && *s > 0.0)
        .ok_or_else(invalid)?;
    if w <= 0 || h <= 0 || !(0..=7).contains(&tr) {
        return Err(invalid());
    }
    let (w, h) = if tr % 2 == 1 { (h, w) } else { (w, h) };
    // Python's `round` rounds ties to even: round_ties_even.
    let lw = (w as f64 / scale).round_ties_even() as i64;
    let lh = (h as f64 / scale).round_ties_even() as i64;
    Ok(Mon {
        raw: obj,
        description,
        disabled,
        rect: (x, y, x + lw, y + lh),
    })
}

pub fn locate_edge(edge: &Edge, monitors: &Value) -> Result<Geometry, Blocked> {
    let list = monitors
        .as_array()
        .filter(|l| (1..=16).contains(&l.len()))
        .ok_or_else(|| Blocked::new("monitor list missing or too large"))?;
    let mons = list.iter().map(rect).collect::<Result<Vec<_>, _>>()?;
    let found: Vec<usize> = (0..mons.len())
        .filter(|i| mons[*i].description == edge.monitor)
        .collect();
    let [idx] = found[..] else {
        return Err(Blocked::new("edge monitor missing or ambiguous"));
    };
    let m = &mons[idx];
    if m.disabled {
        return Err(Blocked::new("edge monitor disabled"));
    }
    let (x0, y0, x1, y1) = m.rect;
    let (line, lo, hi) = match edge.side {
        Side::Right => (x1, y0, y1),
        Side::Left => (x0, y0, y1),
        Side::Bottom => (y1, x0, x1),
        Side::Top => (y0, x0, x1),
    };
    for (i, other) in mons.iter().enumerate() {
        if i == idx || other.disabled {
            continue;
        }
        let (a0, b0, a1, b1) = other.rect;
        let touches = match edge.side {
            Side::Left | Side::Right => {
                let probe = if edge.side == Side::Right {
                    line
                } else {
                    line - 1
                };
                a0 <= probe && probe < a1 && b0 < hi && lo < b1
            }
            Side::Top | Side::Bottom => {
                let probe = if edge.side == Side::Bottom {
                    line
                } else {
                    line - 1
                };
                b0 <= probe && probe < b1 && a0 < hi && lo < a1
            }
        };
        if touches {
            return Err(Blocked::new("edge is not on the outer layout boundary"));
        }
    }
    let mut rects: Vec<Rect> = mons
        .iter()
        .filter(|o| !o.disabled)
        .map(|o| o.rect)
        .collect();
    rects.sort_unstable();
    let fp_keys = [
        "name",
        "description",
        "x",
        "y",
        "width",
        "height",
        "scale",
        "transform",
    ];
    let fingerprint = serde_json::to_string(&(fp_keys.map(|k| m.raw[k].clone()), rects))
        .map_err(|_| Blocked::new("cannot fingerprint layout"))?;
    Ok(Geometry {
        side: edge.side,
        line,
        lo,
        hi,
        rect: m.rect,
        fingerprint,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Fire;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DetectorState {
    WaitInterior,
    Ready,
    Dwelling,
    Latched,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetectorSnapshot {
    pub edge: String,
    pub state: DetectorState,
    pub last_t: Option<u64>,
    pub dwell_since: Option<u64>,
    pub fired_at: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct Detector {
    pub edge: Edge,
    pub geo: Geometry,
    pub max_gap_ms: u64,
    pub cooldown_ms: u64,
    state: DetectorState,
    last_t: Option<u64>,
    dwell_since: Option<u64>,
    fired_at: Option<u64>,
}

impl Detector {
    pub fn new(edge: Edge, geo: Geometry) -> Self {
        Self::with_timing(edge, geo, 80, 3000)
    }
    pub fn with_timing(edge: Edge, geo: Geometry, max_gap_ms: u64, cooldown_ms: u64) -> Self {
        Detector {
            edge,
            geo,
            max_gap_ms,
            cooldown_ms,
            state: DetectorState::WaitInterior,
            last_t: None,
            dwell_since: None,
            fired_at: None,
        }
    }
    pub fn snapshot(&self) -> DetectorSnapshot {
        DetectorSnapshot {
            edge: self.edge.id.clone(),
            state: self.state,
            last_t: self.last_t,
            dwell_since: self.dwell_since,
            fired_at: self.fired_at,
        }
    }
    /// Distance in px to the last pixel of the edge; `None` outside the rectangle.
    fn distance(&self, x: i64, y: i64) -> Option<i64> {
        let (x0, y0, x1, y1) = self.geo.rect;
        if !(x0 <= x && x < x1 && y0 <= y && y < y1) {
            return None;
        }
        Some(match self.geo.side {
            Side::Right => x1 - 1 - x,
            Side::Left => x - x0,
            Side::Bottom => y1 - 1 - y,
            Side::Top => y - y0,
        })
    }

    pub fn sample(&mut self, t_ms: u64, x: i64, y: i64) -> Result<Option<Fire>, Blocked> {
        if self.last_t.is_some_and(|last| t_ms < last) {
            return Err(Blocked::new("non-monotonic sample"));
        }
        let gap = self.last_t.map(|last| t_ms - last);
        self.last_t = Some(t_ms);
        let d = self.distance(x, y);
        let in_band = d.is_some_and(|d| d < self.edge.band_px);
        let away = d.is_none_or(|d| d >= self.edge.rearm_px);
        match self.state {
            DetectorState::WaitInterior => {
                if away {
                    self.state = DetectorState::Ready;
                }
                return Ok(None);
            }
            DetectorState::Latched => {
                let cooled = self.fired_at.is_some_and(|f| t_ms - f >= self.cooldown_ms);
                if away && cooled {
                    self.state = DetectorState::Ready;
                }
                return Ok(None);
            }
            DetectorState::Ready | DetectorState::Dwelling => {}
        }
        if !in_band {
            self.state = DetectorState::Ready;
            self.dwell_since = None;
            return Ok(None);
        }
        let restart = self.state == DetectorState::Ready || gap.is_none_or(|g| g > self.max_gap_ms);
        match self.dwell_since {
            Some(since) if !restart => {
                if t_ms - since >= self.edge.dwell_ms {
                    self.state = DetectorState::Latched;
                    self.fired_at = Some(t_ms);
                    self.dwell_since = None;
                    return Ok(Some(Fire));
                }
                Ok(None)
            }
            _ => {
                self.state = DetectorState::Dwelling;
                self.dwell_since = Some(t_ms);
                Ok(None)
            }
        }
    }
}
