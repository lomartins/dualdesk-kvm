//! Descoberta somente leitura contra uma árvore sysfs FALSA em diretório
//! temporário. Nenhum teste toca /sys ou /dev reais.

mod common;

use common::{FakeSysfs, BOLT_HIDPP_DESC, KEYBOARD_BOOT_DESC};
use dualdesk_transport::discovery::{
    descriptor_is_hidpp, hidraw_number, interface_of, list, parse_hid_id, parse_uevent,
    DiscoveryError, HidId, ReceiverKind, Role,
};
use std::path::Path;

#[test]
fn hid_id_parses_bus_vendor_product() {
    assert_eq!(
        parse_hid_id("0003:0000046D:0000C548"),
        Some(HidId {
            bus: 3,
            vendor: 0x046D,
            product: 0xC548
        })
    );
    assert_eq!(
        parse_hid_id("0005:0000046d:0000b367").map(|i| i.bus),
        Some(5)
    );
    for bad in [
        "",
        "0003:0000046D",
        "0003:0000046D:0000C548:1",
        "zz03:0000046D:0000C548",
        "0003:1000046D:0000C548",
    ] {
        assert_eq!(parse_hid_id(bad), None, "{bad}");
    }
}

#[test]
fn uevent_fields_are_extracted_and_unknown_keys_ignored() {
    let u = parse_uevent(
        "DRIVER=logitech-djreceiver\nHID_ID=0003:0000046D:0000C548\nHID_NAME=Logitech USB Receiver\n\
         HID_PHYS=usb-0000:00:14.0-2/input2\nHID_UNIQ=\nMODALIAS=hid:b0003g0000v0000046Dp0000C548\n",
    );
    assert_eq!(u.id.map(|i| i.product), Some(0xC548));
    assert_eq!(u.name, "Logitech USB Receiver");
    assert_eq!(u.phys, "usb-0000:00:14.0-2/input2");
    assert_eq!(u.uniq, "");
    assert_eq!(parse_uevent("garbage\n=\nHID_ID=nope").id, None);
}

#[test]
fn interface_comes_from_phys_suffix() {
    assert_eq!(interface_of("usb-0000:00:14.0-2/input2"), Some(2));
    assert_eq!(interface_of("usb-0000:00:14.0-2/input0:1"), Some(0));
    assert_eq!(interface_of("aa:bb:cc:dd:ee:ff"), None);
    assert_eq!(interface_of("x/inputZ"), None);
}

#[test]
fn hidpp_descriptor_needs_vendor_page_and_report_10_or_11() {
    assert!(descriptor_is_hidpp(BOLT_HIDPP_DESC));
    assert!(!descriptor_is_hidpp(KEYBOARD_BOOT_DESC));
    // página de fabricante sem 0x10/0x11
    assert!(!descriptor_is_hidpp(&[0x06, 0x00, 0xFF, 0x85, 0x20, 0xC0]));
    // 0x10 sob página genérica
    assert!(!descriptor_is_hidpp(&[0x05, 0x01, 0x85, 0x10, 0xC0]));
    // item longo é pulado inteiro
    assert!(descriptor_is_hidpp(&[
        0xFE, 0x02, 0x00, 0x85, 0x10, 0x06, 0x00, 0xFF, 0x85, 0x11
    ]));
    // truncado / lixo não entra em pânico
    for junk in [
        &[][..],
        &[0x06],
        &[0x06, 0x00],
        &[0xFE, 0xFF],
        &[0x87, 1, 2],
    ] {
        assert!(!descriptor_is_hidpp(junk));
    }
}

#[test]
fn only_plain_hidraw_names_are_accepted() {
    assert_eq!(hidraw_number("hidraw0"), Some(0));
    assert_eq!(hidraw_number("hidraw12"), Some(12));
    for bad in [
        "hidraw",
        "hidrawx",
        "hidraw-1",
        "hidraw01",
        "../hidraw1",
        "hidraw1/",
        "Hidraw1",
    ] {
        assert_eq!(hidraw_number(bad), None, "{bad}");
    }
}

#[test]
fn list_finds_bolt_pairs_and_bluetooth_and_skips_others() {
    let fs = FakeSysfs::reference_desk();
    let nodes = list(&fs.sys(), Path::new("/nonexistent-dev")).unwrap();
    let names: Vec<&str> = nodes.iter().map(|n| n.node.as_str()).collect();
    assert_eq!(
        names,
        ["hidraw0", "hidraw1", "hidraw2", "hidraw5", "hidraw6", "hidraw7", "hidraw10"]
    );
    let by = |n: &str| nodes.iter().find(|x| x.node == n).unwrap();
    let rx = by("hidraw2");
    assert_eq!(
        rx.role,
        Role::Receiver {
            kind: ReceiverKind::Bolt
        }
    );
    assert!(rx.hidpp);
    assert_eq!(rx.interface, Some(2));
    assert_eq!(rx.path, Path::new("/nonexistent-dev/hidraw2"));
    assert!(
        !by("hidraw0").hidpp,
        "interface 0 do receptor é teclado boot"
    );
    assert_eq!(
        by("hidraw5").role,
        Role::Paired {
            wpid: 0xB042,
            receiver: Some("hidraw2".into())
        }
    );
    assert_eq!(
        by("hidraw6").role,
        Role::Paired {
            wpid: 0xB367,
            receiver: Some("hidraw2".into())
        }
    );
    assert_eq!(by("hidraw7").role, Role::Direct { bluetooth: true });
    assert_eq!(by("hidraw7").uniq, "aa:bb:cc:dd:ee:01");
    assert_eq!(
        by("hidraw10").role,
        Role::Receiver {
            kind: ReceiverKind::Unifying
        }
    );
}

#[test]
fn list_is_read_only_and_never_needs_dev() {
    let fs = FakeSysfs::reference_desk();
    let before = fs.snapshot();
    // dev_root inexistente: a descoberta nunca toca o nó.
    let nodes = list(&fs.sys(), &fs.root().join("no-dev-here")).unwrap();
    assert!(!nodes.is_empty());
    assert!(!fs.root().join("no-dev-here").exists());
    assert_eq!(fs.snapshot(), before, "sysfs falso inalterado");
}

#[test]
fn missing_hidraw_class_is_an_error_not_an_empty_list() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(matches!(
        list(tmp.path(), Path::new("/dev")),
        Err(DiscoveryError::NoHidrawClass(_))
    ));
}

#[test]
fn oversized_uevent_is_cut_at_the_read_limit() {
    let fs = FakeSysfs::new();
    let mut big = "X=".to_string() + &"a".repeat(8192) + "\n";
    big.push_str("HID_ID=0003:0000046D:0000C548\nHID_PHYS=x/input2\n");
    fs.node("hidraw3", "usb/a", &big, BOLT_HIDPP_DESC);
    let nodes = list(&fs.sys(), Path::new("/dev")).unwrap();
    assert!(nodes.is_empty(), "HID_ID além do teto não é lido");
}

#[test]
fn node_json_is_flat_and_stable() {
    let fs = FakeSysfs::reference_desk();
    let nodes = list(&fs.sys(), Path::new("/dev")).unwrap();
    let v = serde_json::to_value(nodes.iter().find(|n| n.node == "hidraw5").unwrap()).unwrap();
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "hidpp",
            "id",
            "interface",
            "name",
            "node",
            "path",
            "phys",
            "receiver",
            "role",
            "uniq",
            "wpid"
        ]
    );
    assert_eq!(v["role"], "paired");
    assert_eq!(v["path"], "/dev/hidraw5");
}
