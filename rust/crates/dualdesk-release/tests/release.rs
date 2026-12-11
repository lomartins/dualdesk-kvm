//! Port of tests/test_release_tools.py (no network, no git, no `gh`).

use dualdesk_release::{cask, gate, version};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn tree(cargo: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("rust")).unwrap();
    std::fs::write(
        dir.path().join("rust/Cargo.toml"),
        format!(
            "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"{cargo}\" # pinned\nedition = \"2021\"\n\
             \n[workspace.dependencies]\nversion = \"9.9.9\"\n"
        ),
    )
    .unwrap();
    dir
}

fn bin(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dualdesk-release"))
        .args(args)
        .env_remove("GITHUB_TOKEN")
        .env_remove("GH_TOKEN")
        .output()
        .unwrap()
}

// ---- version -------------------------------------------------------------

#[test]
fn accepts_supported_forms() {
    for (v, pre) in [
        ("0.1.0-alpha.1", true),
        ("1.2.3-beta.4", true),
        ("1.2.3-rc.10", true),
        ("1.2.3", false),
        ("0.1.0", false),
    ] {
        assert_eq!(version::validate(v), Ok(pre), "{v}");
    }
}

#[test]
fn rejects_unsupported_forms() {
    for bad in [
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.2.3a1",
        "1.2.3rc1",
        "1.2.3.post1",
        "1.2.3-alpha",
        "1.2.3-alpha.",
        "1.2.3-alpha.01",
        "1.2.3-dev.1",
        "1.2.3-rc.1.2",
        "v1.2.3",
        "1.2.3-",
        "",
        "1.2.x",
    ] {
        assert!(version::validate(bad).is_err(), "{bad}");
    }
}

#[test]
fn tag_forms() {
    assert_eq!(
        version::tag_to_version("v0.1.0-alpha.1").unwrap(),
        "0.1.0-alpha.1"
    );
    assert_eq!(
        version::tag_to_version("refs/tags/v1.2.3").unwrap(),
        "1.2.3"
    );
    for bad in ["0.1.0-alpha.1", "v0.1.0a1", "release-1.0.0", "v1.2"] {
        assert!(version::tag_to_version(bad).is_err(), "{bad}");
    }
}

#[test]
fn this_repository_is_consistent() {
    let info = version::resolve(None, &repo_root()).unwrap();
    assert_eq!(info.tag, format!("v{}", info.version));
    assert!(version::validate(&info.version).is_ok());
}

#[test]
fn resolve_ok_and_tag_match() {
    let dir = tree("0.1.0-alpha.1");
    let info = version::resolve(Some("v0.1.0-alpha.1"), dir.path()).unwrap();
    assert_eq!(
        info,
        version::Info {
            version: "0.1.0-alpha.1".into(),
            tag: "v0.1.0-alpha.1".into(),
            prerelease: true
        }
    );
}

#[test]
fn section_scoping() {
    // [workspace.dependencies] also has a `version` key; only [workspace.package] counts.
    assert_eq!(version::read_cargo(tree("1.0.0").path()).unwrap(), "1.0.0");
}

#[test]
fn mismatches_and_bad_versions_fail() {
    let dir = tree("0.1.0-alpha.1");
    assert!(version::resolve(Some("v0.1.0-alpha.2"), dir.path()).is_err());
    assert!(version::resolve(Some("v0.1.0"), dir.path()).is_err());
    assert!(version::resolve(None, tree("0.1.0a1").path()).is_err());
    assert!(version::resolve(None, Path::new("/nonexistent-dualdesk")).is_err());
}

#[test]
fn version_cli_exit_codes() {
    let dir = tree("1.2.3-rc.1");
    let root = dir.path().to_str().unwrap();
    let ok = bin(&[
        "version",
        "github-output",
        "--tag",
        "v1.2.3-rc.1",
        "--root",
        root,
    ]);
    assert_eq!(ok.status.code(), Some(0));
    let out = String::from_utf8(ok.stdout).unwrap();
    assert!(out.contains("prerelease=true"), "{out}");
    assert!(out.contains("version=1.2.3-rc.1"), "{out}");
    assert!(out.contains("tag=v1.2.3-rc.1"), "{out}");
    let bad = bin(&["version", "check", "--tag", "v1.2.3", "--root", root]);
    assert_eq!(bad.status.code(), Some(1));
    let show = bin(&["version", "show", "--root", root]);
    let json: Value = serde_json::from_slice(&show.stdout).unwrap();
    assert_eq!(json["version"], "1.2.3-rc.1");
    assert_eq!(json["prerelease"], true);
    assert_eq!(bin(&["version"]).status.code(), Some(2));
    assert_eq!(bin(&["version", "nope"]).status.code(), Some(2));
    assert_eq!(
        bin(&["version", "check", "--bogus", "x"]).status.code(),
        Some(2)
    );
    assert_eq!(bin(&[]).status.code(), Some(2));
}

// ---- cask ----------------------------------------------------------------

#[test]
fn cask_render_from_dmg_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let dmg = tmp
        .path()
        .join("DualDesk-KVM-0.1.0-alpha.1-macos-universal.dmg");
    std::fs::write(&dmg, b"not really a dmg").unwrap();
    let out = tmp.path().join("Casks/dualdesk.rb");
    let run = bin(&[
        "cask",
        "--version",
        "0.1.0-alpha.1",
        "--dmg",
        dmg.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(
        run.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("version \"0.1.0-alpha.1\""));
    let sha = cask::sha256_file(&dmg).unwrap();
    assert_eq!(sha.len(), 64);
    assert!(text.contains(&format!("sha256 \"{sha}\"")));
    assert!(
        text.contains("releases/download/v#{version}/DualDesk-KVM-#{version}-macos-universal.dmg")
    );
    assert!(text.contains("binary \"dualdesk\""));
    assert!(!text.contains('\u{2014}'));
    assert!(!text.contains('@'), "unreplaced placeholder");
}

#[test]
fn cask_sha256_matches_known_vector() {
    let tmp = tempfile::tempdir().unwrap();
    let f = tmp.path().join("abc");
    std::fs::write(&f, b"abc").unwrap();
    assert_eq!(
        cask::sha256_file(&f).unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn cask_stdout_and_file_url() {
    let tmp = tempfile::tempdir().unwrap();
    let dmg = tmp.path().join("DualDesk-KVM-1.0.0-macos-universal.dmg");
    std::fs::write(&dmg, b"x").unwrap();
    let run = bin(&[
        "cask",
        "--version",
        "1.0.0",
        "--dmg",
        dmg.to_str().unwrap(),
        "--url",
        "file:///tmp/x.dmg",
    ]);
    assert_eq!(run.status.code(), Some(0));
    let text = String::from_utf8(run.stdout).unwrap();
    assert!(text.contains("url \"file:///tmp/x.dmg\""));
}

#[test]
fn cask_rejects_wrong_dmg_name_and_bad_input() {
    let tmp = tempfile::tempdir().unwrap();
    let dmg = tmp.path().join("other.dmg");
    std::fs::write(&dmg, b"x").unwrap();
    let run = bin(&[
        "cask",
        "--version",
        "0.1.0-alpha.1",
        "--dmg",
        dmg.to_str().unwrap(),
    ]);
    assert_eq!(run.status.code(), Some(1));
    assert!(cask::render(
        "0.1.0-alpha.1",
        &"0".repeat(64),
        "http://insecure.example/x.dmg",
        ""
    )
    .is_err());
    assert!(cask::render("0.1.0-alpha.1", "XYZ", &cask::default_url(), "").is_err());
    assert!(cask::render("0.1.0a1", &"0".repeat(64), &cask::default_url(), "").is_err());
    assert!(cask::render("1.0.0", &"0".repeat(64), "https://x/\"y", "").is_err());
    assert_eq!(bin(&["cask", "--version", "1.0.0"]).status.code(), Some(2));
}

// ---- ci-gate -------------------------------------------------------------

fn run(id: i64, suite: i64, status: &str, conclusion: Value, started: &str, app: i64) -> Value {
    json!({"id": id, "name": "ci-gate", "status": status, "conclusion": conclusion,
           "started_at": started, "app": {"id": app}, "check_suite": {"id": suite},
           "html_url": format!("u{id}")})
}

fn ok_run(id: i64, suite: i64) -> Value {
    run(
        id,
        suite,
        "completed",
        json!("success"),
        "2026-12-10T10:00:00Z",
        15368,
    )
}

fn suites() -> HashMap<i64, String> {
    HashMap::from([
        (1, ".github/workflows/ci.yml".to_string()),
        (2, ".github/workflows/ci.yml".to_string()),
        (9, ".github/workflows/evil.yml".to_string()),
    ])
}

#[test]
fn gate_green_and_missing() {
    assert_eq!(
        gate::evaluate(&[ok_run(10, 1)], &suites()).0,
        gate::State::Green
    );
    assert_eq!(gate::evaluate(&[], &suites()).0, gate::State::Wait);
}

#[test]
fn gate_ignores_other_workflow_or_app() {
    assert_eq!(
        gate::evaluate(&[ok_run(10, 9)], &suites()).0,
        gate::State::Wait
    );
    let other_app = run(
        10,
        1,
        "completed",
        json!("success"),
        "2026-12-10T10:00:00Z",
        1,
    );
    assert_eq!(gate::evaluate(&[other_app], &suites()).0, gate::State::Wait);
}

#[test]
fn gate_latest_attempt_wins() {
    let failed = run(
        10,
        1,
        "completed",
        json!("failure"),
        "2026-12-10T10:00:00Z",
        15368,
    );
    let retry = run(
        11,
        2,
        "completed",
        json!("success"),
        "2026-12-10T11:00:00Z",
        15368,
    );
    assert_eq!(
        gate::evaluate(&[failed.clone(), retry], &suites()).0,
        gate::State::Green
    );
    let running = run(
        11,
        2,
        "in_progress",
        Value::Null,
        "2026-12-10T11:00:00Z",
        15368,
    );
    assert_eq!(
        gate::evaluate(&[failed, running], &suites()).0,
        gate::State::Wait
    );
}

#[test]
fn gate_cancelled_is_red() {
    let cancelled = run(
        10,
        1,
        "completed",
        json!("cancelled"),
        "2026-12-10T10:00:00Z",
        15368,
    );
    let (state, reason) = gate::evaluate(&[cancelled], &suites());
    assert_eq!(state, gate::State::Red);
    assert!(reason.contains("cancelled"));
}

#[test]
fn gate_poll_waits_then_succeeds_and_times_out() {
    let sha = "0".repeat(40);
    let mut calls = 0;
    let code = gate::poll(
        || {
            calls += 1;
            if calls < 3 {
                Ok((vec![], HashMap::new()))
            } else {
                Ok((vec![ok_run(10, 1)], suites()))
            }
        },
        Duration::from_secs(5),
        Duration::ZERO,
        &sha,
    );
    assert_eq!((code, calls), (0, 3));
    let timed_out = gate::poll(
        || Err(dualdesk_release::ReleaseError::new("boom")),
        Duration::ZERO,
        Duration::ZERO,
        &sha,
    );
    assert_eq!(timed_out, 1);
    let red = gate::poll(
        || {
            Ok((
                vec![run(10, 1, "completed", json!("failure"), "x", 15368)],
                suites(),
            ))
        },
        Duration::from_secs(5),
        Duration::ZERO,
        &sha,
    );
    assert_eq!(red, 1);
}

#[test]
fn gate_cli_usage_errors() {
    let sha = "a".repeat(40);
    // no token
    assert_eq!(
        bin(&["ci-gate", "--repo", "a/b", "--sha", &sha])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(bin(&["ci-gate", "--repo", "a/b"]).status.code(), Some(2));
    let bad = Command::new(env!("CARGO_BIN_EXE_dualdesk-release"))
        .args(["ci-gate", "--repo", "a/b", "--sha", "xyz"])
        .env("GITHUB_TOKEN", "t")
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}
