//! Read-only Hyprland IPC: only `j/cursorpos` and `j/monitors`, a new connection
//! per query, timeout and size limit (ported from the former Python `hypr`).
//! The CLI of this workspace does not call this module against a real compositor.

use crate::Blocked;
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const READ_ONLY: [&str; 2] = ["cursorpos", "monitors"];
pub const LIMIT: usize = 65536;

pub fn socket_path(env: &HashMap<String, String>, uid: Option<u32>) -> Result<PathBuf, Blocked> {
    let run = env
        .get("XDG_RUNTIME_DIR")
        .filter(|r| Path::new(r).is_absolute())
        .ok_or_else(|| Blocked::new("XDG_RUNTIME_DIR must be absolute"))?;
    let sig = env
        .get("HYPRLAND_INSTANCE_SIGNATURE")
        .filter(|s| {
            (1..=128).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .ok_or_else(|| Blocked::new("HYPRLAND_INSTANCE_SIGNATURE missing or invalid"))?;
    let path = Path::new(run).join("hypr").join(sig).join(".socket.sock");
    let meta =
        std::fs::symlink_metadata(&path).map_err(|_| Blocked::new("Hyprland socket not found"))?;
    let me = uid.unwrap_or_else(|| rustix::process::getuid().as_raw());
    if !meta.file_type().is_socket() || meta.uid() != me {
        return Err(Blocked::new(
            "Hyprland socket is not a socket owned by this user",
        ));
    }
    Ok(path)
}

struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Strict;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("JSON value")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Strict, E> {
        Ok(Strict(Value::Bool(v)))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Strict, E> {
        Ok(Strict(Value::from(v)))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Strict, E> {
        Ok(Strict(Value::from(v)))
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Strict, E> {
        serde_json::Number::from_f64(v)
            .map(|n| Strict(Value::Number(n)))
            .ok_or_else(|| E::custom("non-finite JSON number"))
    }
    fn visit_str<E>(self, v: &str) -> Result<Strict, E> {
        Ok(Strict(Value::from(v)))
    }
    fn visit_string<E>(self, v: String) -> Result<Strict, E> {
        Ok(Strict(Value::String(v)))
    }
    fn visit_unit<E>(self) -> Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
        let mut out = Vec::new();
        while let Some(Strict(v)) = seq.next_element()? {
            out.push(v);
        }
        Ok(Strict(Value::Array(out)))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
        let mut out = serde_json::Map::new();
        while let Some(k) = map.next_key::<String>()? {
            let Strict(v) = map.next_value()?;
            if out.insert(k, v).is_some() {
                return Err(de::Error::custom("duplicate JSON key"));
            }
        }
        Ok(Strict(Value::Object(out)))
    }
}

/// Strict JSON: duplicate key, NaN/Infinity and invalid JSON = Blocked.
pub fn strict_json(raw: &[u8]) -> Result<Value, Blocked> {
    serde_json::from_slice::<Strict>(raw)
        .map(|s| s.0)
        .map_err(|_| Blocked::new("invalid compositor reply"))
}

pub struct Hypr {
    pub path: PathBuf,
    pub timeout: Duration,
}

impl Hypr {
    pub fn new(path: &Path) -> Self {
        Self::with_timeout(path, Duration::from_millis(500))
    }

    pub fn with_timeout(path: &Path, timeout: Duration) -> Self {
        Hypr {
            path: path.to_path_buf(),
            timeout,
        }
    }

    pub fn query(&self, cmd: &str) -> Result<Value, Blocked> {
        if !READ_ONLY.contains(&cmd) {
            return Err(Blocked::new(
                "only read-only compositor queries are allowed",
            ));
        }
        let io = |_| Blocked::new("compositor IPC unavailable or timed out");
        let mut s = UnixStream::connect(&self.path).map_err(io)?;
        s.set_read_timeout(Some(self.timeout)).map_err(io)?;
        s.set_write_timeout(Some(self.timeout)).map_err(io)?;
        s.write_all(format!("j/{cmd}").as_bytes()).map_err(io)?;
        let mut body = Vec::new();
        let mut part = [0u8; 8192];
        loop {
            let n = s.read(&mut part).map_err(io)?;
            if n == 0 {
                break;
            }
            if body.len() + n > LIMIT {
                return Err(Blocked::new("compositor reply too large"));
            }
            body.extend_from_slice(&part[..n]);
        }
        strict_json(&body)
    }

    pub fn cursor(&self) -> Result<(i64, i64), Blocked> {
        let v = self.query("cursorpos")?;
        let bad = || Blocked::new("unexpected cursorpos reply");
        let obj = v.as_object().filter(|o| o.len() == 2).ok_or_else(bad)?;
        let coord = |k: &str| match obj.get(k) {
            Some(Value::Number(n)) => n
                .as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.floor() as i64)
                .ok_or_else(bad),
            _ => Err(bad()),
        };
        Ok((coord("x")?, coord("y")?))
    }

    pub fn monitors(&self) -> Result<Value, Blocked> {
        let v = self.query("monitors")?;
        if !v.is_array() {
            return Err(Blocked::new("unexpected monitors reply"));
        }
        Ok(v)
    }
}
