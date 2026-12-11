//! Adaptador `RawReport` -> `dualdesk_hidpp::transport::Transport`.

use crate::backend::RawReport;
use dualdesk_hidpp::frame::Frame;
use dualdesk_hidpp::transport::{Transport, TransportError};
use serde::Serialize;
use std::time::{Duration, Instant};

/// Teto de espera por chamada de `recv`, mesmo que o chamador peça mais.
pub const MAX_WAIT_MS: u32 = 2000;
/// Relatórios não HID++ tolerados por chamada antes de desistir.
pub const MAX_DROPPED_PER_RECV: usize = 64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Stats {
    pub sent: usize,
    pub received: usize,
    /// Relatórios não HID++ (ex.: DJ 0x20/0x21) descartados.
    pub dropped_non_hidpp: usize,
    /// Respostas ao mesmo dispositivo/feature/função com outro sw_id:
    /// sinal de outro cliente HID++ (Solaar) ativo no mesmo nó.
    pub foreign_replies: usize,
}

pub struct ReportTransport<H: RawReport> {
    handle: H,
    last: Option<(u8, u8, u8)>,
    stats: Stats,
}

impl<H: RawReport> ReportTransport<H> {
    pub fn new(handle: H) -> Self {
        ReportTransport {
            handle,
            last: None,
            stats: Stats::default(),
        }
    }
    pub fn stats(&self) -> Stats {
        self.stats
    }
    pub fn into_inner(self) -> H {
        self.handle
    }

    /// Mesma feature e função da última requisição, mas outro sw_id não nulo.
    fn is_foreign(&self, f: &Frame) -> bool {
        let Some((device, sub_id, address)) = self.last else {
            return false;
        };
        let swid = f.address & 0x0F;
        f.device == device
            && f.sub_id == sub_id
            && f.address >> 4 == address >> 4
            && swid != 0
            && swid != address & 0x0F
    }
}

impl<H: RawReport> Transport for ReportTransport<H> {
    /// Só quadros HID++ curtos/longos bem formados chegam ao handle.
    fn send(&mut self, report: &[u8]) -> Result<(), TransportError> {
        let frame = Frame::decode(report).map_err(|e| {
            TransportError::Io(format!("refused: not an HID++ short/long report ({e:?})"))
        })?;
        self.handle.write_report(report)?;
        self.last = Some((frame.device, frame.sub_id, frame.address));
        self.stats.sent += 1;
        Ok(())
    }

    /// Espera no máximo `min(timeout_ms, MAX_WAIT_MS)`; descarta relatórios
    /// não HID++ (no máximo `MAX_DROPPED_PER_RECV` por chamada).
    fn recv(&mut self, timeout_ms: u32) -> Result<Option<Vec<u8>>, TransportError> {
        let wait = Duration::from_millis(u64::from(timeout_ms.min(MAX_WAIT_MS)));
        let deadline = Instant::now() + wait;
        for _ in 0..=MAX_DROPPED_PER_RECV {
            let left = deadline.saturating_duration_since(Instant::now());
            let Some(raw) = self.handle.read_report(left)? else {
                return Ok(None);
            };
            let Ok(frame) = Frame::decode(&raw) else {
                self.stats.dropped_non_hidpp += 1;
                continue;
            };
            self.stats.received += 1;
            if self.is_foreign(&frame) {
                self.stats.foreign_replies += 1;
            }
            return Ok(Some(raw));
        }
        Ok(None)
    }
}
