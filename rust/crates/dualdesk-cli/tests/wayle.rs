//! Port of tests/test_wayle_widget.py plus the status/toggle behaviour of the
//! old script, with an injected `kvm-switch` runner (no daemon, no hardware).

use dualdesk_cli::wayle::{classify, read_state, status, target, toggle};
use serde_json::{json, Value};
use std::time::Duration;

fn st(kb: &str, mouse: &str) -> Value {
    json!({"kb_location": kb, "mouse_where": mouse})
}

#[test]
fn states() {
    assert_eq!(classify(Some(&st("linux", "linux"))).alt, "linux");
    assert_eq!(classify(Some(&st("mac", "mac"))).alt, "mac");
    assert_eq!(classify(Some(&st("mac", "linux"))).alt, "split");
    assert_eq!(classify(None).alt, "unknown");
    assert_eq!(classify(Some(&json!({}))).alt, "unknown");
    assert_eq!(classify(Some(&json!([1]))).alt, "unknown");
}

#[test]
fn texts_and_tooltips_are_the_pt_br_ui_strings() {
    let i = classify(Some(&st("linux", "linux")));
    assert_eq!(
        (i.text, i.tooltip.as_str()),
        (
            "PC",
            "Teclado, mouse e monitor no PC. Clique para enviar ao Mac."
        )
    );
    let i = classify(Some(&st("mac", "mac")));
    assert_eq!(
        (i.text, i.tooltip.as_str()),
        (
            "Mac",
            "Teclado, mouse e monitor no Mac. Clique para voltar ao PC."
        )
    );
    let i = classify(Some(&st("mac", "linux")));
    assert_eq!(
        (i.text, i.tooltip.as_str()),
        (
            "Misto",
            "Teclado em mac, mouse em linux. Clique leva tudo para o PC."
        )
    );
    let i = classify(None);
    assert_eq!(
        (i.text, i.tooltip.as_str()),
        ("?", "kvm-switch indisponível. Clique não faz nada.")
    );
}

#[test]
fn target_selection() {
    assert_eq!(target("linux"), "mac");
    assert_eq!(target("mac"), "linux");
    assert_eq!(target("split"), "linux");
    assert_eq!(target("unknown"), "linux");
}

type Call = (Vec<String>, Duration);

fn fake<'a>(
    reply: Option<(i32, &'a str)>,
    calls: &'a mut Vec<Call>,
) -> impl FnMut(&[&str], Duration) -> Option<(i32, String)> + 'a {
    move |args, t| {
        calls.push((args.iter().map(|a| a.to_string()).collect(), t));
        reply.map(|(c, o)| (c, o.to_string()))
    }
}

#[test]
fn read_state_requires_exit_zero_and_json() {
    let mut calls = vec![];
    let ok = r#"{"kb_location":"linux","mouse_where":"linux","extra":1}"#;
    assert_eq!(
        read_state(&mut fake(Some((0, ok)), &mut calls)),
        serde_json::from_str::<Value>(ok).ok()
    );
    assert_eq!(calls[0].0, ["status"]);
    for bad in [Some((1, ok)), Some((0, "not json")), Some((0, "")), None] {
        assert_eq!(read_state(&mut fake(bad, &mut vec![])), None, "{bad:?}");
    }
}

#[test]
fn status_json_has_exactly_alt_text_tooltip() {
    let out = status(&mut fake(
        Some((0, r#"{"kb_location":"mac","mouse_where":"mac"}"#)),
        &mut vec![],
    ));
    assert_eq!(
        out,
        json!({"alt": "mac", "text": "Mac", "tooltip": "Teclado, mouse e monitor no Mac. Clique para voltar ao PC."})
    );
    let down = status(&mut fake(None, &mut vec![]));
    assert_eq!(down["alt"], "unknown");
    assert_eq!(down.as_object().unwrap().len(), 3);
    // UI text is printed as UTF-8, not escaped
    assert!(down.to_string().contains("indisponível"));
}

#[test]
fn toggle_moves_to_the_other_host_and_refuses_when_unknown() {
    for (state, want) in [
        (st("linux", "linux"), "mac"),
        (st("mac", "mac"), "linux"),
        (st("mac", "linux"), "linux"),
    ] {
        let mut calls = vec![];
        let body = state.to_string();
        let mut run = |args: &[&str], t: Duration| {
            calls.push((args.iter().map(|a| a.to_string()).collect::<Vec<_>>(), t));
            Some(if args == ["status"] {
                (0, body.clone())
            } else {
                (7, String::new())
            })
        };
        assert_eq!(toggle(&mut run), 7, "exit code of the switch is returned");
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, ["status"]);
        assert_eq!(calls[1].0, [want]);
        assert_eq!(calls[1].1, Duration::from_secs(30));
    }
    let mut calls = vec![];
    assert_eq!(toggle(&mut fake(None, &mut calls)), 1);
    assert_eq!(calls.len(), 1, "unknown state never switches");
}
