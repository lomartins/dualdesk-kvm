//! Abstração de plataforma: listar (somente leitura) e abrir um caminho aprovado.

use crate::discovery::{DiscoveryError, HidNode, LOGITECH_VID};
use crate::error::{IoFault, OpenError};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// Um relatório HID por chamada, com prazo. Nunca bloqueia além do prazo.
pub trait RawReport {
    fn write_report(&mut self, report: &[u8]) -> Result<(), IoFault>;
    /// `Ok(None)` = nada chegou dentro de `timeout`.
    fn read_report(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, IoFault>;
}

pub trait DeviceBackend {
    type Handle: RawReport;
    /// Somente leitura: não abre nenhum dispositivo.
    fn list(&self) -> Result<Vec<HidNode>, DiscoveryError>;
    fn open(&self, approved: &Approved) -> Result<Self::Handle, OpenError>;
}

/// Caminho escolhido explicitamente pelo operador. Não há caminho padrão.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approved(PathBuf);

impl Approved {
    /// Aceita só caminho absoluto, sem `..`.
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

/// Política comum: o caminho precisa estar na descoberta, ser Logitech e HID++.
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
