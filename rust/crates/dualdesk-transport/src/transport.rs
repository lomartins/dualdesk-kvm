//! Adaptador `RawReport` -> `dualdesk_hidpp::transport::Transport`.

use crate::backend::RawReport;
use dualdesk_hidpp::frame::Frame;
use dualdesk_hidpp::transport::{Transport, TransportError};
use serde::Serialize;
use std::time::{Duration, Instant};

/// Ceiling on the wait per `recv` call, even if the caller asks for more.
pub const MAX_WAIT_MS: u32 = 2000;
/// Non-HID++ reports tolerated per call before giving up.
pub const MAX_DROPPED_PER_RECV: usize = 64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Stats {
    pub sent: usize,
    pub received: usize,
    /// Non-HID++ reports (e.g. DJ 0x20/0x21) discarded.
    pub dropped_non_hidpp: usize,
    /// Replies to the same device/feature/function with another sw_id:
    /// sign of another HID++ client (Solaar) active on the same node.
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

    /// Same feature and function as the last request, but another non-zero sw_id.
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
    /// Only well-formed short/long HID++ frames reach the handle.
    fn send(&mut self, report: &[u8]) -> Result<(), TransportError> {
        let frame = Frame::decode(report).map_err(|e| {
            TransportError::Io(format!("refused: not an HID++ short/long report ({e:?})"))
        })?;
        self.handle.write_report(report)?;
        self.last = Some((frame.device, frame.sub_id, frame.address));
        self.stats.sent += 1;
        Ok(())
    }

    /// Waits at most `min(timeout_ms, MAX_WAIT_MS)`; discards non-HID++ reports
    /// (at most `MAX_DROPPED_PER_RECV` per call).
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
