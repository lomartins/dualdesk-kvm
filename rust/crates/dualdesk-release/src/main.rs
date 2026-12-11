//! `dualdesk-release`: version check, Homebrew cask and ci-gate wait.
//!
//! ```text
//! dualdesk-release version show|check|github-output [--tag TAG] [--root DIR]
//! dualdesk-release cask --version V --dmg FILE [--url URL] [--out FILE]
//! dualdesk-release ci-gate --repo OWNER/NAME --sha SHA40 [--timeout S] [--interval S]
//! ```
//!
//! Exit codes: 0 ok, 1 mismatch / invalid input / not green, 2 usage error.

use dualdesk_release::{cask, gate, version};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage:
  dualdesk-release version show|check|github-output [--tag TAG] [--root DIR]
  dualdesk-release cask --version V --dmg FILE [--url URL] [--out FILE]
  dualdesk-release ci-gate --repo OWNER/NAME --sha SHA40 [--timeout S] [--interval S]
exit codes: 0 ok, 1 mismatch or not green, 2 usage error";

struct Usage(String);

/// Collects `--flag value` pairs. Unknown flags and missing values are usage errors.
fn flags(args: &[String], known: &[&str]) -> Result<Vec<(String, String)>, Usage> {
    let mut out = Vec::new();
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if !known.contains(&flag.as_str()) {
            return Err(Usage(format!("unknown argument: {flag}")));
        }
        let Some(value) = it.next() else {
            return Err(Usage(format!("{flag} needs a value")));
        };
        out.push((flag.clone(), value.clone()));
    }
    Ok(out)
}

fn get<'a>(f: &'a [(String, String)], name: &str) -> Option<&'a str> {
    f.iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn need<'a>(f: &'a [(String, String)], name: &str) -> Result<&'a str, Usage> {
    get(f, name).ok_or_else(|| Usage(format!("{name} is required")))
}

fn cmd_version(args: &[String]) -> Result<i32, Usage> {
    let Some((sub, rest)) = args.split_first() else {
        return Err(Usage("version needs show, check or github-output".into()));
    };
    if !matches!(sub.as_str(), "show" | "check" | "github-output") {
        return Err(Usage(format!("unknown version command: {sub}")));
    }
    let f = flags(rest, &["--tag", "--root"])?;
    let root = match get(&f, "--root") {
        Some(r) => PathBuf::from(r),
        None => std::env::current_dir()
            .ok()
            .and_then(|d| version::find_root(&d))
            .unwrap_or_else(|| PathBuf::from(".")),
    };
    let tag = get(&f, "--tag").filter(|t| !t.is_empty());
    let info = match version::resolve(tag, &root) {
        Ok(info) => info,
        Err(e) => {
            eprintln!("version: error: {e}");
            return Ok(1);
        }
    };
    match sub.as_str() {
        "show" => println!(
            "{{\n  \"prerelease\": {},\n  \"tag\": \"{}\",\n  \"version\": \"{}\"\n}}",
            info.prerelease, info.tag, info.version
        ),
        "check" => println!(
            "version ok: {} (tag {}, prerelease={})",
            info.version, info.tag, info.prerelease
        ),
        _ => {
            println!("version={}", info.version);
            println!("tag={}", info.tag);
            println!("prerelease={}", info.prerelease);
        }
    }
    Ok(0)
}

fn cmd_cask(args: &[String]) -> Result<i32, Usage> {
    let f = flags(args, &["--version", "--dmg", "--url", "--out"])?;
    let version = need(&f, "--version")?;
    let dmg = PathBuf::from(need(&f, "--dmg")?);
    let url = get(&f, "--url").map_or_else(cask::default_url, str::to_string);
    let expected = cask::dmg_file_name(version);
    let name = dmg.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name != expected {
        eprintln!("make-cask: error: expected {expected}, got {name}");
        return Ok(1);
    }
    let text = match cask::sha256_file(&dmg)
        .map_err(|e| dualdesk_release::ReleaseError::new(format!("{}: {e}", dmg.display())))
        .and_then(|sha| cask::render(version, &sha, &url, name))
    {
        Ok(t) => t,
        Err(e) => {
            eprintln!("make-cask: error: {e}");
            return Ok(1);
        }
    };
    if let Some(out) = get(&f, "--out") {
        let out = PathBuf::from(out);
        let written = out
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&out, &text));
        if let Err(e) = written {
            eprintln!("make-cask: error: {}: {e}", out.display());
            return Ok(1);
        }
        eprintln!("make-cask: wrote {}", out.display());
    } else {
        print!("{text}");
    }
    Ok(0)
}

fn secs(f: &[(String, String)], name: &str, default: u64) -> Result<Duration, Usage> {
    match get(f, name) {
        None => Ok(Duration::from_secs(default)),
        Some(v) => v
            .parse::<u64>()
            .map(Duration::from_secs)
            .map_err(|_| Usage(format!("{name} must be a whole number of seconds"))),
    }
}

fn cmd_gate(args: &[String]) -> Result<i32, Usage> {
    let f = flags(args, &["--repo", "--sha", "--timeout", "--interval"])?;
    let repo = need(&f, "--repo")?;
    let sha = need(&f, "--sha")?;
    let timeout = secs(&f, "--timeout", 40 * 60)?;
    let interval = secs(&f, "--interval", 30)?;
    let has_token = ["GITHUB_TOKEN", "GH_TOKEN"]
        .iter()
        .any(|k| std::env::var(k).is_ok_and(|v| !v.is_empty()));
    if !has_token {
        eprintln!("ci-gate: GITHUB_TOKEN is not set");
        return Ok(2);
    }
    let sha_ok = sha.len() == 40 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let repo_ok = repo.split_once('/').is_some_and(|(o, n)| {
        let part = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        };
        part(o) && part(n)
    });
    if !sha_ok || !repo_ok {
        eprintln!("ci-gate: bad --sha or --repo");
        return Ok(2);
    }
    // `gh` reads GH_TOKEN; accept GITHUB_TOKEN as the workflows export it.
    if std::env::var("GH_TOKEN").unwrap_or_default().is_empty() {
        if let Ok(t) = std::env::var("GITHUB_TOKEN") {
            std::env::set_var("GH_TOKEN", t);
        }
    }
    Ok(gate::poll(
        || gate::fetch(repo, sha),
        timeout,
        interval,
        sha,
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first() {
        Some((cmd, rest)) if cmd == "version" => cmd_version(rest),
        Some((cmd, rest)) if cmd == "cask" => cmd_cask(rest),
        Some((cmd, rest)) if cmd == "ci-gate" => cmd_gate(rest),
        Some((cmd, _)) if cmd == "--help" || cmd == "-h" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => Err(Usage("missing or unknown command".into())),
    };
    match result {
        Ok(0) => ExitCode::SUCCESS,
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(Usage(msg)) => {
            eprintln!("dualdesk-release: {msg}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
