//! The desktop app's review (design review 34), and the terminal's /diff (`counts`, `one`; review 39): the uncommitted work, the branch or one turn as files and pieces, how much
//! of each the next commit holds, and a piece or a file staged, unstaged, reverted and put back.
//!
//! git is run from the repository's root with the user's settings for reading a diff put aside: coloured, without its
//! prefixes, or through another program it was read as "no changes", and in a subfolder `git apply` skipped the files
//! outside it without a word. A piece is never applied from the window's text: the file's diff is read again, as bytes,
//! and the piece found in it, so a file edited meanwhile is refused and one that is not UTF-8 is not rewritten.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub mod branch;
pub mod commit;

/// The text of a whole review, one file's share of it, and a file asked for alone; past them a file is told by its counts.
const ALL: usize = 2_000_000;
const SHARE: usize = 400_000;
const ALONE: usize = 8_000_000;
/// The most files a review lists.
const FILES: usize = 3000;

/// git with its own defaults for a diff and for `apply`, whatever the user's config says.
pub fn git(dir: &Path) -> Command {
    #[cfg(test)]
    GITS.set(GITS.get() + 1);
    let mut c = crate::platform::git();
    c.current_dir(dir).env("GIT_OPTIONAL_LOCKS", "0");
    for s in ["core.quotePath=false", "core.safecrlf=false", "diff.noprefix=false", "diff.mnemonicPrefix=false", "diff.srcPrefix=a/", "diff.dstPrefix=b/",
        "diff.suppressBlankEmpty=false", "diff.relative=false", "diff.interHunkContext=0", "apply.whitespace=nowarn", "apply.ignoreWhitespace=no"] {
        c.args(["-c", s]);
    }
    c
}
#[cfg(test)]
thread_local! {
    /// How many gits this thread asked for (`git`).
    static GITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
/// `git diff`'s flags for the same: no colours, no other program, three lines around a change, whole object ids.
pub const DIFF: [&str; 6] = ["diff", "--no-color", "--no-ext-diff", "--no-textconv", "-U3", "--full-index"];

const LOCKED: &str = "Another git command is at work in this repository";

fn run(c: &mut Command, input: Option<&[u8]>) -> Result<Vec<u8>> {
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().context("running git")?;
    if let Some(i) = input {
        // a git that stops early closes its end: its own words say why
        let _ = child.stdin.take().context("git stdin")?.write_all(i);
    }
    let o = child.wait_with_output()?;
    if !o.status.success() {
        let said = String::from_utf8_lossy(&o.stderr);
        if said.contains("index.lock") {
            bail!("{LOCKED}. Nothing was written; try again in a moment.");
        }
        bail!("{}", said.lines().find(|l| !l.trim().is_empty() && !l.starts_with("warning:")).unwrap_or("git failed").trim_start_matches("error: ").trim_start_matches("fatal: "));
    }
    Ok(o.stdout)
}

/// The index copied with its time: git reads a file again when it is as new as the index, and a copy made later hid an edit
/// of the same length made in the second of the last commit. (None yet in a new repository: git starts one.)
pub fn copy_index(real: &Path, to: &Path) {
    if std::fs::copy(real, to).is_err() {
        let _ = std::fs::remove_file(to);
    } else if let Ok(at) = std::fs::metadata(real).and_then(|m| m.modified()) {
        let _ = std::fs::File::options().write(true).open(to).and_then(|f| f.set_modified(at));
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The repository around `cwd`: its root, the folder's place in it ("app/", empty at the root), and what the uncommitted
/// work is compared with (HEAD, or the empty tree before the first commit).
struct Repo {
    top: PathBuf,
    prefix: String,
    base: String,
    /// it has a commit: `base` is HEAD
    born: bool,
}

impl Repo {
    fn at(cwd: &Path) -> Result<Repo> {
        let out = run(git(cwd).args(["rev-parse", "--show-toplevel", "--show-prefix"]), None).ok().context("This folder is not a git repository, so there is nothing to compare with.")?;
        let out = text(&out);
        let mut l = out.lines();
        let top = PathBuf::from(l.next().unwrap_or_default());
        let prefix = l.next().unwrap_or_default().to_string();
        let head = run(git(&top).args(["rev-parse", "--verify", "-q", "HEAD^{commit}"]), None);
        let born = head.is_ok();
        let base = match head {
            Ok(h) => text(&h).trim().to_string(),
            Err(_) => text(&run(git(&top).args(["hash-object", "-t", "tree", "--stdin"]), Some(b""))?).trim().to_string(),
        };
        Ok(Repo { top, prefix, base, born })
    }

    /// git on whole paths from the root (`:(top)` or `*` in a file's name is its name).
    fn git(&self) -> Command {
        let mut c = git(&self.top);
        c.env("GIT_LITERAL_PATHSPECS", "1");
        c
    }

    /// The user's index with every new file marked in it (their names, not their content), in a file of its own: one `git
    /// diff` then tells them with the rest, renames too. It was one git per new file (2,000 took 7 s, the core held). `of`:
    /// those paths alone. None: there are none, the user's own index does. With it, how many past `FILES` were left out (a
    /// folder of packages no one ignored).
    fn with_new(&self, of: &[&str]) -> (Option<Index>, usize) {
        let new = run(self.git().args(["ls-files", "--others", "--exclude-standard", "-z", "--"]).args(of), None).unwrap_or_default();
        // another repository inside this one is listed as its folder: not a file to compare
        let mut new: Vec<&[u8]> = new.split(|b| *b == 0).filter(|p| !p.is_empty() && !p.ends_with(b"/")).collect();
        let over = new.len().saturating_sub(FILES);
        new.truncate(FILES);
        let Some(real) = run(self.git().args(["rev-parse", "--path-format=absolute", "--git-path", "index"]), None).ok().filter(|_| !new.is_empty()) else { return (None, 0) };
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let index = Index { at: std::env::temp_dir().join(format!("tazuna-review-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))), new: new.join(&0u8) };
        copy_index(Path::new(text(&real).trim_end()), &index.at);
        let _ = self.mark_new(&index.new, Some(&index.at));
        (Some(index), over)
    }

    /// New files (their names, a NUL between two) marked as such in `index`, or in the user's own: git then has them in a diff,
    /// and in `commit -a`. An error where another git has the index.
    fn mark_new(&self, names: &[u8], index: Option<&Path>) -> Result<()> {
        let add = |args: &[&str], input: Option<&[u8]>| {
            let mut c = self.git();
            if let Some(i) = index {
                c.env("GIT_INDEX_FILE", i);
            }
            run(c.args(["add", "-N", "--ignore-errors"]).args(args), input)
        };
        if let Err(e) = add(&["--pathspec-from-file=-", "--pathspec-file-nul"], Some(names)) {
            if e.to_string().starts_with(LOCKED) {
                return Err(e);
            }
            // a git before 2.25 takes no list of names; one name it will not take leaves the others in
            let names: Vec<String> = names.split(|b| *b == 0).map(text).collect();
            for some in names.chunks(100) {
                let _ = add(&[&["--"][..], &some.iter().map(String::as_str).collect::<Vec<_>>()].concat(), None);
            }
        }
        Ok(())
    }

    /// The files between `args` (a base and the work tree, or two trees), renames found.
    fn diff(&self, args: &[&str], index: Option<&Index>, share: usize, all: usize) -> Result<Vec<File>> {
        let mut c = self.git();
        // two empty files are no rename of each other
        c.args(DIFF).args(["-M", "--no-rename-empty"]).args(args);
        if let Some(i) = index {
            c.env("GIT_INDEX_FILE", &i.at);
        }
        read(c, share, all)
    }

    /// One file of the uncommitted work as it is now, whole and with a binary's content.
    fn now(&self, path: &str, from: Option<&str>) -> Result<Option<File>> {
        let mut args = vec!["--binary", &self.base, "--", path];
        args.extend(from);
        let (new, _) = self.with_new(&[path]);
        Ok(self.diff(&args, new.as_ref(), usize::MAX, usize::MAX)?.into_iter().find(|f| f.path == path))
    }

    /// The same file as the next commit would have it, where its pieces can be told: compared with the same file of the last
    /// commit (a new name staged without the old one's removal is a new file, all of it one piece).
    fn staged(&self, f: &File) -> Result<Option<File>> {
        let mut args = vec!["--cached", &self.base, "--", &f.path];
        args.extend(f.from.as_deref());
        Ok(self.diff(&args, None, usize::MAX, usize::MAX)?.into_iter().find(|s| s.path == f.path && s.from == f.from && !s.one_whole()))
    }

    /// The index's entries of `paths`, as `update-index --index-info` takes them back.
    fn entries(&self, paths: &[&str]) -> Result<Vec<u8>> {
        run(self.git().args(["ls-files", "-s", "-z", "--"]).args(paths), None)
    }

    /// The index's entries of `paths` made `entries`, all at once: what is not among them is out of it.
    fn set_entries(&self, paths: &[&str], entries: &[u8]) -> Result<()> {
        let mut info = Vec::new();
        for p in paths {
            info.extend(format!("0 {}\t{p}\0", "0".repeat(self.base.len())).bytes());
        }
        info.extend(entries);
        run(self.git().args(["update-index", "-z", "--index-info"]), Some(&info)).map(drop)
    }

    /// The index's `f` with `hunks` of its changes alone; none: as in the last commit.
    fn keep(&self, f: &File, paths: &[&str], hunks: &[&Hunk]) -> Result<()> {
        if hunks.is_empty() {
            return run(self.git().args(["reset", "-q", "--"]).args(paths), None).map(drop);
        }
        self.stage_hunks(f, hunks)
    }

    /// The index's `f` made the base's with `hunks` alone, under its new name.
    fn stage_hunks(&self, f: &File, hunks: &[&Hunk]) -> Result<()> {
        let old = f.from.as_deref().unwrap_or(&f.path);
        let base = text(&run(self.git().args(["ls-tree", "-z", &self.base, "--", old]), None)?);
        let (mode, id) = base.split('\t').next().and_then(|m| { let mut m = m.split(' '); Some((m.next()?.to_string(), m.nth(1)?.to_string())) }).context("the file is not in the last commit")?;
        let was = run(self.git().args(["cat-file", "blob", &id]), None)?;
        let made = text(&run(self.git().args(["hash-object", "-w", "--stdin"]), Some(&made(&was, hunks)?))?);
        // a mode staged before stays; a renamed file's piece takes its name along
        let mode = text(&self.entries(&[&f.path])?).split(' ').next().filter(|m| !m.is_empty()).map_or(mode, str::to_string);
        let mut paths = vec![f.path.as_str()];
        paths.extend(f.from.as_deref());
        self.set_entries(&paths, format!("{mode} {}\t{}\0", made.trim(), f.path).as_bytes())
    }
}

/// A private index file, gone with its use, and the new files marked in it (a NUL between two names, as git gives them).
struct Index {
    at: PathBuf,
    new: Vec<u8>,
}
impl Drop for Index {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.at);
    }
}

/// One piece: the lines it covers in the old file, where among them its changes are, and its bytes, "@@" line first.
struct Hunk {
    old: (usize, usize),
    span: (usize, usize),
    raw: Vec<u8>,
}

impl Hunk {
    fn body(&self) -> &[u8] {
        let end = self.raw.iter().position(|b| *b == b'\n').map_or(self.raw.len(), |i| i + 1);
        &self.raw[end..]
    }
    /// Its first line in the old file, from 0 (git numbers an empty range by the line before it).
    fn first(&self) -> usize {
        if self.old.1 == 0 { self.old.0 } else { self.old.0.saturating_sub(1) }
    }
    /// Both change the same lines, or lines side by side.
    fn meets(&self, h: &Hunk) -> bool {
        self.span.0 <= h.span.1 && h.span.0 <= self.span.1
    }
}

#[derive(Default)]
struct File {
    path: String,
    from: Option<String>,
    /// its lines before the first piece, and a binary's content after them
    head: Vec<u8>,
    binary: Vec<u8>,
    hunks: Vec<Hunk>,
    added: u64,
    removed: u64,
    size: usize,
    left_out: bool,
}

impl File {
    fn line(&self, starts: &str) -> Option<&[u8]> {
        self.head.split(|b| *b == b'\n').find_map(|l| l.strip_prefix(starts.as_bytes()))
    }
    fn is_binary(&self) -> bool {
        !self.binary.is_empty() || self.line("Binary files ").is_some()
    }
    fn is_submodule(&self) -> bool {
        ["new file mode 160000", "deleted file mode 160000"].iter().any(|l| self.line(l).is_some()) || self.line("index ").is_some_and(|l| l.ends_with(b" 160000"))
            // one with changes of its own that no commit there holds: git gives no ids
            || self.line("index ").is_none() && self.hunks.first().is_some_and(|h| h.body().starts_with(b"-Subproject commit "))
    }
    /// Its pieces cannot be told apart: they go with the file (new, deleted, binary, renamed or a mode alone).
    fn one_whole(&self) -> bool {
        self.hunks.is_empty() || self.line("new file mode").is_some() || self.line("deleted file mode").is_some()
    }
    /// The object ids of its two sides, where git told them.
    fn ids(&self) -> Option<(String, String)> {
        let l = text(self.line("index ")?);
        let (a, b) = l.split(' ').next()?.split_once("..")?;
        Some((a.to_string(), b.to_string()))
    }
    /// What says it is the same file with the same content on both sides: git's lines before the first piece, less those
    /// that differ with how it was asked.
    fn mark(head: &str) -> Vec<&str> {
        head.lines().filter(|l| !l.is_empty() && !l.starts_with("Binary files ") && !l.starts_with("--- ") && !l.starts_with("+++ ")).collect()
    }
    fn patch(&self, hunks: &[&Hunk]) -> Vec<u8> {
        let mut p = self.head.clone();
        p.extend(&self.binary);
        hunks.iter().for_each(|h| p.extend(&h.raw));
        p
    }
    fn text(&self) -> String {
        text(&self.patch(&self.hunks.iter().collect::<Vec<_>>()))
    }
    /// How much of a piece the next commit holds, given the file as it is staged: 2 all of it, 1 other changes to its lines
    /// (a part, or an earlier version), 0 nothing.
    fn held(h: &Hunk, staged: &File) -> u8 {
        if staged.hunks.iter().any(|s| s.old == h.old && s.body() == h.body()) { 2 } else { staged.hunks.iter().any(|s| s.meets(h)) as u8 }
    }
}

/// What tells these files from any others, and from themselves with other content: the window sends it back with a commit,
/// so that one holds what was on screen.
fn mark(files: &[File]) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    files.iter().for_each(|f| File::mark(&text(&f.head)).hash(&mut h));
    format!("{:x}", h.finish())
}

/// A name as git writes it in a diff: in quotes with C's escapes where it holds a quote, a backslash or a control character.
fn name(b: &[u8]) -> String {
    let b = b.strip_suffix(b"\t").unwrap_or(b);
    let Some(q) = b.strip_prefix(b"\"").and_then(|b| b.strip_suffix(b"\"")) else { return text(b) };
    let mut out = Vec::new();
    let mut i = 0;
    while i < q.len() {
        if q[i] != b'\\' || i + 1 == q.len() {
            out.push(q[i]);
            i += 1;
            continue;
        }
        let c = q[i + 1];
        i += 2;
        if c.is_ascii_digit() {
            let end = (i + 2).min(q.len());
            out.push(q[i - 1..end].iter().fold(0u32, |n, d| n * 8 + u32::from(d.wrapping_sub(b'0'))) as u8);
            i = end;
        } else {
            out.push(match c { b'n' => b'\n', b't' => b'\t', b'r' => b'\r', b'a' => 7, b'b' => 8, b'v' => 11, b'f' => 12, c => c });
        }
    }
    text(&out)
}

/// A file's name, and the one it had, from git's lines before its first piece.
fn names(f: &File) -> (String, Option<String>) {
    if let (Some(from), Some(to)) = (f.line("rename from "), f.line("rename to ")) {
        return (name(to), Some(name(from)));
    }
    let side = |starts: &str, own: &str| f.line(starts).map(name).filter(|n| n != "/dev/null").map(|n| n.strip_prefix(own).unwrap_or(&n).to_string());
    if let Some(p) = side("+++ ", "b/").or_else(|| side("--- ", "a/")) {
        return (p, None);
    }
    // no lines to compare (binary, a mode, an empty file): "a/NAME b/NAME", the same name twice
    let both = f.line("diff --git ").unwrap_or_default();
    let half = name(&both[..both.len() / 2]);
    (half.strip_prefix("a/").unwrap_or(&half).to_string(), None)
}

/// A diff read as git writes it, file by file: one past its share, or past what is left for all, keeps its counts alone, so
/// a big one neither hides those after it nor is cut inside a piece.
fn read(mut c: Command, share: usize, all: usize) -> Result<Vec<File>> {
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().context("running git")?;
    let mut out = BufReader::new(child.stdout.take().context("git's output")?);
    let (mut files, mut used, mut line): (Vec<File>, usize, Vec<u8>) = (vec![], 0, vec![]);
    // where the piece being read is in the old file
    let mut at = 0;
    loop {
        line.clear();
        let end = out.read_until(b'\n', &mut line)? == 0;
        if end || line.starts_with(b"diff --git ") {
            if let Some(f) = files.last_mut() {
                (f.path, f.from) = names(f);
                used += if f.left_out { 0 } else { f.size };
            }
            if end {
                break;
            }
            files.push(File { head: std::mem::take(&mut line), ..File::default() });
            continue;
        }
        // "* Unmerged path a.txt" stands between the files, in a merge
        let Some(f) = files.last_mut().filter(|_| !line.starts_with(b"* ")) else { continue };
        f.size += line.len();
        if line.starts_with(b"@@ ") {
            let range = |s: &str| { let mut n = s[1..].split(',').map(|n| n.parse().unwrap_or(1)); (n.next().unwrap_or(1), n.next().unwrap_or(1)) };
            let head = text(&line);
            let old = head.split(' ').nth(1).filter(|s| s.len() > 1).map_or((1, 1), range);
            let h = Hunk { old, span: (usize::MAX, 0), raw: vec![] };
            at = h.first();
            f.hunks.push(h);
        } else if f.hunks.is_empty() {
            if f.binary.is_empty() && !line.starts_with(b"GIT binary patch") { f.head.extend(&line) } else { f.binary.extend(&line) }
            continue;
        }
        let h = f.hunks.last_mut().expect("a piece is open");
        match line[0] {
            b'+' => { f.added += 1; h.span = (h.span.0.min(at), h.span.1.max(at)); }
            b'-' => { f.removed += 1; h.span = (h.span.0.min(at), h.span.1.max(at + 1)); at += 1; }
            b' ' => at += 1,
            _ => {}
        }
        if f.left_out || f.size > share || used + f.size > all {
            f.left_out = true;
            f.hunks.iter_mut().for_each(|h| h.raw = vec![]);
        } else {
            h.raw.extend(&line);
        }
    }
    if !child.wait()?.success() {
        bail!("git could not compare the files");
    }
    files.iter_mut().filter(|f| f.left_out).for_each(|f| f.hunks.clear());
    Ok(files)
}

/// The lines a diff adds, one after the other and none kept, whatever a file's size: each with its file and where it stands
/// there, until `look` says yes to one.
fn added(mut c: Command, look: impl Fn(&str) -> bool) -> Result<Option<(String, usize)>> {
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().context("running git")?;
    let mut out = BufReader::new(child.stdout.take().context("git's output")?);
    let (mut f, mut path, mut at, mut line) = (File::default(), String::new(), None, vec![]);
    let mut found = None;
    while { line.clear(); out.read_until(b'\n', &mut line)? > 0 } {
        if line.starts_with(b"diff --git ") {
            (f, at) = (File { head: line.clone(), ..File::default() }, None);
        } else if line.starts_with(b"@@ ") {
            if at.is_none() {
                path = names(&f).0;
            }
            at = text(&line).split(" +").nth(1).and_then(|n| n.split([',', ' ']).next()?.parse::<usize>().ok());
        } else if let Some(n) = &mut at {
            match line[0] {
                b'+' if look(&text(&line[1..])) => { found = Some((path, *n)); break }
                b'+' | b' ' => *n += 1,
                _ => {}
            }
        } else {
            f.head.extend(&line);
        }
    }
    drop(out); // (one found early: git ends as nobody reads on)
    let ended = child.wait()?.success();
    if found.is_none() && !ended {
        bail!("git could not compare the files");
    }
    Ok(found)
}

/// `base` with the changes of `hunks`, each at the line its header names: nothing is searched for, so a repeated block never
/// takes another's change.
fn made(base: &[u8], hunks: &[&Hunk]) -> Result<Vec<u8>> {
    let lines: Vec<&[u8]> = base.split_inclusive(|b| *b == b'\n').collect();
    let mut sorted = hunks.to_vec();
    sorted.sort_by_key(|h| h.span);
    let (mut out, mut done) = (Vec::with_capacity(base.len()), 0);
    for h in sorted {
        let body: Vec<&[u8]> = h.body().split_inclusive(|b| *b == b'\n').collect();
        let mut at = h.first();
        for (i, l) in body.iter().enumerate() {
            // "\ No newline at end of file" is said of the line before it
            let bare = body.get(i + 1).is_some_and(|n| n[0] == b'\\');
            let line = if bare { l[1..].strip_suffix(b"\n").unwrap_or(&l[1..]) } else { &l[1..] };
            match l[0] {
                b' ' => at += 1,
                b'-' | b'+' => {
                    while done < at {
                        out.extend(*lines.get(done).context("the piece is past the file's end")?);
                        done += 1;
                    }
                    if l[0] == b'+' {
                        out.extend(line);
                    } else {
                        if lines.get(at) != Some(&line) {
                            bail!("the piece does not fit the last commit");
                        }
                        at += 1;
                        done = at;
                    }
                }
                _ => {}
            }
        }
    }
    lines[done.min(lines.len())..].iter().for_each(|l| out.extend(*l));
    Ok(out)
}

/// The start of a file or of a stored blob, enough to say whether it is text (git's own test: no NUL in it).
fn is_text(mut r: impl Read) -> bool {
    let mut b = vec![];
    r.by_ref().take(8000).read_to_end(&mut b).is_ok() && !b.contains(&0)
}

/// What a file is beside its lines, for the window: only what there is to say.
fn facts(repo: &Repo, f: &File, staged: Option<&[File]>, conflicts: &[String], on_disk: bool) -> Value {
    let mut v = json!({"path": f.path});
    if let Some(from) = &f.from {
        v["from"] = json!(from);
    }
    if f.left_out {
        (v["left_out"], v["added"], v["removed"]) = (json!(f.size), json!(f.added), json!(f.removed));
    }
    if f.is_submodule() {
        v["submodule"] = json!(true);
    }
    if conflicts.contains(&f.path) {
        v["conflict"] = json!(true);
    }
    if let Some(s) = staged.and_then(|s| s.iter().find(|s| s.path == f.path)) {
        let same = File::mark(&text(&s.head)) == File::mark(&text(&f.head));
        v["staged"] = json!(if same { 2 } else { 1 });
        if !same && !f.one_whole() {
            v["pieces"] = json!(f.hunks.iter().map(|h| File::held(h, s)).collect::<Vec<_>>());
        }
    }
    if f.is_binary() && let Some((old, new)) = f.ids() {
        // each side's size, and whether it is text: null where the file is not there
        let stored = |id: &str| -> Value {
            let Some(n) = run(repo.git().args(["cat-file", "-s", id]), None).ok().and_then(|n| text(&n).trim().parse::<u64>().ok()) else { return Value::Null };
            json!([n, n < 4_000_000 && run(repo.git().args(["cat-file", "blob", id]), None).is_ok_and(|b| is_text(&b[..]))])
        };
        let here = || std::fs::File::open(repo.top.join(&f.path)).ok().map_or(Value::Null, |h| json!([h.metadata().map_or(0, |m| m.len()), is_text(h)]));
        let gone = f.line("deleted file mode").is_some();
        v["sides"] = json!([if f.line("new file mode").is_some() { Value::Null } else { stored(&old) }, if gone { Value::Null } else if on_disk { here() } else { stored(&new) }]);
    }
    v
}

/// The review asked for by `cmd` (`scope` "uncommitted", "branch" or "turn"; `file` and `from`: that file alone, past its
/// share): `text`, git's diff, and `files`, what there is to say of each beside it, in the same order.
pub fn review(cwd: &Path, cmd: &Value, turn: Option<&crate::session::Change>) -> Value {
    let mut v = json!({"type": "review", "scope": cmd["scope"].as_str().unwrap_or("uncommitted"), "turn": cmd["turn"], "file": cmd["file"], "text": "", "files": []});
    if let Err(e) = fill(cwd, cmd, turn, &mut v) {
        v["error"] = json!(format!("{e:#}"));
        // where an older window reads why there is nothing to compare
        v["base"] = json!(format!("{e:#}"));
    }
    v
}

fn fill(cwd: &Path, cmd: &Value, turn: Option<&crate::session::Change>, v: &mut Value) -> Result<()> {
    let repo = Repo::at(cwd)?;
    v["prefix"] = json!(repo.prefix);
    let alone = cmd["file"].as_str();
    let (share, all) = if alone.is_some() { (ALONE, ALONE) } else { (SHARE, ALL) };
    let mut only: Vec<&str> = alone.into_iter().collect();
    only.extend(cmd["from"].as_str().filter(|_| alone.is_some()));
    let scoped = |a: &[&str]| -> Vec<String> { a.iter().map(|a| a.to_string()).chain((!only.is_empty()).then(|| "--".to_string())).chain(only.iter().map(|p| p.to_string())).collect() };
    let diff = |a: &[&str], index: Option<&Index>| { let a = scoped(a); repo.diff(&a.iter().map(String::as_str).collect::<Vec<_>>(), index, share, all) };
    let mut over = 0;
    let mut with_new = || { let (i, n) = repo.with_new(alone.as_slice()); over = n; i };
    let (mut files, staged) = match cmd["scope"].as_str() {
        Some("turn") => {
            let Some(t) = turn else { return Ok(()) };
            if crate::turns::gone(cwd, &t.before, &t.after) {
                bail!("The files of this turn are no longer kept: git clears its snapshots after about two weeks.");
            }
            let mut fs = diff(&[&t.before, &t.after], None)?;
            // the turn's own files: another program may have written beside it (turns::by_agent)
            fs.retain(|f| t.files.iter().any(|x| x.path == f.path));
            (fs, None)
        }
        Some("branch") => {
            let (name, base) = ["origin/HEAD", "origin/main", "origin/master", "main", "master"].iter()
                .find_map(|b| run(repo.git().args(["merge-base", "HEAD", b]), None).ok().map(|m| (b.to_string(), text(&m).trim().to_string())))
                .context("No default branch to compare with (origin/HEAD, main or master).")?;
            v["base"] = json!(name);
            (diff(&[&base], with_new().as_ref())?, None)
        }
        _ => (diff(&[&repo.base], with_new().as_ref())?, Some(diff(&["--cached", &repo.base], None)?)),
    };
    let conflicts: Vec<String> = if staged.is_some() {
        text(&run(repo.git().args(["ls-files", "-u", "-z"]), None)?).split('\0').filter_map(|l| l.split_once('\t')).map(|(_, p)| p.to_string()).collect()
    } else {
        vec![]
    };
    // for a commit: which files, with what in them, all of them and those staged; how many are staged (one whose file is as in
    // the last commit again is not among the files)
    if let Some(s) = staged.as_ref().filter(|_| alone.is_none()) {
        v["marks"] = json!({"all": mark(&files), "staged": mark(s)});
        v["staged"] = json!(s.len());
    }
    over += files.len().saturating_sub(FILES);
    files.truncate(FILES);
    if over > 0 {
        v["more"] = json!(over);
    }
    let on_disk = cmd["scope"] != "turn";
    v["files"] = files.iter().map(|f| facts(&repo, f, staged.as_deref(), &conflicts, on_disk)).collect();
    v["text"] = json!(files.iter().map(File::text).collect::<String>());
    Ok(())
}

/// A file that differs from the last commit: its name (and the one it had), its lines added and removed.
pub struct Count {
    pub path: String,
    pub from: Option<String>,
    pub added: u64,
    pub removed: u64,
}

/// Those of `paths` (from the repository's root) that differ from the last commit, new files and renames as such.
pub fn counts(cwd: &Path, paths: &[String]) -> Result<Vec<Count>> {
    let repo = Repo::at(cwd)?;
    // more names than a command line holds well: the whole tree
    let mut of: Vec<&str> = if paths.len() > 500 { vec![] } else { paths.iter().map(String::as_str).collect() };
    let (new, _) = repo.with_new(&of);
    // git pairs a rename's two names only where it is asked for both, and `git status` names the new one of a staged one
    let left = text(&run(repo.git().args(["diff", "--cached", "--no-renames", "--no-ext-diff", "--diff-filter=D", "--name-only", "-z", &repo.base]), None)?);
    if !of.is_empty() {
        of.extend(left.split('\0').filter(|p| !p.is_empty()).take(500));
    }
    let mut c = repo.git();
    c.args(["diff", "--numstat", "-z", "--no-color", "--no-ext-diff", "--no-textconv", "-M", "--no-rename-empty", &repo.base, "--"]).args(&of);
    if let Some(i) = &new {
        c.env("GIT_INDEX_FILE", &i.at);
    }
    // "added TAB removed TAB name", a rename's names after it: "added TAB removed TAB", old, new; "-" for a binary's counts
    let out = text(&run(&mut c, None)?);
    let (mut parts, mut files) = (out.split('\0'), vec![]);
    while let Some((added, rest)) = parts.next().and_then(|l| l.split_once('\t')) {
        let Some((removed, path)) = rest.split_once('\t') else { break };
        let from = if path.is_empty() { parts.next() } else { None };
        let path = if path.is_empty() { parts.next().unwrap_or_default() } else { path };
        files.push(Count { path: path.into(), from: from.map(String::from), added: added.parse().unwrap_or(0), removed: removed.parse().unwrap_or(0) });
    }
    Ok(files)
}

/// One file's change against the last commit, for the terminal: a line of what it is beside its lines ("new file",
/// "renamed from a.rs", "binary file") where there is something to say, then its pieces as git writes them.
pub fn one(cwd: &Path, path: &str, from: Option<&str>) -> Result<Vec<String>> {
    let repo = Repo::at(cwd)?;
    let mut args = vec![repo.base.as_str(), "--", path];
    args.extend(from);
    let (new, _) = repo.with_new(&[path]);
    let Some(f) = repo.diff(&args, new.as_ref(), ALONE, ALONE)?.into_iter().find(|f| f.path == path) else {
        return Ok(vec!["the same as in the last commit".into()]);
    };
    Ok(lines(&f.text(), f.left_out.then_some((f.added, f.removed))))
}

/// The same from git's text of the one file (what another computer sends of its own, far/term.rs); `left_out`: the lines added
/// and removed, where they are too many to be in it.
pub fn lines(patch: &str, left_out: Option<(u64, u64)>) -> Vec<String> {
    let at = if patch.starts_with("@@ ") { 0 } else { patch.find("\n@@ ").map_or(patch.len(), |i| i + 1) };
    let (head, pieces) = patch.split_at(at);
    let mode = |starts: &str| head.lines().find_map(|l| l.strip_prefix(starts));
    let (from, mut said) = (mode("rename from "), vec![]);
    if let Some(from) = from {
        said.push(format!("renamed from {}", name(from.as_bytes())));
    }
    if mode("new file mode ").is_some() {
        said.push("new file".into());
    }
    if mode("deleted file mode ").is_some() {
        said.push("deleted".into());
    }
    if let (Some(a), Some(b)) = (mode("old mode "), mode("new mode ")) {
        said.push(match (a.ends_with("755"), b.ends_with("755")) {
            (false, true) => "now a program (executable)".into(),
            (true, false) => "no longer a program (executable)".into(),
            _ => format!("its mode went from {a} to {b}"),
        });
    }
    if mode("Binary files ").is_some() || mode("GIT binary patch").is_some() {
        said.push("binary file".into());
    } else if let Some((added, removed)) = left_out {
        said.push(format!("+{added} −{removed}, too much to show here"));
    } else if pieces.is_empty() {
        said.push(if from.is_some() { "its lines as they were" } else { "no lines changed" }.into());
    }
    let mut out: Vec<String> = if said.is_empty() { vec![] } else { vec![said.join(", ")] };
    out.extend(pieces.lines().map(String::from));
    out
}

/// What a revert took out, to put it back: its patch, and the index's entries of its paths before it.
pub struct Reverted {
    id: u64,
    path: String,
    paths: Vec<String>,
    patch: Vec<u8>,
    entries: Vec<u8>,
}

/// A piece or a whole file staged, unstaged or reverted (`do`), or the last reverts put back ("restore", `undo` their id).
/// `head` is git's lines before the file's first piece as the window has them, `piece` the piece's own (none: the whole
/// file). Refused with nothing written when the file is no longer as they say. The reply names what was done, for Undo too.
pub fn piece(cwd: &Path, cmd: &Value, kept: &mut Vec<Reverted>) -> Value {
    let mut v = json!({"type": "piece", "req": cmd["req"], "do": cmd["do"], "path": cmd["path"], "ok": true});
    match act(cwd, cmd, kept) {
        Ok(undo) => v["undo"] = json!(undo),
        Err(e) => (v["ok"], v["error"]) = (json!(false), json!(format!("{e:#}"))),
    }
    v
}

fn act(cwd: &Path, cmd: &Value, kept: &mut Vec<Reverted>) -> Result<Option<u64>> {
    let repo = Repo::at(cwd)?;
    let what = cmd["do"].as_str().unwrap_or_default();
    if what == "restore" {
        let i = kept.iter().position(|r| cmd["undo"] == r.id).context("This revert can no longer be undone.")?;
        let r = &kept[i];
        run(repo.git().args(["apply", "-"]), Some(&r.patch)).ok().with_context(|| format!("{} has changed since, so what was reverted no longer fits. Nothing was written.", r.path))?;
        repo.set_entries(&r.paths.iter().map(String::as_str).collect::<Vec<_>>(), &r.entries)?;
        kept.remove(i);
        return Ok(None);
    }
    let path = cmd["path"].as_str().context("no file named")?;
    let (from, head, piece) = (cmd["from"].as_str(), cmd["head"].as_str().unwrap_or_default(), cmd["piece"].as_str());
    let since = || format!("{path} has changed since you opened it here. Nothing was {}; this is how it is now.", match what { "stage" => "staged", "unstage" => "unstaged", _ => "reverted" });
    let f = repo.now(path, from)?.with_context(since)?;
    if f.is_submodule() {
        bail!("{path} is a repository of its own: stage or revert its changes there.");
    }
    let mut paths = vec![path];
    paths.extend(f.from.as_deref());
    if !text(&run(repo.git().args(["ls-files", "-u", "-z", "--"]).args(&paths), None)?).is_empty() {
        bail!("{path} is in the middle of a merge: settle its conflict in the file first.");
    }
    // the one piece meant, or the whole file: found in the file as it is now
    let hunk = match piece {
        Some(p) => {
            let (line, body) = p.split_once('\n').unwrap_or((p, ""));
            let near = line.split(['-', ',', ' ']).filter_map(|n| n.parse::<usize>().ok()).next().unwrap_or(0);
            let same = |h: &&Hunk| text(h.body()).trim_end_matches('\n') == body.trim_end_matches('\n');
            let h = f.hunks.iter().filter(same).min_by_key(|h| h.old.0.abs_diff(near)).with_context(since)?;
            (!f.one_whole()).then_some(h)
        }
        None if File::mark(head) != File::mark(&text(&f.head)) => bail!(since()),
        None => None,
    };
    match (what, hunk) {
        ("stage", None) => run(repo.git().args(["update-index", "--add", "--remove", "--replace", "-z", "--stdin"]), Some(paths.join("\0").as_bytes())).map(|_| None),
        ("unstage", None) => repo.keep(&f, &paths, &[]).map(|_| None),
        ("stage" | "unstage", Some(h)) => {
            // the file's other staged changes stay as they are
            let staged = repo.staged(&f)?;
            let mut hs: Vec<&Hunk> = staged.iter().flat_map(|s| &s.hunks).filter(|s| !s.meets(h)).collect();
            if what == "stage" {
                hs.push(h);
            }
            repo.keep(&f, &paths, &hs).map(|_| None)
        }
        ("revert", _) => {
            let entries = repo.entries(&paths)?;
            let patch = match hunk {
                None => f.patch(&f.hunks.iter().collect::<Vec<_>>()),
                // the piece alone: the file keeps its new name and mode
                Some(h) => {
                    let q = |side: &str| format!("\"{side}/{}\"", path.replace('\\', "\\\\").replace('"', "\\\"").replace('\t', "\\t").replace('\n', "\\n"));
                    let mut p = format!("diff --git {} {}\n--- {}\n+++ {}\n", q("a"), q("b"), q("a"), q("b")).into_bytes();
                    p.extend(&h.raw);
                    p
                }
            };
            let undo = |args: &[&str]| run(repo.git().args(["apply", "-R"]).args(args).arg("-"), Some(&patch)).with_context(|| format!("{path} could not be reverted"));
            undo(&["--check"])?;
            // out of the next commit first (it stayed staged, and the review no longer showed it): an index another git holds
            // is refused before anything is written
            match hunk {
                None if !entries.is_empty() || f.from.is_some() || f.line("deleted file mode").is_some() => repo.keep(&f, &paths, &[])?,
                None => {}
                Some(h) => if let Some(s) = repo.staged(&f)? && s.hunks.iter().any(|s| s.meets(h)) {
                    let hs: Vec<&Hunk> = s.hunks.iter().filter(|s| !s.meets(h)).collect();
                    if hs.is_empty() && f.from.is_some() { repo.stage_hunks(&f, &hs)? } else { repo.keep(&f, &paths, &hs)? }
                }
            }
            if let Err(e) = undo(&[]) {
                let _ = repo.set_entries(&paths, &entries);
                return Err(e);
            }
            static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let id = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            kept.push(Reverted { id, path: path.into(), paths: paths.iter().map(|p| p.to_string()).collect(), patch, entries });
            // the last twenty, and no more than some megabytes of them
            while kept.len() > 20 || kept.len() > 1 && kept.iter().map(|r| r.patch.len()).sum::<usize>() > ALONE {
                kept.remove(0);
            }
            Ok(Some(id))
        }
        _ => bail!("not something the review does: {what}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The terminal's /diff (review 39): the user's own git settings change nothing, a rename is one file, names are whole,
    /// and it is the same from a folder in the project.
    #[test]
    fn the_terminals_diff_is_gits_own_whatever_the_settings() {
        let t = T::new("terminal");
        let long: String = (1..30).map(|i| format!("line {i}\n")).collect();
        for (p, b) in [("src/keep.rs", long.as_str()), ("src/old.rs", &long), ("gone.txt", "x\ny\n"), ("über name.txt", "a\n"), ("back.txt", "same\n"), ("run.sh", "#!/bin/sh\n")] {
            t.write(p, b);
        }
        t.commit();
        for (k, v) in [("diff.external", "echo external"), ("color.ui", "always"), ("color.diff", "always"), ("diff.noprefix", "true"), ("diff.context", "0"), ("diff.wordRegex", "."), ("diff.renames", "false"), ("core.quotePath", "true")] {
            t.git(&["config", k, v]);
        }
        t.write("src/keep.rs", long.replace("line 5\n", "line five\n"));
        t.git(&["mv", "src/old.rs", "src/new.rs"]);
        t.write("src/new.rs", format!("{long}one more\n"));
        std::fs::remove_file(t.0.join("gone.txt")).unwrap();
        t.write("über name.txt", "a\nb\n");
        t.write("fresh.md", "# new\ntext\n");
        t.write("pic.png", b"\x89PNG\0\0\x01");
        #[cfg(unix)]
        std::os::unix::fs::PermissionsExt::set_mode(&mut std::fs::metadata(t.0.join("run.sh")).unwrap().permissions(), 0o755);
        let names: Vec<String> = ["src/keep.rs", "src/new.rs", "gone.txt", "über name.txt", "fresh.md", "pic.png", "back.txt"].map(String::from).into();
        for at in [t.0.clone(), t.0.join("src")] {
            let mut found: Vec<_> = counts(&at, &names).unwrap().into_iter().map(|c| (c.path, c.from, c.added, c.removed)).collect();
            found.sort();
            let is = |p: &str, from: Option<&str>, a, r| (p.to_string(), from.map(String::from), a, r);
            assert_eq!(found, [is("fresh.md", None, 2, 0), is("gone.txt", None, 0, 2), is("pic.png", None, 0, 0), is("src/keep.rs", None, 1, 1), is("src/new.rs", Some("src/old.rs"), 1, 0), is("über name.txt", None, 1, 0)], "{at:?}: back.txt is as it was");
            let shown = |p: &str, from: Option<&str>| one(&at, p, from).unwrap();
            let keep = shown("src/keep.rs", None);
            assert!(keep[0].starts_with("@@ -2,7 +2,7 @@") && keep.contains(&"-line 5".to_string()) && keep.contains(&"+line five".to_string()) && !keep.concat().contains('\u{1b}'), "{keep:#?}");
            let new = shown("src/new.rs", Some("src/old.rs"));
            assert!(new[0] == "renamed from src/old.rs" && new.last().unwrap() == "+one more", "{new:#?}");
            assert_eq!(shown("gone.txt", None), ["deleted", "@@ -1,2 +0,0 @@", "-x", "-y"]);
            assert_eq!(shown("fresh.md", None), ["new file", "@@ -0,0 +1,2 @@", "+# new", "+text"]);
            assert_eq!(shown("pic.png", None), ["new file, binary file"]);
            assert_eq!(shown("back.txt", None), ["the same as in the last commit"]);
        }
        // no repository: an error to say, not an empty diff
        let none = std::env::temp_dir().join(format!("tazuna-no-repo-{}", std::process::id()));
        std::fs::create_dir_all(&none).unwrap();
        assert!(one(&none, "a", None).is_err());
        let _ = std::fs::remove_dir(&none);
        let _ = std::fs::remove_dir_all(&t.0);
    }

    /// The work tree's names and contents are read from the root, wherever it is asked (review 39: from a folder in the
    /// project every changed file read as deleted, and a second edit of one was missed).
    /// What a diff's first lines come to in words, for one that git made here and one that came from another computer.
    #[test]
    fn a_diffs_head_is_said_in_words() {
        let head = "diff --git a/a.rs b/b.rs\n";
        for (patch, left_out, want) in [
            ("similarity index 100%\nrename from a.rs\nrename to b.rs\n", None, &["renamed from a.rs, its lines as they were"][..]),
            ("rename from a.rs\nrename to b.rs\n--- a/a.rs\n+++ b/b.rs\n@@ -1 +1 @@\n-a\n+b\n", None, &["renamed from a.rs", "@@ -1 +1 @@", "-a", "+b"]),
            ("new file mode 100644\n--- /dev/null\n+++ b/b.rs\n@@ -0,0 +1 @@\n+b\n", None, &["new file", "@@ -0,0 +1 @@", "+b"]),
            ("new file mode 100644\n", None, &["new file, no lines changed"]),
            ("deleted file mode 100644\n--- a/a.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-a\n", None, &["deleted", "@@ -1 +0,0 @@", "-a"]),
            ("old mode 100644\nnew mode 100755\n", None, &["now a program (executable), no lines changed"]),
            ("old mode 100755\nnew mode 100644\n", None, &["no longer a program (executable), no lines changed"]),
            ("old mode 100644\nnew mode 120000\n", None, &["its mode went from 100644 to 120000, no lines changed"]),
            ("Binary files a/a.png and b/b.png differ\n", None, &["binary file"]),
            ("new file mode 100644\nGIT binary patch\nliteral 3\n", Some((0, 0)), &["new file, binary file"]),
            ("", Some((9000, 12)), &["+9000 −12, too much to show here"]),
            ("--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-@@ -1 @@\n+x\n", None, &["@@ -1 +1 @@", "-@@ -1 @@", "+x"]),
        ] {
            assert_eq!(super::lines(&format!("{head}{patch}"), left_out), want, "{patch}");
        }
        assert_eq!(super::lines("", None), ["no lines changed"]);
        assert_eq!(super::lines("@@ -1 +1 @@\n-a\n+b", None), ["@@ -1 +1 @@", "-a", "+b"], "pieces alone");
    }

    #[test]
    fn a_snapshot_from_a_folder_sees_what_changes_again() {
        let t = T::new("snapshot");
        for p in ["src/a.rs", "top.txt", "old name.txt"] {
            t.write(p, "one\n");
        }
        t.commit();
        t.write("top.txt", "two\n");
        t.write("ü.txt", "new\n");
        t.git(&["mv", "old name.txt", "new name.txt"]);
        let sub = t.0.join("src");
        let before = crate::runlog::git_snapshot(&sub).unwrap();
        t.write("top.txt", "three\n");
        t.write("src/a.rs", "two\n");
        let after = crate::runlog::git_snapshot(&sub).unwrap();
        let mut changed = crate::runlog::changed(&before, &after);
        changed.sort();
        assert_eq!(changed, ["src/a.rs", "top.txt"]);
        let root = crate::runlog::git_snapshot(&t.0).unwrap();
        assert!(crate::runlog::changed(&after, &root).is_empty(), "the same from the root");
        assert!(["ü.txt", "new name.txt"].iter().all(|p| format!("{root:?}").contains(p)) && !format!("{root:?}").contains("old name"), "{root:?}");
        let _ = std::fs::remove_dir_all(&t.0);
    }

    /// A repository of its own with its git's name, and what the tests ask of it.
    pub(super) struct T(pub(super) PathBuf);
    impl T {
        pub(super) fn new(name: &str) -> T {
            let dir = std::env::temp_dir().join(format!("tazuna-changes-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let t = T(dir);
            for a in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "t@t"], &["config", "user.name", "t"], &["config", "core.autocrlf", "false"]] {
                t.git(a);
            }
            t
        }
        pub(super) fn git(&self, args: &[&str]) -> Vec<u8> {
            let o = Command::new("git").args(args).current_dir(&self.0).output().unwrap();
            assert!(o.status.success(), "git {args:?}: {}", text(&o.stderr));
            o.stdout
        }
        pub(super) fn write(&self, p: &str, b: impl AsRef<[u8]>) {
            let f = self.0.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, b).unwrap();
        }
        fn disk(&self, p: &str) -> String {
            std::fs::read(self.0.join(p)).map_or("(none)".into(), |b| text(&b))
        }
        pub(super) fn index(&self, p: &str) -> String {
            text(&Command::new("git").args(["show", &format!(":{p}")]).current_dir(&self.0).output().unwrap().stdout)
        }
        pub(super) fn commit(&self) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-qm", "c"]);
        }
        pub(super) fn review(&self) -> Value {
            review(&self.0, &json!({"scope": "uncommitted"}), None)
        }
        /// The review's file `p` as the window has it: what is said of it, git's lines before its pieces, its pieces.
        fn file(&self, p: &str) -> (Value, String, Vec<String>) {
            let v = self.review();
            let i = v["files"].as_array().unwrap().iter().position(|f| f["path"] == p).unwrap_or_else(|| panic!("{p} is not in {}", v["files"]));
            let section = format!("\n{}", v["text"].as_str().unwrap()).split("\ndiff --git ").nth(i + 1).unwrap().to_string();
            let mut parts = section.split("\n@@ ");
            let head = format!("diff --git {}\n", parts.next().unwrap());
            (v["files"][i].clone(), head, parts.map(|p| format!("@@ {}\n", p.trim_end_matches('\n'))).collect())
        }
        fn ask(&self, what: &str, p: &str, seen: &(Value, String, Vec<String>), piece: Option<usize>, kept: &mut Vec<Reverted>) -> Value {
            super::piece(&self.0, &json!({"do": what, "path": p, "from": seen.0["from"], "head": seen.1, "piece": piece.map(|i| &seen.2[i]), "req": 7}), kept)
        }
        /// The same, and it must work.
        fn ok(&self, what: &str, p: &str, piece: Option<usize>, kept: &mut Vec<Reverted>) -> Value {
            let v = self.ask(what, p, &self.file(p), piece, kept);
            assert_eq!((&v["ok"], &v["req"]), (&json!(true), &json!(7)), "{what} {p}: {v}");
            v
        }
    }
    impl Drop for T {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn lines(n: usize, change: &[(usize, &str)]) -> String {
        (1..=n).map(|i| change.iter().find(|c| c.0 == i).map_or(format!("line {i}\n"), |c| c.1.to_string())).collect()
    }

    #[test]
    fn a_rename_is_one_file_and_goes_and_comes_as_one() {
        let (t, mut kept) = (T::new("rename"), vec![]);
        t.write("src/old.ts", lines(30, &[]));
        t.write("src/kept.ts", lines(30, &[(1, "other\n")]));
        t.commit();
        std::fs::remove_file(t.0.join("src/old.ts")).unwrap();
        t.write("src/new.ts", lines(30, &[(4, "four\n"), (25, "more\n")]));
        let (f, _, pieces) = t.file("src/new.ts");
        assert_eq!((t.review()["files"].as_array().unwrap().len(), &f["from"], pieces.len()), (1, &json!("src/old.ts"), 2), "{f}");
        // one piece staged takes the new name along, the other stays out; the second then joins it
        t.ok("stage", "src/new.ts", Some(1), &mut kept);
        assert_eq!((t.index("src/new.ts"), t.index("src/old.ts")), (lines(30, &[(25, "more\n")]), String::new()));
        assert_eq!(t.file("src/new.ts").0["pieces"], json!([0, 2]));
        t.ok("stage", "src/new.ts", Some(0), &mut kept);
        assert_eq!(t.file("src/new.ts").0["staged"], 2);
        t.ok("unstage", "src/new.ts", Some(1), &mut kept);
        assert_eq!(t.index("src/new.ts"), lines(30, &[(4, "four\n")]));
        // one piece reverted keeps the name; the file reverted takes it back; each undone
        let v = t.ok("revert", "src/new.ts", Some(0), &mut kept);
        assert_eq!((t.disk("src/new.ts"), t.index("src/new.ts")), (lines(30, &[(25, "more\n")]), lines(30, &[])));
        assert_eq!(super::piece(&t.0, &json!({"do": "restore", "undo": v["undo"]}), &mut kept)["ok"], true);
        assert_eq!((t.disk("src/new.ts"), t.index("src/new.ts")), (lines(30, &[(4, "four\n"), (25, "more\n")]), lines(30, &[(4, "four\n")])));
        let v = t.ok("revert", "src/new.ts", None, &mut kept);
        assert_eq!((t.disk("src/new.ts"), t.disk("src/old.ts"), t.review()["text"].clone()), ("(none)".into(), lines(30, &[]), json!("")));
        assert_eq!(super::piece(&t.0, &json!({"do": "restore", "undo": v["undo"]}), &mut kept)["ok"], true);
        assert_eq!((t.disk("src/old.ts"), t.disk("src/new.ts"), kept.len()), ("(none)".into(), lines(30, &[(4, "four\n"), (25, "more\n")]), 0));
    }

    #[test]
    fn a_revert_leaves_nothing_staged_and_can_be_undone() {
        let (t, mut kept) = (T::new("staged"), vec![]);
        t.write("a.txt", lines(40, &[]));
        t.commit();
        t.write("a.txt", lines(40, &[(3, "three\n")]));
        t.git(&["add", "a.txt"]);
        let both = lines(40, &[(3, "three\n"), (30, "thirty\n")]);
        t.write("a.txt", &both);
        assert_eq!((&t.file("a.txt").0["staged"], &t.file("a.txt").0["pieces"]), (&json!(1), &json!([2, 0])));
        let v = t.ok("revert", "a.txt", Some(0), &mut kept);
        assert_eq!((t.disk("a.txt"), t.index("a.txt")), (lines(40, &[(30, "thirty\n")]), lines(40, &[])), "out of the file and of the next commit");
        super::piece(&t.0, &json!({"do": "restore", "undo": v["undo"]}), &mut kept);
        assert_eq!((t.disk("a.txt"), t.index("a.txt")), (both.clone(), lines(40, &[(3, "three\n")])), "both back");
        // an earlier version of a piece is staged: told apart from all of it, and Stage brings it up to date
        t.write("a.txt", lines(40, &[(3, "THREE\n"), (30, "thirty\n")]));
        assert_eq!(t.file("a.txt").0["pieces"], json!([1, 0]));
        t.ok("stage", "a.txt", Some(0), &mut kept);
        assert_eq!(t.index("a.txt"), lines(40, &[(3, "THREE\n")]));
        t.ok("stage", "a.txt", None, &mut kept);
        assert_eq!(t.file("a.txt").0["staged"], 2);
        t.ok("unstage", "a.txt", None, &mut kept);
        assert_eq!((t.index("a.txt"), t.file("a.txt").0["staged"].clone()), (lines(40, &[]), Value::Null));
        // another git holds the index: the review still reads, and nothing is written, in the file either
        t.write(".git/index.lock", "");
        let (seen, was) = (t.file("a.txt"), t.disk("a.txt"));
        for (what, piece) in [("stage", None), ("stage", Some(0)), ("revert", None)] {
            assert!(t.ask(what, "a.txt", &seen, piece, &mut kept)["error"].as_str().unwrap().contains("Another git command"), "{what}");
        }
        std::fs::remove_file(t.0.join(".git/index.lock")).unwrap();
        assert_eq!((t.disk("a.txt"), t.index("a.txt")), (was, lines(40, &[])));
        // a revert whose file was changed after it is not forced back over the change
        let v = t.ok("revert", "a.txt", None, &mut kept);
        t.write("a.txt", "rewritten\n");
        let r = super::piece(&t.0, &json!({"do": "restore", "undo": v["undo"]}), &mut kept);
        assert_eq!((&r["ok"], t.disk("a.txt")), (&json!(false), "rewritten\n".into()), "{r}");
        assert_eq!(super::piece(&t.0, &json!({"do": "restore", "undo": 999}), &mut kept)["ok"], false);
    }

    #[test]
    fn a_file_edited_since_it_was_shown_is_refused() {
        let (t, mut kept) = (T::new("since"), vec![]);
        t.write("a.txt", lines(40, &[]));
        t.write("b.bin", [0u8, 1, 2]);
        t.commit();
        t.write("a.txt", lines(40, &[(5, "five\n"), (30, "thirty\n")]));
        t.write("b.bin", [0u8, 1, 3]);
        t.write("n.txt", "new\n");
        let (a, b, n) = (t.file("a.txt"), t.file("b.bin"), t.file("n.txt"));
        let mine = lines(40, &[(5, "five, and mine\n"), (30, "thirty\n")]);
        t.write("a.txt", &mine);
        t.write("b.bin", [0u8, 1, 4]);
        t.write("n.txt", "new, and mine\n");
        for (p, seen, piece) in [("a.txt", &a, Some(0)), ("a.txt", &a, None), ("b.bin", &b, None), ("n.txt", &n, None), ("n.txt", &n, Some(0))] {
            for what in ["stage", "revert"] {
                let v = t.ask(what, p, seen, piece, &mut kept);
                assert!(v["ok"] == false && v["error"].as_str().unwrap().contains("has changed since you opened it"), "{what} {p}: {v}");
            }
        }
        assert_eq!((t.disk("a.txt"), t.disk("n.txt"), t.git(&["diff", "--cached"]).len(), kept.len()), (mine.clone(), "new, and mine\n".into(), 0, 0), "nothing written");
        // the other piece of the same file is as it was, only further down
        t.write("a.txt", format!("first\n{mine}"));
        assert_eq!(t.ask("revert", "a.txt", &a, Some(1), &mut kept)["ok"], true);
        assert_eq!(t.disk("a.txt"), format!("first\n{}", lines(40, &[(5, "five, and mine\n")])));
        // gone from the changes altogether
        t.write("a.txt", lines(40, &[]));
        assert_eq!(t.ask("revert", "a.txt", &a, None, &mut kept)["ok"], false);
    }

    /// The same change made in two places, one of them staged or reverted: the one clicked, not the first that fits.
    #[test]
    fn a_repeated_block_keeps_its_place() {
        let (t, mut kept) = (T::new("twice"), vec![]);
        let block = |x: &str| format!("a\nb\nc\n{x}\nd\ne\nf\n");
        let doc = |xs: [&str; 3]| xs.map(block).join("p\nq\nr\ns\nt\n");
        t.write("a.txt", doc(["old", "old", "old"]));
        t.commit();
        t.write("a.txt", doc(["new", "new", "new"]));
        t.ok("stage", "a.txt", Some(1), &mut kept);
        assert_eq!((t.index("a.txt"), t.file("a.txt").0["pieces"].clone()), (doc(["old", "new", "old"]), json!([0, 2, 0])));
        t.ok("revert", "a.txt", Some(2), &mut kept);
        assert_eq!((t.disk("a.txt"), t.index("a.txt")), (doc(["new", "new", "old"]), doc(["old", "new", "old"])));
    }

    #[test]
    fn bytes_line_ends_and_modes_go_as_they_are() {
        let (t, mut kept) = (T::new("bytes"), vec![]);
        t.write("latin.txt", b"caf\xe9\none\ntwo\n");
        t.write("crlf.txt", "one\r\ntwo\r\n");
        t.write("end.txt", "one\ntwo");
        t.write("pic.bin", [0u8, 1, 2]);
        t.write("empty.txt", "");
        t.commit();
        let want: [(&str, &[u8]); 5] = [("latin.txt", b"caf\xe9\none\nna\xefve\n"), ("crlf.txt", b"one\r\nTWO\r\n"), ("end.txt", b"one\nTWO"), ("pic.bin", &[0, 9, 9, 9]), ("new-latin.txt", b"\xfcber\n")];
        for (p, b) in want {
            t.write(p, b);
        }
        std::fs::remove_file(t.0.join("empty.txt")).unwrap();
        t.write("made.txt", "");
        for (p, b) in want {
            let whole = t.file(p).2.is_empty();
            t.ok("stage", p, (!whole).then_some(0), &mut kept);
            assert_eq!(t.git(&["show", &format!(":{p}")]), b, "{p} staged as it is on disk");
            t.ok("unstage", p, None, &mut kept);
            let v = t.ok("revert", p, (!whole).then_some(0), &mut kept);
            assert_eq!(super::piece(&t.0, &json!({"do": "restore", "undo": v["undo"]}), &mut kept)["ok"], true, "{p}");
            assert_eq!(std::fs::read(t.0.join(p)).unwrap(), b, "{p} back as it was");
        }
        for p in ["empty.txt", "made.txt"] {
            t.ok("stage", p, None, &mut kept);
            assert_eq!(t.file(p).0["staged"], 2);
            let v = t.ok("revert", p, None, &mut kept);
            assert_eq!(t.0.join(p).exists(), p == "empty.txt");
            super::piece(&t.0, &json!({"do": "restore", "undo": v["undo"]}), &mut kept);
            assert_eq!((t.0.join(p).exists(), t.file(p).0["staged"].clone()), (p == "made.txt", json!(2)), "{p}");
        }
        assert_eq!(t.file("pic.bin").0["sides"], json!([[3, false], [4, false]]));
        t.write("pic.bin", "text now\n");
        assert_eq!(t.file("pic.bin").0["sides"], json!([[3, false], [9, true]]));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(t.0.join("crlf.txt"), std::fs::Permissions::from_mode(0o755)).unwrap();
            // a piece alone leaves the mode out; the file takes it along
            t.ok("stage", "crlf.txt", Some(0), &mut kept);
            assert!(text(&t.git(&["ls-files", "-s", "crlf.txt"])).starts_with("100644") && t.file("crlf.txt").0["staged"] == 1);
            t.ok("stage", "crlf.txt", None, &mut kept);
            assert!(text(&t.git(&["ls-files", "-s", "crlf.txt"])).starts_with("100755") && t.file("crlf.txt").0["staged"] == 2);
        }
    }

    #[test]
    fn names_and_a_subfolder_and_the_users_settings() {
        let (t, mut kept) = (T::new("names"), vec![]);
        let mut names = vec!["with space.txt", "a b/x b/y.txt", "ümlaut.txt", "-dash.txt", "app/in.txt", "lib/out.txt"];
        if cfg!(unix) {
            names.extend([":(top)x.txt", "quo\"te.txt", "tab\there.txt", "back\\slash.txt", "st*r.txt"]);
        }
        for n in &names {
            t.write(n, "one\ntwo\n");
        }
        t.commit();
        for (k, v) in [("color.ui", "always"), ("diff.noprefix", "true"), ("diff.mnemonicPrefix", "true"), ("diff.external", "false"), ("diff.context", "0"), ("apply.whitespace", "fix"), ("diff.renames", "false"),
            ("diff.suppressBlankEmpty", "true"), ("diff.relative", "true"), ("diff.wsErrorHighlight", "all")] {
            t.git(&["config", k, v]);
        }
        for n in &names {
            t.write(n, "one\nTWO  \n");
        }
        t.write("lib/new ü.txt", "n\n");
        names.push("lib/new ü.txt");
        // asked from a subfolder: the whole repository's changes, and each can be staged and reverted
        std::fs::create_dir_all(t.0.join("app")).unwrap();
        let sub = |cmd: Value, kept: &mut Vec<Reverted>| super::piece(&t.0.join("app"), &cmd, kept);
        let v = review(&t.0.join("app"), &json!({"scope": "uncommitted"}), None);
        assert_eq!((&v["prefix"], v["files"].as_array().unwrap().len()), (&json!("app/"), names.len()), "{v}");
        for n in &names {
            let (_, head, pieces) = t.file(n);
            for (what, piece) in [("stage", Some(&pieces[0])), ("unstage", None), ("stage", None), ("revert", Some(&pieces[0]))] {
                let r = sub(json!({"do": what, "path": n, "head": head, "piece": piece}), &mut kept);
                assert_eq!(r["ok"], true, "{what} {n}: {r}");
                if what == "stage" {
                    assert_eq!(t.index(n), t.disk(n), "{n}: its spaces kept too");
                }
            }
            assert_eq!(t.disk(n), if n.contains("new") { "(none)" } else { "one\ntwo\n" });
        }
        assert_eq!(t.git(&["status", "--porcelain"]).len(), 0, "all of it reverted");
    }

    #[test]
    fn a_big_file_hides_no_other_and_many_new_ones_are_quick() {
        let t = T::new("big");
        t.write("a.txt", "x\n");
        t.write("big.txt", lines(40_000, &[]));
        t.write("z.txt", "z\n");
        t.commit();
        let gits = || {
            let before = GITS.get();
            (t.review(), GITS.get() - before)
        };
        t.write("made/0.txt", "0\n");
        let (_, for_one) = gits();
        t.write("big.txt", lines(40_000, &[]).replace("line", "a new line"));
        t.write("z.txt", "Z\n");
        for i in 1..400 {
            t.write(&format!("made/{i}.txt"), format!("{i}\n"));
        }
        let (v, for_all) = gits();
        // it was one git per new file. Counted, not timed: beside the other tests this review took 6.7 s on Windows
        assert!(for_one > 0 && for_all == for_one, "{for_one} gits for one new file, {for_all} for 400");
        let of = |p: &str| v["files"].as_array().unwrap().iter().find(|f| f["path"] == p).cloned().unwrap();
        assert_eq!((v["files"].as_array().unwrap().len(), &of("big.txt")["added"], &of("big.txt")["removed"]), (402, &json!(40_000), &json!(40_000)));
        assert!(of("big.txt")["left_out"].as_u64().unwrap() > SHARE as u64 && of("z.txt")["left_out"].is_null() && v["text"].as_str().unwrap().contains("+Z"));
        // asked for alone it comes whole; and unseen, it is staged by what git calls it
        let one = review(&t.0, &json!({"scope": "uncommitted", "file": "big.txt"}), None);
        assert_eq!((one["text"].as_str().unwrap().matches("\n+").count() - 1, one["files"].as_array().unwrap().len()), (40_000, 1));
        t.ok("stage", "big.txt", None, &mut vec![]);
        assert_eq!(t.index("big.txt"), t.disk("big.txt"));
        assert!(!std::fs::read_dir(std::env::temp_dir()).unwrap().flatten().any(|f| f.file_name().to_string_lossy().starts_with(&format!("tazuna-review-{}-", std::process::id())) && f.metadata().is_ok_and(|m| m.modified().unwrap().elapsed().unwrap_or_default().as_secs() > 60)));
    }

    #[test]
    fn no_repository_no_commit_and_a_merge_are_said() {
        let dir = std::env::temp_dir().join(format!("tazuna-changes-none-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(review(&dir, &json!({}), None)["error"].as_str().unwrap().contains("not a git repository"));
        let _ = std::fs::remove_dir_all(&dir);
        let (t, mut kept) = (T::new("merge"), vec![]);
        // before the first commit, a file staged and one not
        t.write("a.txt", lines(8, &[]));
        t.write("n.txt", "n\n");
        t.git(&["add", "a.txt"]);
        assert_eq!((&t.file("a.txt").0["staged"], &t.file("n.txt").0["staged"]), (&json!(2), &Value::Null));
        t.ok("unstage", "a.txt", None, &mut kept);
        t.ok("stage", "n.txt", None, &mut kept);
        assert_eq!((&t.file("a.txt").0["staged"], &t.file("n.txt").0["staged"]), (&Value::Null, &json!(2)));
        assert!(review(&t.0, &json!({"scope": "branch"}), None)["error"].as_str().unwrap().contains("No default branch"));
        t.commit();
        t.git(&["checkout", "-qb", "other"]);
        t.write("a.txt", lines(8, &[(4, "four\n")]));
        t.commit();
        t.git(&["checkout", "-q", "main"]);
        t.write("a.txt", lines(8, &[(4, "FOUR\n")]));
        t.write("b.txt", "b\n");
        t.commit();
        assert!(!Command::new("git").args(["merge", "other"]).current_dir(&t.0).output().unwrap().status.success());
        t.write("b.txt", "B\n");
        let f = t.file("a.txt");
        assert_eq!(f.0["conflict"], true);
        for what in ["stage", "revert"] {
            assert!(t.ask(what, "a.txt", &f, None, &mut kept)["error"].as_str().unwrap().contains("in the middle of a merge"));
        }
        t.ok("stage", "b.txt", Some(0), &mut kept);
        // the branch against its base: files not added yet too
        t.git(&["reset", "-q", "--hard"]);
        t.git(&["checkout", "-qfb", "feature"]);
        t.write("extra.txt", "e\n");
        let v = review(&t.0, &json!({"scope": "branch"}), None);
        assert_eq!((&v["base"], &v["files"][0]["path"]), (&json!("main"), &json!("extra.txt")), "{v}");
    }

    #[test]
    fn a_turn_is_its_own_files_with_renames() {
        let t = T::new("turn");
        t.write("old.txt", lines(20, &[]));
        t.commit();
        let before = crate::turns::snapshot(&t.0).unwrap();
        std::fs::rename(t.0.join("old.txt"), t.0.join("new.txt")).unwrap();
        t.write("other.txt", "not the turn's\n");
        let after = crate::turns::snapshot(&t.0).unwrap();
        let files = crate::turns::files(&t.0, &before, &after).into_iter().filter(|f| f.path != "other.txt").collect();
        let mut c = crate::session::Change { files, before, after, at_block: 0, undone: false };
        let v = review(&t.0, &json!({"scope": "turn", "turn": 0}), Some(&c));
        assert_eq!((v["files"].as_array().unwrap().len(), &v["files"][0]["from"], &v["files"][0]["path"]), (1, &json!("old.txt"), &json!("new.txt")), "{v}");
        c.after = "0123456789abcdef0123456789abcdef01234567".into();
        assert!(review(&t.0, &json!({"scope": "turn", "turn": 0}), Some(&c))["error"].as_str().unwrap().contains("no longer kept"));
    }

    /// An edit of the same length made in the second of the commit: the index's copy must not look newer than it.
    #[test]
    fn an_edit_in_the_second_of_the_commit_shows() {
        let t = T::new("racy");
        for i in 0..5 {
            t.write("a.txt", format!("one {i}\n"));
            t.commit();
            t.write("a.txt", format!("two {i}\n"));
            t.write("n.txt", format!("{i}\n"));
            assert!(t.review()["text"].as_str().unwrap().contains(&format!("+two {i}")));
            let before = text(&t.git(&["rev-parse", "HEAD^{tree}"])).trim().to_string();
            assert!(crate::turns::files(&t.0, &before, &crate::turns::snapshot(&t.0).unwrap()).iter().any(|f| f.path == "a.txt"));
        }
    }
}
