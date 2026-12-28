//! Labels for runs: the training data for routing (Jev). Kept in their own append-only file next to the run log.
//!
//! - `user`: your verdict, `/good` or `/bad` in the live UI or `tazuna --verdict`. Strongest signal.
//! - `git`: whether a run's changes later landed in a commit (`kept`) or were thrown away (`discarded`).

use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::{collections::HashMap, path::{Path, PathBuf}, process::Command};

/// A run whose changes are in no commit and gone from the working tree after this long counts as discarded.
const DISCARD_AFTER_SECS: u64 = 24 * 3600;

#[cfg(not(test))]
pub fn dir() -> Result<PathBuf> {
    Ok(crate::platform::home().context("HOME")?.join(".local/share/tazuna"))
}

/// Tests keep out of the user's own: their empty runs stood in its log, and a linked computer went on to send.
#[cfg(test)]
pub fn dir() -> Result<PathBuf> {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    Ok(DIR.get_or_init(|| { let d = std::env::temp_dir().join(format!("tazuna-tests-{}", std::process::id())); std::fs::create_dir_all(&d).expect("a folder for the tests"); d }).clone())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn read_jsonl(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub fn runs(base: &Path) -> Vec<Value> {
    read_jsonl(&base.join("runs.jsonl"))
}

pub fn add(base: &Path, run: &str, verdict: &str, note: &str, source: &str) -> Result<()> {
    let line = json!({"ts": now(), "run": run, "verdict": verdict, "note": note, "source": source});
    Ok(crate::runlog::append(&base.join("labels.jsonl"), &line.to_string())?)
}

/// The label that counts for each run: the latest user verdict, else the latest git one.
pub fn load(base: &Path) -> HashMap<String, Value> {
    let mut out: HashMap<String, Value> = HashMap::new();
    for l in read_jsonl(&base.join("labels.jsonl")) {
        let Some(run) = l["run"].as_str().map(String::from) else { continue };
        let keep_old = out.get(&run).is_some_and(|old| old["source"] == "user" && l["source"] != "user");
        if !keep_old {
            out.insert(run, l);
        }
    }
    out
}

/// `tazuna --verdict good|bad [--note ..] [--id RUN]`: labels a run (default: the latest one).
pub fn verdict(base: &Path, verdict: &str, note: &str, run: Option<&str>) -> Result<String> {
    anyhow::ensure!(matches!(verdict, "good" | "bad"), "verdict must be good or bad");
    let id = match run {
        Some(id) => id.to_string(),
        None => runs(base).iter().rev().find_map(|r| r["id"].as_str().map(String::from)).context("no run to label yet (runs from tazuna 0.0.7 on have ids)")?,
    };
    add(base, &id, verdict, note, "user")?;
    Ok(id)
}

fn git(cwd: &Path, args: &[&str]) -> Option<String> {
    Command::new("git").args(args).current_dir(cwd).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Labels finished runs from git: `kept` when any file the run produced was later committed with exactly that content,
/// `discarded` when a day has passed and none of it is committed or still in the working tree. `only` limits it to runs
/// in one repo. Returns (kept, discarded). Two git processes a folder, however many runs it has: one for each file and each
/// commit had taken 640 of them at every start of the terminal, for 40 runs of four files (2026-12-28).
// ponytail: exact content match only; a run whose output you edited before committing stays unlabelled
pub fn label_git(base: &Path, only: Option<&Path>) -> Result<(usize, usize)> {
    // only the fields used, a line at a time: the whole log as JSON values (11 MB of runs, 2026-12-19) took the launch to a
    // 122 MiB peak and left 43 MiB held, where tazuna is ~8 MiB without it
    #[derive(serde::Deserialize)]
    struct Row { id: Option<Value>, ts: Option<Value>, meta: Option<Meta>, git: Option<Git> }
    #[derive(serde::Deserialize)]
    struct Meta { cwd: Option<Value> }
    #[derive(serde::Deserialize)]
    struct Git { after: Option<Value> }
    /// A run's id, when it ended, and what it left: (path from the repository's top, hash).
    type Left = (String, u64, Vec<(String, String)>);
    let labelled = load(base);
    let mut folders: std::collections::BTreeMap<String, Vec<Left>> = Default::default();
    for r in crate::runlog::rows::<Row>(&base.join("runs.jsonl")) {
        let (Some(Value::String(id)), Some(Value::String(cwd)), Some(Value::Object(after))) = (r.id, r.meta.and_then(|m| m.cwd), r.git.and_then(|g| g.after)) else { continue };
        if labelled.contains_key(&id) || after.is_empty() || only.is_some_and(|o| o != Path::new(&cwd)) {
            continue;
        }
        let files = after.into_iter().filter_map(|(p, h)| h.as_str().filter(|h| *h != "deleted").map(|h| (p, h.to_string()))).collect();
        folders.entry(cwd).or_default().push((id, r.ts.as_ref().and_then(Value::as_u64).unwrap_or(0), files));
    }
    let (mut kept, mut discarded) = (0, 0);
    for (cwd, runs) in folders {
        let cwd = Path::new(&cwd);
        let Some((top, _)) = cwd.is_dir().then(|| crate::platform::repo(cwd)).flatten() else { continue };
        let mut paths: Vec<&str> = runs.iter().flat_map(|r| &r.2).map(|f| f.0.as_str()).collect();
        paths.sort_unstable();
        paths.dedup();
        let (Some(committed), Some(here)) = (committed(&top, runs.iter().map(|r| r.1).min().unwrap_or(0), &paths), here(&top, &paths)) else { continue };
        for (id, ts, files) in &runs {
            if files.iter().any(|f| committed.get(&(f.0.as_str(), f.1.clone())).is_some_and(|at| at >= ts)) {
                add(base, id, "kept", "its changes were committed", "git")?;
                kept += 1;
            } else if now().saturating_sub(*ts) > DISCARD_AFTER_SECS && !files.iter().any(|(p, h)| here.get(p.as_str()) == Some(h)) {
                add(base, id, "discarded", "its changes are in no commit and gone from the working tree", "git")?;
                discarded += 1;
            }
        }
    }
    Ok((kept, discarded))
}

/// Paths in one command: Windows takes 32,000 characters.
const SOME: usize = 200;

/// What the commits of every branch since `since` made of `paths`: (path, content's hash) and when last. None: git gave none.
fn committed<'a>(top: &Path, since: u64, paths: &[&'a str]) -> Option<HashMap<(&'a str, String), u64>> {
    let mut out = HashMap::new();
    for some in paths.chunks(SOME) {
        let mut args: Vec<String> = ["log", "--all", "--raw", "-z", "--no-abbrev", "--no-renames", "--format=%x01%ct"].map(String::from).to_vec();
        args.extend([format!("--since=@{since}"), "--".into()]);
        args.extend(some.iter().map(|p| format!(":(top,literal){p}")));
        let text = git(top, &args.iter().map(String::as_str).collect::<Vec<_>>())?;
        let (mut at, mut hash) = (0, "");
        for word in text.split('\0') {
            if !hash.is_empty() {
                if let Ok(i) = some.binary_search(&word) {
                    let last = out.entry((some[i], hash.to_string())).or_insert(at);
                    *last = at.max(*last);
                }
                hash = "";
            } else if let Some(t) = word.trim_start().strip_prefix('\x01') {
                at = t.trim().parse().unwrap_or(0);
            } else if let Some(change) = word.trim_start().strip_prefix(':') {
                // modes, the hash before and after, what was done; its path is the next word
                hash = change.split(' ').nth(3).unwrap_or_default();
            }
        }
    }
    Some(out)
}

/// The hashes of those of `paths` that are files in the work tree now. None: git gave none.
fn here<'a>(top: &Path, paths: &[&'a str]) -> Option<HashMap<&'a str, String>> {
    let there: Vec<&str> = paths.iter().filter(|p| top.join(p).is_file()).copied().collect();
    let mut out = HashMap::new();
    for some in there.chunks(SOME) {
        let hashes = git(top, &[&["hash-object", "--"][..], some].concat())?;
        out.extend(some.iter().copied().zip(hashes.lines().map(String::from)));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_labels_committed_runs_as_kept() {
        let base = std::env::temp_dir().join(format!("tazuna-labels-{}", std::process::id()));
        let repo = base.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let g = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&repo).output().unwrap().status.success(), "{args:?}");
        g(&["init", "-q"]);
        std::fs::write(repo.join("a.txt"), "agent wrote this\n").unwrap();
        let hash = git(&repo, &["hash-object", "a.txt"]).unwrap();
        let run = json!({"id": "r1", "ts": now() - 5, "meta": {"cwd": repo}, "git": {"after": {"a.txt": hash}}});
        std::fs::write(base.join("runs.jsonl"), format!("{run}\n")).unwrap();
        assert_eq!(label_git(&base, None).unwrap(), (0, 0), "not committed yet, and too recent to call discarded");
        g(&["add", "a.txt"]);
        g(&["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "keep"]);
        assert_eq!(label_git(&base, None).unwrap(), (1, 0));
        assert_eq!(load(&base)["r1"]["verdict"], "kept");
        assert_eq!(verdict(&base, "bad", "wrong approach", None).unwrap(), "r1", "defaults to the latest run");
        add(&base, "r1", "kept", "", "git").unwrap();
        assert_eq!(load(&base)["r1"]["verdict"], "bad", "a user verdict beats git");
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn many_runs_are_labelled_at_once() {
        let base = std::env::temp_dir().join(format!("tazuna-labels-many-{}", std::process::id()));
        let repo = base.join("repo");
        std::fs::create_dir_all(repo.join("sub")).unwrap();
        let g = |args: &[&str]| git(&repo, &[&["-c", "user.email=t@t", "-c", "user.name=t"][..], args].concat()).unwrap();
        g(&["init", "-q"]);
        std::fs::write(repo.join("first"), "x").unwrap();
        g(&["add", "."]);
        g(&["commit", "-qm", "first"]);
        let old = now() - 3 * 86_400;
        let mut log = String::new();
        let mut run = |id: &str, cwd: &Path, ts: u64, path: &str, text: &str| {
            std::fs::write(base.join("text"), text).unwrap();
            let hash = git(&repo, &["hash-object", "--", &base.join("text").to_string_lossy()]).unwrap();
            log += &format!("{}\n", json!({"id": id, "ts": ts, "meta": {"cwd": cwd}, "git": {"after": {path: hash, "gone": "deleted"}}}));
        };
        // names git would quote; each committed with what the run left, on another branch too
        for (id, path) in [("spaces", "a b.txt"), ("umlaut", "sub/ä.txt"), ("odd", "[a]*.txt"), ("branch", "other.txt")] {
            run(id, &repo, old, path, id);
        }
        run("from a folder in it", &repo.join("sub"), old, "sub/deep.txt", "deep");
        run("earlier content", &repo, old, "a b.txt", "never committed");
        run("still there", &repo, old, "new.txt", "still");
        run("changed since", &repo, old, "new.txt", "was");
        run("fresh", &repo, now() - 60, "none.txt", "was");
        run("after the commit", &repo, now() + 1000, "a b.txt", "spaces");
        std::fs::write(base.join("runs.jsonl"), log).unwrap();
        for (path, text) in [("a b.txt", "spaces"), ("sub/ä.txt", "umlaut"), ("sub/deep.txt", "deep")] {
            std::fs::write(repo.join(path), text).unwrap();
        }
        if cfg!(not(windows)) {
            std::fs::write(repo.join("[a]*.txt"), "odd").unwrap();
        }
        g(&["add", "."]);
        g(&["commit", "-qm", "kept"]);
        std::fs::write(repo.join("a b.txt"), "changed later").unwrap();
        g(&["commit", "-qam", "more"]);
        g(&["checkout", "-qb", "side"]);
        std::fs::write(repo.join("other.txt"), "branch").unwrap();
        g(&["add", "."]);
        g(&["commit", "-qm", "side"]);
        g(&["checkout", "-q", "-"]);
        std::fs::write(repo.join("new.txt"), "still").unwrap();
        label_git(&base, Some(&repo)).unwrap();
        assert!(!load(&base).contains_key("from a folder in it"), "another folder's");
        label_git(&base, None).unwrap();
        let said = load(&base);
        let verdict = |id: &str| said.get(id).map_or("none", |l| l["verdict"].as_str().unwrap()).to_string();
        for (id, is) in [("spaces", "kept"), ("umlaut", "kept"), ("odd", if cfg!(windows) { "discarded" } else { "kept" }), ("branch", "kept"), ("from a folder in it", "kept"), ("earlier content", "discarded"),
            ("still there", "none"), ("changed since", "discarded"), ("fresh", "none"), ("after the commit", "none")] {
            assert_eq!(verdict(id), is, "{id}");
        }
        assert_eq!(label_git(&base, None).unwrap(), (0, 0), "once");
        std::fs::remove_dir_all(&base).unwrap();
    }
}
