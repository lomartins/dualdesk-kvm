//! Exercises the CLI in-process with two synthetic arrivals (no SSH, no
//! hardware): `simulate split`, then for each host `window` + `event`, and
//! checks the receipt. Run: `cargo run -p dualdesk-cli --example replay`

use dualdesk_cli::cli::run;
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

fn call(base: &[String], args: &[&str], msg: Option<&Value>) -> Value {
    let argv: Vec<String> = base
        .iter()
        .cloned()
        .chain(args.iter().map(|a| a.to_string()))
        .collect();
    let stdin = msg.map(Value::to_string).unwrap_or_default();
    let (code, out) = run(&argv, &mut stdin.as_bytes());
    assert_eq!(code, 0, "{args:?} -> {out}");
    out
}

fn main() {
    let tmp = std::env::temp_dir().join(format!("dualdesk-replay-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).expect("tempdir");
    let cfg = tmp.join("channels.json");
    let channels = json!({
        "enabled": true,
        "video_gate": "no-concurrent-writer",
        "channels": {"keyboard": {"linux": 2, "mac": 3}, "mouse": {"linux": 1, "mac": 2}},
    });
    std::fs::write(&cfg, channels.to_string()).expect("write config");
    let base: Vec<String> = [
        "--state-dir",
        tmp.join("state").to_str().expect("utf-8 path"),
        "--config",
        cfg.to_str().expect("utf-8 path"),
    ]
    .map(String::from)
    .to_vec();

    call(&base, &["simulate", "split"], None);
    for (host, kb, mouse) in [("mac", 3, 2), ("linux", 2, 1)] {
        let token = call(&base, &["window", host, "test-boot"], None)["window"].clone();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_secs_f64();
        let mut ev =
            json!({"type": "kb_arrived", "host": host, "kb_channel": kb, "mouse_channel": mouse});
        if host == "linux" {
            ev["seq"] = json!(1);
            ev["ts"] = json!(stamp);
            ev["mouse_online"] = json!(false);
        } else {
            ev["mouse_present"] = json!(true);
        }
        let msg = json!({"event": ev, "window": token, "boot": "test-boot", "seq": 1, "ts": stamp});
        let r = call(&base, &["event"], Some(&msg));
        assert!(
            r["action"] == "mouse-follow"
                && r["mode"] == "split"
                && r["hardware_confirmed"] == false,
            "unexpected preview receipt: {r}"
        );
        println!("{host} {} {} {}", r["action"], r["mode"], r["source"]);
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
