//! Mapa de canais Easy-Switch independente para teclado e mouse, e o gate
//! de vídeo. Canais são 1-based (1..=3), como impressos no periférico.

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
    /// Validação estrita (como `events.channels` no Python): só `keyboard` e
    /// `mouse`; cada um com `linux` e `mac` (e opcional `windows`), inteiros
    /// 1..=3 sem repetição. Booleanos e floats são recusados.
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

/// Pré-condição para qualquer troca vinda de chegada/borda: o KVM legado
/// dispara DDC em toda chegada de teclado, então só `NoConcurrentWriter`
/// (provado por quem chama) libera. Todo o resto falha fechado.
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
