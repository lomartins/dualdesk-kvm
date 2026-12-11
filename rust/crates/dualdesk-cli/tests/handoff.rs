//! Troca por encosto na borda, ponta a ponta e offline: amostras sintéticas
//! de cursor -> detector -> gate de vídeo -> ChangeHost nativo (0x1814 fn1)
//! num transporte FALSO em memória. Sem Solaar, sem /dev/hidraw.

use dualdesk_cli::handoff::{replay, Replay};
use dualdesk_core::channels::VideoGate;
use serde_json::{json, Value};

fn input() -> Value {
    let mut samples = vec![json!([0, 3000, 500])];
    samples.extend((1..30).map(|i| json!([20 * i, 3839, 500])));
    json!({
        "config": {
            "version": 1, "profile": "split",
            "edges": [{"id": "linux-right-to-mac", "monitor": "Synthetic Panel SYN0002",
                       "side": "right", "target": "mac", "dwell_ms": 300}],
            "devices": {
                "mouse": {"serial": "5A1E0001", "kind": "mouse", "channels": {"linux": 1, "mac": 2}},
                "keyboard": {"serial": "5A1E0002", "kind": "keyboard", "channels": {"linux": 2, "mac": 3}},
            },
        },
        "monitors": [
            {"name": "SYN-L", "description": "Synthetic Panel SYN0001", "x": 0, "y": 0, "width": 1920,
             "height": 1080, "scale": 1, "transform": 0, "disabled": false},
            {"name": "SYN-R", "description": "Synthetic Panel SYN0002", "x": 1920, "y": 0, "width": 1920,
             "height": 1080, "scale": 1, "transform": 0, "disabled": false},
        ],
        "samples": samples,
    })
}

fn types(r: &Replay) -> Vec<String> {
    r.events
        .iter()
        .map(|e| e["type"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn fire_with_proven_gate_sends_mouse_then_keyboard_and_never_claims_arrival() {
    let r = replay(&input(), VideoGate::NoConcurrentWriter).unwrap();
    assert_eq!(types(&r), ["edge-fire", "change-host", "change-host"]);
    assert_eq!(r.events[0]["t_ms"], 320);
    let (m, k) = (&r.events[1], &r.events[2]);
    assert_eq!(
        (m["device"].as_str(), k["device"].as_str()),
        (Some("mouse"), Some("keyboard"))
    );
    // canais 1-based na config; índice de host 0-based no quadro
    assert_eq!(m["receipt"]["target"], 2);
    assert_eq!(k["receipt"]["target"], 3);
    // fake: features [IRoot, 0x0001, 0x0003, 0x1814] -> índice 3; swid 0x0A
    assert_eq!((m["slot"].as_u64(), k["slot"].as_u64()), (Some(3), Some(1)));
    assert_eq!(m["frame"], json!([0x10, 3, 0x03, 0x1A, 1, 0, 0]));
    assert_eq!(k["frame"], json!([0x10, 1, 0x03, 0x1A, 2, 0, 0]));
    assert!(
        k["t_ms"].as_u64() >= Some(320 + 150),
        "teclado depois do mouse"
    );
    for e in [m, k] {
        assert_eq!(e["receipt"]["status"], "requested");
        assert_eq!(e["receipt"]["arrival"], "unverified");
    }
    assert_eq!(r.hardware, "none: in-memory fake transport");
}

#[test]
fn fire_without_proven_gate_fails_closed_and_sends_nothing() {
    for gate in [VideoGate::Unknown, VideoGate::ConcurrentWriter] {
        let r = replay(&input(), gate).unwrap();
        assert_eq!(types(&r), ["edge-fire", "blocked"]);
        assert!(r.events[1]["reason"].as_str().unwrap().contains("video"));
        assert_eq!(r.frames_sent, 0);
    }
}

#[test]
fn parked_cursor_or_full_profile_sends_nothing() {
    let mut parked = input();
    parked["samples"] = json!((0..100)
        .map(|i| json!([20 * i, 3839, 500]))
        .collect::<Vec<_>>());
    let mut full = input();
    full["config"]["profile"] = json!("full");
    for v in [parked, full] {
        let r = replay(&v, VideoGate::NoConcurrentWriter).unwrap();
        assert!(r.events.iter().all(|e| e["type"] != "change-host"));
        assert_eq!(r.frames_sent, 0);
    }
}

#[test]
fn json_api_is_versioned_and_stable() {
    let r = replay(&input(), VideoGate::NoConcurrentWriter).unwrap();
    let v = serde_json::to_value(&r).unwrap();
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "api",
            "events",
            "frames_sent",
            "hardware",
            "hardware_confirmed"
        ]
    );
    assert_eq!(v["api"], "dualdesk-events/v1");
    assert_eq!(v["hardware_confirmed"], false);
}
