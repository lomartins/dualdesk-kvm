//! 1:1 port of the former tests/test_ddc.py and tests/test_quartz.py. Observation only, with
//! an injected executor/inventory: the Rust code calls neither ddcutil nor CoreGraphics.

use dualdesk_core::observe::{ddc_input, quartz_panel, PanelRow};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

fn hex(d: &[u8]) -> String {
    Sha256::digest(d)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

struct Drm {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    blob: Vec<u8>,
    digest: String,
}

impl Drm {
    fn new() -> Drm {
        let tmp = tempfile::tempdir().unwrap();
        let mut edid = vec![0u8; 128];
        edid[..8].copy_from_slice(&[0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00]);
        edid[12..16].copy_from_slice(b"TEST");
        let sum: u32 = edid.iter().map(|b| u32::from(*b)).sum();
        edid[127] = ((256 - sum % 256) % 256) as u8;
        let d = Drm {
            root: tmp.path().to_path_buf(),
            digest: hex(&edid),
            blob: edid,
            _tmp: tmp,
        };
        d.add("card0-DP-1");
        d
    }
    fn add(&self, name: &str) {
        let p = self.root.join(name);
        std::fs::create_dir_all(p.join("i2c-42")).unwrap();
        std::fs::write(p.join("edid"), &self.blob).unwrap();
        std::fs::write(p.join("i2c-42/name"), "GPU AUX channel").unwrap();
        std::fs::write(p.join("status"), "connected").unwrap();
    }
    fn get(
        &self,
        run: &mut dyn FnMut(&[String]) -> Result<String, dualdesk_core::Blocked>,
    ) -> Result<u8, dualdesk_core::Blocked> {
        ddc_input(&self.digest, &self.root, run)
    }
}

#[test]
fn exact_brief_vcp_and_only_targeted_get() {
    let d = Drm::new();
    let mut calls: Vec<Vec<String>> = Vec::new();
    let got = d.get(&mut |a| {
        calls.push(a.to_vec());
        Ok("VCP 60 SNC x11\n".into())
    });
    assert_eq!(got.unwrap(), 17);
    assert_eq!(calls.len(), 1);
    assert!(calls[0].contains(&"--bus".to_string()));
    assert!(calls[0].contains(&"42".to_string()));
    assert_eq!(calls[0][calls[0].len() - 2..], ["getvcp", "60"]);
    for text in [
        "VCP 60 SNC x11\nVCP 60 SNC x10",
        "VCP 62 SNC x11",
        "VCP 60 SNC x1234",
        "",
        "warning: bad",
    ] {
        assert!(d.get(&mut |_| Ok(text.into())).is_err(), "{text:?}");
    }
}

#[test]
fn duplicate_including_internal_never_runs_tool() {
    let d = Drm::new();
    d.add("card0-eDP-1");
    assert!(d.get(&mut |_| panic!("ambiguous identity")).is_err());
}

#[test]
fn hotplug_invalidates_read_and_ambiguous_aux_refused() {
    let d = Drm::new();
    let status = d.root.join("card0-DP-1/status");
    let s2 = status.clone();
    assert!(d
        .get(&mut move |_| {
            std::fs::write(&s2, "disconnected").unwrap();
            Ok("VCP 60 SNC x0f".into())
        })
        .is_err());
    std::fs::write(&status, "connected").unwrap();
    let p: &Path = &d.root.join("card0-DP-1");
    std::fs::create_dir(p.join("i2c-43")).unwrap();
    std::fs::write(p.join("i2c-43/name"), "other aux").unwrap();
    assert!(d.get(&mut |_| panic!("ambiguous bus")).is_err());
}

fn row(id: u32, builtin: bool, v: u32, m: u32, s: u32, w: u64, h: u64) -> PanelRow {
    PanelRow {
        id,
        builtin,
        vendor: v,
        model: m,
        serial: s,
        active: true,
        asleep: false,
        wide: w,
        high: h,
    }
}

#[test]
fn unique_external_and_stable_second_inventory_required() {
    let mut raw = Vec::new();
    for n in [11u32, 22, 33] {
        raw.extend_from_slice(&n.to_be_bytes());
    }
    let fp = hex(&raw);
    let rows = vec![
        row(1, true, 11, 22, 44, 1440, 900),
        row(2, false, 11, 22, 33, 1920, 1080),
    ];
    let got = quartz_panel(&fp, &mut || Ok(rows.clone())).unwrap();
    assert_eq!(
        got,
        serde_json::json!({"active": true, "asleep": false, "pixels": [1920, 1080]})
    );
    let mut internal = rows[1].clone();
    internal.builtin = true;
    let mut zero = rows[1].clone();
    zero.serial = 0;
    for bad in [
        rows[..1].to_vec(),
        vec![rows[0].clone(), rows[1].clone(), rows[1].clone()],
        vec![internal],
        vec![zero],
    ] {
        assert!(quartz_panel(&fp, &mut || Ok(bad.clone())).is_err());
    }
    assert!(quartz_panel(&fp, &mut || Err(dualdesk_core::Blocked::new(
        "online inventory unavailable"
    )))
    .is_err());
    let seq = RefCell::new(vec![rows[..1].to_vec(), rows.clone()]);
    assert!(quartz_panel(&fp, &mut || Ok(seq.borrow_mut().pop().unwrap())).is_err());
}
