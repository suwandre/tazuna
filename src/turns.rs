//! What each turn changed in a project, and its undo (the desktop app's change card, 2026-11-16).
//!
//! Before and after a turn the work tree is written as a git tree (a private index file seeded from the repo's, `git add
//! -A`, `git write-tree`): ignored files stay out, nothing is staged or committed, and the user's index is untouched. The
//! two trees give the turn's files and line counts and each file's diff, whichever engine made the change (an edit tool
//! or a shell command). Undo writes the files back from the tree before, only while they are still as the turn left them.

use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::Command;

fn git(cwd: &Path, args: &[&str], index: Option<&Path>) -> Result<String> {
    let mut c = crate::changes::git(cwd);
    c.args(args);
    if let Some(i) = index {
        c.env("GIT_INDEX_FILE", i);
    }
    let o = c.output().context("running git")?;
    if !o.status.success() {
        bail!("git {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The work tree as a git tree id; None outside a git repo. Writes blob and tree objects to the repo (unreferenced: git's
/// gc drops them in time) and nothing else.
pub fn snapshot(cwd: &Path) -> Option<String> {
    let real = git(cwd, &["rev-parse", "--path-format=absolute", "--git-path", "index"], None).ok()?;
    // one index file per call: two snapshots at once in one process (tests run in threads) shared it and broke each other
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let index = std::env::temp_dir().join(format!("tazuna-index-{}-{n}", std::process::id()));
    // seeded from the repo's index, `add -A` hashes only the files whose stat changed
    crate::changes::copy_index(Path::new(real.trim_end()), &index);
    let tree = git(cwd, &["add", "-A"], Some(&index)).and_then(|_| git(cwd, &["write-tree"], Some(&index))).ok();
    let _ = std::fs::remove_file(&index);
    tree.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// The repository's root: the files' paths are from there, whatever folder of it the project is (Undo in a subfolder looked
/// for "app/app/a.ts" and said the file had changed).
fn top(cwd: &Path) -> std::path::PathBuf {
    git(cwd, &["rev-parse", "--show-toplevel"], None).map_or(cwd.into(), |t| t.trim_end().into())
}

/// One file a turn changed: its path, lines added and removed (None for a binary file), and A, M or D.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    pub added: Option<u64>,
    pub removed: Option<u64>,
    pub status: char,
}

/// The files that differ between two trees.
pub fn files(cwd: &Path, before: &str, after: &str) -> Vec<File> {
    if before == after {
        return vec![];
    }
    let (Ok(num), Ok(names)) = (
        git(cwd, &["diff", "--no-renames", "--numstat", "-z", before, after], None),
        git(cwd, &["diff", "--no-renames", "--name-status", "-z", before, after], None),
    ) else {
        return vec![];
    };
    let mut status = std::collections::HashMap::new();
    let mut parts = names.split('\0');
    while let (Some(s), Some(p)) = (parts.next(), parts.next()) {
        status.insert(p.to_string(), s.chars().next().unwrap_or('M'));
    }
    let mut out: Vec<File> = num.split('\0').filter(|l| !l.is_empty()).filter_map(|l| {
        let mut f = l.splitn(3, '\t');
        let (a, r, p) = (f.next()?, f.next()?, f.next()?);
        Some(File { path: p.to_string(), added: a.parse().ok(), removed: r.parse().ok(), status: *status.get(p).unwrap_or(&'M') })
    }).collect();
    // a file the turn did not delete but newly ignored (it wrote a .gitignore over it): still on disk, out of the tree
    // after since `add -A` skips ignored files, and no change of the turn (review 16: three .pyc files read "deleted")
    let top = if out.iter().any(|f| f.status == 'D') { top(cwd) } else { cwd.into() };
    let kept: Vec<String> = out.iter().filter(|f| f.status == 'D' && top.join(&f.path).exists()).map(|f| f.path.clone()).collect();
    if !kept.is_empty() {
        let ignored = ignored(&top, &kept);
        out.retain(|f| !(f.status == 'D' && ignored.contains(&f.path)));
    }
    out
}

/// The files a turn's agent changed among those that differ: written while one of its tools ran (`runs`: each tool call's
/// start and end, an unfinished one up to now), give or take two seconds for the file system's clock. Another program
/// writing in the project meanwhile (a benchmark beside the chat, 2026-12-08) is no change of the turn, and Undo leaves
/// it alone. A deleted file has no time to tell: it stays.
pub fn by_agent(cwd: &Path, files: Vec<File>, runs: &[(std::time::SystemTime, Option<std::time::SystemTime>)]) -> Vec<File> {
    use std::time::{Duration, SystemTime};
    let slack = Duration::from_secs(2);
    let (now, top) = (SystemTime::now(), if files.is_empty() { cwd.into() } else { top(cwd) });
    files.into_iter().filter(|f| {
        let Ok(at) = std::fs::symlink_metadata(top.join(&f.path)).and_then(|m| m.modified()) else { return true };
        runs.iter().any(|(a, b)| at + slack >= *a && at <= b.unwrap_or(now) + slack)
    }).collect()
}

/// Each tool call's id, start and end.
pub type ToolRuns = Vec<(String, std::time::SystemTime, Option<std::time::SystemTime>)>;

/// Each tool call's start (its `tool_use` came) and end (its result came), for the turn's change card.
pub fn note_tool_runs(runs: &mut ToolRuns, e: &serde_json::Value) {
    let now = std::time::SystemTime::now();
    let kind = e["type"].as_str();
    for c in e["message"]["content"].as_array().into_iter().flatten() {
        match (kind, c["type"].as_str(), c["id"].as_str().or(c["tool_use_id"].as_str())) {
            (Some("assistant"), Some("tool_use"), Some(id)) if !runs.iter().any(|r| r.0 == id) => runs.push((id.to_string(), now, None)),
            (Some("user"), Some("tool_result"), Some(id)) => {
                if let Some(r) = runs.iter_mut().find(|r| r.0 == id && r.2.is_none()) {
                    r.2 = Some(now);
                }
            }
            _ => {}
        }
    }
}

/// Which of `paths` git ignores now (`git check-ignore` exits 1 when none is, so not through `git`; `-z` needs `--stdin`).
fn ignored(cwd: &Path, paths: &[String]) -> std::collections::HashSet<String> {
    use std::io::Write;
    let child = Command::new("git").args(["check-ignore", "-z", "--stdin"]).current_dir(cwd).stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn();
    let Ok(mut child) = child else { return Default::default() };
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(paths.join("\0").as_bytes());
    }
    child.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect())
        .unwrap_or_default()
}

/// One file's unified diff between two trees, cut at `max` bytes.
pub fn diff(cwd: &Path, before: &str, after: &str, path: &str, max: usize) -> String {
    let mut d = git(cwd, &[&crate::changes::DIFF[..], &["--no-renames", before, after, "--", path]].concat(), None).unwrap_or_default();
    if d.len() > max {
        let mut cut = max;
        while !d.is_char_boundary(cut) {
            cut -= 1;
        }
        d.truncate(cut);
        d.push_str("\n… (cut)");
    }
    d
}

/// The blob id of `path` in `tree`, or None when the tree has no such file.
fn blob(cwd: &Path, tree: &str, path: &str) -> Option<String> {
    git(cwd, &["rev-parse", "--verify", "--quiet", &format!("{tree}:{path}")], None).ok().map(|s| s.trim().to_string())
}

/// The file on disk now, as a blob id (None when it does not exist).
fn on_disk(cwd: &Path, path: &str) -> Option<String> {
    cwd.join(path).is_file().then(|| git(cwd, &["hash-object", "--", path], None).ok()).flatten().map(|s| s.trim().to_string())
}

/// What Undo and Diff say when a turn's trees are gone.
pub const GONE: &str = "this turn's snapshot is gone (git cleaned it up)";

/// A turn's trees are no longer in the repository: snapshots are unreferenced objects, which git's gc drops in time (about
/// two weeks), and a card from a conversation opened again can outlive them. They read as "changed after that turn".
pub fn gone(cwd: &Path, before: &str, after: &str) -> bool {
    [before, after].iter().any(|t| git(cwd, &["cat-file", "-e", &format!("{t}^{{tree}}")], None).is_err())
}

/// Puts the turn's files back as they were before it. Refused, with nothing written, when any of them changed after the
/// turn (by the user or a later turn), or its snapshot is gone. ponytail: file modes are not restored (an executable bit a
/// turn added stays).
pub fn undo(cwd: &Path, before: &str, after: &str, changed: &[File]) -> Result<()> {
    if gone(cwd, before, after) {
        bail!("{GONE}");
    }
    let cwd = &top(cwd);
    for f in changed {
        if on_disk(cwd, &f.path) != blob(cwd, after, &f.path) {
            bail!("{} changed after that turn: undo works only while the files are as it left them", f.path);
        }
    }
    for f in changed {
        put(cwd, before, &f.path)?;
    }
    Ok(())
}

/// Takes an undo back (the desktop's Redo): the turn's files as the turn left them. Refused, with nothing written, when any
/// of them changed after the undo, or its snapshot is gone.
pub fn redo(cwd: &Path, before: &str, after: &str, changed: &[File]) -> Result<()> {
    if gone(cwd, before, after) {
        bail!("{GONE}");
    }
    let cwd = &top(cwd);
    for f in changed {
        if on_disk(cwd, &f.path) != blob(cwd, before, &f.path) {
            bail!("{} changed after the undo: redo works only while the files are as the undo left them", f.path);
        }
    }
    for f in changed {
        put(cwd, after, &f.path)?;
    }
    Ok(())
}

/// `path` as it is in `tree`: written from it, or removed where the tree has no such file.
fn put(cwd: &Path, tree: &str, path: &str) -> Result<()> {
    let full = cwd.join(path);
    match blob(cwd, tree, path) {
        Some(b) => {
            let o = Command::new("git").args(["cat-file", "blob", &b]).current_dir(cwd).output().context("running git")?;
            if !o.status.success() {
                bail!("could not read {path} from the snapshot");
            }
            if let Some(dir) = full.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&full, o.stdout).with_context(|| format!("writing {path}"))
        }
        None if full.exists() => std::fs::remove_file(&full).with_context(|| format!("removing {path}")),
        None => Ok(()),
    }
}

/// One piece of a diff (a file's header and one hunk) as a window before desktop 0.11 sends it, applied: reversed in the
/// work tree, or added to the index (`stage`). git checks the piece still fits. Newer windows: changes.rs.
pub fn apply_piece(cwd: &Path, patch: &str, stage: bool) -> Result<()> {
    use std::io::Write;
    let args: &[&str] = if stage { &["apply", "--cached", "--recount", "-"] } else { &["apply", "-R", "--recount", "-"] };
    let mut child = crate::changes::git(&top(cwd)).args(args).stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn().context("running git apply")?;
    child.stdin.take().context("git stdin")?.write_all(patch.as_bytes())?;
    let o = child.wait_with_output()?;
    if !o.status.success() {
        bail!("git apply: {}", String::from_utf8_lossy(&o.stderr).trim());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file another program wrote while the agent waited on its model is not the turn's; one written while a tool ran is,
    /// and so is a deleted one.
    #[test]
    fn only_files_written_while_a_tool_ran_are_the_turns() {
        use std::time::{Duration, SystemTime};
        let dir = std::env::temp_dir().join(format!("tazuna-by-agent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = SystemTime::now() - Duration::from_secs(60);
        std::fs::write(dir.join("bench.jsonl"), "x\n").unwrap();
        std::fs::File::options().write(true).open(dir.join("bench.jsonl")).unwrap().set_modified(old).unwrap();
        std::fs::write(dir.join("mine.txt"), "y\n").unwrap();
        let f = |p: &str, status| File { path: p.into(), added: Some(1), removed: Some(0), status };
        let all = vec![f("bench.jsonl", 'M'), f("mine.txt", 'A'), f("gone.txt", 'D')];
        let runs = [(SystemTime::now() - Duration::from_secs(5), Some(SystemTime::now()))];
        let kept: Vec<String> = by_agent(&dir, all.clone(), &runs).into_iter().map(|f| f.path).collect();
        assert_eq!(kept, ["mine.txt", "gone.txt"]);
        let open = [(SystemTime::now() - Duration::from_secs(5), None)];
        assert_eq!(by_agent(&dir, all.clone(), &open).len(), 2, "a tool still running counts up to now");
        assert_eq!(by_agent(&dir, all, &[]).len(), 1, "no tool ran: only the deletion stays");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_turn_shows_its_files_and_undo_puts_them_back() {
        let dir = std::env::temp_dir().join(format!("tazuna-turns-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let run = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&dir).output().unwrap().status.success());
        run(&["init", "-q"]);
        run(&["config", "user.email", "t@t"]);
        run(&["config", "user.name", "t"]);
        // the files as written (a Windows runner's git turns on autocrlf, and git apply then writes CRLF, as it should there)
        run(&["config", "core.autocrlf", "false"]);
        std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(dir.join("gone.txt"), "x\n").unwrap();
        std::fs::write(dir.join(".gitignore"), "ignored/\n").unwrap();
        run(&["add", "-A"]);
        run(&["commit", "-qm", "init"]);
        let index_before = std::fs::read(dir.join(".git/index")).unwrap();

        let before = snapshot(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "one\nTWO\nthree\n").unwrap();
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();
        std::fs::remove_file(dir.join("gone.txt")).unwrap();
        std::fs::create_dir_all(dir.join("ignored")).unwrap();
        std::fs::write(dir.join("ignored/big.bin"), "zzz").unwrap();
        let after = snapshot(&dir).unwrap();

        let fs = files(&dir, &before, &after);
        let by = |p: &str| fs.iter().find(|f| f.path == p).cloned();
        assert_eq!(fs.len(), 3, "{fs:?}");
        assert_eq!(by("a.txt").map(|f| (f.added, f.removed, f.status)), Some((Some(2), Some(1), 'M')));
        assert_eq!(by("new.txt").map(|f| f.status), Some('A'));
        assert_eq!(by("gone.txt").map(|f| f.status), Some('D'));
        assert!(diff(&dir, &before, &after, "a.txt", 10_000).contains("+TWO"));
        // the user's index is untouched (nothing staged)
        assert_eq!(std::fs::read(dir.join(".git/index")).unwrap(), index_before);

        // a snapshot git cleaned up: said so, not "changed after that turn"
        let lost = "0123456789abcdef0123456789abcdef01234567";
        assert!(gone(&dir, &before, lost) && !gone(&dir, &before, &after));
        assert_eq!(undo(&dir, &before, lost, &fs).unwrap_err().to_string(), GONE);
        // changed again after the turn: refused, nothing written
        std::fs::write(dir.join("new.txt"), "edited by the user\n").unwrap();
        assert!(undo(&dir, &before, &after, &fs).is_err());
        assert!(!dir.join("gone.txt").exists());
        std::fs::write(dir.join("new.txt"), "n\n").unwrap();

        undo(&dir, &before, &after, &fs).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "one\ntwo\n");
        assert_eq!(std::fs::read_to_string(dir.join("gone.txt")).unwrap(), "x\n");
        assert!(!dir.join("new.txt").exists());
        assert_eq!(snapshot(&dir).unwrap(), before);
        // redo: the files as the turn left them, then undone again; refused once a file changed after the undo
        redo(&dir, &before, &after, &fs).unwrap();
        assert_eq!(snapshot(&dir).unwrap(), after);
        undo(&dir, &before, &after, &fs).unwrap();
        std::fs::write(dir.join("a.txt"), "edited after the undo\n").unwrap();
        assert!(redo(&dir, &before, &after, &fs).is_err());
        assert!(!dir.join("new.txt").exists(), "nothing written");
        std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();

        // an older window's review: one piece staged, then reverted
        std::fs::write(dir.join("a.txt"), "one\nTWO\n").unwrap();
        let d = git(&dir, &["diff", "HEAD"], None).unwrap();
        let piece = |path: &str| {
            let start = d.find(&format!("diff --git a/{path}")).unwrap();
            let end = d[start + 1..].find("diff --git").map_or(d.len(), |e| start + 1 + e);
            d[start..end].to_string()
        };
        apply_piece(&dir, &piece("a.txt"), true).unwrap();
        assert!(git(&dir, &["diff", "--cached", "--name-only"], None).unwrap().contains("a.txt"), "staged");
        apply_piece(&dir, &piece("a.txt"), false).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "one\ntwo\n", "reverted in the work tree");
        assert!(apply_piece(&dir, &piece("a.txt"), false).is_err(), "no longer fits");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_a_turn_newly_ignores_is_not_a_deletion() {
        let dir = std::env::temp_dir().join(format!("tazuna-ignored-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pkg/__pycache__")).unwrap();
        let run = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&dir).output().unwrap().status.success());
        run(&["init", "-q"]);
        run(&["config", "user.email", "t@t"]);
        run(&["config", "user.name", "t"]);
        std::fs::write(dir.join("pkg/core.py"), "x = 1\n").unwrap();
        run(&["add", "-A"]);
        run(&["commit", "-qm", "init"]);
        // untracked, not ignored before the turn: in its snapshot
        std::fs::write(dir.join("pkg/__pycache__/core.pyc"), [0u8, 1, 2]).unwrap();
        let before = snapshot(&dir).unwrap();
        std::fs::write(dir.join(".gitignore"), "__pycache__/\n").unwrap();
        let after = snapshot(&dir).unwrap();
        let fs = files(&dir, &before, &after);
        assert!(fs.iter().all(|f| f.path != "pkg/__pycache__/core.pyc"), "{fs:?}");
        assert!(fs.iter().any(|f| f.path == ".gitignore" && f.status == 'A'), "{fs:?}");
        // a file really deleted still shows as deleted
        std::fs::remove_file(dir.join("pkg/core.py")).unwrap();
        let later = snapshot(&dir).unwrap();
        assert!(files(&dir, &after, &later).iter().any(|f| f.path == "pkg/core.py" && f.status == 'D'));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A project that is a folder of its repository: its turns' files are found, and undone, from the root's paths.
    #[test]
    fn a_turn_in_a_subfolder_is_undone() {
        let dir = std::env::temp_dir().join(format!("tazuna-turns-sub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join("app");
        std::fs::create_dir_all(&app).unwrap();
        let run = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&dir).output().unwrap().status.success());
        for a in [&["init", "-q"][..], &["config", "user.email", "t@t"], &["config", "user.name", "t"], &["config", "core.autocrlf", "false"]] {
            run(a);
        }
        std::fs::write(app.join("a.txt"), "one\n").unwrap();
        std::fs::write(dir.join("beside.txt"), "x\n").unwrap();
        run(&["add", "-A"]);
        run(&["commit", "-qm", "init"]);
        let before = snapshot(&app).unwrap();
        let start = std::time::SystemTime::now();
        std::fs::write(app.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(app.join("new.txt"), "n\n").unwrap();
        std::fs::remove_file(dir.join("beside.txt")).unwrap();
        let after = snapshot(&app).unwrap();
        let fs = files(&app, &before, &after);
        assert_eq!(by_agent(&app, fs.clone(), &[(start, None)]).len(), 3);
        assert_eq!(by_agent(&app, fs.clone(), &[]).len(), 1, "a time is read for each file still there");
        undo(&app, &before, &after, &fs).unwrap();
        assert_eq!((std::fs::read_to_string(app.join("a.txt")).unwrap().as_str(), app.join("new.txt").exists(), dir.join("beside.txt").exists()), ("one\n", false, true));
        redo(&app, &before, &after, &fs).unwrap();
        assert_eq!((std::fs::read_to_string(app.join("a.txt")).unwrap().as_str(), app.join("new.txt").exists(), dir.join("beside.txt").exists()), ("one\ntwo\n", true, false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
