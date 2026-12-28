//! Two conversations at work in one folder: which of them wrote a file (2026-12-28, review 56).
//!
//! A turn's files are the ones that changed while its tools ran (turns.rs), whichever tool or command wrote them. With a
//! second conversation in the same folder that was not enough: one that had changed nothing got the other's new file on its
//! card, and its Undo deleted it. So each conversation notes here what its tools can have written and when: a line as such a
//! call starts and one as it ends, in a file of its process's own (`beside/PID.jsonl` in tazuna's data folder, for the user
//! alone). `turns::by_agent` reads the others'. A command is not kept: its words are, hashed.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What one tool call can have written.
#[derive(Clone, Debug, PartialEq)]
pub enum Wrote {
    Nothing,
    /// an edit tool's file: this one and no other
    File(PathBuf),
    /// a command, an agent, a tool tazuna doesn't know: any file; the words of the command (hashed), which may name it
    Any(Vec<u64>),
}

/// A tool call as the turn keeps it: only what tells what it wrote (not an edit's text).
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Reads,
    Edit(String),
    Shell(String),
    Other,
}

impl Call {
    pub fn of(tool: &str, input: &Value) -> Call {
        let text = |k: &str| input[k].as_str().filter(|s| !s.is_empty()).map(str::to_string);
        match tool.strip_prefix("mcp__lean__").unwrap_or(tool) {
            "Write" | "Edit" | "MultiEdit" | "NotebookEdit" | "write" | "edit" => text("file_path").or_else(|| text("notebook_path")).or_else(|| text("path")).map_or(Call::Other, Call::Edit),
            "Bash" | "bash" | "PowerShell" | "Monitor" => text("command").map_or(Call::Other, Call::Shell),
            // (Agent and Task are not among them: what an agent does is not always told here; nor are TaskOutput and
            // BashOutput, which wait for something that writes)
            "Read" | "Glob" | "Grep" | "LS" | "NotebookRead" | "LSP" | "WebFetch" | "WebSearch" | "ToolSearch" | "TodoWrite" | "TodoRead" | "TaskCreate" | "TaskGet" | "TaskList" | "TaskUpdate"
            | "AskUserQuestion" | "ExitPlanMode" | "ListMcpResourcesTool" | "ReadMcpResourceTool" | "read" | "search" | "list" | "grep" | "glob" | "fetch" | "earlier" => Call::Reads,
            _ => Call::Other,
        }
    }

    pub fn wrote(&self, cwd: &Path) -> Wrote {
        match self {
            Call::Reads => Wrote::Nothing,
            Call::Edit(p) => Wrote::File(real(&cwd.join(p))),
            Call::Shell(c) if only_reads(c) => Wrote::Nothing,
            Call::Shell(c) => Wrote::Any(words(c)),
            Call::Other => Wrote::Any(vec![]),
        }
    }
}

/// A command that surely writes nothing: plain readers alone, with no output to a file. Not risky.rs's reading rule, which
/// is about leave: it lets a test run, and those write. Whatever is not understood here can write.
fn only_reads(command: &str) -> bool {
    const READERS: [&str; 32] = ["cd", "ls", "cat", "head", "tail", "wc", "grep", "egrep", "fgrep", "rg", "find", "pwd", "echo", "printf", "stat", "file", "du", "df", "which", "type", "test", "[", "true",
        "cut", "tr", "diff", "cmp", "jq", "date", "sleep", "basename", "dirname"];
    const GIT: [&str; 10] = ["status", "diff", "log", "show", "rev-parse", "ls-files", "blame", "grep", "describe", "shortlog"];
    // what is quoted is no command, unless it runs one
    let (mut bare, mut quote, mut chars) = (String::new(), None, command.chars());
    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            Some('"') if c == '\\' => _ = chars.next(),
            Some('"') if matches!(c, '`' | '$' | '(') => bare.push(c),
            Some(_) => {}
            None if matches!(c, '"' | '\'') => {
                quote = Some(c);
                bare.push('_');
            }
            None => bare.push(c),
        }
    }
    for quiet in ["2>&1", "2>/dev/null", "2> /dev/null", ">/dev/null", "> /dev/null"] {
        bare = bare.replace(quiet, " ");
    }
    quote.is_none() && !bare.contains(['>', '`', '\\']) && !bare.contains("$(") && !bare.contains("<(")
        && bare.split(['\n', ';', '|', '&']).map(str::trim).filter(|c| !c.is_empty()).all(|c| {
            let w: Vec<&str> = c.split_whitespace().collect();
            match w[0] {
                "git" => w.get(1).is_some_and(|s| GIT.contains(s)) && !w.iter().any(|a| a.starts_with("--output")),
                "find" => !w.iter().any(|a| ["-exec", "-ok", "-delete", "-fprint", "-fls"].iter().any(|x| a.starts_with(x))),
                name => READERS.contains(&name),
            }
        })
}

/// A command that leaves something running behind its result.
fn detached(command: &str) -> bool {
    let c = command.trim_end();
    c.ends_with('&') && !c.ends_with("&&") || c.split(|c: char| c.is_whitespace() || ";|&()".contains(c)).any(|w| ["nohup", "setsid", "disown"].contains(&w))
}

/// `path` without links and dots, as far as it exists (a new file's folder may not be there yet).
pub fn real(path: &Path) -> PathBuf {
    let mut rest = vec![];
    let mut at = path;
    loop {
        if let Ok(p) = at.canonicalize() {
            return rest.iter().rev().fold(p, |p: PathBuf, n| p.join(n));
        }
        let (Some(up), Some(name)) = (at.parent(), at.file_name()) else { return path.into() };
        rest.push(name.to_os_string());
        at = up;
    }
}

/// A command's words, hashed, a path's without its "./" and "../"; the first 400.
fn words(command: &str) -> Vec<u64> {
    let mut seen = HashSet::new();
    command.split(|c: char| c.is_whitespace() || "\"'`<>|;&()=,:".contains(c)).map(|w| {
        let mut w = w.trim_end_matches('/');
        while let Some(r) = w.strip_prefix("./").or_else(|| w.strip_prefix("../")) {
            w = r;
        }
        w
    }).filter(|w| w.len() > 1 && !w.starts_with('-')).map(crate::recall::hash).filter(|h| seen.insert(*h)).take(400).collect()
}

/// A command's words name `file` (from the repository's root `top`): the file, the end of its path, or a folder it is in.
fn named(words: &[u64], top: &Path, file: &str) -> bool {
    if words.is_empty() {
        return false;
    }
    let parts: Vec<&str> = file.split('/').collect();
    (0..parts.len()).any(|a| (a..parts.len()).any(|b| words.contains(&crate::recall::hash(&parts[a..=b].join("/")))))
        || words.contains(&crate::recall::hash(&top.join(file).to_string_lossy()))
}

/// One call that can have written something, a turn's own or another conversation's.
#[derive(Clone, Debug)]
pub struct Work {
    pub wrote: Wrote,
    pub start: SystemTime,
    pub end: Option<SystemTime>,
}

/// A file system's clock, give or take.
const SLACK: Duration = Duration::from_secs(2);

/// A call from `start` to `end` ran at `at`.
pub fn ran_at(at: SystemTime, start: SystemTime, end: Option<SystemTime>) -> bool {
    at + SLACK >= start && at <= end.unwrap_or_else(SystemTime::now) + SLACK
}

impl Work {
    /// It edited this very file.
    fn edited(&self, full: &Path) -> bool {
        matches!(&self.wrote, Wrote::File(p) if p == full)
    }

    /// It can have written a file changed at `at` (None: it is gone, nothing tells when) by a command.
    fn can(&self, at: Option<SystemTime>) -> bool {
        matches!(self.wrote, Wrote::Any(_)) && at.is_none_or(|at| ran_at(at, self.start, self.end))
    }

    fn names(&self, top: &Path, file: &str) -> bool {
        matches!(&self.wrote, Wrote::Any(w) if named(w, top, file))
    }
}

/// Whose a changed file is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whose {
    /// this turn's, or nobody else can have written it: the time alone decides, as with one conversation
    Mine,
    Theirs,
    /// either can have written it, or both did: on the card, but Undo leaves it alone
    Either,
}

/// Whose `file` (from the repository's root `top`, changed at `at`) is. An edit tool's own file is certain, unless a command
/// of the other side can have written it after the edit. Between two commands it is the one's that names it, but only
/// to leave it off the other's card: a name is no proof (`python test.py`), and what Undo takes back must be this turn's for
/// sure.
pub fn whose(top: &Path, file: &str, at: Option<SystemTime>, mine: &[Work], theirs: &[Work]) -> Whose {
    let full = top.join(file);
    let edited = |ws: &[Work]| ws.iter().any(|w| w.edited(&full));
    // changed later than these edits, by more than `slack`
    let later = |ws: &[Work], slack| !at.is_some_and(|at| ws.iter().any(|w| w.edited(&full) && at + SLACK >= w.start && at <= w.end.unwrap_or_else(SystemTime::now) + slack));
    let (can, names) = (|ws: &[Work]| ws.iter().any(|w| w.can(at)), |ws: &[Work]| ws.iter().any(|w| w.can(at) && w.names(top, file)));
    let too = |other: &[Work], editor: &[Work]| can(other) && later(editor, SLACK) || names(other) && later(editor, Duration::ZERO);
    match (edited(mine), edited(theirs)) {
        (true, true) => Whose::Either,
        (true, false) => if too(theirs, mine) { Whose::Either } else { Whose::Mine },
        (false, true) => if too(mine, theirs) { Whose::Either } else { Whose::Theirs },
        _ if !can(theirs) => Whose::Mine,
        _ if !can(mine) || names(theirs) && !names(mine) => Whose::Theirs,
        _ => Whose::Either,
    }
}

fn ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Set for the agents tazuna starts: a tazuna started in one of their commands does that agent's work, no conversation
/// beside it.
pub const INSIDE: &str = "TAZUNA_BESIDE";

/// A call of ours whose end is still to be noted. It is over once its result is here and nothing of it runs on: a background
/// command or agent answers at once and works for minutes after (its `task_notification` comes then; a waited-for one's
/// comes before its result), and one that left something running (`detached`) stays open as long as this process lives.
#[derive(Default)]
struct Open {
    runs: bool,
    /// its result came: it failed or not
    failed: Option<bool>,
}
type Opens = HashMap<String, Open>;

/// None: this process has noted nothing yet.
static OPEN: Mutex<Option<Opens>> = Mutex::new(None);

/// Notes what this conversation's tools write, for the ones beside it.
pub fn tell(cwd: &Path, e: &Value) {
    if (e["message"]["content"].is_array() || e["type"] == "system" && e["tool_use_id"].is_string()) && std::env::var_os(INSIDE).is_none() && let Ok(dir) = crate::labels::dir() {
        let mut open = OPEN.lock().unwrap_or_else(|p| p.into_inner());
        let _ = tell_in(&dir.join("beside"), std::process::id(), open.get_or_insert_with(|| { tidy(&dir.join("beside"), std::process::id()); Opens::new() }), cwd, e);
    }
}

/// Files a day old (nothing that ran then is part of a turn now), and one an earlier process of this number left.
fn tidy(dir: &Path, pid: u32) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let old = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > Duration::from_secs(86_400)));
        let theirs = pid_of(&f.path());
        if theirs == Some(pid) || old && theirs.is_some_and(|p| !crate::platform::lives(p)) {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// `PID.jsonl`, or `PID.1.jsonl` once it was full.
fn pid_of(path: &Path) -> Option<u32> {
    path.file_name()?.to_str()?.strip_suffix(".jsonl")?.split('.').next()?.parse().ok()
}

/// The end of a call, once it is over.
fn over(open: &mut Opens, id: &str, now: u64) -> Option<Value> {
    let failed = open.get(id).filter(|o| !o.runs)?.failed?;
    open.remove(id);
    Some(json!({"id": id, "end": now, "failed": failed}))
}

fn tell_in(dir: &Path, pid: u32, open: &mut Opens, cwd: &Path, e: &Value) -> std::io::Result<()> {
    let now = ms(SystemTime::now());
    let mut out = String::new();
    for c in e["message"]["content"].as_array().into_iter().flatten() {
        let line = match (e["type"].as_str(), c["type"].as_str(), c["id"].as_str().or(c["tool_use_id"].as_str())) {
            (Some("assistant"), Some("tool_use"), Some(id)) if !open.contains_key(id) => {
                let mut l = json!({"id": id, "start": now, "cwd": cwd});
                let call = Call::of(c["name"].as_str().unwrap_or_default(), &c["input"]);
                match call.wrote(cwd) {
                    Wrote::Nothing => continue,
                    Wrote::File(p) => l["file"] = json!(p),
                    Wrote::Any(w) => l["words"] = json!(w),
                }
                open.insert(id.to_string(), Open { runs: matches!(&call, Call::Shell(c) if detached(c)), failed: None });
                l
            }
            (Some("user"), Some("tool_result"), Some(id)) => {
                let Some(o) = open.get_mut(id) else { continue };
                o.failed = Some(c["is_error"] == true);
                let Some(l) = over(open, id, now) else { continue };
                l
            }
            _ => continue,
        };
        out.push_str(&format!("{line}\n"));
    }
    if e["type"] == "system" && let Some(id) = e["tool_use_id"].as_str() && let Some(o) = open.get_mut(id) {
        match e["subtype"].as_str() {
            Some("task_started") => o.runs = true,
            Some("task_notification") => {
                o.runs = false;
                out.extend(over(open, id, now).map(|l| format!("{l}\n")));
            }
            _ => {}
        }
    }
    if out.is_empty() {
        return Ok(());
    }
    let path = dir.join(format!("{pid}.jsonl"));
    match std::fs::metadata(&path) {
        Err(_) => {
            crate::platform::private_dir(dir, true)?;
            drop(crate::platform::private_file(&path, true)?);
        }
        // a megabyte is some thousand calls: the older ones aside
        Ok(m) if m.len() > 1 << 20 => {
            std::fs::rename(&path, dir.join(format!("{pid}.1.jsonl")))?;
            drop(crate::platform::private_file(&path, true)?);
        }
        Ok(_) => {}
    }
    std::fs::OpenOptions::new().append(true).open(&path)?.write_all(out.as_bytes())
}

/// What the other conversations at work in the repository at `top` can have written since `since`.
pub fn others(top: &Path, since: SystemTime) -> Vec<Work> {
    crate::labels::dir().map(|d| others_in(&d.join("beside"), std::process::id(), top, since)).unwrap_or_default()
}

fn others_in(dir: &Path, pid: u32, top: &Path, since: SystemTime) -> Vec<Work> {
    let (since, top) = (since - SLACK, &real(top));
    let mut tops = HashMap::new();
    let home = crate::platform::home().map(|h| real(&h));
    // a conversation in this repository, or in a folder around it (not the home folder: a chat's is no project). A worktree
    // in it is a repository of its own
    let mut here = |cwd: &str| *tops.entry(cwd.to_string()).or_insert_with(|| {
        let at = real(&crate::turns::top(Path::new(cwd)));
        top.starts_with(&at) && (at == *top || Some(&at) != home.as_ref())
    });
    let mut out = vec![];
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, Ok(told)) = (f.path(), f.metadata().and_then(|m| m.modified())) else { continue };
        let Some(p) = pid_of(&path).filter(|p| *p != pid) else { continue };
        let lives = crate::platform::lives(p);
        if !lives && told < since {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let lines: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let ends: HashMap<&str, &Value> = lines.iter().filter(|l| l["end"].is_u64()).filter_map(|l| Some((l["id"].as_str()?, l))).collect();
        let time = |v: &Value| v.as_u64().map(|t| UNIX_EPOCH + Duration::from_millis(t));
        for l in &lines {
            let (Some(id), Some(start), Some(cwd)) = (l["id"].as_str(), time(&l["start"]), l["cwd"].as_str()) else { continue };
            let done = ends.get(id);
            // (one its process did not see the end of went no further than that process)
            let end = done.and_then(|d| time(&d["end"])).or((!lives).then_some(told));
            if end.is_some_and(|e| e < since) {
                continue;
            }
            let wrote = match l["file"].as_str() {
                // (an edit that failed wrote nothing)
                Some(_) if done.is_some_and(|d| d["failed"] == true) => continue,
                Some(p) if Path::new(p).starts_with(top) => Wrote::File(p.into()),
                Some(_) => continue,
                None if here(cwd) => Wrote::Any(l["words"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect()),
                None => continue,
            };
            out.push(Work { wrote, start, end });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_only_reads_is_told_from_the_others() {
        for c in ["ls -la && cat a.rs", "grep -rn \"a|b > c\" src | head -5", "git status --short; git diff HEAD~1 2>/dev/null", "grep \"a\\|b\\\" > c\" d", "cd app && find . -name '*.rs' 2>&1 | wc -l"] {
            assert!(only_reads(c), "{c}");
        }
        for c in ["npm test", "make", "cat a > b", "echo hi >> b", "find . -name '*.pyc' -delete", "git checkout .", "ls | xargs rm", "echo \"$(rm a)\"", "sort -o a a", "ls; touch x", "cat 'a", "echo \"a\\\"\" > b", "git diff --output=x", "FOO=1 ls", "uniq a b"] {
            assert!(!only_reads(c), "{c}");
        }
        assert!(["npm start &", "nohup ./bench.sh > out.txt 2>&1 & echo $!", "(setsid ./x)"].iter().all(|c| detached(c)));
        assert!(!["npm start & sleep 2; curl localhost; kill %1", "a &&", "echo nohup.txt"].iter().any(|c| detached(c)));
    }

    /// What one conversation notes, another in the same repository reads: its edits by file, its commands by their words,
    /// never the command itself; not a reading one's, nor one's in another folder or worktree, nor its own.
    #[test]
    fn a_conversation_reads_what_the_others_wrote() {
        let base = real(&std::env::temp_dir()).join(format!("tazuna-beside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (dir, repo) = (base.join("beside"), base.join("repo"));
        for r in [&repo, &base.join("other"), &repo.join("wt")] {
            std::fs::create_dir_all(r).unwrap();
            assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(r).status().unwrap().success());
        }
        std::fs::create_dir_all(repo.join("app")).unwrap();
        let began = SystemTime::now();
        // (this test's own process, and one that always lives beside it: init, Windows' System)
        let (me, them) = (std::process::id(), if cfg!(windows) { 4 } else { 1 });
        let call = |id: &str, tool: &str, input: Value| json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": tool, "input": input}]}});
        let done = |id: &str, bad: bool| json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "ok", "is_error": bad}]}});
        let mut open = Opens::new();
        let mut tell = |pid: u32, cwd: &Path, e: Value| tell_in(&dir, pid, &mut open, cwd, &e).unwrap();
        tell(them, &repo.join("app"), call("1", "Write", json!({"file_path": "new/a.rs", "content": "secret text"})));
        tell(them, &repo.join("app"), done("1", false));
        tell(them, &repo, call("2", "Edit", json!({"file_path": "b.rs"})));
        tell(them, &repo, done("2", true));
        tell(them, &repo, call("3", "Read", json!({"file_path": "c.rs"})));
        tell(them, &repo, call("4", "Bash", json!({"command": "curl -H 'token: hunter2' x.example > out/data.json"})));
        tell(them, &base.join("other"), call("5", "Bash", json!({"command": "make"})));
        tell(them, &repo.join("wt"), call("6", "Bash", json!({"command": "make"})));
        tell(me, &repo, call("7", "Bash", json!({"command": "make"})));
        let got = others_in(&dir, me, &repo, began);
        assert_eq!(got.len(), 2, "{got:?}");
        assert!(got[0].edited(&repo.join("app/new/a.rs")) && got[0].end.is_some());
        assert!(got[1].names(&repo, "out/data.json") && got[1].names(&repo, "web/out/data.json") && !got[1].names(&repo, "data.txt") && got[1].end.is_none());
        let kept = std::fs::read_to_string(dir.join(format!("{them}.jsonl"))).unwrap();
        assert!(!kept.contains("hunter2") && !kept.contains("secret") && !kept.contains("curl"), "{kept}");
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(dir.join(format!("{them}.jsonl"))).unwrap().permissions()) & 0o777, 0o600);
        // a background command answers at once and writes on until its notification; a waited-for one's comes before its
        // result; one that was left running stays
        let task = |id: &str, what: &str| json!({"type": "system", "subtype": what, "task_id": "t", "tool_use_id": id});
        let ended = |id: &str| std::fs::read_to_string(dir.join(format!("{them}.jsonl"))).unwrap().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).any(|l| l["id"] == id && l["end"].is_u64());
        for (id, order, over_at) in [("8", ["task_started", "result", "task_notification"], 2), ("9", ["task_started", "task_notification", "result"], 2)] {
            tell(them, &base.join("other"), call(id, "Bash", json!({"command": "./bench.sh"})));
            for (k, what) in order.into_iter().enumerate() {
                tell(them, &base.join("other"), if what == "result" { done(id, false) } else { task(id, what) });
                assert_eq!(ended(id), k == over_at, "{id} {what}");
            }
        }
        tell(them, &base.join("other"), call("10", "bash", json!({"command": "nohup ./bench.sh &"})));
        tell(them, &base.join("other"), done("10", false));
        assert!(!ended("10"));
        // one that ended before the turn began is no part of it; the one still running is
        assert_eq!(others_in(&dir, me, &repo, SystemTime::now() + Duration::from_secs(60)).len(), 1);
        // what an earlier process of our number left goes
        tidy(&dir, me);
        assert!(!dir.join(format!("{me}.jsonl")).exists() && dir.join(format!("{them}.jsonl")).exists());
        std::fs::remove_dir_all(&base).ok();
    }
}
