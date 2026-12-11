//! Parser de eventos (quadros não solicitados). Não interpreta o que não conhece.

use crate::frame::Frame;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    /// `10 slot 41 proto flags wpid_lo wpid_hi`; `flags & 0x40` = link não estabelecido.
    Connection {
        slot: u8,
        protocol: u8,
        link_established: bool,
        wpid: u16,
    },
    /// Evento 0 da feature 0x1814 (firmware novo anuncia troca de host). Parâmetros
    /// brutos: o formato não foi verificado em hardware.
    ChangeHost {
        slot: u8,
        raw: Vec<u8>,
    },
    Other {
        device: u8,
        sub_id: u8,
        address: u8,
    },
}

pub const SUB_ID_CONNECTION: u8 = 0x41;

pub fn parse_event(frame: &Frame, change_host_index: Option<u8>) -> Event {
    let p = &frame.params;
    if frame.sub_id == SUB_ID_CONNECTION && p.len() >= 3 {
        return Event::Connection {
            slot: frame.device,
            protocol: frame.address,
            link_established: p[0] & 0x40 == 0,
            wpid: u16::from(p[2]) << 8 | u16::from(p[1]),
        };
    }
    if change_host_index.is_some_and(|i| i != 0 && i == frame.sub_id) && frame.address == 0 {
        return Event::ChangeHost {
            slot: frame.device,
            raw: p.clone(),
        };
    }
    Event::Other {
        device: frame.device,
        sub_id: frame.sub_id,
        address: frame.address,
    }
}
