//! Tabelas de erro HID++ 1.0 (sub-id 0x8F) e 2.0 (sub-id 0xFF) e
//! classificação de uma resposta frente à requisição enviada.

use crate::frame::Frame;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Hidpp20Error {
    pub code: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Hidpp10Error {
    pub code: u8,
}

impl Hidpp20Error {
    pub fn from_code(code: u8) -> Self {
        Hidpp20Error { code }
    }
    pub fn name(&self) -> &'static str {
        match self.code {
            0x00 => "no-error",
            0x01 => "unknown",
            0x02 => "invalid-argument",
            0x03 => "out-of-range",
            0x04 => "hardware-error",
            0x05 => "logitech-internal",
            0x06 => "invalid-feature-index",
            0x07 => "invalid-function",
            0x08 => "busy",
            0x09 => "unsupported",
            _ => "unlisted",
        }
    }
}

impl Hidpp10Error {
    pub fn from_code(code: u8) -> Self {
        Hidpp10Error { code }
    }
    pub fn name(&self) -> &'static str {
        match self.code {
            0x01 => "invalid-sub-id",
            0x02 => "invalid-address",
            0x03 => "invalid-value",
            0x04 => "connection-request-failed",
            0x05 => "too-many-devices",
            0x06 => "already-exists",
            0x07 => "busy",
            0x08 => "unknown-device",
            0x09 => "resource-error",
            0x0A => "request-unavailable",
            0x0B => "invalid-parameter-value",
            0x0C => "wrong-pin-code",
            _ => "unlisted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplyClass {
    Ok(Vec<u8>),
    Unreachable(Hidpp10Error),
    DeviceError(Hidpp20Error),
    Unrelated,
}

pub const SUB_ID_ERROR_10: u8 = 0x8F;
pub const SUB_ID_ERROR_20: u8 = 0xFF;

/// Classifica `reply` em relação a `request`. Qualquer quadro que não seja a
/// resposta (mesmo dispositivo, mesmo índice e mesmo `function|swid`) é `Unrelated`.
pub fn classify(request: &Frame, reply: &Frame) -> ReplyClass {
    if reply.device != request.device {
        return ReplyClass::Unrelated;
    }
    let p = &reply.params;
    match reply.sub_id {
        SUB_ID_ERROR_10
            if reply.address == request.sub_id && p.first() == Some(&request.address) =>
        {
            ReplyClass::Unreachable(Hidpp10Error::from_code(p.get(1).copied().unwrap_or(0)))
        }
        SUB_ID_ERROR_20
            if reply.address == request.sub_id && p.first() == Some(&request.address) =>
        {
            ReplyClass::DeviceError(Hidpp20Error::from_code(p.get(1).copied().unwrap_or(0)))
        }
        sub if sub == request.sub_id && reply.address == request.address => {
            ReplyClass::Ok(p.clone())
        }
        _ => ReplyClass::Unrelated,
    }
}
