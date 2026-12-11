//! Port 1:1 de tests/test_modes.py e tests/test_transaction.py (main b090f3c).

use dualdesk_core::model::{
    desired, input_code, steps, transition, Desk, DeskFault, Host, Mode, Simulator, Status, World,
    PROOFS,
};
use serde_json::{json, Value};

// ---- test_modes.py ----------------------------------------------------------

#[test]
fn three_profiles_use_independent_inputs_and_external_layouts() {
    let d = Simulator::new();
    for (mode, hosts) in [
        (Mode::AllLinux, (Host::Linux, Host::Linux)),
        (Mode::AllMac, (Host::Mac, Host::Mac)),
        (Mode::Split, (Host::Linux, Host::Mac)),
    ] {
        let fin = desired(&d.read(), mode);
        for (side, host) in [("left", hosts.0), ("right", hosts.1)] {
            assert_eq!(fin[&format!("{side}.input")], json!(input_code(side, host)));
            for cand in [Host::Mac, Host::Linux] {
                assert_eq!(
                    fin[&format!("{side}.{}", cand.as_str())],
                    json!(cand == host)
                );
            }
        }
        assert_eq!(fin["internal"], d.read()["internal"]);
        let mouse = if mode == Mode::Split {
            Host::Linux
        } else {
            hosts.0
        };
        assert_eq!(fin["mouse"], json!(mouse.as_str()));
    }
    assert_ne!(
        input_code("left", Host::Linux),
        input_code("right", Host::Linux)
    );
    assert_ne!(
        input_code("left", Host::Mac),
        input_code("right", Host::Mac)
    );
    let keys: Vec<String> = steps(&d.read(), Mode::AllMac)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(
        keys,
        [
            "left.mac",
            "left.input",
            "left.linux",
            "right.mac",
            "right.input",
            "right.linux",
            "keyboard",
            "mouse"
        ]
    );
}

// ---- test_transaction.py ----------------------------------------------------

/// Simulator com um `write` substituível (equivalente às subclasses do Python).
struct Hooked<F: FnMut(&mut Simulator, &str, &Value) -> Result<(), DeskFault>> {
    inner: Simulator,
    hook: F,
}

impl<F: FnMut(&mut Simulator, &str, &Value) -> Result<(), DeskFault>> Desk for Hooked<F> {
    fn epoch(&self) -> u64 {
        self.inner.epoch()
    }
    fn proofs(&self) -> Vec<String> {
        self.inner.proofs()
    }
    fn read(&self) -> World {
        self.inner.read()
    }
    fn write(&mut self, key: &str, value: Value) -> Result<(), DeskFault> {
        (self.hook)(&mut self.inner, key, &value)
    }
}

fn hooked<F: FnMut(&mut Simulator, &str, &Value) -> Result<(), DeskFault>>(hook: F) -> Hooked<F> {
    Hooked {
        inner: Simulator::new(),
        hook,
    }
}

#[test]
fn second_screen_failure_reverts_first_and_ambiguous_write() {
    let mut d = hooked(|s, k, v| {
        s.write(k, v.clone())?;
        if k == "right.input" && *v == json!(input_code("right", Host::Mac)) {
            return Err(DeskFault::Io("lost ack".into()));
        }
        Ok(())
    });
    let old = d.read();
    let r = transition(&mut d, Mode::AllMac).unwrap();
    assert_eq!(r.status, Status::RolledBack);
    assert_eq!(old, d.read());
    assert!(!r.attempted.iter().any(|k| k == "mouse"));
}

#[test]
fn hotplug_during_write_does_not_compensate_new_device() {
    let mut d = hooked(|s, k, v| {
        s.write(k, v.clone())?;
        s.epoch += 1;
        Ok(())
    });
    let r = transition(&mut d, Mode::AllMac).unwrap();
    assert_eq!(r.status, Status::RecoveryRequired);
    assert_eq!(r.attempted, ["left.mac"]);
    assert!(r.restored.is_empty());
}

#[test]
fn silent_write_not_success() {
    let mut d = hooked(|_, _, _| Ok(()));
    assert_eq!(
        transition(&mut d, Mode::AllMac).unwrap().status,
        Status::RolledBack
    );
}

#[test]
fn full_verification_checks_other_fields_too() {
    let mut d = hooked(|s, k, v| {
        s.write(k, v.clone())?;
        s.world.insert("internal".into(), json!("unexpected"));
        Ok(())
    });
    assert_eq!(
        transition(&mut d, Mode::AllMac).unwrap().status,
        Status::RecoveryRequired
    );
}

#[test]
fn reject_unknown_snapshot_and_capabilities_even_on_noop() {
    let mut d = Simulator::new();
    d.world.insert("right.input".into(), Value::Null);
    assert!(transition(&mut d, Mode::AllLinux).is_err());
    for missing in PROOFS {
        let mut d = Simulator::new();
        d.proofs.remove(*missing);
        assert!(transition(&mut d, Mode::AllLinux).is_err(), "{missing}");
    }
}

#[test]
fn success_is_simulated_and_explicit_split_does_not_move_hid() {
    let mut d = Simulator::new();
    assert_eq!(
        transition(&mut d, Mode::AllMac).unwrap().status,
        Status::SimulatedVerified
    );
    let r = transition(&mut d, Mode::Split).unwrap();
    assert_eq!(d.world["keyboard"], json!("mac"));
    assert!(!r
        .attempted
        .iter()
        .any(|k| ["mouse", "keyboard", "internal"].contains(&k.as_str())));
}

#[test]
fn incoherent_snapshot_or_float_input_refuses_before_write() {
    for (key, value) in [
        ("right.linux", json!(false)),
        ("left.input", json!(101.0)),
        ("left.mac", json!(true)),
    ] {
        let mut d = Simulator::new();
        d.world.insert(key.into(), value);
        assert!(transition(&mut d, Mode::AllMac).is_err(), "{key}");
    }
}

#[test]
fn transition_result_json_matches_python_shape() {
    let mut d = Simulator::new();
    let r = transition(&mut d, Mode::Split).unwrap();
    let v = serde_json::to_value(&r).unwrap();
    assert_eq!(
        v,
        json!({"status": "simulated-verified", "attempted": ["right.mac", "right.input", "right.linux"], "restored": []})
    );
    assert_eq!(Mode::parse("all-mac").unwrap(), Mode::AllMac);
    assert!(Mode::parse("unexpected").is_err());
}
