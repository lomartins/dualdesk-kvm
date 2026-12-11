"""Tests for the release helpers in scripts/release (no network, no git)."""

import importlib.util
import io
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def _load(name, filename):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / "release" / filename)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


version = _load("release_version", "version.py")
cask = _load("release_cask", "make-cask.py")
gate = _load("release_gate", "require-ci-gate.py")


def _tree(py, cargo):
    tmp = tempfile.TemporaryDirectory()
    root = Path(tmp.name)
    (root / "rust").mkdir()
    (root / "pyproject.toml").write_text(
        '[build-system]\nrequires = ["setuptools>=77"]\n\n[project]\nname = "x"\nversion = "%s"\n' % py)
    (root / "rust" / "Cargo.toml").write_text(
        '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "%s" # pinned\nedition = "2021"\n'
        '\n[workspace.dependencies]\nversion = "9.9.9"\n' % cargo)
    return tmp, root


class VersionMapping(unittest.TestCase):
    def test_pep440_to_semver(self):
        cases = {
            "0.1.0a1": "0.1.0-alpha.1",
            "1.2.3b4": "1.2.3-beta.4",
            "1.2.3rc10": "1.2.3-rc.10",
            "1.2.3": "1.2.3",
        }
        for py, cargo in cases.items():
            self.assertEqual(version.pep440_to_semver(py), cargo)

    def test_rejects_unsupported_forms(self):
        for bad in ["1.2", "1.2.3.post1", "1.2.3.dev0", "01.2.3", "1.2.3-alpha.1", "v1.2.3", "1.2.3a"]:
            with self.assertRaises(version.VersionError, msg=bad):
                version.pep440_to_semver(bad)

    def test_prerelease_flag(self):
        self.assertTrue(version.is_prerelease("0.1.0a1"))
        self.assertTrue(version.is_prerelease("2.0.0rc1"))
        self.assertFalse(version.is_prerelease("2.0.0"))

    def test_tag_forms(self):
        self.assertEqual(version.tag_to_version("v0.1.0a1"), "0.1.0a1")
        self.assertEqual(version.tag_to_version("refs/tags/v1.2.3"), "1.2.3")
        for bad in ["0.1.0a1", "v0.1.0-alpha.1", "release-1.0.0"]:
            with self.assertRaises(version.VersionError, msg=bad):
                version.tag_to_version(bad)


class VersionFiles(unittest.TestCase):
    def test_this_repository_is_consistent(self):
        info = version.resolve()
        self.assertEqual(info["tag"], "v" + info["version"])
        self.assertEqual(version.pep440_to_semver(info["version"]), info["cargo_version"])

    def test_resolve_ok_and_tag_match(self):
        tmp, root = _tree("0.1.0a1", "0.1.0-alpha.1")
        with tmp:
            info = version.resolve("v0.1.0a1", root)
            self.assertEqual(info, {"version": "0.1.0a1", "cargo_version": "0.1.0-alpha.1",
                                    "tag": "v0.1.0a1", "prerelease": True})

    def test_section_scoping(self):
        # [workspace.dependencies] also has a `version` key; only [workspace.package] counts.
        tmp, root = _tree("1.0.0", "1.0.0")
        with tmp:
            self.assertEqual(version.read_cargo(root), "1.0.0")

    def test_mismatches_fail(self):
        tmp, root = _tree("0.1.0a1", "0.1.0-alpha.2")
        with tmp:
            with self.assertRaises(version.VersionError):
                version.resolve(None, root)
        tmp, root = _tree("0.1.0a1", "0.1.0-alpha.1")
        with tmp:
            with self.assertRaises(version.VersionError):
                version.resolve("v0.1.0a2", root)

    def test_cli_exit_codes(self):
        tmp, root = _tree("1.2.3rc1", "1.2.3-rc.1")
        with tmp:
            out = io.StringIO()
            with redirect_stdout(out):
                self.assertEqual(version.main(["github-output", "--tag", "v1.2.3rc1", "--root", str(root)]), 0)
            self.assertIn("prerelease=true", out.getvalue())
            self.assertIn("cargo_version=1.2.3-rc.1", out.getvalue())
            with redirect_stderr(io.StringIO()):
                self.assertEqual(version.main(["check", "--tag", "v1.2.3", "--root", str(root)]), 1)


class Cask(unittest.TestCase):
    def test_render_from_dmg_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            dmg = Path(tmp) / "DualDesk-KVM-0.1.0a1-macos-universal.dmg"
            dmg.write_bytes(b"not really a dmg")
            out = Path(tmp) / "Casks" / "dualdesk.rb"
            with redirect_stderr(io.StringIO()):
                self.assertEqual(cask.main(["--version", "0.1.0a1", "--dmg", str(dmg), "--out", str(out)]), 0)
            text = out.read_text()
            self.assertIn('version "0.1.0a1"', text)
            self.assertIn('sha256 "%s"' % cask.sha256_file(dmg), text)
            self.assertIn("releases/download/v#{version}/DualDesk-KVM-#{version}-macos-universal.dmg", text)
            self.assertIn('binary "dualdesk"', text)
            self.assertNotIn("\u2014", text)

    def test_rejects_wrong_dmg_name_and_bad_url(self):
        with tempfile.TemporaryDirectory() as tmp:
            dmg = Path(tmp) / "other.dmg"
            dmg.write_bytes(b"x")
            with redirect_stderr(io.StringIO()):
                self.assertEqual(cask.main(["--version", "0.1.0a1", "--dmg", str(dmg)]), 1)
        with self.assertRaises(ValueError):
            cask.render("0.1.0a1", "0" * 64, url="http://insecure.example/x.dmg")
        with self.assertRaises(ValueError):
            cask.render("0.1.0a1", "XYZ")


def _run(cid, suite, status="completed", conclusion="success", started="2026-12-10T10:00:00Z", app=15368):
    return {"id": cid, "name": "ci-gate", "status": status, "conclusion": conclusion,
            "started_at": started, "app": {"id": app}, "check_suite": {"id": suite}, "html_url": "u%d" % cid}


class CiGate(unittest.TestCase):
    CI = {1: ".github/workflows/ci.yml", 2: ".github/workflows/ci.yml", 9: ".github/workflows/evil.yml"}

    def test_green(self):
        self.assertEqual(gate.evaluate([_run(10, 1)], self.CI)[0], "green")

    def test_missing_waits(self):
        self.assertEqual(gate.evaluate([], self.CI)[0], "wait")

    def test_other_workflow_or_app_is_ignored(self):
        self.assertEqual(gate.evaluate([_run(10, 9)], self.CI)[0], "wait")
        self.assertEqual(gate.evaluate([_run(10, 1, app=1)], self.CI)[0], "wait")

    def test_latest_attempt_wins(self):
        runs = [_run(10, 1, conclusion="failure", started="2026-12-10T10:00:00Z"),
                _run(11, 2, started="2026-12-10T11:00:00Z")]
        self.assertEqual(gate.evaluate(runs, self.CI)[0], "green")
        runs[1]["status"], runs[1]["conclusion"] = "in_progress", None
        self.assertEqual(gate.evaluate(runs, self.CI)[0], "wait")

    def test_cancelled_is_red(self):
        self.assertEqual(gate.evaluate([_run(10, 1, conclusion="cancelled")], self.CI)[0], "red")


if __name__ == "__main__":
    unittest.main()
