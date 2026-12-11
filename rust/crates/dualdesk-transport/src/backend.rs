//! Platform abstraction: list (read-only) and open an approved path.

use crate::discovery::{DiscoveryError, HidNode, LOGITECH_VID};
use crate::error::{IoFault, OpenError};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// One HID report per call, with a deadline. Never blocks past the deadline.
pub trait RawReport {
    fn write_report(&mut self, report: &[u8]) -> Result<(), IoFault>;
    /// `Ok(None)` = nada chegou dentro de `timeout`.
    fn read_report(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, IoFault>;
}

pub trait DeviceBackend {
    type Handle: RawReport;
    /// Read-only: opens no device.
    fn list(&self) -> Result<Vec<HidNode>, DiscoveryError>;
    fn open(&self, approved: &Approved) -> Result<Self::Handle, OpenError>;
}

/// Path explicitly chosen by the operator. There is no default path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approved(PathBuf);

impl Approved {
    /// Accepts only an absolute path, without `..`.
    pub fn explicit(path: impl Into<PathBuf>) -> Result<Approved, OpenError> {
        let path = path.into();
        let refuse = |reason: &str| OpenError::NotApproved {
            reason: format!("{reason}: {}", path.display()),
        };
        if !path.is_absolute() {
            return Err(refuse("approved path must be absolute"));
        }
        if path
            .components()
            .any(|c| !matches!(c, Component::RootDir | Component::Normal(_)))
        {
            return Err(refuse("approved path must be normalized"));
        }
        Ok(Approved(path))
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

/// Common policy: the path must be in discovery, be Logitech and HID++.
pub fn authorize<'a>(nodes: &'a [HidNode], approved: &Approved) -> Result<&'a HidNode, OpenError> {
    let refuse = |reason: &str| OpenError::NotApproved {
        reason: format!("{reason}: {}", approved.path().display()),
    };
    let node = nodes
        .iter()
        .find(|n| n.path == approved.path())
        .ok_or_else(|| refuse("not a discovered Logitech node"))?;
    if node.id.vendor != LOGITECH_VID {
        return Err(refuse("not a Logitech node"));
    }
    if !node.hidpp {
        return Err(refuse("node has no HID++ interface"));
    }
    Ok(node)
}
