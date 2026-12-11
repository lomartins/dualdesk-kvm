//! Release helper for the GitHub workflows.
//!
//! Three small tools in one binary, replacing the former Python scripts:
//!
//! * [`version`]: the single version source is `[workspace.package] version`
//!   in `rust/Cargo.toml` (SemVer). A release tag is `v` + that version.
//! * [`cask`]: renders the Homebrew cask for the macOS `.dmg`.
//! * [`gate`]: decides whether `ci.yml`'s `ci-gate` job is green for a SHA.

pub mod cask;
pub mod gate;
pub mod version;

use std::fmt;

/// Any failure the tools report; always exit code 1 at the CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseError(pub String);

impl ReleaseError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

impl fmt::Display for ReleaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ReleaseError {}

pub type Result<T> = std::result::Result<T, ReleaseError>;
