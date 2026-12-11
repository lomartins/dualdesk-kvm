//! `dualdesk wayle status|toggle`: native replacement for the old
//! `scripts/linux/dualdesk-wayle` Python script (Wayle custom module).
//!
//! `status` is read-only: it asks the `kvm-switch` daemon CLI for its JSON
//! status and classifies it. `toggle` hands everything to the other host
//! through `kvm-switch mac|linux`, the only path that touches hardware today.
//! DualDesk's own `apply` stays blocked behind the physical gates.
//! Tooltips are user-facing UI strings and stay pt-BR.

use serde_json::{json, Value};
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Result of running `kvm-switch <args>`: `(exit code, stdout)`, or `None`
/// when the binary is missing, cannot be waited on, or times out.
pub type Runner<'a> = dyn FnMut(&[&str], Duration) -> Option<(i32, String)> + 'a;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indicator {
    pub alt: &'static str,
    pub text: &'static str,
    pub tooltip: String,
}

const STATUS_TIMEOUT: Duration = Duration::from_secs(6);
const SWITCH_TIMEOUT: Duration = Duration::from_secs(30);

/// Classifies a `kvm-switch status` document (`None` = unavailable).
pub fn classify(status: Option<&Value>) -> Indicator {
    let field = |k: &str| status.and_then(|s| s.get(k)).and_then(Value::as_str);
    let nonempty = status
        .and_then(Value::as_object)
        .is_some_and(|o| !o.is_empty());
    if !nonempty {
        return Indicator {
            alt: "unknown",
            text: "?",
            tooltip: "kvm-switch indisponível. Clique não faz nada.".into(),
        };
    }
    let (kb, mouse) = (field("kb_location"), field("mouse_where"));
    match (kb, mouse) {
        (Some("linux"), Some("linux")) => Indicator {
            alt: "linux",
            text: "PC",
            tooltip: "Teclado, mouse e monitor no PC. Clique para enviar ao Mac.".into(),
        },
        (Some("mac"), Some("mac")) => Indicator {
            alt: "mac",
            text: "Mac",
            tooltip: "Teclado, mouse e monitor no Mac. Clique para voltar ao PC.".into(),
        },
        _ => Indicator {
            alt: "split",
            text: "Misto",
            tooltip: format!(
                "Teclado em {}, mouse em {}. Clique leva tudo para o PC.",
                kb.unwrap_or("?"),
                mouse.unwrap_or("?")
            ),
        },
    }
}

/// Host that `toggle` sends everything to from the given state.
pub fn target(alt: &str) -> &'static str {
    if alt == "linux" {
        "mac"
    } else {
        "linux"
    }
}

pub fn read_state(run: &mut Runner) -> Option<Value> {
    match run(&["status"], STATUS_TIMEOUT)? {
        (0, out) => serde_json::from_str(&out).ok(),
        _ => None,
    }
}

/// `{"alt","text","tooltip"}` for the Wayle module.
pub fn status(run: &mut Runner) -> Value {
    let i = classify(read_state(run).as_ref());
    json!({"alt": i.alt, "text": i.text, "tooltip": i.tooltip})
}

/// Exit code of `toggle`: 1 when the state is unknown, else the child's.
pub fn toggle(run: &mut Runner) -> i32 {
    let i = classify(read_state(run).as_ref());
    if i.alt == "unknown" {
        return 1;
    }
    run(&[target(i.alt)], SWITCH_TIMEOUT).map_or(1, |(code, _)| code)
}

/// Real runner: `kvm-switch` from `PATH`, killed after the deadline.
pub fn kvm_switch(args: &[&str], timeout: Duration) -> Option<(i32, String)> {
    let mut child = Command::new("kvm-switch")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    // Drain on a thread so a chatty child cannot block on a full pipe.
    let reader = std::thread::spawn(move || {
        let mut out = String::new();
        let _ = stdout.read_to_string(&mut out);
        out
    });
    let deadline = Instant::now() + timeout;
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(-1),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    Some((code, reader.join().ok()?))
}

/// Entry point for `dualdesk wayle ...` (argv without the `wayle` word).
pub fn main(argv: &[String]) -> i32 {
    match argv.first().map(String::as_str).unwrap_or("status") {
        "status" if argv.len() <= 1 => {
            println!("{}", status(&mut kvm_switch));
            0
        }
        "toggle" if argv.len() == 1 => toggle(&mut kvm_switch),
        _ => {
            eprintln!("usage: dualdesk wayle [status|toggle]");
            64
        }
    }
}
