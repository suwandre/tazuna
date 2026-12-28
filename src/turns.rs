//! What each turn changed in a project, and its undo (the desktop app's change card, 2026-11-16).
//!
//! Before and after a turn the work tree is written as a git tree (a private index file seeded from the repo's, filled as
//! `git add -A` would, `git write-tree`): ignored files stay out, nothing is staged or committed, and the user's index is untouched. The
//! two trees give the turn's files and line counts and each file's diff, whichever engine made the change (an edit tool
//! or a shell command). Undo writes the files back from the tree before, only while they are still as the turn left them.

use crate::beside::{self, Whose, Wrote};
use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

fn git(cwd: &Path, args: &[&str], index: Option<&Path>) -> Result<String> {
    git_fed(cwd, args, index, None)
}

fn git_fed(cwd: &Path, args: &[&str], index: Option<&Path>, input: Option<Vec<u8>>) -> Result<String> {
    use std::process::Stdio;
    let mut c = crate::changes::git(cwd);
    c.args(args);
    if let Some(i) = index {
        c.env("GIT_INDEX_FILE", i);
    }
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().context("running git")?;
    if let (Some(text), Some(mut to)) = (input, child.stdin.take()) {
        // (off this thread: git may answer before it has read all; one that stops early says why itself)
        std::thread::spawn(move || std::io::Write::write_all(&mut to, &text));
    }
    let o = child.wait_with_output().context("running git")?;
    if !o.status.success() {
        bail!("git {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The work tree as a git tree id; None outside a git repo. Writes blob and tree objects to the repo (unreferenced: git's
/// gc drops them in time) and nothing else.
pub fn snapshot(cwd: &Path) -> Option<String> {
    let at = git(cwd, &["rev-parse", "--path-format=absolute", "--git-path", "index", "--show-toplevel"], None).ok()?;
    let (real, top) = at.trim_end().split_once('\n')?;
    let top = Path::new(top.trim_end());
    // one index file per call: two snapshots at once in one process (tests run in threads) shared it and broke each other
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let index = std::env::temp_dir().join(format!("tazuna-index-{}-{n}", std::process::id()));
    // seeded from the repo's index, only the files whose stat changed are hashed
    crate::changes::copy_index(Path::new(real.trim_end()), &index);
    let added = match filled(top, &index) {
        Some(()) => Ok(String::new()),
        None => git(top, &["add", "-A"], Some(&index)),
    };
    let tree = added.and_then(|_| git(top, &["write-tree"], Some(&index))).ok();
    let _ = std::fs::remove_file(&index);
    tree.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// A file git doesn't know is kept in the repository's objects up to this size. A 60 MB data file that changed held each
/// message back by 2.6 s and left another 60 MB in `.git`, turn by turn (2026-12-28).
const BIG: u64 = 10 << 20;
/// What stands for a bigger one in the trees, so that a change of it is still one: this, its size and when it was written.
const STAND_IN: &str = "tazuna keeps no copy of this file, which is over 10 MB and not in git: ";

/// The work tree into `index` as `git add -A` does it, with stand-ins for its big untracked files; None: git would not. The
/// folder is walked once, beside the look at the known files: in one of 50,000 files a walk before `add -A` and its own held
/// each message back by 40 ms more, this by no more than `add -A` alone (80 ms; 45 where nothing is new).
fn filled(top: &Path, index: &Path) -> Option<()> {
    let list = std::thread::scope(|s| {
        let known = s.spawn(|| git(top, &["add", "-u"], Some(index)));
        let list = git(top, &["ls-files", "--others", "--exclude-standard", "-z"], Some(index));
        known.join().ok()?.ok()?;
        list.ok()
    })?;
    let size = |p: &str| std::fs::symlink_metadata(top.join(p)).ok().filter(|m| m.is_file() && m.len() > BIG);
    let (mut small, mut big) = (String::new(), vec![]);
    for p in list.split_terminator('\0') {
        match size(p) {
            Some(m) => big.push((p, m)),
            // (a repository of its own is named with a slash)
            None => small.extend([p.trim_end_matches('/'), "\0"]),
        }
    }
    if !small.is_empty() {
        git_fed(top, &["update-index", "--add", "-z", "--stdin"], Some(index), Some(small.into_bytes())).ok()?;
    }
    if big.is_empty() {
        return Some(());
    }
    let mut entries = String::new();
    for (p, m) in big {
        let written = m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        let blob = git_fed(top, &["hash-object", "-w", "--stdin"], None, Some(format!("{STAND_IN}{} bytes, written {written}\n", m.len()).into_bytes())).ok()?;
        entries += &format!("100644 {} 0\t{p}\0", blob.trim());
    }
    git_fed(top, &["update-index", "-z", "--index-info"], Some(index), Some(entries.into_bytes())).ok()?;
    Some(())
}

/// Those of `blobs` that are stand-ins.
fn stand_ins(cwd: &Path, blobs: &[&str]) -> std::collections::HashSet<String> {
    let ask = |how: &str, blobs: &[&str]| match blobs {
        [] => String::new(),
        _ => git_fed(cwd, &["cat-file", how], None, Some((blobs.join("\n") + "\n").into_bytes())).unwrap_or_default(),
    };
    // by their size first: most are whole source files with one line changed
    let sizes = ask("--batch-check=%(objectname) %(objectsize)", blobs);
    let (least, most) = (STAND_IN.len(), STAND_IN.len() + 80);
    let near: Vec<&str> = sizes.lines().filter_map(|l| l.split_once(' ')).filter(|(_, n)| n.parse().is_ok_and(|n| (least..most).contains(&n))).map(|(b, _)| b).collect();
    let text = ask("--batch=%(objectname)", &near);
    let (mut out, mut before) = (std::collections::HashSet::new(), "");
    for l in text.lines() {
        if l.starts_with(STAND_IN) {
            out.insert(before.to_string());
        }
        before = l;
    }
    out
}

/// The repository's root: the files' paths are from there, whatever folder of it the project is (Undo in a subfolder looked
/// for "app/app/a.ts" and said the file had changed).
pub fn top(cwd: &Path) -> std::path::PathBuf {
    git(cwd, &["rev-parse", "--show-toplevel"], None).map_or(cwd.into(), |t| t.trim_end().into())
}

/// One file a turn changed: its path, lines added and removed (None for a binary file), and A, M or D. `shared`: another
/// conversation at work in the folder may have written it (beside.rs), so Undo leaves it alone. `big`: too big to keep a copy
/// of (`BIG`), so Undo leaves it alone as well: it is `shared` too, which is all an older tazuna knows of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    pub path: String,
    pub added: Option<u64>,
    pub removed: Option<u64>,
    pub status: char,
    pub shared: bool,
    pub big: bool,
}

/// The files that differ between two trees.
pub fn files(cwd: &Path, before: &str, after: &str) -> Vec<File> {
    if before == after {
        return vec![];
    }
    let (Ok(num), Ok(names)) = (
        git(cwd, &["diff", "--no-renames", "--numstat", "-z", before, after], None),
        git(cwd, &["diff", "--no-renames", "--raw", "--no-abbrev", "-z", before, after], None),
    ) else {
        return vec![];
    };
    // (:100644 100644 <blob before> <blob after> M, then its path)
    let mut status = std::collections::HashMap::new();
    let mut parts = names.split('\0');
    while let (Some(s), Some(p)) = (parts.next(), parts.next()) {
        let w: Vec<&str> = s.split(' ').collect();
        status.insert(p, (w.last().and_then(|s| s.chars().next()).unwrap_or('M'), [w.get(2), w.get(3)].map(|b| b.copied().unwrap_or_default())));
    }
    let mut out: Vec<File> = num.split('\0').filter(|l| !l.is_empty()).filter_map(|l| {
        let mut f = l.splitn(3, '\t');
        let (a, r, p) = (f.next()?, f.next()?, f.next()?);
        Some(File { path: p.to_string(), added: a.parse().ok(), removed: r.parse().ok(), status: status.get(p).map_or('M', |s| s.0), ..File::default() })
    }).collect();
    // a stand-in is one line; an ordinary file may be one too
    let one = |f: &File| f.added.is_some_and(|n| n < 2) && f.removed.is_some_and(|n| n < 2);
    let blobs: Vec<&str> = out.iter().filter(|f| one(f)).filter_map(|f| status.get(f.path.as_str())).flat_map(|s| s.1).filter(|b| b.trim_start_matches('0') != "").collect();
    let big = stand_ins(cwd, &blobs);
    for f in out.iter_mut().filter(|f| status.get(f.path.as_str()).is_some_and(|s| s.1.iter().any(|b| big.contains(*b)))) {
        (f.added, f.removed, f.shared, f.big) = (None, None, true, true);
    }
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

/// The files a turn's agent changed among those that differ: written while one of its tools ran that can have written it
/// (`runs`: each call's start and end, an unfinished one up to now), give or take two seconds for the file system's clock.
/// Another program writing in the project meanwhile (a benchmark beside the chat, 2026-12-08) is no change of the turn, and
/// Undo leaves it alone; nor is what another conversation wrote (beside.rs, `theirs`). A deleted file has no time to tell: it
/// stays where a command ran.
pub fn by_agent(cwd: &Path, files: Vec<File>, runs: &ToolRuns, theirs: impl FnOnce(&Path, SystemTime) -> Vec<beside::Work>) -> Vec<File> {
    let mine: Vec<beside::Work> = runs.iter().filter_map(|r| match r.call.wrote(cwd) {
        Wrote::Nothing => None,
        // (an edit that failed wrote nothing itself; what ran on it, a hook, may have)
        Wrote::File(_) if r.failed => Some(beside::Work { wrote: Wrote::Any(vec![]), start: r.start, end: r.end }),
        wrote => Some(beside::Work { wrote, start: r.start, end: r.end }),
    }).collect();
    let (false, Some(since)) = (files.is_empty(), mine.iter().map(|w| w.start).min()) else { return vec![] };
    let top = beside::real(&top(cwd));
    let theirs = theirs(&top, since);
    files.into_iter().filter_map(|mut f| {
        let at = std::fs::symlink_metadata(top.join(&f.path)).and_then(|m| m.modified()).ok();
        // an edit's own file counts whenever it changed last: another conversation may have been at it since
        let timed = match at {
            Some(at) => mine.iter().any(|w| beside::ran_at(at, w.start, w.end)),
            None => mine.iter().any(|w| matches!(w.wrote, Wrote::Any(_))),
        };
        let whose = beside::whose(&top, &f.path, at, &mine, &theirs);
        f.shared = f.big || whose == Whose::Either;
        (whose != Whose::Theirs && (timed || f.shared)).then_some(f)
    }).collect()
}

/// A tool call of the turn: when it ran, and what it was.
#[derive(Clone, Debug)]
pub struct ToolRun {
    id: String,
    start: SystemTime,
    end: Option<SystemTime>,
    failed: bool,
    call: beside::Call,
}
pub type ToolRuns = Vec<ToolRun>;

/// Each tool call's start (its `tool_use` came) and end (its result came), for the turn's change card.
pub fn note_tool_runs(runs: &mut ToolRuns, e: &serde_json::Value) {
    let now = SystemTime::now();
    let kind = e["type"].as_str();
    for c in e["message"]["content"].as_array().into_iter().flatten() {
        match (kind, c["type"].as_str(), c["id"].as_str().or(c["tool_use_id"].as_str())) {
            (Some("assistant"), Some("tool_use"), Some(id)) if !runs.iter().any(|r| r.id == id) => {
                runs.push(ToolRun { id: id.to_string(), start: now, end: None, failed: false, call: beside::Call::of(c["name"].as_str().unwrap_or_default(), &c["input"]) });
            }
            (Some("user"), Some("tool_result"), Some(id)) => {
                if let Some(r) = runs.iter_mut().find(|r| r.id == id && r.end.is_none()) {
                    (r.end, r.failed) = (Some(now), c["is_error"] == true);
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

/// `path` is still as the turn left it (its tree `after`): neither the user nor another conversation changed it since.
pub fn as_left(cwd: &Path, after: &str, path: &str) -> bool {
    on_disk(&top(cwd), path) == blob(cwd, after, path)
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
    use serde_json::json;
    use std::time::Duration;

    fn file(p: &str, status: char) -> File {
        File { path: p.into(), added: Some(1), removed: Some(0), status, ..File::default() }
    }
    /// A tool call `from` seconds ago that ended `to` seconds ago (None: it runs).
    fn run_of(tool: &str, input: serde_json::Value, from: u64, to: Option<u64>) -> ToolRun {
        let ago = |s| SystemTime::now() - Duration::from_secs(s);
        ToolRun { id: format!("{tool}-{from}"), start: ago(from), end: to.map(ago), failed: false, call: beside::Call::of(tool, &input) }
    }
    fn alone(_: &Path, _: SystemTime) -> Vec<beside::Work> {
        vec![]
    }

    /// A big file git doesn't know: each change of it is on the turn's card, nothing of it goes into the repository, and Undo
    /// leaves it alone, whatever the turn did to it, and puts the others back.
    #[test]
    fn one_walk_makes_the_tree_of_add_all() {
        let dir = std::env::temp_dir().join(format!("tazuna-walk-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("nest")).unwrap();
        let g = |at: &Path, args: &[&str]| git(at, &[&["-c", "user.email=t@t", "-c", "user.name=t"][..], args].concat(), None).unwrap();
        let w = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
        g(&dir, &["init", "-q"]);
        for name in ["was a file", "changed", "deleted", "same"] {
            w(name, "one\n");
        }
        w(".gitignore", "*.log\n");
        g(&dir, &["add", "."]);
        g(&dir, &["commit", "-qm", "first"]);
        // a file that became a folder, one only announced (`add -N`), a repository within, a link, a program, an ignored one
        for name in ["was a file", "deleted"] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::create_dir_all(dir.join("was a file/ü")).unwrap();
        for (name, text) in [("was a file/ü/in", "in\n"), ("changed", "two\n"), ("announced", "a\n"), ("new", "n\n"), ("x.log", "l\n"), ("nest/n", "n\n")] {
            w(name, text);
        }
        g(&dir, &["add", "-N", "announced"]);
        g(&dir.join("nest"), &["init", "-q"]);
        g(&dir.join("nest"), &["add", "n"]);
        g(&dir.join("nest"), &["commit", "-qm", "n"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::os::unix::fs::symlink("nowhere", dir.join("link")).unwrap();
            std::fs::set_permissions(dir.join("new"), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let got = snapshot(&dir).unwrap();
        g(&dir, &["add", "-A"]);
        assert_eq!(got, g(&dir, &["write-tree"]).trim());
        assert_eq!(snapshot(&dir).unwrap(), got, "nothing is new to git now");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_big_file_is_named_and_not_kept() {
        let dir = std::env::temp_dir().join(format!("tazuna-big-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let g = |args: &[&str]| git(&dir, &[&["-c", "user.email=t@t", "-c", "user.name=t"][..], args].concat(), None).unwrap();
        g(&["init", "-q"]);
        let big = |name: &str, more: u64| std::fs::File::create(dir.join(name)).unwrap().set_len(BIG + more).unwrap();
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        big("tracked.bin", 1);
        g(&["add", "."]);
        g(&["commit", "-qm", "first"]);
        std::fs::write(dir.join("new one.txt"), "x\n").unwrap();
        std::fs::write(dir.join("gone.txt"), "x\n").unwrap();
        for (name, more) in [("data/ä b.db", 1), ("grows.db", 1), ("goes.db", 1), ("just under.db", 0)] {
            big(name, more);
        }
        // a repository within, which `git add` takes as one entry
        std::fs::create_dir_all(dir.join("inner")).unwrap();
        for args in [&["init", "-q"][..], &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "x"]] {
            git(&dir.join("inner"), args, None).unwrap();
        }
        let before = snapshot(&dir.join("data")).unwrap();
        assert_eq!(snapshot(&dir).unwrap(), before, "nothing changed, from any folder of it");
        let kept = |tree: &str, path: &str| git(&dir, &["cat-file", "blob", &format!("{tree}:{path}")], None).unwrap().len();
        assert_eq!((kept(&before, "just under.db"), kept(&before, "tracked.bin")), (BIG as usize, BIG as usize + 1), "what git knows is kept, and what is not too big");
        assert!(kept(&before, "data/ä b.db") < 200 && kept(&before, "new one.txt") == 2);
        assert!(git(&dir, &["ls-tree", &before, "inner"], None).unwrap().starts_with("160000"));

        big("grows.db", 9);
        big("made.db", 1);
        std::fs::remove_file(dir.join("goes.db")).unwrap();
        std::fs::remove_file(dir.join("gone.txt")).unwrap();
        std::fs::write(dir.join("a.txt"), "two\n").unwrap();
        let after = snapshot(&dir).unwrap();
        let changed = files(&dir, &before, &after);
        let said: Vec<_> = changed.iter().map(|f| (f.path.as_str(), f.status, f.big, f.shared, f.added)).collect();
        assert_eq!(said, [("a.txt", 'M', false, false, Some(1)), ("goes.db", 'D', true, true, None), ("gone.txt", 'D', false, false, Some(0)), ("grows.db", 'M', true, true, None), ("made.db", 'A', true, true, None)]);
        assert!(diff(&dir, &before, &after, "grows.db", 9999).contains("tazuna keeps no copy of this file"));
        let own = crate::session::Change { before: before.clone(), after: after.clone(), files: changed, at_block: 0, undone: false }.own();
        undo(&dir, &before, &after, &own).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "one\n");
        assert!(dir.join("gone.txt").exists() && !dir.join("goes.db").exists(), "never the stand-in in its place");
        assert_eq!(["grows.db", "made.db"].map(|f| std::fs::metadata(dir.join(f)).unwrap().len()), [BIG + 9, BIG + 1]);
        // the work tree alone was read: the user's own index has nothing of it
        assert_eq!(git(&dir, &["diff", "--cached", "--name-only"], None).unwrap(), "");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file another program wrote while the agent waited on its model is not the turn's; one written while a tool ran is,
    /// and so is a deleted one.
    #[test]
    fn only_files_written_while_a_tool_ran_are_the_turns() {
        let dir = std::env::temp_dir().join(format!("tazuna-by-agent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = SystemTime::now() - Duration::from_secs(60);
        std::fs::write(dir.join("bench.jsonl"), "x\n").unwrap();
        std::fs::File::options().write(true).open(dir.join("bench.jsonl")).unwrap().set_modified(old).unwrap();
        std::fs::write(dir.join("mine.txt"), "y\n").unwrap();
        let all = vec![file("bench.jsonl", 'M'), file("mine.txt", 'A'), file("gone.txt", 'D')];
        let test = json!({"command": "npm test"});
        let of = |runs: &ToolRuns| by_agent(&dir, all.clone(), runs, alone).into_iter().map(|f| f.path).collect::<Vec<_>>();
        assert_eq!(of(&vec![run_of("Bash", test.clone(), 5, Some(0))]), ["mine.txt", "gone.txt"]);
        assert_eq!(of(&vec![run_of("Bash", test, 5, None)]).len(), 2, "a tool still running counts up to now");
        assert!(of(&vec![]).is_empty(), "no tool ran: nothing is the turn's");
        assert!(of(&vec![run_of("Read", json!({"file_path": "a.rs"}), 5, None), run_of("Bash", json!({"command": "ls -la && cat a.rs"}), 5, None)]).is_empty(), "one that only read changed nothing: the user did");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Two conversations at work in one folder (review 56): one that changed nothing had the other's new file on its card,
    /// and its Undo deleted it.
    #[test]
    fn a_file_of_another_conversation_is_not_the_turns() {
        let dir = std::env::temp_dir().join(format!("tazuna-by-other-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["latency.svg", "a.rs", "b.rs", "both.rs", "gen.rs"] {
            std::fs::write(dir.join(f), "x\n").unwrap();
        }
        let real = beside::real(&dir);
        let work = |tool: &str, input: serde_json::Value, from: u64, to: Option<u64>| { let r = run_of(tool, input, from, to); beside::Work { wrote: r.call.wrote(&real), start: r.start, end: r.end } };
        let of = |files: &[&str], runs: Vec<ToolRun>, theirs: Vec<beside::Work>| by_agent(&dir, files.iter().map(|f| file(f, if dir.join(f).exists() { 'A' } else { 'D' })).collect(), &runs, |_, _| theirs)
            .into_iter().map(|f| format!("{}{}", f.path, if f.shared { "?" } else { "" })).collect::<Vec<_>>();
        let (tests, edit) = (|| run_of("bash", json!({"command": "npm test"}), 30, None), |p: &str| json!({"path": p}));
        // the other's edit tool wrote it, however long our tests ran
        assert!(of(&["latency.svg"], vec![tests()], vec![work("write", edit("latency.svg"), 3, Some(2))]).is_empty());
        // ours did, and theirs ran a command meanwhile
        assert_eq!(of(&["a.rs"], vec![run_of("Edit", json!({"file_path": real.join("a.rs")}), 3, None), tests()], vec![work("Bash", json!({"command": "cargo test a.rs"}), 30, None)]), ["a.rs"]);
        // both edited it; two commands, neither of which names it
        assert_eq!(of(&["both.rs"], vec![run_of("edit", edit("both.rs"), 9, Some(8))], vec![work("edit", edit("both.rs"), 3, Some(2))]), ["both.rs?"]);
        assert_eq!(of(&["gen.rs", "gone.rs"], vec![tests()], vec![work("bash", json!({"command": "make"}), 9, None)]), ["gen.rs?", "gone.rs?"]);
        // an edit, and a command of the other side after it: both had a hand in it, whichever way round
        assert_eq!(of(&["both.rs"], vec![run_of("edit", edit("both.rs"), 30, Some(29)), run_of("bash", json!({"command": "sleep 30"}), 29, None)], vec![work("bash", json!({"command": "npm run format"}), 3, None)]), ["both.rs?"]);
        assert_eq!(of(&["both.rs"], vec![run_of("edit", edit("both.rs"), 3, Some(1))], vec![work("bash", json!({"command": "echo x >> both.rs"}), 1, None)]), ["both.rs?"]);
        assert_eq!(of(&["both.rs"], vec![run_of("bash", json!({"command": "npm run format"}), 3, None)], vec![work("edit", edit("both.rs"), 30, Some(29))]), ["both.rs?"]);
        // a command that names it: not ours, and no proof that it is where we are the one
        assert!(of(&["latency.svg"], vec![tests()], vec![work("bash", json!({"command": "python3 plot.py > ./latency.svg"}), 9, None)]).is_empty());
        assert_eq!(of(&["latency.svg"], vec![run_of("bash", json!({"command": "python3 plot.py > latency.svg"}), 9, None)], vec![work("bash", json!({"command": "npm test"}), 9, None)]), ["latency.svg?"]);
        // theirs only read, or had ended before: as with one conversation
        assert_eq!(of(&["b.rs"], vec![tests()], vec![work("bash", json!({"command": "grep -n x b.rs"}), 9, None), work("bash", json!({"command": "make"}), 90, Some(60))]), ["b.rs"]);
        std::fs::remove_dir_all(&dir).ok();
        // Undo applies to the last turn with a file that is its own for sure
        let turn = |files: &[(&str, bool)], undone| crate::session::Change { before: String::new(), after: String::new(), files: files.iter().map(|(p, shared)| File { shared: *shared, ..file(p, 'M') }).collect(), at_block: 0, undone };
        let turns = [turn(&[("a.rs", false)], false), turn(&[("b.rs", true), ("c.rs", false)], false), turn(&[("gen.rs", true)], false)];
        assert_eq!(crate::session::last_undoable(&turns), Some(1));
        assert_eq!(turns[1].own().iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["c.rs"]);
        assert_eq!(crate::session::last_undoable(&turns[2..]), None);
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
        std::fs::write(app.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(app.join("new.txt"), "n\n").unwrap();
        std::fs::remove_file(dir.join("beside.txt")).unwrap();
        let after = snapshot(&app).unwrap();
        let fs = files(&app, &before, &after);
        assert_eq!(by_agent(&app, fs.clone(), &vec![run_of("bash", json!({"command": "make"}), 5, None)], alone).len(), 3);
        assert_eq!(by_agent(&app, fs.clone(), &vec![run_of("bash", json!({"command": "make"}), 90, Some(60))], alone).len(), 1, "a time is read for each file still there");
        undo(&app, &before, &after, &fs).unwrap();
        assert_eq!((std::fs::read_to_string(app.join("a.txt")).unwrap().as_str(), app.join("new.txt").exists(), dir.join("beside.txt").exists()), ("one\n", false, true));
        redo(&app, &before, &after, &fs).unwrap();
        assert_eq!((std::fs::read_to_string(app.join("a.txt")).unwrap().as_str(), app.join("new.txt").exists(), dir.join("beside.txt").exists()), ("one\ntwo\n", true, false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
