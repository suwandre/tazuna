//! Project-level `.tazuna.json` configuration: declarative verification, typecheck, and worktree file rules.
//!
//! Commands (`verify`, `typecheck`) run shell commands on this machine, so they are only honoured when the project is
//! trusted (`trust.rs`, same gate as `.claude/settings.json` hooks and `.tazuna/setup.sh`). `worktree.include` only
//! lists relative paths copied through `worktree::copy_inside` (like `.worktreeinclude`).

use serde::Deserialize;
use std::path::Path;

pub const FILE: &str = ".tazuna.json";

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Shell command run by `verify` after edits (overrides auto-detection; overridden by `--verify` / `--no-verify`).
    pub verify: Option<String>,
    /// Shell command run as the type/compile check (diffed against a session baseline in `diag` and `verify`).
    pub typecheck: Option<String>,
    /// File suffixes or names that trigger `typecheck` (e.g. `[".py", "pyproject.toml"]`). Empty means any changed file.
    pub typecheck_extensions: Vec<String>,
    /// Worktree options.
    pub worktree: WorktreeConfig,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct WorktreeConfig {
    /// Extra untracked project-relative files to copy into new worktrees (same safety checks as `.worktreeinclude`).
    pub include: Vec<String>,
}

impl Config {
    fn clean(mut self) -> Self {
        self.verify = self.verify.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        self.typecheck = self.typecheck.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        self.typecheck_extensions = self.typecheck_extensions.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        self.worktree.include = self.worktree.include.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        self
    }

    /// Whether this config declares any shell command (`verify` or `typecheck`), which requires repo trust.
    pub fn has_commands(&self) -> bool {
        self.verify.is_some() || self.typecheck.is_some()
    }
}

/// Reads and parses `<cwd>/.tazuna.json`, without checking trust. Returns None when missing or malformed.
pub fn read_raw(cwd: &Path) -> Option<Config> {
    let text = std::fs::read_to_string(cwd.join(FILE)).ok()?;
    serde_json::from_str::<Config>(&text).ok().map(Config::clean)
}

/// Whether `<cwd>/.tazuna.json` defines commands that can run on this machine.
pub fn has_commands(cwd: &Path) -> bool {
    read_raw(cwd).is_some_and(|c| c.has_commands())
}

/// Reads `<cwd>/.tazuna.json` only when `cwd` is trusted in `base`.
pub fn read_trusted_in(base: &Path, cwd: &Path) -> Option<Config> {
    if !crate::trust::is_trusted(base, cwd) {
        return None;
    }
    read_raw(cwd)
}

/// Reads `<cwd>/.tazuna.json` only when `cwd` is trusted in tazuna's data directory.
pub fn read_trusted(cwd: &Path) -> Option<Config> {
    let base = crate::labels::dir().ok()?;
    read_trusted_in(&base, cwd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_config_and_enforces_trust() {
        let tmp = std::env::temp_dir().join(format!("tazuna-rc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (base, repo) = (tmp.join("data"), tmp.join("repo"));
        std::fs::create_dir_all(&repo).unwrap();
        assert!(read_raw(&repo).is_none());
        assert!(!has_commands(&repo));

        // malformed JSON returns None cleanly
        std::fs::write(repo.join(FILE), "{not valid json").unwrap();
        assert!(read_raw(&repo).is_none());
        assert!(!has_commands(&repo));

        // worktree-only config does not require command trust
        std::fs::write(repo.join(FILE), r#"{"worktree": {"include": ["config/local.toml", "  "]}}"#).unwrap();
        let raw = read_raw(&repo).unwrap();
        assert!(!raw.has_commands());
        assert_eq!(raw.worktree.include, vec!["config/local.toml"]);

        // commands require trust
        std::fs::write(
            repo.join(FILE),
            r#"{"verify": "  pytest -q  ", "typecheck": "mypy src", "typecheck_extensions": [".py", "pyproject.toml"]}"#,
        ).unwrap();
        assert!(has_commands(&repo));
        assert!(read_trusted_in(&base, &repo).is_none(), "untrusted repo must not load commands");
        crate::trust::trust(&base, &repo).unwrap();
        let trusted = read_trusted_in(&base, &repo).unwrap();
        assert_eq!(trusted.verify.as_deref(), Some("pytest -q"));
        assert_eq!(trusted.typecheck.as_deref(), Some("mypy src"));
        assert_eq!(trusted.typecheck_extensions, vec![".py", "pyproject.toml"]);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
