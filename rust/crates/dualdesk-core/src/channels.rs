//! Independent Easy-Switch channel maps for keyboard and mouse, and the video
//! gate. Channels are 1-based (1..=3), as printed on the peripheral.

use crate::model::Host;
use crate::Blocked;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceChannels {
    pub linux: u8,
    pub mac: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows: Option<u8>,
}

impl DeviceChannels {
    pub fn get(&self, host: Host) -> u8 {
        match host {
            Host::Linux => self.linux,
            Host::Mac => self.mac,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelMap {
    pub keyboard: DeviceChannels,
    pub mouse: DeviceChannels,
}

impl ChannelMap {
    /// Strict validation (as `events.channels` in the former Python): only `keyboard` and
    /// `mouse`; each with `linux` and `mac` (and optional `windows`), integers
    /// 1..=3 without repeats. Booleans and floats are refused.
    pub fn from_value(v: &Value) -> Result<ChannelMap, Blocked> {
        let missing = || Blocked::new("missing device maps");
        let obj = v.as_object().ok_or_else(missing)?;
        if obj.len() != 2 {
            return Err(missing());
        }
        let device = |name: &str| -> Result<DeviceChannels, Blocked> {
            let bad = || Blocked::new("each device needs explicit unique paired channels");
            let m = obj
                .get(name)
                .ok_or_else(missing)?
                .as_object()
                .ok_or_else(bad)?;
            if !m
                .keys()
                .all(|k| ["linux", "mac", "windows"].contains(&k.as_str()))
            {
                return Err(bad());
            }
            let ch = |k: &str| -> Result<Option<u8>, Blocked> {
                match m.get(k) {
                    None => Ok(None),
                    Some(Value::Number(n)) if !n.is_f64() => n
                        .as_u64()
                        .filter(|c| (1..=3).contains(c))
                        .map(|c| Some(c as u8))
                        .ok_or_else(bad),
                    Some(_) => Err(bad()),
                }
            };
            let d = DeviceChannels {
                linux: ch("linux")?.ok_or_else(bad)?,
                mac: ch("mac")?.ok_or_else(bad)?,
                windows: ch("windows")?,
            };
            let mut all = vec![d.linux, d.mac];
            all.extend(d.windows);
            let n = all.len();
            all.sort_unstable();
            all.dedup();
            if all.len() != n {
                return Err(bad());
            }
            Ok(d)
        };
        Ok(ChannelMap {
            keyboard: device("keyboard")?,
            mouse: device("mouse")?,
        })
    }
}

/// Precondition for any switch coming from an arrival/edge: the legacy KVM
/// fires DDC on every keyboard arrival, so only `NoConcurrentWriter`
/// (proven by the caller) releases it. Everything else fails closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum VideoGate {
    #[default]
    Unknown,
    ConcurrentWriter,
    NoConcurrentWriter,
}

impl VideoGate {
    pub fn require(self) -> Result<(), Blocked> {
        match self {
            VideoGate::NoConcurrentWriter => Ok(()),
            VideoGate::ConcurrentWriter => Err(Blocked::new(
                "concurrent video writer present (legacy KVM drives DDC on arrival)",
            )),
            VideoGate::Unknown => Err(Blocked::new(
                "video gate not proven: no-concurrent-writer is a precondition",
            )),
        }
    }
}
