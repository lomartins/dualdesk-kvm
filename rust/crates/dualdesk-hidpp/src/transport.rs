//! Transporte de relatórios HID++ atrás de um trait. Este crate não traz
//! implementação real; uma casca de plataforma pode fornecer uma, com consentimento.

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
