//! Dublês compartilhados: sysfs falso em diretório temporário e descritores.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

/// Interface HID++ de um receptor Bolt (curto 0x10 e longo 0x11 sob 0xFF00).
pub const BOLT_HIDPP_DESC: &[u8] = &[
    0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x10, 0x75, 0x08, 0x95, 0x06, 0x15, 0x00, 0x26,
    0xFF, 0x00, 0x09, 0x01, 0x81, 0x00, 0x09, 0x01, 0x91, 0x00, 0xC0, 0x06, 0x00, 0xFF, 0x09, 0x02,
    0xA1, 0x01, 0x85, 0x11, 0x75, 0x08, 0x95, 0x13, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x09, 0x02, 0x81,
    0x00, 0x09, 0x02, 0x91, 0x00, 0xC0,
];

/// Teclado boot (interface 0): página genérica, sem HID++.
pub const KEYBOARD_BOOT_DESC: &[u8] = &[
    0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0x00, 0x25, 0x01,
    0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0xC0,
];

pub fn uevent(id: &str, name: &str, phys: &str, uniq: &str) -> String {
    format!("DRIVER=hid-generic\nHID_ID={id}\nHID_NAME={name}\nHID_PHYS={phys}\nHID_UNIQ={uniq}\n")
}

pub struct FakeSysfs {
    tmp: tempfile::TempDir,
}

impl FakeSysfs {
    pub fn new() -> FakeSysfs {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("sys/class/hidraw")).unwrap();
        FakeSysfs { tmp }
    }

    pub fn root(&self) -> &Path {
        self.tmp.path()
    }

    pub fn sys(&self) -> PathBuf {
        self.tmp.path().join("sys")
    }

    /// Cria `devices/<dev>` com uevent/descritor e `class/hidraw/<name>/device` -> ele.
    pub fn node(&self, name: &str, dev: &str, uevent: &str, desc: &[u8]) {
        let d = self.sys().join("devices").join(dev);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("uevent"), uevent).unwrap();
        fs::write(d.join("report_descriptor"), desc).unwrap();
        let c = self.sys().join("class/hidraw").join(name);
        fs::create_dir_all(&c).unwrap();
        std::os::unix::fs::symlink(&d, c.join("device")).unwrap();
    }

    /// Mesa de referência: Bolt (3 interfaces, 2 pareados), BT direto, Unifying,
    /// um dispositivo não Logitech, uma entrada quebrada e um nome estranho.
    pub fn reference_desk() -> FakeSysfs {
        let fs_ = FakeSysfs::new();
        let usb = "pci0000:00/usb1/1-2";
        let rx = format!("{usb}/1-2:1.2/0003:046D:C548.0003");
        fs_.node(
            "hidraw0",
            &format!("{usb}/1-2:1.0/0003:046D:C548.0001"),
            &uevent(
                "0003:0000046D:0000C548",
                "Logitech USB Receiver",
                "usb-0000:00:14.0-2/input0",
                "",
            ),
            KEYBOARD_BOOT_DESC,
        );
        fs_.node(
            "hidraw1",
            &format!("{usb}/1-2:1.1/0003:046D:C548.0002"),
            &uevent(
                "0003:0000046D:0000C548",
                "Logitech USB Receiver",
                "usb-0000:00:14.0-2/input1",
                "",
            ),
            &[0x05, 0x01, 0x09, 0x02, 0xC0],
        );
        fs_.node(
            "hidraw2",
            &rx,
            &uevent(
                "0003:0000046D:0000C548",
                "Logitech USB Receiver",
                "usb-0000:00:14.0-2/input2",
                "",
            ),
            BOLT_HIDPP_DESC,
        );
        fs_.node(
            "hidraw5",
            &format!("{rx}/0003:046D:B042.0007"),
            &uevent(
                "0003:0000046D:0000B042",
                "Logitech MX Master 3S",
                "usb-0000:00:14.0-2/input2:3",
                "5A1E0001",
            ),
            BOLT_HIDPP_DESC,
        );
        fs_.node(
            "hidraw6",
            &format!("{rx}/0003:046D:B367.0008"),
            &uevent(
                "0003:0000046D:0000B367",
                "Logitech MX Keys S",
                "usb-0000:00:14.0-2/input2:1",
                "5A1E0002",
            ),
            BOLT_HIDPP_DESC,
        );
        fs_.node(
            "hidraw3",
            "pci0000:00/usb1/1-3/1-3:1.0/0003:1234:5678.0004",
            &uevent(
                "0003:00001234:00005678",
                "Other Vendor",
                "usb-0000:00:14.0-3/input0",
                "",
            ),
            BOLT_HIDPP_DESC,
        );
        fs::create_dir_all(fs_.sys().join("class/hidraw/hidraw4")).unwrap();
        fs_.node(
            "hidraw7",
            "virtual/bt/hci0/hci0:1/0005:046D:B367.0009",
            &uevent(
                "0005:0000046D:0000B367",
                "MX Keys S",
                "11:22:33:44:55:66",
                "aa:bb:cc:dd:ee:01",
            ),
            BOLT_HIDPP_DESC,
        );
        fs_.node(
            "hidraw10",
            "pci0000:00/usb1/1-4/1-4:1.2/0003:046D:C52B.000A",
            &uevent(
                "0003:0000046D:0000C52B",
                "Logitech USB Receiver",
                "usb-0000:00:14.0-4/input2",
                "",
            ),
            BOLT_HIDPP_DESC,
        );
        fs::create_dir_all(fs_.sys().join("class/hidraw/foo")).unwrap();
        fs_
    }

    /// Conteúdo de todos os arquivos, ordenado: prova de que nada foi escrito.
    pub fn snapshot(&self) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(p: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
            let mut entries: Vec<_> = fs::read_dir(p)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect();
            entries.sort();
            for e in entries {
                let meta = fs::symlink_metadata(&e).unwrap();
                if meta.is_dir() {
                    walk(&e, out);
                } else if meta.is_file() {
                    out.push((e.clone(), fs::read(&e).unwrap()));
                } else {
                    out.push((
                        e.clone(),
                        fs::read_link(&e)
                            .unwrap()
                            .into_os_string()
                            .into_encoded_bytes(),
                    ));
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.sys(), &mut out);
        out
    }
}
