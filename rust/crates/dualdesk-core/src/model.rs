//! Modelo isolado da mesa (port de dualdesk/core.py). Valores sintéticos; nunca
//! use estes códigos de entrada com hardware.

use crate::Blocked;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub type World = BTreeMap<String, Value>;

pub const SIDES: [&str; 2] = ["left", "right"];
pub const PROOFS: &[&str] = &[
    "rollback",
    "layout",
    "identity",
    "hosts",
    "authorization",
    "driver",
];
pub const INTERNAL_FIXTURE: &str = "unchanged-fixture";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Host {
    Linux,
    Mac,
}

impl Host {
    pub const ALL: [Host; 2] = [Host::Linux, Host::Mac];
    pub fn as_str(self) -> &'static str {
        match self {
            Host::Linux => "linux",
            Host::Mac => "mac",
        }
    }
    pub fn parse(s: &str) -> Result<Host, Blocked> {
        match s {
            "linux" => Ok(Host::Linux),
            "mac" => Ok(Host::Mac),
            _ => Err(Blocked::new("unknown host")),
        }
    }
    pub fn other(self) -> Host {
        match self {
            Host::Linux => Host::Mac,
            Host::Mac => Host::Linux,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    AllLinux,
    AllMac,
    Split,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::AllLinux, Mode::AllMac, Mode::Split];
    pub fn parse(s: &str) -> Result<Mode, Blocked> {
        Mode::ALL
            .into_iter()
            .find(|m| m.as_str() == s)
            .ok_or_else(|| Blocked::new("unknown profile"))
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::AllLinux => "all-linux",
            Mode::AllMac => "all-mac",
            Mode::Split => "split",
        }
    }
    /// (left, right)
    pub fn hosts(self) -> (Host, Host) {
        match self {
            Mode::AllLinux => (Host::Linux, Host::Linux),
            Mode::AllMac => (Host::Mac, Host::Mac),
            Mode::Split => (Host::Linux, Host::Mac),
        }
    }
}

/// Códigos artificiais, distintos por painel; não são recomendação de porta.
pub fn input_code(side: &str, host: Host) -> i64 {
    match (side, host) {
        ("left", Host::Linux) => 101,
        ("left", Host::Mac) => 102,
        (_, Host::Linux) => 112,
        (_, Host::Mac) => 111,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskFault {
    Blocked(String),
    /// Equivalente a OSError no Python (ack perdido, E/S).
    Io(String),
}

impl From<Blocked> for DeskFault {
    fn from(b: Blocked) -> Self {
        DeskFault::Blocked(b.0)
    }
}

pub trait Desk {
    fn epoch(&self) -> u64;
    fn proofs(&self) -> Vec<String>;
    fn read(&self) -> World;
    fn write(&mut self, key: &str, value: Value) -> Result<(), DeskFault>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Simulator {
    pub world: World,
    pub epoch: u64,
    pub proofs: BTreeSet<String>,
}

pub fn default_world() -> World {
    let mut w = World::new();
    for side in SIDES {
        for h in Host::ALL {
            w.insert(
                format!("{side}.{}", h.as_str()),
                Value::Bool(h == Host::Linux),
            );
        }
        w.insert(
            format!("{side}.input"),
            Value::from(input_code(side, Host::Linux)),
        );
    }
    w.insert("keyboard".into(), Value::from("linux"));
    w.insert("mouse".into(), Value::from("linux"));
    w.insert("internal".into(), Value::from(INTERNAL_FIXTURE));
    w
}

impl Simulator {
    pub fn new() -> Self {
        Self::with_world(default_world())
    }
    pub fn with_world(world: World) -> Self {
        Simulator {
            world,
            epoch: 1,
            proofs: PROOFS.iter().map(|p| p.to_string()).collect(),
        }
    }
}

impl Default for Simulator {
    fn default() -> Self {
        Self::new()
    }
}

impl Desk for Simulator {
    fn epoch(&self) -> u64 {
        self.epoch
    }
    fn proofs(&self) -> Vec<String> {
        self.proofs.iter().cloned().collect()
    }
    fn read(&self) -> World {
        self.world.clone()
    }
    fn write(&mut self, key: &str, value: Value) -> Result<(), DeskFault> {
        if key == "internal" || !self.world.contains_key(key) {
            return Err(DeskFault::Blocked("not an external action".into()));
        }
        self.world.insert(key.to_string(), value);
        Ok(())
    }
}

pub fn desired(before: &World, mode: Mode) -> World {
    let mut after = before.clone();
    let (l, r) = mode.hosts();
    for (side, host) in [("left", l), ("right", r)] {
        after.insert(format!("{side}.input"), Value::from(input_code(side, host)));
        for h in Host::ALL {
            after.insert(format!("{side}.{}", h.as_str()), Value::Bool(h == host));
        }
    }
    if mode != Mode::Split {
        after.insert("keyboard".into(), Value::from(l.as_str()));
        after.insert("mouse".into(), Value::from(l.as_str()));
    }
    after
}

/// Ordem: por lado, liga o layout do dono, troca a entrada, desliga o outro;
/// depois teclado e mouse. Só as chaves que mudam.
pub fn steps(before: &World, mode: Mode) -> Vec<(String, Value)> {
    let after = desired(before, mode);
    let (l, r) = mode.hosts();
    let mut keys = Vec::new();
    for (side, h) in [("left", l), ("right", r)] {
        keys.push(format!("{side}.{}", h.as_str()));
        keys.push(format!("{side}.input"));
        keys.push(format!("{side}.{}", h.other().as_str()));
    }
    keys.push("keyboard".into());
    keys.push("mouse".into());
    keys.into_iter()
        .filter(|k| after.get(k) != before.get(k))
        .map(|k| {
            let v = after[&k].clone();
            (k, v)
        })
        .collect()
}

fn strict_int(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) if !n.is_f64() => n.as_i64(),
        _ => None,
    }
}

pub fn valid_world(w: &Value) -> bool {
    let Some(map) = w.as_object() else {
        return false;
    };
    let fixture = default_world();
    if map.len() != fixture.len() || !fixture.keys().all(|k| map.contains_key(k)) {
        return false;
    }
    if map["internal"] != INTERNAL_FIXTURE {
        return false;
    }
    let host_ok = |k: &str| map[k].as_str().is_some_and(|s| Host::parse(s).is_ok());
    if !host_ok("keyboard") || !host_ok("mouse") {
        return false;
    }
    SIDES.iter().all(|side| {
        Host::ALL
            .iter()
            .all(|h| map[&format!("{side}.{}", h.as_str())].is_boolean())
            && strict_int(&map[&format!("{side}.input")])
                .is_some_and(|code| Host::ALL.iter().any(|h| input_code(side, *h) == code))
    })
}

pub fn world_value(w: &World) -> Value {
    Value::Object(w.clone().into_iter().collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    SimulatedVerified,
    RecoveryRequired,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitionResult {
    pub status: Status,
    pub attempted: Vec<String>,
    pub restored: Vec<String>,
}

enum Abort {
    Fault,
}

impl From<DeskFault> for Abort {
    fn from(_: DeskFault) -> Self {
        Abort::Fault
    }
}

impl From<Blocked> for Abort {
    fn from(_: Blocked) -> Self {
        Abort::Fault
    }
}

fn observe(d: &dyn Desk, epoch: u64) -> Result<World, Blocked> {
    let proofs_ok = |d: &dyn Desk| {
        let mut have = d.proofs();
        have.sort();
        let mut want: Vec<String> = PROOFS.iter().map(|p| p.to_string()).collect();
        want.sort();
        have == want
    };
    if epoch != d.epoch() || !proofs_ok(d) {
        return Err(Blocked::new("capability or generation changed"));
    }
    let w = d.read();
    if epoch != d.epoch() || !proofs_ok(d) || !valid_world(&world_value(&w)) {
        return Err(Blocked::new("unknown snapshot"));
    }
    Ok(w)
}

/// Verifica imagens completas antes/depois; nunca compensa outra geração.
pub fn transition(d: &mut dyn Desk, mode: Mode) -> Result<TransitionResult, Blocked> {
    let epoch = d.epoch();
    let initial = observe(d, epoch)?;
    let incoherent = SIDES.iter().any(|side| {
        Host::ALL.iter().any(|h| {
            initial[&format!("{side}.{}", h.as_str())]
                != Value::Bool(initial[&format!("{side}.input")] == input_code(side, *h))
        })
    });
    if incoherent {
        return Err(Blocked::new(
            "unknown request or initial input/layout disagreement",
        ));
    }
    let mut expected = initial.clone();
    let mut attempted: Vec<String> = Vec::new();
    let mut restored: Vec<String> = Vec::new();

    let forward = (|| -> Result<(), Abort> {
        for (k, value) in steps(&initial, mode) {
            if observe(d, epoch)? != expected {
                return Err(Abort::Fault);
            }
            attempted.push(k.clone());
            expected.insert(k.clone(), value.clone());
            d.write(&k, value)?;
            if observe(d, epoch)? != expected {
                return Err(Abort::Fault);
            }
        }
        if observe(d, epoch)? != desired(&initial, mode) {
            return Err(Abort::Fault);
        }
        Ok(())
    })();

    let status = match forward {
        Ok(()) => Status::SimulatedVerified,
        Err(Abort::Fault) => {
            let back = (|| -> Result<bool, Abort> {
                for k in attempted.iter().rev() {
                    let current = observe(d, epoch)?;
                    // Ack perdido pode significar aplicado OU inalterado; nada além disso.
                    let mut previous = expected.clone();
                    previous.insert(k.clone(), initial[k].clone());
                    if current != expected && current != previous {
                        return Err(Abort::Fault);
                    }
                    if current != previous {
                        d.write(k, initial[k].clone())?;
                        if observe(d, epoch)? != previous {
                            return Err(Abort::Fault);
                        }
                        restored.push(k.clone());
                    }
                    expected = previous;
                }
                Ok(observe(d, epoch)? == initial)
            })();
            if matches!(back, Ok(true)) {
                Status::RolledBack
            } else {
                Status::RecoveryRequired
            }
        }
    };
    Ok(TransitionResult {
        status,
        attempted,
        restored,
    })
}
