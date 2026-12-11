//! Fixa o contrato JSON de estado/eventos para qualquer casca (Rust UI ou
//! SwiftUI). Mudar uma chave aqui é quebra de API: exige versão nova.

use dualdesk_core::channels::VideoGate;
use dualdesk_core::edge::{locate_edge, Detector, EdgeConfig};
use dualdesk_core::ledger::Ledger;
use dualdesk_core::model::Mode;
use serde_json::{json, Value};

fn keys(v: &Value) -> Vec<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn state_json_keys_are_pinned() {
    let t = tempfile::tempdir().unwrap();
    let mut l = Ledger::open(&t.path().join("s")).unwrap();
    let empty = l.status();
    let want = [
        "desk",
        "hardware_confirmed",
        "last",
        "mode",
        "revision",
        "source",
        "status",
    ];
    assert_eq!(keys(&empty), want);
    assert_eq!(empty["desk"], Value::Null);
    let s = l.simulate(Mode::Split).unwrap();
    assert_eq!(keys(&s), want);
    assert_eq!(keys(&s["desk"]), ["keyboard", "left", "mouse", "right"]);
    assert_eq!(s["source"], "synthetic");
    assert_eq!(s["hardware_confirmed"], false);
}

#[test]
fn detector_and_gate_json_are_pinned() {
    let cfg = json!({"version": 1, "profile": "split",
        "edges": [{"id": "e", "monitor": "M", "side": "right", "target": "mac"}],
        "devices": {"mouse": {"serial": "00000001", "kind": "mouse", "channels": {"linux": 1, "mac": 2}},
                    "keyboard": {"serial": "00000002", "kind": "keyboard", "channels": {"linux": 2, "mac": 3}}}});
    let c = EdgeConfig::load(&cfg).unwrap();
    let mons = json!([{"name": "A", "description": "M", "x": 0, "y": 0, "width": 100, "height": 100,
                       "scale": 1, "transform": 0, "disabled": false}]);
    let d = Detector::new(c.edges[0].clone(), locate_edge(&c.edges[0], &mons).unwrap());
    let snap = serde_json::to_value(d.snapshot()).unwrap();
    assert_eq!(
        keys(&snap),
        ["dwell_since", "edge", "fired_at", "last_t", "state"]
    );
    assert_eq!(snap["state"], "wait-interior");
    assert_eq!(json!(VideoGate::default()), "unknown");
    assert_eq!(json!(VideoGate::NoConcurrentWriter), "no-concurrent-writer");
}
