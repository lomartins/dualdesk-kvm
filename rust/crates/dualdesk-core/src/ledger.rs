//! A single coordinator owning the directory, with a pending marker (write-ahead)
//! and atomic snapshots (ported from the former Python `ledger`).

use crate::model::{
    desired, transition, valid_world, world_value, Desk, Host, Mode, Simulator, Status, World,
};
use crate::Blocked;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::fs::File;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const LEDGER_FILE: &str = "preview.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LedgerData {
    pub version: u64,
    pub rev: u64,
    pub status: String,
    pub mode: Option<String>,
    pub world: Value,
    pub window: Value,
    pub seen: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<Value>,
}

pub struct Ledger {
    pub path: PathBuf,
    pub data: LedgerData,
    _lock: File,
}

pub type Model = dyn Fn(World) -> Box<dyn Desk>;

const STATUSES: [&str; 5] = [
    "empty",
    "pending",
    "recovery-required",
    "rolled-back",
    "simulated-verified",
];

fn blocked(msg: &str) -> impl Fn(std::io::Error) -> Blocked + '_ {
    move |_| Blocked::new(msg)
}

fn world_of(v: &Value) -> World {
    v.as_object()
        .map(|m| m.clone().into_iter().collect())
        .unwrap_or_default()
}

fn coherent(s: &LedgerData) -> bool {
    if s.version != 1 || !valid_world(&s.world) || !STATUSES.contains(&s.status.as_str()) {
        return false;
    }
    if s.status == "simulated-verified" {
        let Some(mode) = s.mode.as_deref().and_then(|m| Mode::parse(m).ok()) else {
            return false;
        };
        let world = world_of(&s.world);
        return desired(&world, mode) == world;
    }
    true
}

impl Ledger {
    pub fn open(path: &Path) -> Result<Ledger, Blocked> {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
            .map_err(blocked("cannot create state directory"))?;
        let meta = std::fs::symlink_metadata(path).map_err(blocked("state directory"))?;
        if !meta.is_dir()
            || meta.uid() != rustix::process::getuid().as_raw()
            || meta.mode() & 0o077 != 0
        {
            return Err(Blocked::new("use an owner-only (0700) state directory"));
        }
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(path.join("lock"))
            .map_err(blocked("cannot open lock"))?;
        if lock.try_lock().is_err() {
            return Err(Blocked::new("coordinator busy"));
        }
        let data = match std::fs::read(path.join(LEDGER_FILE)) {
            Ok(raw) => serde_json::from_slice::<LedgerData>(&raw)
                .ok()
                .filter(coherent)
                .ok_or_else(|| Blocked::new("invalid preview ledger"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => LedgerData {
                version: 1,
                rev: 0,
                status: "empty".into(),
                mode: None,
                world: world_value(&Simulator::new().read()),
                window: Value::Null,
                seen: Map::new(),
                last: None,
            },
            Err(_) => return Err(Blocked::new("invalid preview ledger")),
        };
        Ok(Ledger {
            path: path.to_path_buf(),
            data,
            _lock: lock,
        })
    }

    pub fn save(&self) -> Result<(), Blocked> {
        let fail = blocked("cannot persist preview ledger");
        let mut tmp = tempfile::NamedTempFile::new_in(&self.path).map_err(&fail)?;
        serde_json::to_writer(&mut tmp, &self.data)
            .map_err(|_| Blocked::new("cannot encode ledger"))?;
        tmp.as_file().sync_all().map_err(&fail)?;
        tmp.persist(self.path.join(LEDGER_FILE))
            .map_err(|e| fail(e.error))?;
        File::open(&self.path)
            .and_then(|d| d.sync_all())
            .map_err(&fail)?;
        Ok(())
    }

    pub fn status(&self) -> Value {
        let s = &self.data;
        let verified = s.status == "simulated-verified";
        let desk = match s.mode.as_deref().and_then(|m| Mode::parse(m).ok()) {
            Some(mode) if verified => {
                let (l, r) = mode.hosts();
                json!({
                    "left": l.as_str(),
                    "right": r.as_str(),
                    "keyboard": s.world["keyboard"],
                    "mouse": s.world["mouse"],
                })
            }
            _ => Value::Null,
        };
        let status = if s.status == "pending" {
            "recovery-required"
        } else {
            s.status.as_str()
        };
        json!({
            "desk": desk,
            "source": "synthetic",
            "hardware_confirmed": false,
            "status": status,
            "mode": if verified { json!(s.mode) } else { Value::Null },
            "revision": s.rev,
            "last": s.last.clone().unwrap_or(Value::Null),
        })
    }

    pub fn begin(&mut self) -> Result<(), Blocked> {
        let st = self.status();
        if st["status"] == "recovery-required" || st["status"] == "rolled-back" {
            return Err(Blocked::new(
                "automation fenced; archive preview ledger and use a new directory",
            ));
        }
        self.data.status = "pending".into();
        self.data.mode = None;
        self.data.rev += 1;
        self.data.window = Value::Null;
        self.save()
    }

    pub fn simulate(&mut self, mode: Mode) -> Result<Value, Blocked> {
        self.simulate_with(mode, None, &|w| Box::new(Simulator::with_world(w)))
    }

    /// `arrived`: keyboard already physically observed in the modeled event.
    pub fn simulate_with(
        &mut self,
        mode: Mode,
        arrived: Option<Host>,
        model: &Model,
    ) -> Result<Value, Blocked> {
        self.begin()?;
        let mut world = world_of(&self.data.world);
        if let Some(h) = arrived {
            world.insert("keyboard".into(), Value::from(h.as_str()));
        }
        let mut d = model(world);
        let result = transition(d.as_mut(), mode)?;
        let verified = result.status == Status::SimulatedVerified;
        self.data.last = Some(serde_json::to_value(&result).unwrap_or(Value::Null));
        self.data.status = serde_json::to_value(result.status)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| "recovery-required".into());
        self.data.world = world_value(&d.read());
        self.data.mode = verified.then(|| mode.as_str().to_string());
        self.save()?;
        Ok(self.status())
    }
}
