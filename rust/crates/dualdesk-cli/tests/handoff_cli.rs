//! `dualdesk handoff --dry-run|--apply` e `dualdesk hid-list`, executando o
//! binário real. Nenhum teste abre dispositivo: o caminho do receptor no plano
//! aponta para um FIFO (abrir para leitura bloquearia -> o teste estouraria o
//! prazo) ou para um caminho inexistente; a listagem usa um sysfs falso.

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_dualdesk");

struct Run {
    code: i32,
    out: Value,
}

fn run(dir: &Path, args: &[&str]) -> Run {
    let mut child = Command::new(BIN)
        .arg("--state-dir")
        .arg(dir.join("state"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdin.take());
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(10) {
            child.kill().unwrap();
            panic!("dualdesk {args:?} bloqueou (abriu o FIFO?)");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let o = child.wait_with_output().unwrap();
    let text = String::from_utf8(o.stdout).unwrap();
    Run {
        code: o.status.code().unwrap_or(-1),
        out: serde_json::from_str(&text).unwrap_or_else(|_| panic!("not JSON: {text:?}")),
    }
}

fn plan(receiver: &str) -> Value {
    json!({
        "version": 1,
        "target": "mac",
        "receiver_path": receiver,
        "devices": {
            "keyboard": {"slot": 1, "wpid": "B367", "channels": {"linux": 2, "mac": 3}},
            "mouse": {"slot": 3, "wpid": "B042", "channels": {"linux": 1, "mac": 2}, "change_host_index": 3},
        },
    })
}

fn write_plan(dir: &Path, v: &Value) -> PathBuf {
    let p = dir.join("plan.json");
    std::fs::File::create(&p)
        .unwrap()
        .write_all(v.to_string().as_bytes())
        .unwrap();
    p
}

fn fifo(dir: &Path) -> PathBuf {
    let p = dir.join("hidraw-fifo");
    assert!(Command::new("mkfifo").arg(&p).status().unwrap().success());
    p
}

#[test]
fn dry_run_prints_device_slot_channel_and_exact_frames_without_opening() {
    let tmp = tempfile::tempdir().unwrap();
    let rx = fifo(tmp.path());
    let p = write_plan(tmp.path(), &plan(rx.to_str().unwrap()));
    let r = run(tmp.path(), &["handoff", "--dry-run", p.to_str().unwrap()]);
    assert_eq!(r.code, 0, "{}", r.out);
    let o = &r.out;
    assert_eq!(o["status"], "dry-run");
    assert_eq!(o["api"], "dualdesk-handoff/v1");
    assert_eq!(o["hardware_confirmed"], false);
    assert_eq!(o["opened"], json!([]));
    assert_eq!(o["frames_sent"], 0);
    assert_eq!(o["receiver_path"], rx.to_str().unwrap());
    assert!(o["apply"].as_str().unwrap().contains("blocked"));
    let steps = o["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    let (m, k) = (&steps[0], &steps[1]);
    assert_eq!(
        (m["device"].as_str(), k["device"].as_str()),
        (Some("mouse"), Some("keyboard"))
    );
    assert_eq!((m["slot"].as_u64(), k["slot"].as_u64()), (Some(3), Some(1)));
    assert_eq!(
        (m["channel"].as_u64(), k["channel"].as_u64()),
        (Some(2), Some(3))
    );
    assert_eq!(
        (m["host_index"].as_u64(), k["host_index"].as_u64()),
        (Some(1), Some(2))
    );
    assert_eq!(
        (m["wpid"].as_str(), k["wpid"].as_str()),
        (Some("B042"), Some("B367"))
    );
    assert_eq!(
        (m["delay_ms"].as_u64(), k["delay_ms"].as_u64()),
        (Some(0), Some(150))
    );
    let hex = |s: &Value| -> Vec<(String, String, String)> {
        s["frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["stage"].as_str().unwrap().into(),
                    f["hex"].as_str().unwrap().into(),
                    f["reply"].as_str().unwrap().into(),
                )
            })
            .collect()
    };
    let t = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    assert_eq!(
        hex(m),
        [
            t("get-feature", "10 03 00 0A 18 14 00", "expected"),
            t("get-host-info", "10 03 03 0A 00 00 00", "expected"),
            t("set-current-host", "10 03 03 1A 01 00 00", "none"),
        ]
    );
    // sem índice conhecido: '??' é resolvido em tempo de execução pelo get-feature
    assert_eq!(
        hex(k),
        [
            t("get-feature", "10 01 00 0A 18 14 00", "expected"),
            t("get-host-info", "10 01 ?? 0A 00 00 00", "expected"),
            t("set-current-host", "10 01 ?? 1A 02 00 00", "none"),
        ]
    );
    assert!(
        !tmp.path().join("state").exists(),
        "dry-run não escreve estado"
    );
}

#[test]
fn dry_run_does_not_require_the_receiver_to_exist() {
    let tmp = tempfile::tempdir().unwrap();
    let p = write_plan(tmp.path(), &plan("/nonexistent/receiver-node"));
    let r = run(tmp.path(), &["handoff", "--dry-run", p.to_str().unwrap()]);
    assert_eq!(r.code, 0, "{}", r.out);
    let mut v = plan("/x");
    v.as_object_mut().unwrap().remove("receiver_path");
    let p = write_plan(tmp.path(), &v);
    let r = run(tmp.path(), &["handoff", "--dry-run", p.to_str().unwrap()]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert_eq!(r.out["receiver_path"], Value::Null);
}

#[test]
fn apply_is_blocked_by_the_physical_gate_with_exit_2() {
    let tmp = tempfile::tempdir().unwrap();
    let rx = fifo(tmp.path());
    let p = write_plan(tmp.path(), &plan(rx.to_str().unwrap()));
    for plan_arg in [p.to_str().unwrap(), "/nonexistent/plan.json"] {
        let r = run(tmp.path(), &["handoff", "--apply", plan_arg]);
        assert_eq!(r.code, 2);
        assert_eq!(r.out["status"], "blocked");
        assert_eq!(r.out["hardware_confirmed"], false);
        let reason = r.out["reason"].as_str().unwrap();
        assert!(reason.contains("physical gate"), "{reason}");
        assert!(reason.contains("docs/hid-transport.md"), "{reason}");
        assert!(reason.contains("nothing was opened"), "{reason}");
    }
}

#[test]
fn handoff_needs_exactly_one_mode_and_one_plan() {
    let tmp = tempfile::tempdir().unwrap();
    let p = write_plan(tmp.path(), &plan("/x/rx"));
    let ps = p.to_str().unwrap();
    for args in [
        vec!["handoff", ps],
        vec!["handoff", "--dry-run", "--apply", ps],
        vec!["handoff", "--dry-run"],
        vec!["handoff", "--dry-run", ps, ps],
    ] {
        let r = run(tmp.path(), &args);
        assert_eq!(r.code, 2, "{args:?}");
        assert!(
            r.out["reason"].as_str().unwrap().contains("usage"),
            "{args:?}"
        );
    }
}

#[test]
fn invalid_plans_are_refused_before_printing_frames() {
    let tmp = tempfile::tempdir().unwrap();
    let mutate: Vec<(&str, Mutation)> = vec![
        (
            "slot",
            Box::new(|v| v["devices"]["mouse"]["slot"] = json!(7)),
        ),
        (
            "slot0",
            Box::new(|v| v["devices"]["mouse"]["slot"] = json!(0)),
        ),
        (
            "channel",
            Box::new(|v| v["devices"]["mouse"]["channels"]["mac"] = json!(4)),
        ),
        (
            "wpid",
            Box::new(|v| v["devices"]["mouse"]["wpid"] = json!("XYZ1")),
        ),
        (
            "index",
            Box::new(|v| v["devices"]["mouse"]["change_host_index"] = json!(0)),
        ),
        ("target", Box::new(|v| v["target"] = json!("windows"))),
        ("version", Box::new(|v| v["version"] = json!(2))),
        ("extra", Box::new(|v| v["swid"] = json!(15))),
        (
            "devkey",
            Box::new(|v| v["devices"]["trackpad"] = v["devices"]["mouse"].clone()),
        ),
        ("nodev", Box::new(|v| v["devices"] = json!({}))),
        (
            "relative",
            Box::new(|v| v["receiver_path"] = json!("hidraw2")),
        ),
    ];
    for (name, f) in mutate {
        let mut v = plan("/x/rx");
        f(&mut v);
        let p = write_plan(tmp.path(), &v);
        let r = run(tmp.path(), &["handoff", "--dry-run", p.to_str().unwrap()]);
        assert_eq!(r.code, 2, "{name}: {}", r.out);
        assert_eq!(r.out["status"], "blocked", "{name}");
        assert!(r.out.get("steps").is_none(), "{name}");
    }
}

type Mutation = Box<dyn Fn(&mut Value)>;

fn fake_sysfs(root: &Path) {
    let dev = root.join("sys/devices/usb1/1-2:1.2/0003:046D:C548.0003");
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(
        dev.join("uevent"),
        "HID_ID=0003:0000046D:0000C548\nHID_NAME=Logitech USB Receiver\nHID_PHYS=usb-1/input2\n",
    )
    .unwrap();
    std::fs::write(
        dev.join("report_descriptor"),
        [0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x10, 0xC0],
    )
    .unwrap();
    let class = root.join("sys/class/hidraw/hidraw2");
    std::fs::create_dir_all(&class).unwrap();
    std::os::unix::fs::symlink(&dev, class.join("device")).unwrap();
}

#[test]
fn hid_list_reads_only_the_given_sysfs_tree() {
    let tmp = tempfile::tempdir().unwrap();
    fake_sysfs(tmp.path());
    let sys = tmp.path().join("sys");
    let r = run(
        tmp.path(),
        &["hid-list", "--sysfs-root", sys.to_str().unwrap()],
    );
    assert_eq!(r.code, 0, "{}", r.out);
    assert_eq!(r.out["status"], "listed");
    assert_eq!(r.out["opened"], json!([]));
    assert_eq!(r.out["hardware_confirmed"], false);
    let nodes = r.out["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0]["node"], "hidraw2");
    assert_eq!(nodes[0]["role"], "receiver");
    assert_eq!(nodes[0]["kind"], "bolt");
    assert_eq!(nodes[0]["hidpp"], true);
    let missing = run(
        tmp.path(),
        &["hid-list", "--sysfs-root", "/nonexistent-sysfs"],
    );
    assert_eq!(missing.code, 2);
}

#[test]
fn hid_list_of_the_real_sysfs_needs_explicit_consent() {
    // não lê /sys: recusa antes, por falta de --consent-read
    let tmp = tempfile::tempdir().unwrap();
    let r = run(tmp.path(), &["hid-list"]);
    assert_eq!(r.code, 2);
    assert!(r.out["reason"].as_str().unwrap().contains("consent"));
}

#[test]
fn doctor_reports_transport_present_but_apply_blocked() {
    let tmp = tempfile::tempdir().unwrap();
    let r = run(tmp.path(), &["doctor"]);
    assert_eq!(r.code, 0);
    let t = r.out["hidpp"]["transport"].as_str().unwrap();
    assert!(t.contains("hidraw") && t.contains("IOHID"), "{t}");
    assert!(r.out["hidpp"]["apply"]
        .as_str()
        .unwrap()
        .contains("blocked"));
}
