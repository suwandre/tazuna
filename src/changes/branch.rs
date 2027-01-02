//! The branches of a repository (the desktop's list on its start page and in the folder's menu, 2026-12-31): all of them, and
//! the folder put on another one. By the user's own git, with their settings and hooks, and never by force: what is not
//! committed stays as it is, or nothing happens.

use super::commit::{branch_of, default_of, no, no_with, own, remote_of, tip};
use super::{Repo, run, text};
use crate::platform;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// As many as the window gets, the newest first; how many are left out is said.
const MOST: usize = 5000;

/// The branch this folder is on, read from its HEAD: no git command, so it can be asked before every message.
pub fn here(cwd: &Path) -> Option<String> {
    let head = std::fs::read_to_string(platform::repo(cwd)?.1.join("HEAD")).ok()?;
    // (a repository that keeps its branches in one table has a placeholder there)
    head.trim().strip_prefix("ref: refs/heads/").filter(|b| *b != ".invalid").map(String::from)
}

/// Every branch, by its last commit: its name, that time, the folder that has it open; then `far`, those only a remote has.
/// With them the one this folder is on, the remote's default one, and how many files here are not committed.
pub(super) fn list(cwd: &Path) -> Result<Value> {
    let repo = Repo::at(cwd).ok().context("This folder is not a git repository.")?;
    let on = branch_of(&repo);
    let main = default_of(&repo, remote_of(&repo, on.as_deref()).as_deref());
    let refs = |more: &str| run(repo.git().args(["for-each-ref", "--sort=-committerdate", &format!("--format=%(refname)%00%(committerdate:unix)%00{more}"), "refs/heads", "refs/remotes"]), None);
    // (a git before 2.23 cannot say which folder has a branch)
    let all = text(&refs("%(worktreepath)").or_else(|_| refs(""))?);
    let rows: Vec<(&str, i64, &str)> = all.lines().filter_map(|l| {
        let mut p = l.split('\0');
        Some((p.next()?, p.next()?.parse().unwrap_or(0), p.next().unwrap_or_default()))
    }).collect();
    let mut out: Vec<Value> = vec![];
    let mut names = std::collections::HashSet::new();
    for (r, at, folder) in &rows {
        let Some(name) = r.strip_prefix("refs/heads/") else { continue };
        names.insert(name);
        // (the project's own part of that folder, where the project is a part of its repository; one that was deleted is none)
        let there = Some(PathBuf::from(folder)).filter(|p| !folder.is_empty() && on.as_deref() != Some(name) && p.is_dir()).map(|p| {
            let part = p.join(&repo.prefix);
            if part.is_dir() { part } else { p }.components().collect::<PathBuf>()
        });
        out.push(json!({"name": name, "at": at, "folder": there}));
    }
    let remotes = run(repo.git().arg("remote"), None).map(|o| text(&o)).unwrap_or_default();
    for (r, at, _) in &rows {
        let Some(rest) = r.strip_prefix("refs/remotes/") else { continue };
        // (a remote's own name can hold a slash)
        let known = remotes.lines().filter(|n| rest.strip_prefix(*n).is_some_and(|x| x.starts_with('/'))).max_by_key(|n| n.len());
        let Some((remote, name)) = known.map(|n| (n, &rest[n.len() + 1..])).or_else(|| rest.split_once('/')) else { continue };
        if name != "HEAD" && !names.contains(name) {
            out.push(json!({"name": name, "at": at, "far": remote}));
        }
    }
    let more = out.len().saturating_sub(MOST);
    if more > 0 {
        // (the two the list starts with are never among them)
        let keep = |v: &Value| [&on, &main].into_iter().flatten().any(|n| v["name"] == n.as_str());
        let old = out.split_off(MOST);
        out.extend(old.into_iter().filter(keep));
    }
    let changed = run(repo.git().args(["status", "--porcelain", "--no-renames", "--untracked-files=no"]), None).map_or(0, |o| text(&o).lines().count());
    Ok(json!({"on": on, "main": main, "changed": changed, "list": out, "more": more}))
}

/// A branch's whole ref, from its name and the remote that has it (`far`): the one here where there is one by now.
pub fn ref_of(cwd: &Path, name: &str, far: Option<&str>) -> Option<String> {
    let repo = Repo::at(cwd).ok()?;
    [Some(format!("refs/heads/{name}")), far.map(|r| format!("refs/remotes/{r}/{name}"))].into_iter().flatten().find(|r| tip(&repo, r).is_some())
}

/// The folder put on the branch `to`; one that only the remote `far` has becomes one here that follows it. git refuses where
/// that would write over something not committed, and so it does here for a file it is told to ignore (a .env: by itself git
/// writes over those without a word). Not ended half-way: with some files of each branch, nothing would be right.
pub(super) fn switch(cwd: &Path, cmd: &Value) -> Result<Value> {
    let repo = Repo::at(cwd).ok().context("This folder is not a git repository.")?;
    let to = cmd["to"].as_str().unwrap_or_default();
    let was = branch_of(&repo);
    let Some(from) = ref_of(cwd, to, cmd["far"].as_str()).filter(|_| !to.starts_with('-')) else {
        return no("gone", &format!("There is no branch called {to} any more."));
    };
    let mut c = own(&repo);
    c.args(["checkout", "-q", "--no-overwrite-ignore"]);
    if from.starts_with("refs/heads/") { c.args([to, "--"]) } else { c.args(["-b", to, "--track", &from, "--"]) };
    // (into a file: what a hook leaves running would hold a pipe open, and this would wait for it)
    let at = std::env::temp_dir().join(format!("tazuna-switch-{}-{:x}", std::process::id(), u64::from_le_bytes(platform::random())));
    let ran = std::fs::File::create_new(&at).and_then(|f| c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(f).status());
    let said = crate::strip_ansi(&text(&std::fs::read(&at).unwrap_or_default()));
    let _ = std::fs::remove_file(&at);
    let ok = ran.context("running git")?.success();
    // (a hook that runs after it can say no, and the folder is on the branch all the same)
    if branch_of(&repo).as_deref() == Some(to) && (ok || was.as_deref() != Some(to)) {
        return Ok(json!({"branch": to, "was": was, "output": (!ok).then(|| said.trim())}));
    }
    if said.contains("index.lock") {
        return no("locked", "Another git command is at work in this repository. Try again in a moment.");
    }
    // the files in its way, each on a line of its own after a tab, whatever language git speaks
    let files: Vec<&str> = said.lines().filter_map(|l| l.strip_prefix('\t')).map(str::trim).collect();
    if !files.is_empty() {
        return Ok(json!({"ok": false, "why": "files", "files": files[..files.len().min(50)], "n": files.len(), "error": format!("{to} has other versions of files here that are not committed.")}));
    }
    let why = said.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("warning:") && !l.starts_with("hint:")).unwrap_or("git did not switch and did not say why.");
    no_with("", why.trim_start_matches("error: ").trim_start_matches("fatal: "), &said)
}

#[cfg(test)]
mod tests {
    use super::super::commit::{Desk, begin};
    use super::super::tests::T;
    use super::*;

    fn step(t: &T, cmd: Value) -> Value {
        begin(&t.0, &cmd, &Desk::default())(&|_| {})
    }
    fn say(t: &T, a: &[&str]) -> String {
        text(&t.git(a)).trim().to_string()
    }
    fn read(t: &T, p: &str) -> String {
        std::fs::read_to_string(t.0.join(p)).unwrap_or_default()
    }
    fn names(v: &Value) -> Vec<String> {
        v["list"].as_array().unwrap().iter().map(|b| format!("{}{}", b["name"].as_str().unwrap(), b["far"].as_str().map_or(String::new(), |r| format!(" on {r}")))).collect()
    }
    /// main and other, `a.txt` different on each, `.env` ignored; on main.
    fn two(name: &str) -> T {
        let t = T::new(name);
        t.write(".gitignore", ".env\n");
        t.write("a.txt", "main\n");
        t.write("same.txt", "same\n");
        t.commit();
        t.git(&["checkout", "-q", "-b", "other"]);
        t.write("a.txt", "other\n");
        t.write("new.txt", "other\n");
        t.commit();
        t.git(&["checkout", "-q", "main"]);
        t
    }

    #[test]
    fn every_branch_is_listed() {
        let (t, far, up) = (two("branches"), T::new("branches-far"), T::new("branches-up"));
        for (n, r) in [("origin", &far), ("my/fork", &up)] {
            r.git(&["config", "receive.denyCurrentBranch", "ignore"]);
            t.git(&["remote", "add", n, &r.0.to_string_lossy()]);
            t.git(&["push", "-q", n, "main", "main:theirs"]);
        }
        t.git(&["push", "-q", "origin", "main:only/there"]);
        t.git(&["remote", "set-head", "origin", "main"]);
        let wt = t.0.with_file_name(format!("{}-wt", t.0.file_name().unwrap().to_string_lossy()));
        t.git(&["worktree", "add", "-q", "-b", "elsewhere", &wt.to_string_lossy()]);
        t.write("a.txt", "mine\n");
        t.write("untracked.txt", "x\n");
        let v = step(&t, json!({"do": "branches", "req": 4}));
        let mut all = names(&v);
        all.sort();
        assert_eq!(all, ["elsewhere", "main", "only/there on origin", "other", "theirs on my/fork", "theirs on origin"], "{v}");
        assert_eq!((&v["ok"], &v["on"], &v["main"], &v["changed"], &v["more"], &v["req"]), (&json!(true), &json!("main"), &json!("main"), &json!(1), &json!(0), &json!(4)), "{v}");
        let of = |n: &str| v["list"].as_array().unwrap().iter().find(|b| b["name"] == n).unwrap().clone();
        assert!(of("elsewhere")["folder"].as_str().unwrap().ends_with("-wt") && of("main")["folder"].is_null() && of("other")["folder"].is_null() && of("other")["at"].as_i64().unwrap() > 1_000_000_000, "{v}");
        // a folder that is gone is none to go to, and git's own word why it does not switch is passed on
        std::fs::remove_dir_all(&wt).unwrap();
        let v = step(&t, json!({"do": "branches"}));
        assert!(v["list"].as_array().unwrap().iter().all(|b| b["folder"].is_null()), "{v}");
        let v = step(&t, json!({"do": "switch", "to": "elsewhere"}));
        assert!(v["ok"] == false && v["error"].as_str().unwrap().contains("elsewhere") && !v["error"].as_str().unwrap().starts_with("fatal"), "{v}");
        // a commit alone, and a repository with none yet
        t.git(&["checkout", "-q", "--", "a.txt"]);
        t.git(&["checkout", "-q", "--detach"]);
        assert!(step(&t, json!({"do": "branches"}))["on"].is_null() && here(&t.0).is_none());
        assert_eq!(step(&t, json!({"do": "switch", "to": "other"}))["branch"], "other");
        let new = T::new("branches-new");
        assert_eq!((names(&step(&new, json!({"do": "branches"}))).len(), here(&new.0)), (0, Some("main".into())));
    }

    #[test]
    fn a_switch_keeps_what_is_not_committed_or_does_nothing() {
        let t = two("switch");
        // a file that is the same on both goes along, a new one too
        t.write("same.txt", "mine\n");
        t.write("notes.txt", "mine\n");
        let v = step(&t, json!({"do": "switch", "to": "other", "req": 2}));
        assert_eq!((&v["ok"], &v["branch"], &v["was"], &v["output"], &v["req"]), (&json!(true), &json!("other"), &json!("main"), &json!(null), &json!(2)), "{v}");
        assert_eq!((read(&t, "a.txt"), read(&t, "same.txt"), read(&t, "notes.txt"), here(&t.0)), ("other\n".into(), "mine\n".into(), "mine\n".into(), Some("other".into())));
        // one that differs is in the way: nothing at all happens
        t.write("a.txt", "mine\n");
        let before = say(&t, &["status", "--porcelain"]);
        let v = step(&t, json!({"do": "switch", "to": "main"}));
        assert_eq!((&v["ok"], &v["why"], &v["files"], &v["n"]), (&json!(false), &json!("files"), &json!(["a.txt"]), &json!(1)), "{v}");
        assert_eq!((say(&t, &["status", "--porcelain"]), read(&t, "a.txt"), here(&t.0)), (before, "mine\n".into(), Some("other".into())));
        // so is a new one, and one git is told to ignore, which it would write over by itself
        t.git(&["checkout", "-q", "--", "a.txt"]);
        t.write(".env", "THEIRS=1\n");
        t.git(&["add", "-f", ".env"]);
        t.git(&["commit", "-qm", "env", "--", ".env"]);
        t.git(&["checkout", "-q", "main"]);
        t.write(".env", "MINE=1\n");
        t.write("new.txt", "mine\n");
        let v = step(&t, json!({"do": "switch", "to": "other"}));
        assert_eq!((&v["why"], &v["n"], read(&t, ".env"), read(&t, "new.txt"), here(&t.0)), (&json!("files"), &json!(2), "MINE=1\n".into(), "mine\n".into(), Some("main".into())), "{v}");
        // no branch, no option for git
        for to in ["nowhere", "-f", "", "HEAD", "refs/heads/other"] {
            let v = step(&t, json!({"do": "switch", "to": to}));
            assert_eq!((&v["ok"], &v["why"], here(&t.0)), (&json!(false), &json!("gone"), Some("main".into())), "{to}: {v}");
        }
    }

    #[test]
    fn a_branch_only_the_remote_has_becomes_one_here() {
        let (t, far) = (two("switch-far"), T::new("switch-far-far"));
        t.git(&["remote", "add", "origin", &far.0.to_string_lossy()]);
        t.git(&["push", "-q", "origin", "other:theirs"]);
        assert_eq!(step(&t, json!({"do": "switch", "to": "theirs"}))["why"], "gone", "not without its remote");
        let v = step(&t, json!({"do": "switch", "to": "theirs", "far": "origin"}));
        assert_eq!((&v["branch"], say(&t, &["rev-parse", "--abbrev-ref", "theirs@{u}"]), read(&t, "a.txt")), (&json!("theirs"), "origin/theirs".into(), "other\n".into()), "{v}");
        assert!(names(&step(&t, json!({"do": "branches"}))).contains(&"theirs".to_string()));
        // one that is here by now is taken as it is
        t.git(&["checkout", "-q", "main"]);
        assert_eq!(step(&t, json!({"do": "switch", "to": "theirs", "far": "origin"}))["ok"], true);
        // a tag of the same name does not stand in for the branch
        t.git(&["tag", "main", "theirs"]);
        assert_eq!((&step(&t, json!({"do": "switch", "to": "main"}))["branch"], read(&t, "a.txt")), (&json!("main"), "main\n".into()));
    }

    /// The user's hooks run; one that fails after the switch has not undone it, and one that leaves something running is not waited for.
    #[test]
    fn hooks_run_and_do_not_hold_it() {
        let t = two("switch-hook");
        let hook = |s: &str| {
            t.write(".git/hooks/post-checkout", format!("#!/bin/sh\n{s}\n"));
            #[cfg(unix)]
            std::fs::set_permissions(t.0.join(".git/hooks/post-checkout"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        };
        hook("echo no lfs here >&2; exit 3");
        let v = step(&t, json!({"do": "switch", "to": "other"}));
        assert_eq!((&v["ok"], &v["branch"], v["output"].as_str().unwrap_or_default().contains("no lfs here")), (&json!(true), &json!("other"), true), "{v}");
        hook("sleep 30 &");
        let from = std::time::Instant::now();
        assert_eq!(step(&t, json!({"do": "switch", "to": "main"}))["ok"], true);
        assert!(from.elapsed() < std::time::Duration::from_secs(15), "{:?}", from.elapsed());
    }

    #[test]
    fn a_project_inside_its_repository_and_one_step_at_a_time() {
        let t = two("switch-part");
        t.write("app/x.txt", "x\n");
        t.commit();
        let wt = t.0.with_file_name(format!("{}-wt", t.0.file_name().unwrap().to_string_lossy()));
        t.git(&["worktree", "add", "-q", "-b", "elsewhere", &wt.to_string_lossy()]);
        let v = list(&t.0.join("app")).unwrap();
        let there = v["list"].as_array().unwrap().iter().find(|b| b["name"] == "elsewhere").unwrap()["folder"].as_str().unwrap().to_string();
        assert!(Path::new(&there).ends_with("app") && Path::new(&there).join("x.txt").is_file(), "{there}");
        std::fs::remove_dir_all(&wt).unwrap();
        // a commit at work holds the desk; the list only reads
        let desk = Desk::default();
        let held = begin(&t.0, &json!({"do": "undo"}), &desk);
        assert_eq!(begin(&t.0, &json!({"do": "switch", "to": "other"}), &desk)(&|_| {})["why"], "busy");
        assert_eq!(begin(&t.0, &json!({"do": "branches"}), &desk)(&|_| {})["ok"], true);
        drop(held);
        // a merge under way: git's own word for it
        t.write("a.txt", "again\n");
        t.commit();
        let _ = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "merge", "other"]).current_dir(&t.0).output();
        let v = step(&t, json!({"do": "switch", "to": "other"}));
        assert!(v["ok"] == false && !v["error"].as_str().unwrap().is_empty() && here(&t.0).as_deref() == Some("main"), "{v}");
    }
}
