//! Descoberta somente leitura por sysfs: `class/hidraw/*/device/uevent` e
//! `report_descriptor`. Nunca abre nada sob `/dev`; o caminho do nó é só
//! composto (`dev_root/hidrawN`) para que o operador o aprove.

use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const SYSFS_ROOT: &str = "/sys";
pub const DEV_ROOT: &str = "/dev";
pub const LOGITECH_VID: u16 = 0x046D;
pub const BOLT_PID: u16 = 0xC548;
pub const UNIFYING_PIDS: [u16; 2] = [0xC52B, 0xC532];
pub const BUS_USB: u16 = 0x0003;
pub const BUS_BLUETOOTH: u16 = 0x0005;
/// Teto de leitura de arquivos de sysfs (HID_MAX_DESCRIPTOR_SIZE).
pub const READ_LIMIT: u64 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HidId {
    pub bus: u16,
    pub vendor: u16,
    pub product: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Uevent {
    pub id: Option<HidId>,
    pub name: String,
    pub phys: String,
    pub uniq: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReceiverKind {
    Bolt,
    Unifying,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "role", rename_all = "kebab-case")]
pub enum Role {
    Receiver {
        kind: ReceiverKind,
    },
    /// Filho de um receptor (hid-logitech-dj): o product id é o wpid.
    Paired {
        wpid: u16,
        receiver: Option<String>,
    },
    /// Bluetooth ou USB direto, sem receptor.
    Direct {
        bluetooth: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HidNode {
    /// `hidrawN`
    pub node: String,
    /// Caminho composto, NUNCA aberto pela descoberta.
    pub path: PathBuf,
    pub id: HidId,
    pub name: String,
    pub phys: String,
    pub uniq: String,
    pub interface: Option<u8>,
    pub hidpp: bool,
    #[serde(flatten)]
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum DiscoveryError {
    NoHidrawClass(String),
    Io(String),
}

/// `HID_ID=0003:0000046D:0000C548` (valor sem a chave).
pub fn parse_hid_id(value: &str) -> Option<HidId> {
    let parts: Vec<&str> = value.split(':').collect();
    let [bus, vendor, product] = parts[..] else {
        return None;
    };
    let field = |s: &str| -> Option<u16> {
        if (s.len() != 8 && s.len() != 4) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u16::try_from(u32::from_str_radix(s, 16).ok()?).ok()
    };
    Some(HidId {
        bus: field(bus)?,
        vendor: field(vendor)?,
        product: field(product)?,
    })
}

pub fn parse_uevent(text: &str) -> Uevent {
    let mut u = Uevent::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k {
            "HID_ID" => u.id = parse_hid_id(v),
            "HID_NAME" => u.name = v.to_string(),
            "HID_PHYS" => u.phys = v.to_string(),
            "HID_UNIQ" => u.uniq = v.to_string(),
            _ => {}
        }
    }
    u
}

/// Interface USB pelo sufixo `/inputN` de HID_PHYS.
pub fn interface_of(phys: &str) -> Option<u8> {
    let (_, tail) = phys.rsplit_once("/input")?;
    let digits = tail.split(':').next()?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Descritor com página de uso de fabricante (0xFF00/0xFF43) e relatórios
/// HID++ 0x10 ou 0x11. Parser de itens curtos; itens longos são pulados.
pub fn descriptor_is_hidpp(desc: &[u8]) -> bool {
    let mut i = 0;
    let mut page: u32 = 0;
    while i < desc.len() {
        let prefix = desc[i];
        if prefix == 0xFE {
            let Some(&size) = desc.get(i + 1) else {
                return false;
            };
            i += 3 + usize::from(size);
            continue;
        }
        let size = [0usize, 1, 2, 4][usize::from(prefix & 0x03)];
        let Some(data) = desc.get(i + 1..i + 1 + size) else {
            return false;
        };
        let value = data
            .iter()
            .rev()
            .fold(0u32, |acc, b| (acc << 8) | u32::from(*b));
        match prefix & 0xFC {
            0x04 => page = value,
            0x84 if matches!(page, 0xFF00 | 0xFF43) && matches!(value, 0x10 | 0x11) => return true,
            _ => {}
        }
        i += 1 + size;
    }
    false
}

/// `hidrawN` -> N; qualquer outro nome é recusado.
pub fn hidraw_number(name: &str) -> Option<u32> {
    let digits = name.strip_prefix("hidraw")?;
    let ok = !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'));
    if ok {
        digits.parse().ok()
    } else {
        None
    }
}

fn read_limited(path: &Path) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(READ_LIMIT)
        .read_to_end(&mut buf)
        .ok()?;
    Some(buf)
}

fn read_uevent(dir: &Path) -> Option<Uevent> {
    let raw = read_limited(&dir.join("uevent"))?;
    Some(parse_uevent(&String::from_utf8_lossy(&raw)))
}

fn receiver_kind(id: &HidId) -> Option<ReceiverKind> {
    match (id.vendor, id.product) {
        (LOGITECH_VID, BOLT_PID) => Some(ReceiverKind::Bolt),
        (LOGITECH_VID, p) if UNIFYING_PIDS.contains(&p) => Some(ReceiverKind::Unifying),
        _ => None,
    }
}

/// Papel de um id HID; `None` se não for Logitech.
pub fn classify(id: &HidId, parent_is_receiver: bool) -> Option<Role> {
    if id.vendor != LOGITECH_VID {
        return None;
    }
    Some(match receiver_kind(id) {
        Some(kind) => Role::Receiver { kind },
        None if parent_is_receiver => Role::Paired {
            wpid: id.product,
            receiver: None,
        },
        None => Role::Direct {
            bluetooth: id.bus == BUS_BLUETOOTH,
        },
    })
}

/// Identificador absoluto de um IOHIDDevice no macOS (não há nó em /dev).
pub fn iohid_path(location: u32, usage_page: u16, usage: u16) -> PathBuf {
    PathBuf::from(format!(
        "/iohid/location-{location:08x}/{usage_page:04x}-{usage:04x}"
    ))
}

/// Lista nós Logitech (VID 046d) sob `sysfs_root/class/hidraw`, ordenados por N.
pub fn list(sysfs_root: &Path, dev_root: &Path) -> Result<Vec<HidNode>, DiscoveryError> {
    let class = sysfs_root.join("class/hidraw");
    let entries = std::fs::read_dir(&class)
        .map_err(|e| DiscoveryError::NoHidrawClass(format!("{}: {e}", class.display())))?;
    // (número, nó, diretório canônico do dispositivo HID, diretório pai)
    let mut found: Vec<(u32, HidNode, Option<PathBuf>, Option<PathBuf>)> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| DiscoveryError::Io(e.to_string()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(n) = hidraw_number(&name) else {
            continue;
        };
        let device = entry.path().join("device");
        let Some(u) = read_uevent(&device) else {
            continue;
        };
        let Some(id) = u.id else {
            continue;
        };
        let hidpp = read_limited(&device.join("report_descriptor"))
            .is_some_and(|d| descriptor_is_hidpp(&d));
        let canon = std::fs::canonicalize(&device).ok();
        let parent = canon
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        let parent_is_receiver = parent
            .as_deref()
            .and_then(read_uevent)
            .and_then(|p| p.id)
            .is_some_and(|p| receiver_kind(&p).is_some());
        let Some(role) = classify(&id, parent_is_receiver) else {
            continue;
        };
        let node = HidNode {
            path: dev_root.join(&name),
            node: name,
            id,
            name: u.name,
            interface: interface_of(&u.phys),
            phys: u.phys,
            uniq: u.uniq,
            hidpp,
            role,
        };
        found.push((n, node, canon, parent));
    }
    let receivers: Vec<(PathBuf, String)> = found
        .iter()
        .filter(|(_, node, _, _)| matches!(node.role, Role::Receiver { .. }))
        .filter_map(|(_, node, canon, _)| Some((canon.clone()?, node.node.clone())))
        .collect();
    for (_, node, _, parent) in found.iter_mut() {
        if let Role::Paired { receiver, .. } = &mut node.role {
            *receiver = receivers
                .iter()
                .find(|(c, _)| Some(c) == parent.as_ref())
                .map(|(_, n)| n.clone());
        }
    }
    found.sort_by_key(|(n, ..)| *n);
    Ok(found.into_iter().map(|(_, node, ..)| node).collect())
}
