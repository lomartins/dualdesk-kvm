//! Block a release unless the `ci-gate` job of `ci.yml` is green for a SHA.
//!
//! Only check runs created by the GitHub Actions app (id 15368) whose workflow
//! file is `.github/workflows/ci.yml` count. A job called `ci-gate` in any
//! other workflow (for example one added by a pull request) is ignored.
//! The GitHub REST API is read through the preinstalled `gh` CLI.

use crate::{ReleaseError, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::process::Command;
use std::time::{Duration, Instant};

pub const ACTIONS_APP_ID: i64 = 15368;
pub const WORKFLOW_PATH: &str = ".github/workflows/ci.yml";
pub const CHECK_NAME: &str = "ci-gate";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Green,
    Red,
    Wait,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Green => "green",
            State::Red => "red",
            State::Wait => "wait",
        }
    }
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Pure decision. `check_runs` are the items of
/// `GET /commits/{sha}/check-runs?check_name=ci-gate`; `suite_paths` maps a
/// check suite id to the workflow file path that produced it.
pub fn evaluate(check_runs: &[Value], suite_paths: &HashMap<i64, String>) -> (State, String) {
    let mine: Vec<&Value> = check_runs
        .iter()
        .filter(|cr| {
            cr.get("name").and_then(Value::as_str) == Some(CHECK_NAME)
                && cr.pointer("/app/id").and_then(Value::as_i64) == Some(ACTIONS_APP_ID)
                && cr
                    .pointer("/check_suite/id")
                    .and_then(Value::as_i64)
                    .and_then(|id| suite_paths.get(&id))
                    .map(String::as_str)
                    == Some(WORKFLOW_PATH)
        })
        .collect();
    let Some(latest) = mine.into_iter().max_by(|a, b| {
        let key = |v: &Value| {
            (
                str_of(v, "started_at").to_string(),
                v.get("id").and_then(Value::as_i64).unwrap_or(0),
            )
        };
        key(a).cmp(&key(b))
    }) else {
        return (
            State::Wait,
            format!("no {CHECK_NAME} check run from {WORKFLOW_PATH} yet"),
        );
    };
    let url = str_of(latest, "html_url");
    let status = str_of(latest, "status");
    if status != "completed" {
        return (
            State::Wait,
            format!("latest {CHECK_NAME} is {status} ({url})"),
        );
    }
    match str_of(latest, "conclusion") {
        "success" => (State::Green, format!("{CHECK_NAME} success: {url}")),
        other => (State::Red, format!("{CHECK_NAME} {other}: {url}")),
    }
}

/// One snapshot of what GitHub knows about the SHA.
pub type Snapshot = (Vec<Value>, HashMap<i64, String>);

fn gh_api(path: &str) -> Result<Value> {
    let out = Command::new("gh")
        .args(["api", "-H", "X-GitHub-Api-Version: 2022-11-28", path])
        .output()
        .map_err(|e| ReleaseError::new(format!("cannot run gh: {e}")))?;
    if !out.status.success() {
        return Err(ReleaseError::new(format!(
            "gh api {path}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    serde_json::from_slice(&out.stdout)
        .map_err(|e| ReleaseError::new(format!("gh api {path}: {e}")))
}

/// Reads the check runs and the workflow path of each check suite via `gh`.
pub fn fetch(repo: &str, sha: &str) -> Result<Snapshot> {
    let runs_json = gh_api(&format!(
        "repos/{repo}/commits/{sha}/check-runs?check_name={CHECK_NAME}&filter=all&per_page=100"
    ))?;
    let runs: Vec<Value> = runs_json
        .get("check_runs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut paths = HashMap::new();
    for suite in runs
        .iter()
        .filter_map(|cr| cr.pointer("/check_suite/id").and_then(Value::as_i64))
    {
        if paths.contains_key(&suite) {
            continue;
        }
        let wr = gh_api(&format!(
            "repos/{repo}/actions/runs?check_suite_id={suite}&per_page=5"
        ))?;
        for run in wr
            .get("workflow_runs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if str_of(run, "head_sha") == sha {
                let path = str_of(run, "path");
                paths.insert(suite, path.split('@').next().unwrap_or("").to_string());
            }
        }
    }
    Ok((runs, paths))
}

/// Polls `fetch` until green (0), red (1) or the timeout (1).
pub fn poll(
    mut fetch: impl FnMut() -> Result<Snapshot>,
    timeout: Duration,
    interval: Duration,
    sha: &str,
) -> i32 {
    let deadline = Instant::now() + timeout;
    loop {
        let (state, reason) = match fetch() {
            Ok((runs, paths)) => evaluate(&runs, &paths),
            Err(e) => (State::Wait, format!("API error: {e}")),
        };
        println!("ci-gate: {}: {reason}", state.as_str());
        match state {
            State::Green => return 0,
            State::Red => return 1,
            State::Wait => {}
        }
        if Instant::now() >= deadline {
            println!(
                "::error::ci-gate is not green for {sha} after {}s",
                timeout.as_secs()
            );
            return 1;
        }
        std::thread::sleep(interval);
    }
}
