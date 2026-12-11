#!/usr/bin/env python3
"""Release version checks for DualDesk KVM (stdlib only, Python >= 3.9).

One version, two spellings:
  pyproject.toml  [project] version          PEP 440   0.1.0a1, 1.2.3rc2, 1.2.3
  rust/Cargo.toml [workspace.package] version SemVer    0.1.0-alpha.1, 1.2.3-rc.2, 1.2.3
  git tag                                    "v" + PEP 440: v0.1.0a1, v1.2.3rc2, v1.2.3

Suffix map: aN <-> -alpha.N, bN <-> -beta.N, rcN <-> -rc.N. Any suffix marks a
prerelease. Other PEP 440 forms (post, dev, local, epochs) are rejected on
purpose: the release workflow only knows these three channels.

Usage:
  scripts/release/version.py show                 # JSON with every field
  scripts/release/version.py check [--tag TAG]    # exit 1 on any mismatch
  scripts/release/version.py github-output [--tag TAG]   # key=value lines

Exit codes: 0 ok, 1 mismatch or invalid version, 2 usage error.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

PEP440 = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:(a|b|rc)(\d+))?$")
SEMVER = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:-(alpha|beta|rc)\.(\d+))?$")
TO_SEMVER = {"a": "alpha", "b": "beta", "rc": "rc"}


class VersionError(ValueError):
    pass


def _section_value(text: str, section: str, key: str) -> str:
    """Return a string value from a TOML section without a TOML parser.

    Enough for the two flat files of this repo; tests pin the behaviour.
    """
    current = None
    for raw in text.splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        header = re.match(r"^\[([^\[\]]+)\]$", line)
        if header:
            current = header.group(1).strip()
            continue
        if current == section:
            m = re.match(r'^%s\s*=\s*"([^"]*)"$' % re.escape(key), line)
            if m:
                return m.group(1)
    raise VersionError("no %s in [%s]" % (key, section))


def read_pyproject(root: Path = ROOT) -> str:
    return _section_value((root / "pyproject.toml").read_text(encoding="utf-8"), "project", "version")


def read_cargo(root: Path = ROOT) -> str:
    return _section_value((root / "rust" / "Cargo.toml").read_text(encoding="utf-8"), "workspace.package", "version")


def pep440_to_semver(version: str) -> str:
    m = PEP440.match(version)
    if not m:
        raise VersionError("not a supported PEP 440 version (X.Y.Z[a|b|rcN]): %r" % version)
    major, minor, patch, kind, num = m.groups()
    base = "%s.%s.%s" % (int(major), int(minor), int(patch))
    if base != "%s.%s.%s" % (major, minor, patch):
        raise VersionError("leading zeros are not allowed: %r" % version)
    return base if kind is None else "%s-%s.%d" % (base, TO_SEMVER[kind], int(num))


def is_prerelease(version: str) -> bool:
    m = PEP440.match(version)
    if not m:
        raise VersionError("not a supported PEP 440 version: %r" % version)
    return m.group(4) is not None


def tag_to_version(tag: str) -> str:
    tag = tag.strip()
    if tag.startswith("refs/tags/"):
        tag = tag[len("refs/tags/"):]
    if not tag.startswith("v"):
        raise VersionError("tag must start with 'v': %r" % tag)
    version = tag[1:]
    pep440_to_semver(version)  # validates the shape
    return version


def resolve(tag: str | None = None, root: Path = ROOT) -> dict:
    """Read both files, cross-check them and (optionally) the tag."""
    py = read_pyproject(root)
    cargo = read_cargo(root)
    expected_cargo = pep440_to_semver(py)
    if not SEMVER.match(cargo):
        raise VersionError("rust/Cargo.toml version is not X.Y.Z[-alpha|beta|rc.N]: %r" % cargo)
    if cargo != expected_cargo:
        raise VersionError(
            "pyproject.toml %s maps to Cargo %s, but rust/Cargo.toml says %s" % (py, expected_cargo, cargo)
        )
    expected_tag = "v" + py
    if tag:
        if tag_to_version(tag) != py:
            raise VersionError("tag %s does not match pyproject.toml %s (expected %s)" % (tag, py, expected_tag))
    return {
        "version": py,
        "cargo_version": cargo,
        "tag": expected_tag,
        "prerelease": is_prerelease(py),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["show", "check", "github-output"])
    parser.add_argument("--tag", help="git tag or refs/tags/... to compare (optional)")
    parser.add_argument("--root", type=Path, default=ROOT, help=argparse.SUPPRESS)
    args = parser.parse_args(argv)
    try:
        info = resolve(args.tag or None, args.root)
    except (VersionError, OSError) as exc:
        print("version: error: %s" % exc, file=sys.stderr)
        return 1
    if args.command == "show":
        print(json.dumps(info, indent=2, sort_keys=True))
    elif args.command == "check":
        print("version ok: %s (cargo %s, tag %s, prerelease=%s)" % (
            info["version"], info["cargo_version"], info["tag"], str(info["prerelease"]).lower()))
    else:
        for key in ("version", "cargo_version", "tag", "prerelease"):
            value = info[key]
            print("%s=%s" % (key, str(value).lower() if isinstance(value, bool) else value))
    return 0


if __name__ == "__main__":
    sys.exit(main())
