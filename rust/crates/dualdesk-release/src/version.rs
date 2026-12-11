//! Version checks. One source of truth: `rust/Cargo.toml`.
//!
//! Accepted shapes are `X.Y.Z` (stable) and `X.Y.Z-alpha.N`, `-beta.N`,
//! `-rc.N` (prerelease). Everything else is rejected on purpose: the release
//! workflow only knows these channels. Tags are `v` + version.

use crate::{ReleaseError, Result};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub version: String,
    pub tag: String,
    pub prerelease: bool,
}

fn number(part: &str) -> bool {
    !part.is_empty()
        && part.bytes().all(|b| b.is_ascii_digit())
        && (part == "0" || !part.starts_with('0'))
}

/// Validates `X.Y.Z[-alpha|beta|rc.N]` and returns whether it is a prerelease.
pub fn validate(version: &str) -> Result<bool> {
    let bad = || {
        ReleaseError::new(format!(
            "not a supported SemVer version (X.Y.Z[-alpha|beta|rc.N]): {version:?}"
        ))
    };
    let (core, pre) = match version.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (version, None),
    };
    let nums: Vec<&str> = core.split('.').collect();
    if nums.len() != 3 || !nums.iter().all(|p| number(p)) {
        return Err(bad());
    }
    if let Some(pre) = pre {
        match pre.split_once('.') {
            Some(("alpha" | "beta" | "rc", n)) if number(n) => {}
            _ => return Err(bad()),
        }
    }
    Ok(pre.is_some())
}

/// Returns a string value of `key` inside `[section]` without a TOML parser.
/// Enough for the flat `rust/Cargo.toml`; the tests pin the behaviour.
pub fn section_value(text: &str, section: &str, key: &str) -> Result<String> {
    let mut current = "";
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && !line.starts_with("[[") {
            current = line[1..line.len() - 1].trim();
            continue;
        }
        if current == section {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                if k.trim() == key && v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
                    let inner = &v[1..v.len() - 1];
                    if !inner.contains('"') {
                        return Ok(inner.to_string());
                    }
                }
            }
        }
    }
    Err(ReleaseError::new(format!("no {key} in [{section}]")))
}

pub fn read_cargo(root: &Path) -> Result<String> {
    let path = root.join("rust").join("Cargo.toml");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| ReleaseError::new(format!("{}: {e}", path.display())))?;
    section_value(&text, "workspace.package", "version")
}

pub fn tag_to_version(tag: &str) -> Result<String> {
    let tag = tag.trim();
    let tag = tag.strip_prefix("refs/tags/").unwrap_or(tag);
    let Some(version) = tag.strip_prefix('v') else {
        return Err(ReleaseError::new(format!(
            "tag must start with 'v': {tag:?}"
        )));
    };
    validate(version)?;
    Ok(version.to_string())
}

/// Reads `rust/Cargo.toml` under `root` and (optionally) checks the tag.
pub fn resolve(tag: Option<&str>, root: &Path) -> Result<Info> {
    let version = read_cargo(root)?;
    let prerelease =
        validate(&version).map_err(|e| ReleaseError::new(format!("rust/Cargo.toml: {e}")))?;
    let expected = format!("v{version}");
    if let Some(tag) = tag {
        if tag_to_version(tag)? != version {
            return Err(ReleaseError::new(format!(
                "tag {tag} does not match rust/Cargo.toml {version} (expected {expected})"
            )));
        }
    }
    Ok(Info {
        version,
        tag: expected,
        prerelease,
    })
}

/// `rust/Cargo.toml` is found by walking up from `start`.
pub fn find_root(start: &Path) -> Option<std::path::PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join("rust").join("Cargo.toml").is_file())
        .map(Path::to_path_buf)
}
