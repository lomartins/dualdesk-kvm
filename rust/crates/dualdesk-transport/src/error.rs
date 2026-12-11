//! Erros de abertura e de E/S, e o mapeamento errno -> categoria.

use dualdesk_hidpp::transport::TransportError;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "error", rename_all = "kebab-case")]
pub enum OpenError {
    /// Path outside policy (not explicit, not in discovery, no HID++...).
    NotApproved {
        reason: String,
    },
    PermissionDenied,
    /// Outro processo segura o handle exclusivo.
    Busy,
    NotFound,
    NotCharDevice,
    Disconnected,
    Io {
        detail: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "fault", rename_all = "kebab-case")]
pub enum IoFault {
    Disconnected,
    /// The kernel would refuse without blocking (full queue); nothing was written.
    WouldBlock,
    ShortWrite {
        wrote: usize,
        len: usize,
    },
    Refused {
        reason: String,
    },
    Io {
        detail: String,
    },
}

/// errno de `open`/`flock` -> [`OpenError`].
pub fn open_errno(code: i32) -> OpenError {
    use rustix::io::Errno;
    match Errno::from_raw_os_error(code) {
        Errno::ACCESS | Errno::PERM => OpenError::PermissionDenied,
        // EBUSY from open; EWOULDBLOCK from the non-blocking flock
        Errno::BUSY | Errno::WOULDBLOCK => OpenError::Busy,
        Errno::NOENT => OpenError::NotFound,
        Errno::NODEV | Errno::NXIO => OpenError::Disconnected,
        e => OpenError::Io {
            detail: format!("{e}"),
        },
    }
}

/// errno de `read`/`write`/`poll` -> [`IoFault`].
pub fn io_errno(code: i32) -> IoFault {
    use rustix::io::Errno;
    match Errno::from_raw_os_error(code) {
        Errno::IO
        | Errno::NODEV
        | Errno::NXIO
        | Errno::PIPE
        | Errno::CONNRESET
        | Errno::SHUTDOWN => IoFault::Disconnected,
        Errno::AGAIN => IoFault::WouldBlock,
        e => IoFault::Io {
            detail: format!("{e}"),
        },
    }
}

impl From<IoFault> for TransportError {
    fn from(f: IoFault) -> Self {
        match f {
            IoFault::Disconnected => TransportError::Closed,
            other => TransportError::Io(format!("{other:?}")),
        }
    }
}

// IOReturn (IOKit/IOReturn.h), valores fixos da ABI.
pub const IO_NO_DEVICE: u32 = 0xE000_02C0;
pub const IO_NOT_PRIVILEGED: u32 = 0xE000_02C1;
pub const IO_EXCLUSIVE_ACCESS: u32 = 0xE000_02C5;
pub const IO_NOT_OPEN: u32 = 0xE000_02CD;
pub const IO_BUSY: u32 = 0xE000_02D5;
pub const IO_NOT_ATTACHED: u32 = 0xE000_02D9;
pub const IO_NOT_PERMITTED: u32 = 0xE000_02E2;

/// IOReturn de `IOHIDDeviceOpen` (macOS) -> [`OpenError`].
pub fn open_ioreturn(code: i32) -> OpenError {
    match code as u32 {
        IO_EXCLUSIVE_ACCESS | IO_BUSY => OpenError::Busy,
        IO_NOT_PERMITTED | IO_NOT_PRIVILEGED => OpenError::PermissionDenied,
        IO_NO_DEVICE | IO_NOT_ATTACHED => OpenError::Disconnected,
        other => OpenError::Io {
            detail: format!("IOReturn {other:#010x}"),
        },
    }
}

/// IOReturn of `IOHIDDeviceSetReport` / removal (macOS) -> [`IoFault`].
pub fn io_ioreturn(code: i32) -> IoFault {
    match code as u32 {
        IO_NOT_ATTACHED | IO_NO_DEVICE | IO_NOT_OPEN => IoFault::Disconnected,
        IO_BUSY => IoFault::WouldBlock,
        other => IoFault::Io {
            detail: format!("IOReturn {other:#010x}"),
        },
    }
}
