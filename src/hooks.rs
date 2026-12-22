//! A hook: the user's own shell command, run after each turn that changed files (a formatter, a linter, a sync), in the
//! project's folder and at no token cost: the model never sees it, and only a failure shows, as a notice. One per
//! project, set on the desktop's settings page or by hand in ~/.config/tazuna/hooks.json
//! (`{"/path/to/project": {"after_turn": "cargo fmt"}}`). It lives in the user's config, never the repository's: a
//! repository cannot make tazuna run anything.

use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn file() -> Option<PathBuf> {
    crate::platform::home().map(|h| h.join(".config/tazuna/hooks.json"))
}

fn key(cwd: &Path) -> String {
    cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf()).to_string_lossy().into_owned()
}

/// The command to run after a turn that changed files in `cwd`, if the user set one.
pub fn after_turn(cwd: &Path) -> Option<String> {
    let conf: Value = serde_json::from_str(&std::fs::read_to_string(file()?).ok()?).ok()?;
    conf[key(cwd)]["after_turn"].as_str().map(str::trim).filter(|c| !c.is_empty()).map(String::from)
}

/// Why hooks.json cannot be read, when it is there and cannot: no command runs then, in any project.
pub fn unreadable() -> Option<String> {
    crate::mcpc::read_object(&file()?).err().map(|e| format!("{e:#}"))
}

/// Sets `cwd`'s command (empty: none). A file that does not parse is left alone: it holds the other projects' commands
/// (until 0.11.0 one slip in it and the next command set here wiped them all; review 36).
pub fn set_after_turn(cwd: &Path, cmd: &str) -> Result<()> {
    set_in(&file().context("no home folder")?, cwd, cmd)
}

fn set_in(path: &Path, cwd: &Path, cmd: &str) -> Result<()> {
    let mut conf = crate::mcpc::read_object(path)?;
    let cmd = cmd.trim();
    if cmd.is_empty() {
        conf.as_object_mut().map(|m| m.shift_remove(&key(cwd)));
    } else {
        conf[key(cwd)] = json!({"after_turn": cmd});
    }
    crate::mcpc::write_private(path, &conf)
}

/// Runs `cmd` in `cwd` on a thread of its own; its outcome comes back on `tx` as `{"type": "tazuna_hook", "ok", "text"}`
/// (text: a line on success, the output's tail on a failure).
pub fn spawn(cwd: PathBuf, cmd: String, tx: std::sync::mpsc::Sender<Value>) {
    std::thread::spawn(move || {
        let o = crate::verify::run(&cwd, &cmd);
        let text = if o.ok {
            format!("hook `{cmd}` ran ({:.1} s)", o.secs)
        } else {
            let tail: Vec<&str> = o.output.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect();
            format!("hook `{cmd}` failed{}:\n{}", if o.timed_out { " (timed out)" } else { "" }, tail.join("\n"))
        };
        let _ = tx.send(json!({"type": "tazuna_hook", "ok": o.ok, "text": text}));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slip_in_the_file_keeps_the_other_projects_commands() {
        let dir = std::env::temp_dir().join(format!("tazuna-hooks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hooks.json");
        for slip in ["{\n  \"/work/a\": {\"after_turn\": \"cargo fmt\"},\n}", "[]"] {
            std::fs::write(&file, slip).unwrap();
            let e = format!("{:#}", set_in(&file, &dir, "make fmt").unwrap_err());
            assert!(e.contains("hooks.json"), "{e}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), slip, "left as it is");
        }
        std::fs::write(&file, r#"{"/work/a": {"after_turn": "cargo fmt"}}"#).unwrap();
        set_in(&file, &dir, "make fmt").unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((&v["/work/a"]["after_turn"], &v[key(&dir)]["after_turn"]), (&json!("cargo fmt"), &json!("make fmt")));
        set_in(&file, &dir, " ").unwrap();
        assert!(!std::fs::read_to_string(&file).unwrap().contains("make fmt"), "empty: none");
        // one that is a link into someone's dotfiles stays a link
        #[cfg(unix)]
        {
            let link = dir.join("link.json");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            set_in(&link, &dir, "make fmt").unwrap();
            assert!(link.is_symlink() && std::fs::read_to_string(&file).unwrap().contains("make fmt"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hook_is_set_per_project_and_runs_its_command() {
        let dir = std::env::temp_dir().join(format!("tazuna-hook-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(dir.clone(), "echo formatted > out.txt".into(), tx.clone());
        let v = rx.recv().unwrap();
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(std::fs::read_to_string(dir.join("out.txt")).unwrap().trim(), "formatted", "in the project's folder");
        spawn(dir.clone(), "echo nope; exit 3".into(), tx);
        let v = rx.recv().unwrap();
        assert!(v["ok"] == false && v["text"].as_str().unwrap().contains("nope"), "{v}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
