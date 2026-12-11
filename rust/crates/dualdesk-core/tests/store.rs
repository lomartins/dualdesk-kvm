//! Port 1:1 de tests/test_store.py.

use dualdesk_core::ledger::Ledger;
use dualdesk_core::model::Mode;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;

#[test]
fn lock_crash_fence_and_verified_persistence() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("state");
    {
        let mut a = Ledger::open(&path).unwrap();
        assert!(
            Ledger::open(&path).is_err(),
            "second coordinator must be refused"
        );
        assert_eq!(a.status()["mode"], Value::Null);
        assert_eq!(
            a.simulate(Mode::Split).unwrap()["status"],
            "simulated-verified"
        );
    }
    {
        let mut a = Ledger::open(&path).unwrap();
        assert_eq!(a.status()["mode"], "split");
        assert_eq!(
            a.status()["desk"],
            json!({"left": "linux", "right": "mac", "keyboard": "linux", "mouse": "linux"})
        );
        a.begin().unwrap(); // interrupted before a verified final observation
    }
    {
        let mut a = Ledger::open(&path).unwrap();
        assert_eq!(a.status()["mode"], Value::Null);
        assert_eq!(a.status()["status"], "recovery-required");
        assert!(a.simulate(Mode::AllLinux).is_err());
    }
}

#[test]
fn untrusted_directory_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("shared");
    std::fs::create_dir(&p).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(Ledger::open(&p).is_err());
}

#[test]
fn corrupt_or_incoherent_ledger_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("state");
    {
        let mut a = Ledger::open(&path).unwrap();
        a.simulate(Mode::Split).unwrap();
    }
    let file = path.join("preview.json");
    let good: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let mut bads = vec![b"{".to_vec(), b"[]".to_vec()];
    for (k, v) in [
        ("version", json!(2)),
        ("rev", json!(-1)),
        ("status", json!("maybe")),
        ("mode", json!("all-mac")), // verified + a mode that does not match the world
        ("seen", json!([])),
    ] {
        let mut b = good.clone();
        b[k] = v;
        bads.push(serde_json::to_vec(&b).unwrap());
    }
    let mut b = good.clone();
    b.as_object_mut().unwrap().remove("window");
    bads.push(serde_json::to_vec(&b).unwrap());
    for raw in bads {
        std::fs::write(&file, &raw).unwrap();
        assert!(
            Ledger::open(&path).is_err(),
            "{}",
            String::from_utf8_lossy(&raw)
        );
    }
}
