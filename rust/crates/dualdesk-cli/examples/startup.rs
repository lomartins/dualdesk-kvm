//! Cold-start micro benchmark (std::time only): spawns a binary many times and
//! reports wall time per invocation. Used to compare the release binary with
//! other commands, e.g.
//!   cargo run --release -p dualdesk-cli --example startup -- target/release/dualdesk 200
//!   cargo run --release -p dualdesk-cli --example startup -- --cmd "python3 -B -m dualdesk" 50 status,plan
//! Cases: `status` (fresh state dir), `plan`, `wayle status` (no daemon on a
//! scrubbed PATH, so it measures process start + the failed lookup).

use std::process::{Command, Stdio};
use std::time::Instant;

fn stats(mut us: Vec<f64>) -> (f64, f64, f64) {
    us.sort_by(f64::total_cmp);
    let n = us.len();
    (us[n / 2], us[n * 95 / 100], us[0])
}

fn main() {
    let mut args = std::env::args().skip(1);
    let first = args
        .next()
        .unwrap_or_else(|| "target/release/dualdesk".into());
    let (program, prefix): (String, Vec<String>) = if first == "--cmd" {
        let cmd = args.next().expect("--cmd needs a command line");
        let mut parts = cmd.split_whitespace().map(String::from);
        (parts.next().expect("empty --cmd"), parts.collect())
    } else {
        (first, vec![])
    };
    let runs: usize = args.next().map_or(200, |n| n.parse().expect("run count"));
    let only: Option<Vec<String>> = args
        .next()
        .map(|list| list.split(',').map(String::from).collect());
    let tmp = std::env::temp_dir().join(format!("dualdesk-startup-{}", std::process::id()));
    let state = tmp.join("state");
    let empty_path = tmp.join("bin");
    std::fs::create_dir_all(&empty_path).expect("tempdir");
    let cases: [(&str, Vec<String>); 3] = [
        (
            "status",
            vec![
                "--state-dir".into(),
                state.display().to_string(),
                "status".into(),
            ],
        ),
        ("plan", vec!["plan".into(), "split".into()]),
        ("wayle status", vec!["wayle".into(), "status".into()]),
    ];
    for (name, case) in cases {
        if only.as_ref().is_some_and(|o| !o.iter().any(|n| n == name)) {
            continue;
        }
        let argv: Vec<&String> = prefix.iter().chain(case.iter()).collect();
        let mut samples = Vec::with_capacity(runs);
        for i in 0..runs + 5 {
            let started = Instant::now();
            let mut cmd = Command::new(&program);
            cmd.args(&argv).env("PYTHONDONTWRITEBYTECODE", "1");
            if name == "wayle status" {
                cmd.env("PATH", &empty_path); // no kvm-switch on PATH
            }
            let status = cmd
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .expect("spawn");
            let us = started.elapsed().as_secs_f64() * 1e6;
            assert!(status.code().is_some(), "{name}: killed by signal");
            if i >= 5 {
                samples.push(us);
            }
        }
        let (median, p95, min) = stats(samples);
        println!("{name:<13} n={runs} median={median:.0} us p95={p95:.0} us min={min:.0} us");
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
