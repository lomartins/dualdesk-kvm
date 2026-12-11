//! Linux `/dev/hidraw*` (and any unix fd: the tests use socketpair/pty).

use crate::backend::{authorize, Approved, DeviceBackend, RawReport};
use crate::discovery::{self, DiscoveryError, HidNode};
use crate::error::{io_errno, open_errno, IoFault, OpenError};
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use rustix::fs::{
    fcntl_getfl, fcntl_setfl, flock, fstat, open, FileType, FlockOperation, Mode, OFlags,
};
use rustix::io::Errno;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Largest report read (long HID++ = 20; headroom for DJ 0x21 = 32).
pub const READ_BUF: usize = 64;

pub struct FdReport {
    fd: OwnedFd,
}

impl FdReport {
    /// Adopts an already open fd and puts it in non-blocking mode.
    pub fn from_fd(fd: OwnedFd) -> Result<FdReport, IoFault> {
        let flags = fcntl_getfl(&fd).map_err(|e| io_errno(e.raw_os_error()))?;
        fcntl_setfl(&fd, flags | OFlags::NONBLOCK).map_err(|e| io_errno(e.raw_os_error()))?;
        Ok(FdReport { fd })
    }
}

impl RawReport for FdReport {
    /// A single non-blocking attempt (EINTR retries); full queue = `WouldBlock`.
    fn write_report(&mut self, report: &[u8]) -> Result<(), IoFault> {
        if report.is_empty() {
            return Err(IoFault::Refused {
                reason: "empty report".into(),
            });
        }
        loop {
            match rustix::io::write(&self.fd, report) {
                Ok(n) if n == report.len() => return Ok(()),
                Ok(n) => {
                    return Err(IoFault::ShortWrite {
                        wrote: n,
                        len: report.len(),
                    })
                }
                Err(Errno::INTR) => continue,
                Err(e) => return Err(io_errno(e.raw_os_error())),
            }
        }
    }

    /// `poll` with a deadline and a non-blocking read; EOF/EIO/ENODEV = disconnection.
    fn read_report(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, IoFault> {
        let deadline = Instant::now() + timeout;
        let mut buf = [0u8; READ_BUF];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let ts = Timespec {
                tv_sec: i64::try_from(left.as_secs()).unwrap_or(i64::MAX),
                tv_nsec: i64::from(left.subsec_nanos()),
            };
            let mut fds = [PollFd::new(&self.fd, PollFlags::IN)];
            match poll(&mut fds, Some(&ts)) {
                Ok(0) => return Ok(None),
                Ok(_) => {}
                Err(Errno::INTR) => continue,
                Err(e) => return Err(io_errno(e.raw_os_error())),
            }
            match rustix::io::read(&self.fd, &mut buf) {
                Ok(0) => return Err(IoFault::Disconnected),
                Ok(n) => return Ok(Some(buf[..n].to_vec())),
                Err(Errno::INTR) | Err(Errno::AGAIN) if Instant::now() < deadline => continue,
                Err(Errno::AGAIN) => return Ok(None),
                Err(e) => return Err(io_errno(e.raw_os_error())),
            }
        }
    }
}

pub struct HidrawBackend {
    pub sysfs_root: PathBuf,
    pub dev_root: PathBuf,
    pub require_char_device: bool,
}

impl HidrawBackend {
    pub fn system() -> HidrawBackend {
        HidrawBackend::rooted(discovery::SYSFS_ROOT, discovery::DEV_ROOT)
    }
    pub fn rooted(sysfs_root: impl Into<PathBuf>, dev_root: impl Into<PathBuf>) -> HidrawBackend {
        HidrawBackend {
            sysfs_root: sysfs_root.into(),
            dev_root: dev_root.into(),
            require_char_device: true,
        }
    }
}

impl DeviceBackend for HidrawBackend {
    type Handle = FdReport;

    fn list(&self) -> Result<Vec<HidNode>, DiscoveryError> {
        discovery::list(&self.sysfs_root, &self.dev_root)
    }

    /// Authorizes BEFORE any syscall on the node; then opens non-blocking,
    /// checks it is a char device and takes an exclusive non-blocking `flock`.
    fn open(&self, approved: &Approved) -> Result<FdReport, OpenError> {
        let nodes = self.list().map_err(|e| OpenError::NotApproved {
            reason: format!("discovery failed: {e:?}"),
        })?;
        authorize(&nodes, approved)?;
        let errno = |e: rustix::io::Errno| open_errno(e.raw_os_error());
        let fd = open(
            approved.path(),
            OFlags::RDWR | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY,
            Mode::empty(),
        )
        .map_err(errno)?;
        if self.require_char_device {
            let st = fstat(&fd).map_err(errno)?;
            if FileType::from_raw_mode(st.st_mode) != FileType::CharacterDevice {
                return Err(OpenError::NotCharDevice);
            }
        }
        flock(&fd, FlockOperation::NonBlockingLockExclusive).map_err(errno)?;
        FdReport::from_fd(fd).map_err(|f| OpenError::Io {
            detail: format!("{f:?}"),
        })
    }
}
