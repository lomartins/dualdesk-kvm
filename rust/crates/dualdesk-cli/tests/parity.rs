//! JSON parity with the retired Python CLI. `golden/python-cli.json` holds the
//! exact output (exit code + JSON) the Python implementation printed for the
//! same commands in fresh state directories (captured from commit c971263
//! before the package was deleted). Key order is irrelevant: JSON objects
//! compare as maps.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn run(state: &Path, args: &[String]) -> (i64, Value) {
    let o = Command::new(env!("CARGO_BIN_EXE_dualdesk"))
        .arg("--state-dir")
        .arg(state)
        .args(args)
        .env_remove("SSH_ORIGINAL_COMMAND")
        .output()
        .unwrap();
    let text = String::from_utf8(o.stdout).unwrap();
    (
        i64::from(o.status.code().unwrap_or(-1)),
        serde_json::from_str(&text).unwrap_or_else(|_| panic!("{text:?}")),
    )
}

fn golden() -> Vec<Value> {
    let raw = include_str!("golden/python-cli.json");
    serde_json::from_str(raw).unwrap()
}

#[test]
fn state_commands_print_the_same_json_as_the_python_cli() {
    let t = tempfile::tempdir().unwrap();
    let mut compared = 0;
    for e in golden().iter().filter(|e| e["script"] != -1) {
        let dir = t.path().join(format!("s{}", e["script"]));
        let args: Vec<String> = e["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let (code, out) = run(&dir, &args);
        assert_eq!(
            (code, &out),
            (e["code"].as_i64().unwrap(), &e["out"]),
            "{args:?}"
        );
        compared += 1;
    }
    assert_eq!(compared, 17);
}

#[test]
fn doctor_keeps_every_python_key_and_value() {
    // Rust adds `hidpp` and `video_gate`; every key Python printed must stay
    // with the same value (platform and PATH lookup are host-dependent).
    let g = golden();
    let py = g.iter().find(|e| e["script"] == -1).unwrap();
    let t = tempfile::tempdir().unwrap();
    let (code, out) = run(&t.path().join("unused"), &["doctor".to_string()]);
    assert_eq!(code, py["code"].as_i64().unwrap());
    for (k, v) in py["out"].as_object().unwrap() {
        assert!(out.get(k).is_some(), "missing key {k}");
        if k != "ddcutil_on_path" && k != "platform" {
            assert_eq!(&out[k], v, "{k}");
        }
    }
    assert!(!t.path().join("unused").exists());
}
