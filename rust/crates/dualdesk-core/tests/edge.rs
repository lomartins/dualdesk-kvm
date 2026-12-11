//! Port 1:1 de tests/test_edge.py (borda, commit 60533b1, SPEC-COMPORTAMENTO §2–§4).

use dualdesk_core::edge::{locate_edge, Detector, Edge, EdgeConfig, Fire};
use serde_json::{json, Value};

fn monitors() -> Value {
    json!([
        {"name": "SYN-L", "description": "Synthetic Panel SYN0001", "x": 0, "y": 0,
         "width": 1920, "height": 1080, "scale": 1, "transform": 0, "disabled": false},
        {"name": "SYN-R", "description": "Synthetic Panel SYN0002", "x": 1920, "y": 0,
         "width": 1920, "height": 1080, "scale": 1, "transform": 0, "disabled": false},
    ])
}

fn cfg() -> Value {
    json!({
        "version": 1,
        "profile": "split",
        "edges": [{
            "id": "linux-right-to-mac", "monitor": "Synthetic Panel SYN0002",
            "side": "right", "target": "mac", "band_px": 2, "rearm_px": 64, "dwell_ms": 300,
        }],
        "devices": {
            "mouse": {"serial": "5A1E0001", "kind": "mouse", "channels": {"linux": 1, "mac": 2}},
            "keyboard": {"serial": "5A1E0002", "kind": "keyboard", "channels": {"linux": 2, "mac": 3}},
        },
    })
}

fn cfg_with(key: &str, v: Value) -> Value {
    let mut c = cfg();
    c[key] = v;
    c
}

fn edge0(c: &Value) -> Edge {
    EdgeConfig::load(c).unwrap().edges[0].clone()
}

// ---- Config (C1–C3) ----------------------------------------------------------

#[test]
fn default_has_no_edge() {
    let c = EdgeConfig::load(&cfg_with("edges", json!([]))).unwrap();
    assert!(c.edges.is_empty());
    assert!(!c.active());
    assert_eq!(
        c.inactive_reason(),
        Some("nenhuma borda configurada (padrão)")
    );
    // C-base
    let base = EdgeConfig::load(&cfg()).unwrap();
    assert!(base.active());
    assert_eq!(base.inactive_reason(), None);
}

#[test]
fn full_profile_disables_edge() {
    let c = EdgeConfig::load(&cfg_with("profile", json!("full"))).unwrap();
    assert!(!c.active());
    assert!(c.inactive_reason().unwrap().contains("full"));
}

#[test]
fn rejects_ambiguous_or_unsafe_maps() {
    let mut bad = Vec::new();
    let mut c = cfg();
    c["devices"]["mouse"]["channels"] = json!({"linux": 1, "mac": 1});
    bad.push(c);
    let mut c = cfg();
    c["devices"]["keyboard"]["serial"] = c["devices"]["mouse"]["serial"].clone();
    bad.push(c);
    let mut c = cfg();
    c["devices"]["mouse"]["serial"] = json!("mouse");
    bad.push(c);
    let mut c = cfg();
    c["devices"]["mouse"]["channels"]["mac"] = json!(true);
    bad.push(c);
    let mut c = cfg();
    c["devices"]["mouse"]["channels"]["mac"] = json!(4);
    bad.push(c);
    let mut c = cfg();
    c["edges"][0]["target"] = json!("linux");
    bad.push(c);
    let mut c = cfg();
    c["edges"][0]["extra"] = json!(1);
    bad.push(c);
    let mut c = cfg();
    c["edges"][0]["dwell_ms"] = json!(20);
    bad.push(c);
    let mut c = cfg();
    c["devices"].as_object_mut().unwrap().remove("keyboard");
    bad.push(c);
    bad.push(cfg_with("profile", json!("maybe")));
    assert_eq!(bad.len(), 10);
    for item in bad {
        assert!(EdgeConfig::load(&item).is_err(), "{item}");
    }
}

// ---- Layout (G1–G4) ----------------------------------------------------------

#[test]
fn edge_on_outer_boundary() {
    let geo = locate_edge(&edge0(&cfg()), &monitors()).unwrap();
    assert_eq!(geo.line, 3840);
    assert_eq!((geo.lo, geo.hi), (0, 1080));
}

#[test]
fn shared_edge_is_rejected() {
    let mut c = cfg();
    c["edges"][0]["monitor"] = json!("Synthetic Panel SYN0001");
    let err = locate_edge(&edge0(&c), &monitors()).unwrap_err();
    assert!(err.0.contains("boundary"), "{err}");
}

#[test]
fn missing_duplicate_or_disabled_monitor_is_rejected() {
    let edge = edge0(&cfg());
    let m = monitors();
    let mut x = m[1].clone();
    x["name"] = json!("SYN-X");
    x["x"] = json!(4000);
    let dup = json!([m[0], m[1], x]);
    let mut off1 = m[1].clone();
    off1["disabled"] = json!(true);
    let off = json!([m[0], off1]);
    for mons in [json!([m[0]]), dup, off] {
        assert!(locate_edge(&edge, &mons).is_err(), "{mons}");
    }
}

#[test]
fn scaled_and_rotated_logical_extent() {
    let m = monitors();
    let mut r = m[1].clone();
    r["scale"] = json!(1.5);
    r["transform"] = json!(1);
    let geo = locate_edge(&edge0(&cfg()), &json!([m[0], r])).unwrap();
    assert_eq!(geo.line, 1920 + 720);
    assert_eq!((geo.lo, geo.hi), (0, 1280));
}

// ---- Detection (D1–D7) -------------------------------------------------------

fn det() -> Detector {
    let e = edge0(&cfg());
    let g = locate_edge(&e, &monitors()).unwrap();
    Detector::new(e, g)
}

fn run_path(d: &mut Detector, points: &[(u64, i64, i64)]) -> Vec<(u64, Fire)> {
    points
        .iter()
        .filter_map(|&(t, x, y)| d.sample(t, x, y).unwrap().map(|f| (t, f)))
        .collect()
}

#[test]
fn entry_from_interior_then_dwell_fires_once() {
    let mut d = det();
    let mut path = vec![(0, 3000, 500)];
    path.extend((1..30).map(|i| (20 * i, 3839, 500)));
    assert_eq!(run_path(&mut d, &path), vec![(320, Fire)]);
}

#[test]
fn cursor_already_parked_at_edge_never_fires() {
    let mut d = det();
    let path: Vec<_> = (0..200).map(|i| (20 * i, 3839, 500)).collect();
    assert!(run_path(&mut d, &path).is_empty());
}

#[test]
fn short_touch_debounced() {
    let mut d = det();
    let mut path = vec![(0, 3000, 500)];
    for k in 0..5 {
        let base = 1000 * k;
        path.extend((1..10).map(|i| (base + 20 * i, 3839, 500)));
        path.push((base + 200, 3830, 500));
    }
    assert!(run_path(&mut d, &path).is_empty());
}

#[test]
fn sample_gap_restarts_dwell() {
    let mut d = det();
    let path = [
        (0, 3000, 500),
        (20, 3839, 500),
        (40, 3839, 500),
        (400, 3839, 500),
    ];
    assert!(run_path(&mut d, &path).is_empty());
    let more: Vec<_> = (1..16).map(|i| (400 + 20 * i, 3839, 500)).collect();
    assert_eq!(run_path(&mut d, &more), vec![(700, Fire)]);
}

#[test]
fn latch_requires_interior_rearm_and_cooldown() {
    let mut d = det();
    let mut t = 0u64;
    let mut at = |d: &mut Detector, x: i64, step: u64| {
        t += step;
        d.sample(t, x, 500).unwrap()
    };
    at(&mut d, 3000, 20);
    let fired = (0..20).filter(|_| at(&mut d, 3839, 20).is_some()).count();
    assert_eq!(fired, 1);
    // só balança perto da borda: sem rearm, sem segundo disparo
    for _ in 0..50 {
        for x in [3830, 3839] {
            assert_eq!(at(&mut d, x, 20), None);
        }
    }
    // sair além de rearm_px rearma só depois do cooldown
    at(&mut d, 3700, 20);
    for _ in 0..20 {
        assert_eq!(at(&mut d, 3839, 20), None);
    }
    at(&mut d, 3700, 3000);
    let fired = (0..20).filter(|_| at(&mut d, 3839, 20).is_some()).count();
    assert_eq!(fired, 1);
}

#[test]
fn outside_span_or_other_monitor_does_not_fire() {
    let mut d = det();
    let mut path = vec![(0, 3000, 500)];
    path.extend((1..40).map(|i| (20 * i, 3839, 1200)));
    path.extend((1..40).map(|i| (900 + 20 * i, 1919, 500)));
    assert!(run_path(&mut d, &path).is_empty());
}

#[test]
fn out_of_order_sample_resets() {
    let mut d = det();
    assert_eq!(d.sample(0, 3000, 500).unwrap(), None);
    assert_eq!(d.sample(100, 3839, 500).unwrap(), None);
    let before = d.snapshot();
    assert!(d.sample(50, 3839, 500).is_err());
    assert_eq!(d.snapshot(), before, "Blocked sem alterar o estado");
}

// ---- OtherSides (G5, G6, D8) — "teste depois" na referência ----------------

fn edge_at(monitor: &str, side: &str) -> Edge {
    let mut c = cfg();
    c["edges"][0]["monitor"] = json!(monitor);
    c["edges"][0]["side"] = json!(side);
    edge0(&c)
}

#[test]
fn geometry_per_side() {
    for (mon, side, line, span) in [
        ("Synthetic Panel SYN0001", "left", 0, (0, 1080)),
        ("Synthetic Panel SYN0001", "top", 0, (0, 1920)),
        ("Synthetic Panel SYN0002", "bottom", 1080, (1920, 3840)),
    ] {
        let geo = locate_edge(&edge_at(mon, side), &monitors()).unwrap();
        assert_eq!(geo.line, line, "{side}");
        assert_eq!((geo.lo, geo.hi), span, "{side}");
    }
}

#[test]
fn shared_right_left_edges_rejected() {
    for (mon, side) in [
        ("Synthetic Panel SYN0002", "left"),
        ("Synthetic Panel SYN0001", "right"),
    ] {
        assert!(
            locate_edge(&edge_at(mon, side), &monitors()).is_err(),
            "{side}"
        );
    }
}

#[test]
fn dwell_fires_on_each_side() {
    for (mon, side, inner, at_edge) in [
        ("Synthetic Panel SYN0001", "left", (900, 500), (0, 500)),
        ("Synthetic Panel SYN0001", "top", (900, 500), (900, 0)),
        (
            "Synthetic Panel SYN0002",
            "bottom",
            (2500, 500),
            (2500, 1079),
        ),
    ] {
        let e = edge_at(mon, side);
        let g = locate_edge(&e, &monitors()).unwrap();
        let mut d = Detector::new(e, g);
        d.sample(0, inner.0, inner.1).unwrap();
        let fired: Vec<bool> = (1..30)
            .map(|i| d.sample(20 * i, at_edge.0, at_edge.1).unwrap().is_some())
            .collect();
        assert_eq!(fired.iter().filter(|f| **f).count(), 1, "{side}");
        assert_eq!(fired.iter().position(|f| *f), Some(15), "{side}: t=320 ms");
    }
}
