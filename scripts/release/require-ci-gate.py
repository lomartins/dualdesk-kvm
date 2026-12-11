#!/usr/bin/env python3
"""Block a release unless the `ci-gate` job of ci.yml is green for this SHA.

Reads the GitHub REST API with GITHUB_TOKEN (needs `checks: read` and
`actions: read`). Polls while the latest ci-gate run is still queued or in
progress, so a tag pushed right after a merge waits for CI instead of failing.

  GITHUB_TOKEN=... scripts/release/require-ci-gate.py --repo lomartins/dualdesk-kvm --sha <40-hex>

Only check runs created by the GitHub Actions app (id 15368) whose workflow
file is .github/workflows/ci.yml count. A job called `ci-gate` in any other
workflow (for example one added by a pull request) is ignored.

Exit codes: 0 green, 1 red/cancelled/missing after timeout, 2 usage error.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

API = os.environ.get("GITHUB_API_URL", "https://api.github.com")
ACTIONS_APP_ID = 15368
WORKFLOW_PATH = ".github/workflows/ci.yml"
CHECK_NAME = "ci-gate"


def _get(url: str, token: str) -> dict:
    req = urllib.request.Request(url, headers={
        "Accept": "application/vnd.github+json",
        "Authorization": "Bearer " + token,
        "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "dualdesk-release-gate",
    })
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.load(resp)


def evaluate(check_runs: list[dict], workflow_path_of_suite: dict) -> tuple[str, str]:
    """Pure decision: ('green'|'red'|'wait', reason).

    check_runs: items from GET /commits/{sha}/check-runs?check_name=ci-gate
    workflow_path_of_suite: {check_suite_id: workflow file path}
    """
    mine = [
        cr for cr in check_runs
        if cr.get("name") == CHECK_NAME
        and (cr.get("app") or {}).get("id") == ACTIONS_APP_ID
        and workflow_path_of_suite.get((cr.get("check_suite") or {}).get("id")) == WORKFLOW_PATH
    ]
    if not mine:
        return "wait", "no ci-gate check run from %s yet" % WORKFLOW_PATH
    latest = max(mine, key=lambda cr: (cr.get("started_at") or "", cr.get("id") or 0))
    if latest.get("status") != "completed":
        return "wait", "latest ci-gate is %s (%s)" % (latest.get("status"), latest.get("html_url"))
    if latest.get("conclusion") == "success":
        return "green", "ci-gate success: %s" % latest.get("html_url")
    return "red", "ci-gate %s: %s" % (latest.get("conclusion"), latest.get("html_url"))


def fetch(repo: str, sha: str, token: str) -> tuple[list[dict], dict]:
    runs = _get("%s/repos/%s/commits/%s/check-runs?check_name=%s&filter=all&per_page=100"
                % (API, repo, sha, CHECK_NAME), token).get("check_runs", [])
    paths = {}
    for suite_id in {(cr.get("check_suite") or {}).get("id") for cr in runs}:
        if suite_id is None:
            continue
        wr = _get("%s/repos/%s/actions/runs?check_suite_id=%d&per_page=5" % (API, repo, suite_id), token)
        for run in wr.get("workflow_runs", []):
            if run.get("head_sha") == sha:
                paths[suite_id] = run.get("path", "").split("@", 1)[0]
    return runs, paths


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--timeout", type=int, default=40 * 60, help="seconds to wait for a running ci-gate")
    parser.add_argument("--interval", type=int, default=30)
    args = parser.parse_args(argv)
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if not token:
        print("require-ci-gate: GITHUB_TOKEN is not set", file=sys.stderr)
        return 2
    if not re.fullmatch(r"[0-9a-f]{40}", args.sha) or not re.fullmatch(r"[\w.-]+/[\w.-]+", args.repo):
        print("require-ci-gate: bad --sha or --repo", file=sys.stderr)
        return 2
    deadline = time.monotonic() + args.timeout
    while True:
        try:
            state, reason = evaluate(*fetch(args.repo, args.sha, token))
        except urllib.error.URLError as exc:
            state, reason = "wait", "API error: %s" % exc
        print("require-ci-gate: %s: %s" % (state, reason), flush=True)
        if state == "green":
            return 0
        if state == "red":
            return 1
        if time.monotonic() >= deadline:
            print("::error::ci-gate is not green for %s after %ss" % (args.sha, args.timeout))
            return 1
        time.sleep(args.interval)


if __name__ == "__main__":
    sys.exit(main())
