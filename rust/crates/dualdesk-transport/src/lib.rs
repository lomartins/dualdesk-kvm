//! Real HID transport for `dualdesk-hidpp`, plus the read-only CoreGraphics display inventory.
//!
//! The only crate in the workspace that knows device nodes. Rules:
//! - discovery only reads sysfs (uevent, report_descriptor); it never opens the node;
//! - opening requires an explicit path, present in discovery, Logitech and with a
//!   HID++ interface; the handle is non-blocking and exclusive across instances;
//! - every read has a deadline; writes never block.
//!
//! macOS (IOHIDManager) lives in `macos`, compiled on macOS only.

pub mod backend;
pub mod discovery;
pub mod error;
#[cfg(target_os = "linux")]
pub mod hidraw;
#[cfg(any(target_os = "macos", dualdesk_macos_check))]
pub mod macos;
pub mod quartz;
pub mod transport;
