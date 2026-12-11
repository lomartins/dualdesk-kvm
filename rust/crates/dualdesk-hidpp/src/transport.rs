//! HID++ report transport behind a trait. This crate ships no real
//! implementation; a platform shell may supply one, with consent.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    Closed,
    Io(String),
}

pub trait Transport {
    fn send(&mut self, report: &[u8]) -> Result<(), TransportError>;
    /// `Ok(None)` = nada chegou dentro de `timeout_ms`.
    fn recv(&mut self, timeout_ms: u32) -> Result<Option<Vec<u8>>, TransportError>;
}
