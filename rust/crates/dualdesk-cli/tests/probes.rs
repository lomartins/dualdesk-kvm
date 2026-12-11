//! `probe-input` / `probe-layout` end to end with injected hooks (fake DRM
//! sysfs, fake ddcutil output, fake CoreGraphics inventory) plus the contract
//! of the real tool runner on harmless scripts. No hardware, no ddcutil.

use dualdesk_cli::cli::run_with;
use dualdesk_cli::probe::{read_tool_with, Hooks};
use dualdesk_core::observe::PanelRow;
use dualdesk_core::Blocked;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

fn hex(d: &[u8]) -> String {
    Sha256::digest(d)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn fake_drm(root: &Path) -> String {
    let mut edid = vec![0u8; 128];
    edid[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
    let sum: u32 = edid.iter().map(|b| u32::from(*b)).sum();
    edid[127] = ((256 - sum % 256) % 256) as u8;
    let p = root.join("card0-DP-1");
    std::fs::create_dir_all(p.join("i2c-42")).unwrap();
    std::fs::write(p.join("edid"), &edid).unwrap();
    std::fs::write(p.join("i2c-42/name"), "GPU AUX channel").unwrap();
    std::fs::write(p.join("status"), "connected").unwrap();
    hex(&edid)
}

type Calls = Rc<RefCell<Vec<Vec<String>>>>;

fn hooks(root: &Path, vcp: &'static str, rows: Vec<PanelRow>) -> (Hooks, Calls) {
    let calls: Calls = Rc::default();
    let c = calls.clone();
    (
        Hooks {
            drm_root: root.to_path_buf(),
            ddc: Box::new(move |argv| {
                c.borrow_mut().push(argv.to_vec());
                Ok(vcp.to_string())
            }),
            inventory: Box::new(move || Ok(rows.clone())),
        },
        calls,
    )
}

fn go(argv: &[&str], h: &mut Hooks) -> (i32, Value) {
    let args: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    run_with(&args, &mut std::io::empty(), h)
}

#[test]
fn probe_input_reads_one_vcp_with_consent() {
    let t = tempfile::tempdir().unwrap();
    let digest = fake_drm(t.path());
    let (mut h, calls) = hooks(t.path(), "VCP 60 SNC x0f\n", vec![]);
    let (code, out) = go(
        &["probe-input", "--edid-sha256", &digest, "--consent-read"],
        &mut h,
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out,
        json!({"status": "observed-input", "input_code": 15, "source": "hardware-read-only", "hardware_confirmed": false})
    );
    let calls = calls.borrow();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0][0], "/usr/bin/ddcutil");
    assert!(calls[0].ends_with(&["--brief".into(), "getvcp".into(), "60".into()]));
}

#[test]
fn probes_refuse_without_consent_peer_or_digest_before_touching_anything() {
    let t = tempfile::tempdir().unwrap();
    let digest = fake_drm(t.path());
    let (mut h, calls) = hooks(t.path(), "VCP 60 SNC x0f", vec![]);
    for argv in [
        vec!["probe-input", "--edid-sha256", &digest],
        vec!["probe-layout", "--display-sha256", &digest],
        vec![
            "--peer",
            "p.json",
            "probe-input",
            "--edid-sha256",
            &digest,
            "--consent-read",
        ],
        vec!["probe-input", "--consent-read"],
    ] {
        let (code, out) = go(&argv, &mut h);
        assert_eq!(
            (code, out["status"].as_str()),
            (2, Some("blocked")),
            "{argv:?}"
        );
        assert_eq!(out["hardware_confirmed"], false);
    }
    assert!(calls.borrow().is_empty());
    let (_, out) = go(&["probe-input", "--edid-sha256", &digest], &mut h);
    assert!(out["reason"].as_str().unwrap().contains("consent"));
}

#[test]
fn probe_input_refuses_a_bad_digest_or_readback() {
    let t = tempfile::tempdir().unwrap();
    let digest = fake_drm(t.path());
    let (mut h, _) = hooks(t.path(), "VCP 60 SNC x0f", vec![]);
    let (code, out) = go(
        &["probe-input", "--edid-sha256", "ABC", "--consent-read"],
        &mut h,
    );
    assert_eq!((code, out["status"].as_str()), (2, Some("blocked")));
    let (mut h, _) = hooks(t.path(), "garbage", vec![]);
    let (code, out) = go(
        &["probe-input", "--edid-sha256", &digest, "--consent-read"],
        &mut h,
    );
    assert_eq!(
        (code, out["reason"].as_str()),
        (2, Some("unexpected VCP 60 readback"))
    );
}

fn row(builtin: bool, serial: u32) -> PanelRow {
    PanelRow {
        id: 2,
        builtin,
        vendor: 11,
        model: 22,
        serial,
        active: true,
        asleep: false,
        wide: 1920,
        high: 1080,
    }
}

#[test]
fn probe_layout_reports_one_external_panel() {
    let mut raw = Vec::new();
    for n in [11u32, 22, 33] {
        raw.extend_from_slice(&n.to_be_bytes());
    }
    let fp = hex(&raw);
    let (mut h, _) = hooks(
        Path::new("/nonexistent"),
        "",
        vec![row(false, 33), row(true, 44)],
    );
    let (code, out) = go(
        &["probe-layout", "--display-sha256", &fp, "--consent-read"],
        &mut h,
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out,
        json!({"status": "observed-layout", "source": "hardware-read-only", "hardware_confirmed": false,
               "active": true, "asleep": false, "pixels": [1920, 1080]})
    );
    let (mut h, _) = hooks(Path::new("/nonexistent"), "", vec![row(true, 33)]);
    let (code, out) = go(
        &["probe-layout", "--display-sha256", &fp, "--consent-read"],
        &mut h,
    );
    assert_eq!((code, out["status"].as_str()), (2, Some("blocked")));
    h.inventory = Box::new(|| Err(Blocked::new("online inventory unavailable or truncated")));
    let (_, out) = go(
        &["probe-layout", "--display-sha256", &fp, "--consent-read"],
        &mut h,
    );
    assert_eq!(out["reason"], "online inventory unavailable or truncated");
}

fn script(dir: &Path, body: &str) -> Vec<String> {
    let f = dir.join("tool");
    std::fs::write(&f, format!("{body}\n")).unwrap();
    // Run through sh: executing a just-written file races with forks in other
    // test threads (ETXTBSY).
    vec!["/bin/sh".into(), f.to_string_lossy().into_owned()]
}

#[test]
fn read_tool_accepts_only_clean_exit_zero_within_the_deadline() {
    let t = tempfile::tempdir().unwrap();
    let ok = script(t.path(), "echo VCP 60 SNC x0f");
    assert_eq!(
        read_tool_with(&ok, Duration::from_secs(5)).unwrap(),
        "VCP 60 SNC x0f\n"
    );
    for bad in ["exit 1", "echo noise >&2", "echo ok; echo noise >&2"] {
        let a = script(t.path(), bad);
        let e = read_tool_with(&a, Duration::from_secs(5)).unwrap_err();
        assert_eq!(e.0, "targeted GET failed; no retry", "{bad}");
    }
    let slow = script(t.path(), "exec sleep 5");
    let started = std::time::Instant::now();
    assert!(read_tool_with(&slow, Duration::from_millis(100)).is_err());
    assert!(started.elapsed() < Duration::from_secs(3));
    assert!(read_tool_with(&["/nonexistent/tool".into()], Duration::from_secs(1)).is_err());
}

#[test]
fn read_tool_scrubs_the_environment() {
    let t = tempfile::tempdir().unwrap();
    let a = script(t.path(), "env | sort");
    let out = std::env::var("HOME").ok();
    let got = read_tool_with(&a, Duration::from_secs(5)).unwrap();
    assert!(got.contains("LC_ALL=C"));
    assert!(got.contains("PATH=/usr/bin:/bin"));
    if let Some(home) = out {
        assert!(!got.contains(&format!("HOME={home}")));
    }
}
