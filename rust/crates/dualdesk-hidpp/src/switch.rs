//! Sessão de troca de host: getFeature(0x1814) -> fn0 -> fn1.
//!
//! fn1 não tem resposta. Sucesso aqui quer dizer "quadro enviado"
//! (`status = requested`), nunca chegada: `arrival` é sempre "unverified".
//! A queda do link (0x41 com link ausente) só prova saída deste receptor.

use crate::changehost::{
    get_feature, get_host_info, parse_feature_reply, parse_host_info, set_current_host, Channel,
    Link, FEATURE_CHANGE_HOST,
};
use crate::error::{classify, ReplyClass};
use crate::event::{parse_event, Event};
use crate::frame::Frame;
use crate::transport::{Transport, TransportError};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SwitchStatus {
    Requested,
    AlreadyOnTarget,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SwitchReceipt {
    pub status: SwitchStatus,
    pub arrival: &'static str,
    pub feature_index: u8,
    pub host_count: u8,
    pub previous: Channel,
    pub target: Channel,
    pub departure_observed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "error", rename_all = "kebab-case")]
pub enum SwitchError {
    Invalid { detail: String },
    Transport { detail: String },
    Timeout { stage: &'static str },
    Unreachable { code: u8, name: &'static str },
    DeviceError { code: u8, name: &'static str },
    Unsupported,
    OutOfRange { channel: u8, count: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchOptions {
    pub swid: u8,
    pub reply_timeout_ms: u32,
    pub departure_window_ms: u32,
    /// Quantos quadros não relacionados tolerar enquanto espera uma resposta.
    pub max_unrelated: usize,
}

impl Default for SwitchOptions {
    fn default() -> Self {
        SwitchOptions {
            swid: 0x0A,
            reply_timeout_ms: 500,
            departure_window_ms: 300,
            max_unrelated: 32,
        }
    }
}

fn invalid<E: std::fmt::Debug>(e: E) -> SwitchError {
    SwitchError::Invalid {
        detail: format!("{e:?}"),
    }
}

fn transport(e: TransportError) -> SwitchError {
    SwitchError::Transport {
        detail: format!("{e:?}"),
    }
}

/// Envia `request` e espera a resposta correspondente, ignorando eventos alheios.
fn call<T: Transport>(
    t: &mut T,
    request: &Frame,
    stage: &'static str,
    opts: &SwitchOptions,
) -> Result<Vec<u8>, SwitchError> {
    t.send(&request.encode().map_err(invalid)?)
        .map_err(transport)?;
    for _ in 0..=opts.max_unrelated {
        let Some(raw) = t.recv(opts.reply_timeout_ms).map_err(transport)? else {
            return Err(SwitchError::Timeout { stage });
        };
        let Ok(frame) = Frame::decode(&raw) else {
            continue;
        };
        match classify(request, &frame) {
            ReplyClass::Ok(params) => return Ok(params),
            ReplyClass::Unreachable(e) => {
                return Err(SwitchError::Unreachable {
                    code: e.code,
                    name: e.name(),
                })
            }
            ReplyClass::DeviceError(e) => {
                return Err(SwitchError::DeviceError {
                    code: e.code,
                    name: e.name(),
                })
            }
            ReplyClass::Unrelated => {}
        }
    }
    Err(SwitchError::Timeout { stage })
}

pub fn switch_host<T: Transport>(
    t: &mut T,
    link: Link,
    target: Channel,
    opts: &SwitchOptions,
) -> Result<SwitchReceipt, SwitchError> {
    let lookup = get_feature(link, opts.swid, FEATURE_CHANGE_HOST).map_err(invalid)?;
    let params = call(t, &lookup, "get-feature", opts)?;
    let feature = parse_feature_reply(&params).ok_or(SwitchError::Unsupported)?;
    let read = get_host_info(link, feature.index, opts.swid).map_err(invalid)?;
    let info = parse_host_info(&call(t, &read, "get-host-info", opts)?).map_err(invalid)?;
    if target.host_index() >= info.count {
        return Err(SwitchError::OutOfRange {
            channel: target.get(),
            count: info.count,
        });
    }
    let previous = Channel::from_host_index(info.current).map_err(invalid)?;
    let mut receipt = SwitchReceipt {
        status: SwitchStatus::AlreadyOnTarget,
        arrival: "unverified",
        feature_index: feature.index,
        host_count: info.count,
        previous,
        target,
        departure_observed: false,
    };
    if previous == target {
        return Ok(receipt);
    }
    let change = set_current_host(link, feature.index, opts.swid, target).map_err(invalid)?;
    t.send(&change.encode().map_err(invalid)?)
        .map_err(transport)?;
    receipt.status = SwitchStatus::Requested;
    let device = link.device().map_err(invalid)?;
    for _ in 0..=opts.max_unrelated {
        let Some(raw) = t.recv(opts.departure_window_ms).map_err(transport)? else {
            break;
        };
        let Ok(frame) = Frame::decode(&raw) else {
            continue;
        };
        if let Event::Connection {
            slot,
            link_established: false,
            ..
        } = parse_event(&frame, Some(feature.index))
        {
            if slot == device {
                receipt.departure_observed = true;
                break;
            }
        }
    }
    Ok(receipt)
}
