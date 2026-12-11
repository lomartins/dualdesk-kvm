//! Transporte HID real para `dualdesk-hidpp`.
//!
//! Único crate do workspace que conhece nós de dispositivo. Regras:
//! - descoberta só lê sysfs (uevent, report_descriptor); nunca abre o nó;
//! - abrir exige caminho explícito, presente na descoberta, Logitech e com
//!   interface HID++; o handle é não bloqueante e exclusivo entre instâncias;
//! - toda leitura tem prazo; escrita nunca bloqueia.
//!
//! macOS (IOHIDManager) fica em `macos`, compilado só em macOS.

pub mod backend;
pub mod discovery;
pub mod error;
#[cfg(target_os = "linux")]
pub mod hidraw;
#[cfg(any(target_os = "macos", dualdesk_macos_check))]
pub mod macos;
pub mod quartz;
pub mod transport;
