//! Quadros HID++ curto (0x10, 7 bytes) e longo (0x11, 20 bytes). Puro, sem I/O.

use serde::Serialize;

pub const REPORT_SHORT: u8 = 0x10;
pub const REPORT_LONG: u8 = 0x11;
pub const SHORT_LEN: usize = 7;
pub const LONG_LEN: usize = 20;
pub const SHORT_PARAMS: usize = 3;
pub const LONG_PARAMS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReportKind {
    Short,
    Long,
}

/// Um quadro decodificado. `sub_id` é o byte 2 (índice de feature em HID++ 2.0,
/// ou 0x80/0x81/0x8F/0x41 em HID++ 1.0); `address` é o byte 3
/// (`function << 4 | swid` em 2.0, registrador em 1.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Frame {
    pub kind: ReportKind,
    pub device: u8,
    pub sub_id: u8,
    pub address: u8,
    pub params: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    Empty,
    UnknownReportId(u8),
    BadLength {
        kind: ReportKind,
        expected: usize,
        got: usize,
    },
    TooManyParams {
        kind: ReportKind,
        max: usize,
        got: usize,
    },
    BadFunction(u8),
    BadSwid(u8),
}

impl ReportKind {
    pub fn report_id(self) -> u8 {
        match self {
            ReportKind::Short => REPORT_SHORT,
            ReportKind::Long => REPORT_LONG,
        }
    }

    pub fn frame_len(self) -> usize {
        match self {
            ReportKind::Short => SHORT_LEN,
            ReportKind::Long => LONG_LEN,
        }
    }

    pub fn max_params(self) -> usize {
        self.frame_len() - 4
    }
}

impl Frame {
    pub fn function(&self) -> u8 {
        self.address >> 4
    }

    pub fn swid(&self) -> u8 {
        self.address & 0x0F
    }

    pub fn encode(&self) -> Result<Vec<u8>, CodecError> {
        let max = self.kind.max_params();
        if self.params.len() > max {
            return Err(CodecError::TooManyParams {
                kind: self.kind,
                max,
                got: self.params.len(),
            });
        }
        let mut raw = Vec::with_capacity(self.kind.frame_len());
        raw.extend_from_slice(&[
            self.kind.report_id(),
            self.device,
            self.sub_id,
            self.address,
        ]);
        raw.extend_from_slice(&self.params);
        raw.resize(self.kind.frame_len(), 0);
        Ok(raw)
    }

    pub fn decode(raw: &[u8]) -> Result<Frame, CodecError> {
        let kind = match raw.first() {
            None => return Err(CodecError::Empty),
            Some(&REPORT_SHORT) => ReportKind::Short,
            Some(&REPORT_LONG) => ReportKind::Long,
            Some(&other) => return Err(CodecError::UnknownReportId(other)),
        };
        if raw.len() != kind.frame_len() {
            return Err(CodecError::BadLength {
                kind,
                expected: kind.frame_len(),
                got: raw.len(),
            });
        }
        Ok(Frame {
            kind,
            device: raw[1],
            sub_id: raw[2],
            address: raw[3],
            params: raw[4..].to_vec(),
        })
    }

    /// Requisição HID++ 2.0: `function` 0..=15, `swid` 1..=15 (0 é reservado a eventos).
    pub fn request(
        kind: ReportKind,
        device: u8,
        feature_index: u8,
        function: u8,
        swid: u8,
        params: &[u8],
    ) -> Result<Frame, CodecError> {
        if function > 0x0F {
            return Err(CodecError::BadFunction(function));
        }
        if swid == 0 || swid > 0x0F {
            return Err(CodecError::BadSwid(swid));
        }
        let frame = Frame {
            kind,
            device,
            sub_id: feature_index,
            address: (function << 4) | swid,
            params: params.to_vec(),
        };
        frame.encode()?;
        Ok(frame)
    }
}
