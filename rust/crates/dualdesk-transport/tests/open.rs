//! Política de abertura e mapeamento de erros. Os "nós" são arquivos
//! temporários e um pty do próprio teste ligados por symlink com nome
//! `hidrawN` dentro de um dev_root temporário. Nenhum /dev/hidraw real.
#![cfg(target_os = "linux")]

mod common;

use common::FakeSysfs;
use dualdesk_hidpp::transport::TransportError;
use dualdesk_transport::backend::{authorize, Approved, DeviceBackend};
use dualdesk_transport::discovery::list;
use dualdesk_transport::error::{io_errno, open_errno, IoFault, OpenError};
use dualdesk_transport::hidraw::HidrawBackend;
use rustix::io::Errno;
use rustix::pty::{grantpt, openpt, ptsname, unlockpt, OpenptFlags};
use std::fs;
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

struct Desk {
    sysfs: FakeSysfs,
    dev: tempfile::TempDir,
}

impl Desk {
    fn new() -> Desk {
        Desk {
            sysfs: FakeSysfs::reference_desk(),
            dev: tempfile::tempdir().unwrap(),
        }
    }
    fn backend(&self) -> HidrawBackend {
        HidrawBackend::rooted(self.sysfs.sys(), self.dev.path())
    }
    fn node(&self, n: &str) -> PathBuf {
        self.dev.path().join(n)
    }
    fn approved(&self, n: &str) -> Approved {
        Approved::explicit(self.node(n)).unwrap()
    }
}

/// pty do próprio teste: o lado escravo é um char device de verdade.
fn pty() -> (OwnedFd, PathBuf) {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    grantpt(&master).unwrap();
    unlockpt(&master).unwrap();
    let name = ptsname(&master, Vec::new()).unwrap();
    (master, PathBuf::from(name.to_str().unwrap()))
}

fn is_root() -> bool {
    rustix::process::geteuid().is_root()
}

#[test]
fn errno_maps_to_stable_open_categories() {
    let cases = [
        (Errno::ACCESS, OpenError::PermissionDenied),
        (Errno::PERM, OpenError::PermissionDenied),
        (Errno::BUSY, OpenError::Busy),
        (Errno::WOULDBLOCK, OpenError::Busy),
        (Errno::NOENT, OpenError::NotFound),
        (Errno::NODEV, OpenError::Disconnected),
        (Errno::NXIO, OpenError::Disconnected),
    ];
    for (e, want) in cases {
        assert_eq!(open_errno(e.raw_os_error()), want, "{e:?}");
    }
    assert!(matches!(
        open_errno(Errno::INVAL.raw_os_error()),
        OpenError::Io { .. }
    ));
}

#[test]
fn errno_maps_to_stable_io_faults() {
    for e in [
        Errno::IO,
        Errno::NODEV,
        Errno::NXIO,
        Errno::PIPE,
        Errno::CONNRESET,
        Errno::SHUTDOWN,
    ] {
        assert_eq!(io_errno(e.raw_os_error()), IoFault::Disconnected, "{e:?}");
    }
    assert_eq!(io_errno(Errno::AGAIN.raw_os_error()), IoFault::WouldBlock);
    assert!(matches!(
        io_errno(Errno::INVAL.raw_os_error()),
        IoFault::Io { .. }
    ));
    assert_eq!(
        TransportError::from(IoFault::Disconnected),
        TransportError::Closed
    );
    assert!(matches!(
        TransportError::from(IoFault::WouldBlock),
        TransportError::Io(_)
    ));
}

#[test]
fn approval_requires_an_explicit_absolute_path() {
    assert!(Approved::explicit("/dev/hidraw2").is_ok());
    for bad in ["hidraw2", "", "/dev/../dev/hidraw2", "./hidraw2"] {
        assert!(
            matches!(Approved::explicit(bad), Err(OpenError::NotApproved { .. })),
            "{bad}"
        );
    }
}

#[test]
fn authorize_accepts_only_discovered_logitech_hidpp_nodes() {
    let d = Desk::new();
    let nodes = list(&d.sysfs.sys(), d.dev.path()).unwrap();
    assert_eq!(
        authorize(&nodes, &d.approved("hidraw2")).unwrap().node,
        "hidraw2"
    );
    assert_eq!(
        authorize(&nodes, &d.approved("hidraw5")).unwrap().node,
        "hidraw5"
    );
    for refused in ["hidraw0", "hidraw3", "hidraw4", "hidraw9"] {
        let e = authorize(&nodes, &d.approved(refused)).unwrap_err();
        assert!(matches!(e, OpenError::NotApproved { .. }), "{refused}");
    }
    let OpenError::NotApproved { reason } = authorize(&nodes, &d.approved("hidraw0")).unwrap_err()
    else {
        unreachable!()
    };
    assert!(reason.contains("HID++"), "{reason}");
    // mesmo nome fora do dev_root
    let elsewhere = tempfile::tempdir().unwrap();
    assert!(authorize(
        &nodes,
        &Approved::explicit(elsewhere.path().join("hidraw2")).unwrap()
    )
    .is_err());
}

#[test]
fn unapproved_node_is_refused_before_any_open() {
    let d = Desk::new();
    // se o backend tentasse abrir, o erro seria PermissionDenied/NotCharDevice
    fs::write(d.node("hidraw0"), b"").unwrap();
    fs::set_permissions(d.node("hidraw0"), fs::Permissions::from_mode(0o000)).unwrap();
    assert!(matches!(
        d.backend().open(&d.approved("hidraw0")),
        Err(OpenError::NotApproved { .. })
    ));
}

#[test]
fn eacces_is_permission_denied() {
    if is_root() {
        eprintln!("root ignora modo 000; teste não se aplica");
        return;
    }
    let d = Desk::new();
    fs::write(d.node("hidraw2"), b"").unwrap();
    fs::set_permissions(d.node("hidraw2"), fs::Permissions::from_mode(0o000)).unwrap();
    assert_eq!(
        d.backend().open(&d.approved("hidraw2")).err(),
        Some(OpenError::PermissionDenied)
    );
}

#[test]
fn missing_node_is_not_found() {
    let d = Desk::new();
    assert_eq!(
        d.backend().open(&d.approved("hidraw2")).err(),
        Some(OpenError::NotFound)
    );
}

#[test]
fn regular_file_is_not_a_char_device() {
    let d = Desk::new();
    fs::write(d.node("hidraw2"), b"").unwrap();
    assert_eq!(
        d.backend().open(&d.approved("hidraw2")).err(),
        Some(OpenError::NotCharDevice)
    );
    let mut lax = d.backend();
    lax.require_char_device = false;
    assert!(lax.open(&d.approved("hidraw2")).is_ok());
}

#[test]
fn second_open_is_busy_until_the_first_handle_drops() {
    let d = Desk::new();
    let (_master, slave) = pty();
    std::os::unix::fs::symlink(&slave, d.node("hidraw2")).unwrap();
    let b = d.backend();
    let first = b.open(&d.approved("hidraw2")).expect("pty é char device");
    assert_eq!(
        b.open(&d.approved("hidraw2")).err(),
        Some(OpenError::Busy),
        "handle exclusivo entre instâncias"
    );
    drop(first);
    assert!(b.open(&d.approved("hidraw2")).is_ok());
}

#[test]
fn backend_list_is_the_read_only_discovery() {
    let d = Desk::new();
    let nodes = d.backend().list().unwrap();
    assert_eq!(nodes, list(&d.sysfs.sys(), d.dev.path()).unwrap());
    assert_eq!(
        fs::read_dir(d.dev.path()).unwrap().count(),
        0,
        "nada criado em dev"
    );
}

#[test]
fn system_backend_points_at_real_roots_but_list_is_not_called_here() {
    let b = HidrawBackend::system();
    assert_eq!(b.sysfs_root, PathBuf::from("/sys"));
    assert_eq!(b.dev_root, PathBuf::from("/dev"));
    assert!(b.require_char_device);
}
