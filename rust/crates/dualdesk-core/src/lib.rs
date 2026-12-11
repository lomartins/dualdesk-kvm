//! Núcleo do DualDesk KVM em Rust: modelo da mesa, perfis com falha fechada,
//! ledger com marcador pending, detector de borda e API de estado em JSON.
//! Nenhum módulo daqui escreve em hardware.
#![forbid(unsafe_code)]

pub mod channels;
pub mod drills;
pub mod edge;
pub mod events;
pub mod hypr;
pub mod ledger;
pub mod model;
pub mod observe;
pub mod wire;

/// Recusa fail-closed (equivalente a `Blocked` no Python).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocked(pub String);

impl Blocked {
    pub fn new(reason: impl Into<String>) -> Self {
        Blocked(reason.into())
    }
}

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Blocked {}
