//! Codec HID++ puro para Easy-Switch (feature 0x1814 ChangeHost).
//!
//! Sem acesso a dispositivo: o transporte é um trait e o único implementador
//! deste crate é um fake em memória. Nada aqui abre hidraw, receptor Bolt ou rede.
#![forbid(unsafe_code)]

pub mod changehost;
pub mod error;
pub mod event;
pub mod fake;
pub mod frame;
pub mod switch;
pub mod transport;
