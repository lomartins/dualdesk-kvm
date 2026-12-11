//! Read-only hardware probes behind explicit local consent (`probe-input`,
//! `probe-layout`). Ports dualdesk/ddc.py (runner) and dualdesk/quartz.py
//! (CoreGraphics inventory). There is intentionally no write path.

use dualdesk_core::observe::PanelRow;
use dualdesk_core::Blocked;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAX_OUTPUT: u64 = 64 * 1024;

pub type DdcRunner = Box<dyn FnMut(&[String]) -> Result<String, Blocked>>;
pub type Inventory = Box<dyn FnMut() -> Result<Vec<PanelRow>, Blocked>>;

/// Everything a probe touches, injectable so tests never reach hardware.
pub struct Hooks {
    /// DRM sysfs root searched for the connector (`/sys/class/drm`).
    pub drm_root: PathBuf,
    /// Runs the targeted `ddcutil getvcp` and returns its stdout.
    pub ddc: DdcRunner,
    /// Lists the online displays (CoreGraphics on macOS).
    pub inventory: Inventory,
}

impl Hooks {
    pub fn system() -> Hooks {
        Hooks {
            drm_root: PathBuf::from("/sys/class/drm"),
            ddc: Box::new(|argv| {
                if !cfg!(target_os = "linux") {
                    return Err(Blocked::new("probe requires Linux DRM"));
                }
                read_tool(argv)
            }),
            inventory: Box::new(system_inventory),
        }
    }
}

/// Runs a read-only tool with a scrubbed environment and a deadline; any
/// non-zero exit, stderr output or timeout is a refusal (no retry).
pub fn read_tool_with(argv: &[String], timeout: Duration) -> Result<String, Blocked> {
    let failed = || Blocked::new("targeted GET failed; no retry");
    let (program, args) = argv.split_first().ok_or_else(failed)?;
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| failed())?;
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(p) = pipe {
                let _ = p.take(MAX_OUTPUT).read_to_end(&mut buf);
            }
            buf
        })
    };
    let out = drain(child.stdout.take().map(|p| Box::new(p) as _));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as _));
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(failed());
            }
        }
    };
    let (out, err) = (
        out.join().map_err(|_| failed())?,
        err.join().map_err(|_| failed())?,
    );
    if !status.success() || !err.iter().all(u8::is_ascii_whitespace) {
        return Err(failed());
    }
    String::from_utf8(out).map_err(|_| failed())
}

pub fn read_tool(argv: &[String]) -> Result<String, Blocked> {
    read_tool_with(argv, Duration::from_secs(5))
}

#[cfg(any(target_os = "macos", dualdesk_macos_check))]
fn system_inventory() -> Result<Vec<PanelRow>, Blocked> {
    dualdesk_transport::quartz::online()
        .map_err(|e| Blocked::new(e.to_string()))
        .map(|rows| {
            rows.into_iter()
                .map(|r| PanelRow {
                    id: r.id,
                    builtin: r.builtin,
                    vendor: r.vendor,
                    model: r.model,
                    serial: r.serial,
                    active: r.active,
                    asleep: r.asleep,
                    wide: r.wide,
                    high: r.high,
                })
                .collect()
        })
}

#[cfg(not(any(target_os = "macos", dualdesk_macos_check)))]
fn system_inventory() -> Result<Vec<PanelRow>, Blocked> {
    Err(Blocked::new("CoreGraphics requires macOS"))
}
