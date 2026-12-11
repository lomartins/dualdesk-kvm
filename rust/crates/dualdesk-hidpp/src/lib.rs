//! Pure HID++ codec for Easy-Switch (feature 0x1814 ChangeHost).
//!
//! No device access: the transport is a trait and the only implementor
//! in this crate is an in-memory fake. Nothing here opens hidraw, a Bolt receiver or the network.
#![forbid(unsafe_code)]

pub mod changehost;
pub mod error;
pub mod event;
pub mod fake;
pub mod frame;
pub mod switch;
pub mod transport;
