//! Partes puras do adaptador macOS (IOHIDManager), testáveis em qualquer SO:
//! mapeamento de IOReturn e identificação do nó. O FFI em si (src/macos.rs) só
//! compila em macOS e NÃO é exercitado por estes testes.

use dualdesk_transport::discovery::{classify, iohid_path, HidId, ReceiverKind, Role};
use dualdesk_transport::error::{io_ioreturn, open_ioreturn, IoFault, OpenError};

const fn ior(code: u32) -> i32 {
    code as i32
}

#[test]
fn ioreturn_open_codes_map_to_stable_categories() {
    assert_eq!(open_ioreturn(ior(0xE000_02C5)), OpenError::Busy); // ExclusiveAccess
    assert_eq!(open_ioreturn(ior(0xE000_02D5)), OpenError::Busy); // Busy
    assert_eq!(open_ioreturn(ior(0xE000_02E2)), OpenError::PermissionDenied); // NotPermitted (TCC)
    assert_eq!(open_ioreturn(ior(0xE000_02C1)), OpenError::PermissionDenied); // NotPrivileged
    assert_eq!(open_ioreturn(ior(0xE000_02C0)), OpenError::Disconnected); // NoDevice
    assert!(
        matches!(open_ioreturn(ior(0xE000_02BC)), OpenError::Io { ref detail } if detail.contains("0xe00002bc"))
    );
}

#[test]
fn ioreturn_io_codes_map_to_stable_faults() {
    assert_eq!(io_ioreturn(ior(0xE000_02D9)), IoFault::Disconnected); // NotAttached
    assert_eq!(io_ioreturn(ior(0xE000_02C0)), IoFault::Disconnected); // NoDevice
    assert_eq!(io_ioreturn(ior(0xE000_02CD)), IoFault::Disconnected); // NotOpen
    assert_eq!(io_ioreturn(ior(0xE000_02D5)), IoFault::WouldBlock); // Busy
    assert!(matches!(io_ioreturn(ior(0xE000_02D6)), IoFault::Io { .. })); // Timeout
}

#[test]
fn classify_is_shared_by_linux_and_macos() {
    let id = |bus, product| HidId {
        bus,
        vendor: 0x046D,
        product,
    };
    assert_eq!(
        classify(&id(3, 0xC548), false),
        Some(Role::Receiver {
            kind: ReceiverKind::Bolt
        })
    );
    assert_eq!(
        classify(&id(3, 0xB042), true),
        Some(Role::Paired {
            wpid: 0xB042,
            receiver: None
        })
    );
    assert_eq!(
        classify(&id(5, 0xB367), false),
        Some(Role::Direct { bluetooth: true })
    );
    assert_eq!(
        classify(
            &HidId {
                bus: 3,
                vendor: 0x1234,
                product: 0xC548
            },
            false
        ),
        None
    );
}

#[test]
fn iohid_path_is_absolute_and_stable() {
    let p = iohid_path(0x1420_0000, 0xFF00, 0x0002);
    assert_eq!(p.to_str(), Some("/iohid/location-14200000/ff00-0002"));
    assert!(p.is_absolute());
}
