//! Port 1:1 de tests/test_events.py, mais o gate de vídeo pedido para o Rust.

use dualdesk_core::channels::{ChannelMap, VideoGate};
use dualdesk_core::events::{arm, consume, Clock};
use dualdesk_core::ledger::Ledger;
use dualdesk_core::model::{Mode, Simulator};
use serde_json::{json, Value};

fn cfg() -> Value {
    json!({
        "enabled": true,
        "channels": {"keyboard": {"linux": 2, "mac": 3}, "mouse": {"linux": 1, "mac": 2}},
    })
}

fn clock(wall: f64, mono: f64, local: &str) -> Clock {
    Clock {
        wall,
        mono,
        local: local.into(),
    }
}

struct Fx {
    _tmp: tempfile::TempDir,
    l: Ledger,
}

fn setup() -> Fx {
    let tmp = tempfile::tempdir().unwrap();
    let mut l = Ledger::open(&tmp.path().join("desk")).unwrap();
    l.simulate(Mode::Split).unwrap();
    Fx { _tmp: tmp, l }
}

impl Fx {
    fn arm(&mut self, host: &str) -> Value {
        arm(
            &mut self.l,
            &cfg(),
            host,
            "source-boot",
            &clock(100.0, 10.0, "local-boot"),
        )
        .unwrap()["window"]
            .clone()
    }

    fn envelope(&mut self, host: &str, seq: u64) -> Value {
        let c = cfg();
        let mut e = json!({
            "type": "kb_arrived",
            "host": host,
            "kb_channel": c["channels"]["keyboard"][host],
            "mouse_channel": c["channels"]["mouse"][host],
        });
        if host == "linux" {
            for (k, v) in [
                ("mouse_online", json!(false)),
                ("monitor_input", json!(255)),
                ("monitor_confirmed", json!(true)),
                ("seq", json!(seq)),
                ("ts", json!(101.0)),
            ] {
                e[k] = v;
            }
        } else {
            e["mouse_present"] = json!(true);
        }
        json!({"window": self.arm(host), "boot": "source-boot", "seq": seq, "ts": 101.0, "event": e})
    }

    fn send_at(&mut self, e: &Value, c: Clock) -> Result<Value, dualdesk_core::Blocked> {
        consume(&mut self.l, &cfg(), e, &c, VideoGate::NoConcurrentWriter)
    }

    fn send(&mut self, e: &Value) -> Result<Value, dualdesk_core::Blocked> {
        self.send_at(e, clock(101.0, 11.0, "local-boot"))
    }
}

#[test]
fn split_both_directions_never_calls_video() {
    let mut f = setup();
    let rev_before_video = f.l.data.rev;
    for host in ["mac", "linux"] {
        let e = f.envelope(host, 1);
        let r = f.send(&e).unwrap();
        assert_eq!(r["action"], "mouse-follow");
        assert_eq!(f.l.data.world["mouse"], host);
        assert_eq!(f.l.status()["mode"], "split");
        // sem caminho de vídeo: o mundo dos painéis segue o de split
        let w = &f.l.data.world;
        assert_eq!(w["left.input"], json!(101));
        assert_eq!(w["right.input"], json!(111));
        assert_eq!(
            r["last"],
            json!({"action": "mouse-follow", "channel": cfg()["channels"]["mouse"][host]})
        );
    }
    assert!(f.l.data.rev > rev_before_video);
}

#[test]
fn totals_follow_only_explicitly_mapped_peer() {
    let mut f = setup();
    f.l.simulate(Mode::AllLinux).unwrap();
    let e = f.envelope("mac", 1);
    let r = f.send(&e).unwrap();
    assert_eq!(r["mode"], "all-mac");
    assert_eq!(r["action"], "follow-profile");
}

#[test]
fn duplicate_sequence_rejected_even_in_new_window() {
    let mut f = setup();
    let e = f.envelope("mac", 1);
    f.send(&e).unwrap();
    let e = f.envelope("mac", 1);
    assert!(f.send(&e).is_err());
}

#[test]
fn stale_before_window_and_new_revision_fail() {
    let mut f = setup();
    for c in [
        clock(120.0, 30.0, "local-boot"),
        clock(101.0, 11.0, "other-boot"),
        clock(99.0, 11.0, "local-boot"),
    ] {
        let e = f.envelope("mac", 1);
        assert!(f.send_at(&e, c).is_err());
    }
    let e = f.envelope("mac", 1);
    f.l.simulate(Mode::Split).unwrap();
    assert!(f.send(&e).is_err());
    let mut e = f.envelope("mac", 1);
    e["ts"] = json!(99.0);
    assert!(f.send(&e).is_err());
}

#[test]
fn unknown_mismatched_unmapped_or_disabled_refused() {
    let mut f = setup();
    for (k, v) in [
        ("type", json!("want")),
        ("host", json!("windows")),
        ("kb_channel", json!(1)),
        ("mouse_channel", Value::Null),
        ("kb_channel", json!(true)),
    ] {
        let mut e = f.envelope("mac", 1);
        e["event"][k] = v;
        assert!(f.send(&e).is_err(), "{k}");
    }
    let mut off = cfg();
    off["enabled"] = json!(false);
    assert!(arm(&mut f.l, &off, "mac", "boot", &clock(100.0, 10.0, "x")).is_err());
}

// ---- Extra (Rust): gate "sem escritor de vídeo concorrente" -----------------

#[test]
fn arrival_without_proven_video_gate_fails_closed_and_keeps_ledger() {
    for gate in [VideoGate::Unknown, VideoGate::ConcurrentWriter] {
        let mut f = setup();
        let e = f.envelope("mac", 1);
        let before = f.l.data.clone();
        let r = consume(
            &mut f.l,
            &cfg(),
            &e,
            &clock(101.0, 11.0, "local-boot"),
            gate,
        );
        assert!(r.is_err(), "{gate:?}");
        assert_eq!(f.l.data, before, "nothing consumed or written");
        // a mesma janela ainda serve quando o gate for provado
        assert_eq!(f.send(&e).unwrap()["action"], "mouse-follow");
    }
}

#[test]
fn channel_maps_are_independent_strict_and_unique() {
    let m = ChannelMap::from_value(&cfg()["channels"]).unwrap();
    assert_eq!((m.keyboard.linux, m.keyboard.mac), (2, 3));
    assert_eq!((m.mouse.linux, m.mouse.mac), (1, 2));
    for bad in [
        json!({"keyboard": {"linux": 1, "mac": 1}, "mouse": {"linux": 1, "mac": 2}}),
        json!({"keyboard": {"linux": 0, "mac": 1}, "mouse": {"linux": 1, "mac": 2}}),
        json!({"keyboard": {"linux": 4, "mac": 1}, "mouse": {"linux": 1, "mac": 2}}),
        json!({"keyboard": {"linux": 1.0, "mac": 2}, "mouse": {"linux": 1, "mac": 2}}),
        json!({"keyboard": {"linux": 1}, "mouse": {"linux": 1, "mac": 2}}),
        json!({"keyboard": {"linux": 1, "mac": 2, "bsd": 3}, "mouse": {"linux": 1, "mac": 2}}),
        json!({"keyboard": {"linux": 1, "mac": 2}}),
        json!({"keyboard": {"linux": 1, "mac": 2}, "mouse": {"linux": 1, "mac": 2}, "pen": {}}),
    ] {
        assert!(ChannelMap::from_value(&bad).is_err(), "{bad}");
    }
    let with_windows =
        json!({"keyboard": {"linux": 1, "mac": 2, "windows": 3}, "mouse": {"linux": 1, "mac": 2}});
    assert_eq!(
        ChannelMap::from_value(&with_windows)
            .unwrap()
            .keyboard
            .windows,
        Some(3)
    );
    let _ = Simulator::new();
}
