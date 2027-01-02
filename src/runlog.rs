//! Run log: one JSON line per run in ~/.local/share/tazuna/runs.jsonl.
//!
//! A run is one user message until claude's `result` (or the process dying). The log records why it stopped, what it
//! cost, how each turn used the prompt cache, and what changed in the repo: the data the router and Jev will learn from.

use serde_json::{Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

/// Per-turn token counts: [input, cache write, cache read, output].
type Turn = [u64; 4];

pub struct Run {
    started_ms: f64,
    pub prompt: String,
    /// Sent while the run before it was at work, and not taken by claude yet: on screen it waits (live.rs `taken`).
    pub waiting: bool,
    /// The summaries of earlier conversations that went with it, until their cards are shown (live.rs `taken`).
    pub told: Vec<crate::recap::Recap>,
    /// The chats it names by their IDs, each with its title (chats.rs `titled`).
    pub names: Vec<(String, String)>,
    /// Images went with its message.
    pub images: bool,
    turns: Vec<Turn>,
    /// The turns that are an own-loop subagent's calls (engine.rs `agents`) or a compaction's summary call.
    sub_turns: Vec<usize>,
    /// The first turn after each compaction: a smaller context, no cache miss.
    cuts: Vec<usize>,
    /// tool name -> (calls, failures)
    tools: BTreeMap<String, (u32, u32)>,
    /// tool_use id -> tool name, to attribute failures
    ids: BTreeMap<String, String>,
    interrupted: bool,
    /// When its tools ran (`written`).
    tool_runs: crate::turns::ToolRuns,
    /// Content hashes of the files that differed from HEAD when the run started.
    pub git_before: Before,
    /// The work tree as `changed_files` last read it, and when: the end of a turn asked git status of the whole tree twice
    /// within milliseconds (what changed, then the log's summary: 110 ms each at 100,000 files, on the screen's thread).
    /// Kept for `FRESH`, and dropped on the run's next event.
    after: std::cell::RefCell<Option<(std::time::Instant, Tree)>>,
    /// The commits it made, as of the one checked out then.
    commits: std::cell::RefCell<Option<(Option<String>, Commits)>>,
    /// $ across all rounds (claude reports per process; the caller adds each result's share).
    cost: f64,
    verify_cmd: Option<String>,
    /// The verification gave no result, and why ("could_not_run", "timed_out"): the log says so, not "claimed".
    verify_none: Option<&'static str>,
    /// One entry per verification: (passed, seconds).
    verify_rounds: Vec<(bool, f64)>,
    /// The last failed verification's failure (verify.rs `failure_key`): the same again ends the fix rounds.
    pub last_failure: Option<String>,
    /// Failed tests moved this run to the stronger model.
    escalated: bool,
    /// What the run had cost on a plan's key (Mistral Vibe) when it moved to the stronger model: its reference price, not
    /// money, in `cost` beside the stronger model's spend (the user, 2026-11-25).
    plan_cost: f64,
    /// The repo's type check output when the run started, so verification only fails on errors this run added. Shared:
    /// the next run on the same tree reuses it, and verification's thread waits for it, not the screen.
    pub types_before: Option<SharedBaseline>,
    /// The self-review turn was sent, or the independent reviewer ran: once per run.
    pub reviewed: bool,
    /// The independent reviewer's result (`--review-model`), for the run log.
    pub review: Option<Value>,
    /// Debugging leftovers already sent back (verify.rs `leftovers`): each is told once.
    pub leftovers: Vec<String>,
    /// The cheaper lane's part of an escalated run (`escalated`).
    lane: Option<Value>,
    /// Times the conversation was compacted in this run (a `compact_boundary`: claude's, or the own loop's since
    /// 2026-11-27), so benchmarks can see them.
    compactions: u32,
}

/// How long a turn's end may reuse the work tree it read (`Run::snapshot`): the checks after a reply follow each other
/// within milliseconds; tests or a review in between take longer, and are read again.
const FRESH: std::time::Duration = std::time::Duration::from_secs(1);

pub type SharedBaseline = std::sync::Arc<std::sync::Mutex<Baseline>>;

/// The work tree when a run starts (`git_snapshot`), read on a thread from just before the message goes out: at 100,000
/// files git status held the screen 125 ms on each message (PC benchmark 0.4.11). A reader waits for it. The agent's first
/// edit can come before git is through (a fast model, a slow disk): what was written since the reading began is not from
/// before the run (`not_since`). Counted as there before it, the run "changed no files": no checks ran, and a headless one
/// went on to the stronger model (review 48).
#[derive(Clone)]
pub struct Before(std::sync::Arc<std::sync::Mutex<Snapshot>>);

enum Snapshot {
    Pending(std::thread::JoinHandle<Option<Start>>),
    Done(Option<Start>),
}

/// The work tree a run starts on.
#[derive(Clone)]
pub struct Start {
    /// `Tree::files`, and `Tree::head`.
    files: BTreeMap<String, String>,
    head: Option<String>,
    began: std::time::SystemTime,
}

impl Start {
    fn now(cwd: &Path, began: std::time::SystemTime) -> Option<Start> {
        read_tree(cwd).map(|t| Start { files: not_since(t.files, cwd, began), head: t.head, began })
    }

    /// The same files on the same commit: nothing changed between two runs' starts.
    pub fn same(&self, other: &Start) -> bool {
        (&self.files, &self.head) == (&other.files, &other.head)
    }
}

impl Before {
    /// The tree read now, on a thread.
    pub fn read(cwd: &Path) -> Before {
        let (cwd, began) = (cwd.to_path_buf(), std::time::SystemTime::now());
        Before(std::sync::Arc::new(std::sync::Mutex::new(Snapshot::Pending(std::thread::spawn(move || Start::now(&cwd, began))))))
    }

    /// One known already (none for a chat, or a test's).
    fn known(start: Option<Start>) -> Before {
        Before(std::sync::Arc::new(std::sync::Mutex::new(Snapshot::Done(start))))
    }

    /// `f` on the tree, once read (None: not a git work tree, or git failed).
    pub fn with<R>(&self, f: impl FnOnce(Option<&Start>) -> R) -> R {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Snapshot::Pending(_) = &*s {
            let Snapshot::Pending(h) = std::mem::replace(&mut *s, Snapshot::Done(None)) else { unreachable!() };
            *s = Snapshot::Done(h.join().ok().flatten());
        }
        match &*s {
            Snapshot::Done(tree) => f(tree.as_ref()),
            Snapshot::Pending(_) => unreachable!(),
        }
    }
}

/// Output of a command that started with the run: pending until the first verification needs it.
pub enum Baseline {
    /// None from the thread: it was stopped or ran out of time, so its list of errors is not whole.
    Pending(std::thread::JoinHandle<Option<String>>),
    Done(Option<String>),
}

impl Baseline {
    pub fn get(&mut self) -> Option<String> {
        let output = match std::mem::replace(self, Baseline::Done(None)) {
            Baseline::Pending(h) => h.join().ok().flatten(),
            Baseline::Done(v) => v,
        };
        *self = Baseline::Done(output.clone());
        output
    }
}

impl Run {
    /// A message claude took into this run's turn (live.rs: its echo came before this run's result): the run log keeps
    /// both messages under the one run that turn's result ends.
    pub fn join(&mut self, later: Run) {
        self.prompt = format!("{}\n\n{}", self.prompt, later.prompt);
    }

    pub fn new(prompt: &str, at_ms: f64, cwd: &Path) -> Self {
        Self::with_git(prompt, at_ms, Before::read(cwd))
    }

    pub fn chat(prompt: &str, at_ms: f64) -> Self {
        Self::with_git(prompt, at_ms, Before::known(None))
    }

    fn with_git(prompt: &str, at_ms: f64, git_before: Before) -> Self {
        Run {
            started_ms: at_ms,
            prompt: prompt.to_string(),
            waiting: false,
            told: vec![],
            names: vec![],
            images: false,
            turns: Vec::new(),
            sub_turns: Vec::new(),
            cuts: Vec::new(),
            tools: BTreeMap::new(),
            ids: BTreeMap::new(),
            interrupted: false,
            tool_runs: Vec::new(),
            git_before,
            after: Default::default(),
            commits: Default::default(),
            cost: 0.0,
            verify_cmd: None,
            verify_none: None,
            verify_rounds: Vec::new(),
            last_failure: None,
            escalated: false,
            plan_cost: 0.0,
            types_before: None,
            reviewed: false,
            review: None,
            leftovers: Vec::new(),
            lane: None,
            compactions: 0,
        }
    }

    /// `from_plan`: the cheaper lane ran on a plan's key, so what it cost so far stays apart (`plan_cost_usd`). `lane`: its
    /// provider and key variable, logged with its part so far (`lane`: model calls, tokens, cost): the run's own `provider`
    /// is claude's by the end, and a provider's allowance counted here (accounts.rs) takes the lane's part.
    pub fn escalated(&mut self, from_plan: bool, lane: Option<(String, String)>) {
        self.escalated = true;
        // the stronger model's fix rounds are compared among themselves
        self.last_failure = None;
        if from_plan {
            self.plan_cost = self.cost;
        }
        if let Some((provider, key_env)) = lane {
            let sum = |k: usize| self.turns.iter().map(|t| t[k]).sum::<u64>();
            self.lane = Some(json!({"provider": provider, "key_env": key_env, "turns": self.turns.len(), "cost_usd": (self.cost * 1e6).round() / 1e6,
                "tokens": {"input": sum(0), "cache_write": sum(1), "cache_read": sum(2), "output": sum(3)}}));
        }
    }

    pub fn add_cost(&mut self, usd: f64) {
        self.cost += usd;
    }

    /// The same for a call that ended before: the cheaper lane's, where the run has moved on from it.
    pub fn add_late(&mut self, usd: f64) {
        self.cost += usd;
        if let Some(l) = &mut self.lane {
            add_to(l, usd);
        }
    }

    /// The tests gave no result (`why`: "could_not_run" or "timed_out"): the command is kept, no round is counted.
    pub fn no_verify(&mut self, cmd: &str, why: &'static str) {
        self.verify_cmd = Some(cmd.to_string());
        self.verify_none = Some(why);
    }

    pub fn add_verify(&mut self, cmd: &str, ok: bool, secs: f64) {
        self.verify_cmd = Some(cmd.to_string());
        self.verify_rounds.push((ok, secs));
    }

    /// Failed verifications so far (each one earned claude another round).
    pub fn failed_rounds(&self) -> u32 {
        self.verify_rounds.iter().filter(|(ok, _)| !ok).count() as u32
    }

    pub fn is_interrupted(&self) -> bool {
        self.interrupted
    }

    /// Files this run has changed so far, those in the commits it made too.
    pub fn changed_files(&self, cwd: &Path) -> Vec<String> {
        self.since(cwd, changed_since).unwrap_or_default()
    }

    /// What stood before the commits this run made (a commit, or git's empty tree): HEAD is not that any more. None: it
    /// made none that changed a file.
    pub fn base(&self, cwd: &Path) -> Option<String> {
        self.since(cwd, |_, _, commits| commits.base.clone()).flatten()
    }

    /// `f` on the tree at the start, the one now, and the commits in between. None without a tree at the start (not a
    /// repository): nothing to compare, git not asked (a reply's end waited for it).
    fn since<R>(&self, cwd: &Path, f: impl FnOnce(&Start, &Tree, &Commits) -> R) -> Option<R> {
        self.git_before.with(|start| {
            let start = start?;
            let after = self.tree(cwd)?;
            let mut known = self.commits.borrow_mut();
            if known.as_ref().is_none_or(|(head, _)| *head != after.head) {
                *known = Some((after.head.clone(), commits(cwd, start, after.head.as_deref())));
            }
            Some(f(start, &after, &known.as_ref()?.1))
        })
    }

    /// The files its tools wrote, whichever they were (a shell command too), for the report under its answer: each path from
    /// the repository's root, and whether git showed no change in it before the run (its lines against HEAD are the run's then,
    /// unless it committed the file).
    pub fn written(&self, cwd: &Path) -> Vec<(String, bool)> {
        let files = self.changed_files(cwd).into_iter().filter(|p| !crate::ui::is_generated(p))
            .map(|path| crate::turns::File { path, status: 'M', ..Default::default() }).collect();
        let files = crate::turns::by_agent(cwd, files, &self.tool_runs, crate::beside::others);
        self.since(cwd, |start, _, commits| files.into_iter().map(|f| {
            let clean = !start.files.contains_key(&f.path) && !commits.own.contains(&f.path);
            (f.path, clean)
        }).collect()).unwrap_or_default()
    }

    /// The work tree now: the one `changed_files` read if it is under FRESH old and nothing came from the run since.
    pub fn snapshot(&self, cwd: &Path) -> Option<BTreeMap<String, String>> {
        self.tree(cwd).map(|t| t.files)
    }

    fn tree(&self, cwd: &Path) -> Option<Tree> {
        if let Some((_, tree)) = self.after.borrow().as_ref().filter(|(at, _)| at.elapsed() < FRESH) {
            return Some(tree.clone());
        }
        let tree = read_tree(cwd)?;
        *self.after.borrow_mut() = Some((std::time::Instant::now(), tree.clone()));
        Some(tree)
    }

    pub fn interrupted(&mut self) {
        self.interrupted = true;
    }

    /// Nothing of an answer has come: no call has ended, no step begun.
    pub fn unanswered(&self) -> bool {
        self.turns.is_empty() && self.tools.is_empty()
    }

    /// Feed every claude event that belongs to this run.
    pub fn observe(&mut self, e: &Value) {
        // the run is at work again: the tree may change
        *self.after.get_mut() = None;
        crate::turns::note_tool_runs(&mut self.tool_runs, e);
        match e["type"].as_str() {
            Some("stream_event") if e["event"]["type"] == "message_delta" => {
                let u = &e["event"]["usage"];
                let n = |k: &str| u[k].as_u64().unwrap_or(0);
                if e["event"]["tazuna_role"].is_string() {
                    self.sub_turns.push(self.turns.len());
                }
                self.turns.push([n("input_tokens"), n("cache_creation_input_tokens"), n("cache_read_input_tokens"), n("output_tokens")]);
            }
            Some("assistant") => {
                for c in e["message"]["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "tool_use") {
                    let name = c["name"].as_str().unwrap_or_default();
                    let name = crate::session::own_name(name).to_string();
                    self.ids.insert(c["id"].as_str().unwrap_or_default().to_string(), name.clone());
                    self.tools.entry(name).or_default().0 += 1;
                }
            }
            Some("system") if e["subtype"] == "compact_boundary" => {
                self.compactions += 1;
                self.cuts.push(self.turns.len());
            }
            Some("user") => {
                for c in e["message"]["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "tool_result" && c["is_error"] == true) {
                    if let Some(t) = c["tool_use_id"].as_str().and_then(|id| self.ids.get(id)).and_then(|n| self.tools.get_mut(n)) {
                        t.1 += 1;
                    }
                }
            }
            _ => {}
        }
    }

    /// Turns that re-read less than half of what the previous turn had in cache (`session::misses`; models with a minimum
    /// cacheable length cache nothing on short prompts; that is not a miss). An own-loop subagent's turns and a compaction's
    /// summary are conversations of their own: left out of the comparison, as is a turn without usage.
    fn cache_misses(&self) -> Vec<usize> {
        let own = self.turns.iter().enumerate().filter(|(i, t)| t[0] + t[1] + t[2] > 0 && !self.sub_turns.contains(i));
        crate::session::misses(own.map(|(i, t)| (i, t[1] + t[2], t[2])), &self.cuts)
    }

    /// Builds the log line. `result` is claude's last result event, or None if the process died first.
    pub fn finish(self, result: Option<&Value>, at_ms: f64, meta: &Value, cwd: &Path) -> Value {
        let git = self.since(cwd, |start, after, commits| git_changes(cwd, changed_since(start, after, commits), after.clone(), commits)).unwrap_or(Value::Null);
        self.line(result, at_ms, meta, git)
    }

    /// The line of a run tazuna does not see to its end (it is closing, or the row `OpenRun` keeps for a crash), without its
    /// changed files: git status takes 110 ms at 100,000 files.
    pub fn cut(&self, at_ms: f64, meta: &Value) -> Value {
        self.line(None, at_ms, meta, Value::Null)
    }

    fn line(&self, result: Option<&Value>, at_ms: f64, meta: &Value, git: Value) -> Value {
        let verify = match (self.verify_rounds.last(), &self.verify_cmd) {
            _ if self.interrupted => "skipped",
            (Some((true, _)), _) => "verified",
            (Some((false, _)), _) => "verify_failed",
            (None, _) if self.verify_none.is_some() => self.verify_none.unwrap_or_default(),
            (None, _) if result.is_none() => "skipped",
            (None, _) if meta["verify"] == "off" => "off",
            (None, _) => "claimed",
        };
        let stop = match result {
            _ if self.interrupted => "stopped",
            None => "crashed",
            Some(r) => match r["subtype"].as_str() {
                Some("success") if r["is_error"] != true => "completed",
                Some("error_max_turns") => "max_turns",
                Some(s) if s.contains("budget") => "budget",
                _ => "error",
            },
        };
        let sum = |k: usize| self.turns.iter().map(|t| t[k]).sum::<u64>();
        let total_in = sum(0) + sum(1) + sum(2);
        let first_line = self.prompt.lines().next().unwrap_or_default();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let mut line = json!({
            // what labels refer to: `tazuna --verdict good --id <id>`
            "id": next_id(now.as_millis() as u64),
            "ts": now.as_secs(),
            "meta": meta,
            "prompt": first_line.chars().take(200).collect::<String>(),
            "prompt_chars": self.prompt.chars().count(),
            "stop": stop,
            "result_subtype": result.map(|r| r["subtype"].clone()).unwrap_or(Value::Null),
            "terminal_reason": result.map(|r| r["terminal_reason"].clone()).unwrap_or(Value::Null),
            "secs": ((at_ms - self.started_ms) / 100.0).round() / 10.0,
            "turns": self.turns.len(),
            "compactions": self.compactions,
            "cost_usd": (self.cost * 1e6).round() / 1e6,
            "escalated": self.escalated,
            "review": self.review,
            "verify": {
                "status": verify,
                "cmd": self.verify_cmd,
                "rounds": self.verify_rounds.len(),
                // `+ 0.0`: an empty f64 sum is -0.0
                "secs": (self.verify_rounds.iter().map(|r| r.1).sum::<f64>() * 10.0).round() / 10.0 + 0.0,
            },
            "tokens": {"input": sum(0), "cache_write": sum(1), "cache_read": sum(2), "output": sum(3)},
            "cache_hit": if total_in == 0 { 0.0 } else { (sum(2) as f64 / total_in as f64 * 1000.0).round() / 1000.0 },
            "cache_misses": self.cache_misses(),
            "per_turn": self.turns,
            "tools": self.tools.iter().map(|(k, (c, f))| (k.clone(), json!({"calls": c, "failed": f}))).collect::<serde_json::Map<_, _>>(),
            "git": git,
        });
        // the plan's share of `cost_usd`, where a plan's run moved on to a billed model: the usage page and the spend cap
        // leave it out of the paid money
        if self.plan_cost > 0.0 {
            line["plan_cost_usd"] = json!((self.plan_cost * 1e6).round() / 1e6);
        }
        if let Some(l) = &self.lane {
            line["lane"] = l.clone();
        }
        if !self.names.is_empty() {
            line["names"] = json!(self.names);
        }
        line
    }
}

/// One more line, in one write: other processes append to the same file. A line another one left cut off (a full disk, a
/// crash) ends first; the new one went under with it.
pub fn append(file: &Path, line: &str) -> std::io::Result<()> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut f = std::fs::OpenOptions::new().read(true).create(true).append(true).open(file)?;
    let mut last = [b'\n'];
    if f.seek(SeekFrom::End(0))? > 0 {
        f.seek(SeekFrom::End(-1))?;
        f.read_exact(&mut last)?;
    }
    let ends = if last == [b'\n'] { "" } else { "\n" };
    f.write_all(format!("{ends}{line}\n").as_bytes())
}

/// What a run's line says that the lists, the cap and the start ask for; the rest of it (its tokens, its files) is passed
/// over unread. Whatever a line has of another kind counts as not there.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub struct Row {
    #[serde(deserialize_with = "as_text")]
    pub id: Option<String>,
    #[serde(deserialize_with = "as_count")]
    pub ts: Option<u64>,
    #[serde(deserialize_with = "as_text")]
    pub prompt: Option<String>,
    #[serde(deserialize_with = "as_number")]
    pub cost_usd: Option<f64>,
    #[serde(deserialize_with = "as_number")]
    pub plan_cost_usd: Option<f64>,
    /// The chats its message names by their IDs, each with its title then.
    #[serde(deserialize_with = "as_pairs")]
    pub names: Vec<(String, String)>,
    pub meta: Meta,
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub struct Meta {
    #[serde(deserialize_with = "as_text")]
    pub session_id: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub cwd: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub recording: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub continues: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub mode: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub model: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub provider: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub key_env: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub effort: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub permission: Option<String>,
    #[serde(deserialize_with = "as_text")]
    pub profile: Option<String>,
    /// A turn a chat handed to the agent (None: from before 0.42.1, which did not say).
    #[serde(deserialize_with = "as_bool")]
    pub handed: Option<bool>,
    /// On a plan (`"plan": true`).
    #[serde(deserialize_with = "is_true")]
    pub plan: bool,
    /// The own loop's: it says `"claude_version": null`; a line without the word is from before there was one.
    #[serde(rename = "claude_version", deserialize_with = "is_null")]
    pub own: bool,
}

fn as_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match serde::Deserialize::deserialize(d)? {
        Value::String(s) => Some(s),
        _ => None,
    })
}

fn as_bool<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    <Value as serde::Deserialize>::deserialize(d).map(|v| v.as_bool())
}

fn as_pairs<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<(String, String)>, D::Error> {
    <Value as serde::Deserialize>::deserialize(d).map(|v| serde_json::from_value(v).unwrap_or_default())
}

fn as_count<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    <Value as serde::Deserialize>::deserialize(d).map(|v| v.as_u64())
}

fn as_number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    <Value as serde::Deserialize>::deserialize(d).map(|v| v.as_f64())
}

fn is_true<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    <Value as serde::Deserialize>::deserialize(d).map(|v| v == true)
}

fn is_null<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    <Value as serde::Deserialize>::deserialize(d).map(|v| v.is_null())
}

/// The lines of `log`, first to last, one in memory at a time: read whole, a log of 10,000 runs (23 MB) took the window's
/// core from 14 to 269 MB as it started (2026-12-28). A line that is no `T` is passed over.
pub fn rows<T: serde::de::DeserializeOwned>(log: &Path) -> impl Iterator<Item = T> + use<T> {
    use std::io::BufRead;
    let (mut from, mut line) = (std::fs::File::open(log).ok().map(std::io::BufReader::new), vec![]);
    std::iter::from_fn(move || {
        loop {
            line.clear();
            if from.as_mut()?.read_until(b'\n', &mut line).ok()? == 0 {
                return None;
            }
            if let Ok(r) = serde_json::from_slice(&line) {
                return Some(r);
            }
        }
    })
}

/// The same from the last line back, in pieces: what asks for the latest reads no more than it needs.
pub fn rows_back<T: serde::de::DeserializeOwned>(log: &Path) -> impl Iterator<Item = T> + use<T> {
    back(log, 256 << 10)
}

fn back<T: serde::de::DeserializeOwned>(log: &Path, piece: u64) -> impl Iterator<Item = T> + use<T> {
    use std::io::{Read, Seek, SeekFrom};
    let mut from = std::fs::File::open(log).ok();
    let mut at = from.as_ref().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len());
    let mut held: Vec<u8> = vec![]; // read, and not given yet; begins within a line until `at` is 0
    std::iter::from_fn(move || {
        loop {
            let line = match held.iter().rposition(|b| *b == b'\n') {
                Some(i) => held.split_off(i + 1),
                None if at == 0 && held.is_empty() => return None,
                None if at == 0 => std::mem::take(&mut held),
                None => {
                    let size = at.min(piece);
                    at -= size;
                    let mut more = vec![0; size as usize];
                    let f = from.as_mut()?;
                    f.seek(SeekFrom::Start(at)).and_then(|_| f.read_exact(&mut more)).ok()?;
                    more.append(&mut held);
                    held = more;
                    continue;
                }
            };
            held.pop(); // the break before it
            if let Ok(r) = serde_json::from_slice(&line) {
                return Some(r);
            }
        }
    })
}

/// The runs that ended since `since` (seconds), latest first. A run is logged as it ends, but for one a crash left behind
/// (`recover_open`): a hundred older ones in a row end the search, not one.
pub fn rows_since(log: &Path, since: u64) -> impl Iterator<Item = Row> + use<> {
    let mut old = 0;
    let new = move |r: &Row| r.ts.is_some_and(|t| t >= since);
    rows_back::<Row>(log).take_while(move |r| {
        old = if new(r) { 0 } else { old + 1 };
        old < 100
    }).filter(new)
}

/// What `rows` gives, of a log at hand as text.
#[cfg(test)]
pub fn parse<T: serde::de::DeserializeOwned>(log: &str) -> impl Iterator<Item = T> {
    log.lines().filter_map(|l| serde_json::from_str(l).ok())
}

/// Spaces after a line whose cost is still to come: the figure may take more digits (`amend`).
pub const ROOM: &str = "                        ";

/// More was charged for a run than its line counted: the cheaper lane's part too, where it moved on to claude.
pub fn add_to(line: &mut Value, add: f64) {
    line["cost_usd"] = json!(((line["cost_usd"].as_f64().unwrap_or(0.0) + add) * 1e6).round() / 1e6);
    if line["lane"].is_object() {
        add_to(&mut line["lane"], add);
    }
}

/// A run's id: when it ended, in milliseconds, and never one this process has given before. Two runs that ended in the same one
/// shared an id, and a cost that came late (`amend`) went to the wrong one (2026-12-23).
fn next_id(now_ms: u64) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let next = |last: u64| now_ms.max(last + 1);
    let last = LAST.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |l| Some(next(l))).unwrap_or_default();
    format!("{:x}", next(last))
}

/// The same in the log itself: the line of run `id`, one of the last, is written again in its place and at its length, so a
/// run stays one line, whoever reads or appends meanwhile, and no other window takes it for a new turn (`newer`).
pub fn amend(log: &Path, id: &str, add: f64) {
    use std::io::{Read, Seek, SeekFrom, Write};
    let write = || -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().read(true).write(true).open(log)?;
        let from = f.metadata()?.len().saturating_sub(4 << 20);
        f.seek(SeekFrom::Start(from))?;
        let mut tail = vec![];
        f.read_to_end(&mut tail)?;
        let mut at = tail.len();
        for l in tail.rsplit(|b| *b == b'\n') {
            at -= l.len();
            if let Some(mut line) = serde_json::from_slice::<Value>(l).ok().filter(|v| v["id"] == id) {
                add_to(&mut line, add);
                let text = line.to_string();
                if text.len() <= l.len() {
                    f.seek(SeekFrom::Start(from + at as u64))?;
                    f.write_all(format!("{text}{}", " ".repeat(l.len() - text.len())).as_bytes())?;
                }
                break;
            }
            at = at.saturating_sub(1);
        }
        Ok(())
    };
    if add != 0.0 && let Err(e) = write() {
        eprintln!("run log: {e}");
    }
}

/// The run at work now, as its log line would be if tazuna ended here: kept in `open/` beside the run log, locked while this
/// process lives. A conversation is listed by its runs' lines, and those came at each run's end: one left in its first reply
/// (the window closed, a crash) was in no list, its messages gone with it (2026-12-22). `recover_open` logs what a crash left.
#[derive(Default)]
pub struct OpenRun(Option<(PathBuf, std::fs::File)>);

impl OpenRun {
    /// `line`: the front run's, None when nothing runs. `at`: this session's file.
    pub fn set(&mut self, at: &Path, line: Option<Value>) {
        use std::io::{Seek, Write};
        // another conversation in this process, or its next session: a file of its own (its name says whose it is)
        if line.is_some() && self.0.as_ref().is_some_and(|(p, _)| p != at) {
            drop(std::mem::take(self));
        }
        let Some(line) = line else {
            if let Some((_, f)) = &self.0 {
                let _ = f.set_len(0);
            }
            return;
        };
        if self.0.is_none() {
            let made = at.parent().map(std::fs::create_dir_all).transpose()
                .and_then(|_| std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(at));
            let Some(f) = made.ok().filter(|f| f.try_lock().is_ok()) else { return };
            self.0 = Some((at.to_path_buf(), f));
        }
        if let Some((_, f)) = &mut self.0 {
            let _ = f.set_len(0).and_then(|_| f.rewind()).and_then(|_| f.write_all(line.to_string().as_bytes()));
        }
    }
}

impl Drop for OpenRun {
    fn drop(&mut self) {
        if let Some((p, f)) = self.0.take() {
            drop(f); // Windows removes no open file
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Whether another process than `mine` (its recording's name) is at work on conversation `id` now: a file in `open/` with the
/// conversation in its name, something in it, and locked. By the name: Windows lets nobody read a locked file. Its size is
/// asked of the file: the folder's list has the one from when it was opened there, 0.
pub fn at_work(open: &Path, id: &str, mine: &str) -> bool {
    locked(open, id, mine, 1)
}

/// Whether another process than `mine` has conversation `id` open and ran something in it, at work or not.
pub fn held(open: &Path, id: &str, mine: &str) -> bool {
    locked(open, id, mine, 0)
}

fn locked(open: &Path, id: &str, mine: &str, least: u64) -> bool {
    std::fs::read_dir(open).into_iter().flatten().flatten().any(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        // (its folder's name is in it, which may hold an @)
        let its_own = name.strip_prefix(mine).is_some_and(|r| r.starts_with(['@', '.']));
        !its_own && name.strip_suffix(".json").unwrap_or_default().split('@').any(|p| p == id) && std::fs::metadata(e.path()).is_ok_and(|m| m.len() >= least)
            && std::fs::OpenOptions::new().read(true).write(true).open(e.path()).is_ok_and(|f| f.try_lock().is_err())
    })
}

/// The messages of conversation `id` that other processes than this one (`mine`: its recording) logged after byte `from` of
/// the run log, those of a session that goes on from it too; and where its whole lines end.
pub fn newer(log: &Path, from: u64, id: &str, mine: &Path) -> (usize, u64) {
    use std::io::{Read, Seek};
    let len = std::fs::metadata(log).map_or(0, |m| m.len());
    if len <= from {
        return (0, len); // (shorter: another log in its place)
    }
    let mut new = Vec::new();
    let read = std::fs::File::open(log).and_then(|mut f| f.seek(std::io::SeekFrom::Start(from)).and_then(|_| f.read_to_end(&mut new)));
    let whole = new.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    if read.is_err() || whole == 0 {
        return (0, from);
    }
    let (mut ids, mut n) = (vec![id.to_string()], 0);
    for r in String::from_utf8_lossy(&new[..whole]).lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        let m = &r["meta"];
        let known = |k: &str| m[k].as_str().is_some_and(|s| ids.iter().any(|i| i == s));
        if (known("session_id") || known("continues")) && m["recording"].as_str().map(Path::new) != Some(mine) {
            n += 1;
            ids.extend(m["session_id"].as_str().map(String::from));
        }
    }
    (n, from + whole as u64)
}

/// The runs of tazuna processes that are gone without logging them (a crash, a power cut), into the run log. A file another
/// process holds locked is a run at work.
pub fn recover_open(base: &Path) {
    use std::io::Read;
    for p in std::fs::read_dir(base.join("open")).into_iter().flatten().flatten().map(|e| e.path()) {
        let Ok(mut f) = std::fs::OpenOptions::new().read(true).write(true).open(&p) else { continue };
        if f.try_lock().is_err() {
            continue;
        }
        let mut text = String::new();
        let _ = f.read_to_string(&mut text);
        // just made by a process about to lock it
        if text.is_empty() && f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() < 60)) {
            continue;
        }
        if serde_json::from_str::<Value>(&text).is_ok_and(|v| v["meta"]["session_id"].is_string()) {
            let _ = append(&base.join("runs.jsonl"), &text);
        }
        let _ = f.set_len(0); // one that waited for the lock finds nothing
        drop(f);
        let _ = std::fs::remove_file(&p);
    }
}

fn git(cwd: &Path, args: &[&str]) -> Option<String> {
    crate::platform::git().args(args).current_dir(cwd).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The files that differ from HEAD, path -> content hash, and `state`: all that `git diff HEAD` on them depends on (each
/// one's blob in HEAD and in the index, its modes and its content now) in one number, None where they are all new files:
/// that diff leaves those out.
#[derive(Clone)]
struct Tree {
    files: BTreeMap<String, String>,
    state: Option<u64>,
    /// The commit checked out; None before a repository's first.
    head: Option<String>,
}

/// The commits a run made, as far as they matter for what it changed.
#[derive(Default)]
struct Commits {
    /// The files in them.
    own: std::collections::BTreeSet<String>,
    /// What differs between the commit the run started on and the one checked out now, its own work or not: path -> content
    /// hash in each, or "deleted".
    moved: BTreeMap<String, (String, String)>,
    /// `Run::base`.
    base: Option<String>,
}

/// A run that commits its work leaves a clean tree. Compared with the tree at its start alone, it had changed nothing, so no
/// review, no type check and no tests came after it: 48 of 49 coding tasks of the Harness Leaderboard, which all ask for a
/// commit, ended unchecked (2026-12-25). Its own commits are those made since it began that were not on another branch
/// before: a pull or a checkout brings other people's, a rebase gives old ones a new date (`--cherry-pick` knows them).
// ponytail: a commit the user makes meanwhile in another window counts as the run's, as their edits do
fn commits(cwd: &Path, start: &Start, head: Option<&str>) -> Commits {
    find_commits(cwd, start, head).unwrap_or_default()
}

fn find_commits(cwd: &Path, start: &Start, head: Option<&str>) -> Option<Commits> {
    let head = head.filter(|h| Some(*h) != start.head.as_deref())?;
    // paths come from the root, whatever `diff.relative` says
    let root = &crate::ui::repo_root(&cwd.to_string_lossy()).map_or(cwd.to_path_buf(), PathBuf::from);
    let from = match &start.head {
        Some(h) => h.clone(),
        None => git(root, &["hash-object", "-t", "tree", "--stdin"])?.trim().to_string(), // nothing on stdin: the empty tree
    };
    let mut moved = BTreeMap::new();
    let raw = git(root, &["diff-tree", "-r", "-z", "--no-renames", &from, head])?;
    let mut parts = raw.split('\0');
    // ":100644 100644 <hash> <hash> M", then the path; a side without the file has a hash of zeros
    while let (Some(l), Some(path)) = (parts.next(), parts.next()) {
        let side = |n: usize| l.split(' ').nth(n).filter(|h| h.bytes().any(|b| b != b'0')).unwrap_or("deleted").to_string();
        moved.insert(path.to_string(), (side(2), side(3)));
    }
    let since = format!("--max-age={}", start.began.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs());
    let range = start.head.as_ref().map_or(head.to_string(), |s| format!("{s}..{head}"));
    // each with its parents, the newest first
    let log = git(root, &["log", "--no-show-signature", "--format=%H %P", &since, &range, "--"])?;
    let mut made: Vec<Vec<&str>> = log.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|c| !c.is_empty()).collect();
    // they do not stand on the start: a rebase or another branch, so some may be commits from before in a new place
    if let (Some(s), Some([_, parent, ..])) = (&start.head, made.last().map(|c| &c[..])) && parent != s {
        let (both, not) = (format!("{s}...{head}"), format!("^{parent}"));
        let new = git(root, &["log", "--no-show-signature", "--format=%H", "--cherry-pick", "--right-only", &both, &not, "--"])?;
        made.retain(|c| new.lines().any(|n| n == c[0]));
    }
    let mut own = std::collections::BTreeSet::new();
    for some in made.chunks(200) {
        // of a merge, the files that are as in none of its parents: conflicts it resolved
        let names = git(root, &[&["show", "--no-show-signature", "--format=", "--name-only", "--no-renames", "--cc", "-z"][..], &some.iter().map(|c| c[0]).collect::<Vec<_>>(), &["--"]].concat())?;
        own.extend(names.split('\0').map(|p| p.trim_start_matches('\n')).filter(|p| !p.is_empty()).map(String::from));
    }
    // before the oldest of them; after a pull that is not where the run began. An amended commit was there at the start
    let base = made.last().filter(|_| !own.is_empty()).map(|c| match c.get(1) {
        Some(p) if *p != from && git(root, &["merge-base", "--is-ancestor", p, &from]).is_none() => p.to_string(),
        _ => from.clone(),
    });
    Some(Commits { own, moved, base })
}

/// The files that are not as they were when the run started, by its doing: against the last commit as far as the tree goes,
/// and in the commits it made. One it only committed (the user's changes from before) is as it was.
fn changed_since(start: &Start, after: &Tree, commits: &Commits) -> Vec<String> {
    let all: std::collections::BTreeSet<&String> = start.files.keys().chain(after.files.keys()).chain(&commits.own).collect();
    all.into_iter().filter(|p| {
        let moved = commits.moved.get(*p);
        match (start.files.get(*p), after.files.get(*p)) {
            (Some(was), Some(now)) => was != now,
            // as in the commit checked out now; the same one as at the start: the run took the change back
            (Some(was), None) => moved.is_none_or(|(_, now)| now != was),
            (None, Some(now)) => moved.is_none_or(|(was, _)| was != now),
            (None, None) => moved.is_some(),
        }
    }).cloned().collect()
}

/// What git last said about a repository (by its root), kept while it is still true: a turn asked it five times, each
/// two processes on Windows, over half of a session's CPU there, mostly for the same answer (2026-12-23).
#[derive(Default)]
struct Kept {
    /// Path -> its content hash, and the file's stamp when it was taken.
    hashes: BTreeMap<String, (Stamp, String)>,
    /// `git diff --shortstat HEAD` at a `Tree::state`.
    stat: Option<(u64, String)>,
}

static KEPT: std::sync::Mutex<BTreeMap<PathBuf, Kept>> = std::sync::Mutex::new(BTreeMap::new());

fn kept<R>(root: &Path, f: impl FnOnce(&mut Kept) -> R) -> R {
    f(KEPT.lock().unwrap_or_else(|e| e.into_inner()).entry(root.to_path_buf()).or_default())
}

/// A file as git's index knows one it need not read again: its size and times (and which file it is, on Unix).
type Stamp = (u64, std::time::SystemTime, [i64; 3]);

/// None: written too shortly before `now` to tell a write that is still to come by its time (FAT keeps 2 s steps), or
/// after it (a wrong clock's).
fn stamp(m: &std::fs::Metadata, now: std::time::SystemTime) -> Option<Stamp> {
    let at = m.modified().ok()?;
    #[cfg(unix)]
    let more = { use std::os::unix::fs::MetadataExt; [m.ctime(), m.ctime_nsec(), m.ino() as i64] };
    #[cfg(windows)]
    let more = [std::os::windows::fs::MetadataExt::creation_time(m) as i64, 0, 0];
    now.duration_since(at).is_ok_and(|d| d.as_secs() >= 3).then_some((m.len(), at, more))
}

/// `Tree::files` alone.
pub(crate) fn git_snapshot(cwd: &Path) -> Option<BTreeMap<String, String>> {
    read_tree(cwd).map(|t| t.files)
}

/// The work tree now (read-only: `git status`, and `git hash-object` for the files whose content is not known).
fn read_tree(cwd: &Path) -> Option<Tree> {
    let now = std::time::SystemTime::now();
    let status = git(cwd, &["status", "--porcelain=v2", "--branch", "--no-ahead-behind", "-z", "--untracked-files=all"])?;
    let head = status.split('\0').find_map(|l| l.strip_prefix("# branch.oid ")).filter(|h| !h.starts_with('(')).map(String::from);
    // it names them from the repository's root, wherever it runs: from a folder in it none was found, all of them read as
    // deleted, and an edit of a file that had changed before the conversation was missed (review 39)
    let root = &crate::ui::repo_root(&cwd.to_string_lossy()).map_or(cwd.to_path_buf(), std::path::PathBuf::from);
    let paths = status_paths(&status);
    // a file's stamp is taken before its content is read: a write in between has another one
    let existing: Vec<(&str, Option<Stamp>)> = paths.iter().filter_map(|p| Some((*p, stamp(&std::fs::metadata(root.join(p)).ok().filter(|m| m.is_file())?, now)))).collect();
    let mut files: BTreeMap<String, String> = paths.iter().map(|p| (p.to_string(), "deleted".to_string())).collect();
    let asked: Vec<&str> = kept(root, |k| existing.iter().filter(|(p, s)| match k.hashes.get(*p) {
        Some((was, hash)) if Some(was) == s.as_ref() => {
            files.insert(p.to_string(), hash.clone());
            false
        }
        _ => true,
    }).map(|(p, _)| *p).collect());
    for some in asked.chunks(500) {
        let hashes = git(root, &[&["hash-object", "--"][..], some].concat())?;
        files.extend(some.iter().zip(hashes.lines()).map(|(p, h)| (p.to_string(), h.to_string())));
    }
    kept(root, |k| k.hashes = existing.into_iter().filter_map(|(p, s)| Some((p.to_string(), (s?, files[p].clone())))).collect());
    let state = status.split('\0').any(|l| l.starts_with(['1', '2', 'u'])).then(|| {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        (&status, &files).hash(&mut h);
        h.finish()
    });
    Some(Tree { files, state, head })
}

/// The paths in `git status --porcelain=v2 -z`: "1 XY sub mH mI mW hH hI path", "2 … score path" with a rename's old name
/// after it, "u XY sub m1 m2 m3 mW h1 h2 h3 path" for a conflict, "? path". With -z the names are whole: "über.txt" came as
/// "\303\274ber.txt", in quotes.
fn status_paths(status: &str) -> Vec<&str> {
    let (mut paths, mut parts) = (vec![], status.split('\0'));
    while let Some(l) = parts.next() {
        let fields = match l.as_bytes().first() {
            Some(b'1') => 9,
            Some(b'2') => 10,
            Some(b'u') => 11,
            Some(b'?') => 2,
            _ => continue,
        };
        paths.extend(l.splitn(fields, ' ').nth(fields - 1));
        if fields == 10 {
            parts.next();
        }
    }
    paths
}

/// `tree` as far as it is from before `began`: a file written after it has that time in place of its hash, so it counts as
/// changed since, and nobody says how it was before (a time still to come is a wrong clock's, and says nothing). A deleted
/// file's folder has the time it went.
fn not_since(mut tree: BTreeMap<String, String>, cwd: &Path, began: std::time::SystemTime) -> BTreeMap<String, String> {
    if !tree.is_empty() {
        let (root, now) = (crate::ui::repo_root(&cwd.to_string_lossy()).map_or(cwd.to_path_buf(), std::path::PathBuf::from), std::time::SystemTime::now());
        for (p, h) in tree.iter_mut() {
            let p = root.join(p);
            let at = std::fs::symlink_metadata(&p).or_else(|_| std::fs::symlink_metadata(p.parent().unwrap_or(&root))).and_then(|m| m.modified());
            if let Some(at) = at.ok().filter(|at| *at > began && *at <= now) {
                *h = format!("{at:?}");
            }
        }
    }
    tree
}

pub(crate) fn changed<'a>(before: &'a BTreeMap<String, String>, after: &'a BTreeMap<String, String>) -> Vec<&'a String> {
    let mut v: Vec<&String> = after.iter().filter(|(p, h)| before.get(*p) != Some(h)).map(|(p, _)| p).collect();
    // files the run reverted to HEAD drop out of `git status`
    v.extend(before.keys().filter(|p| !after.contains_key(*p)));
    v
}

/// Files this run changed (`changed_since`), plus the working tree's total diff against HEAD.
fn git_changes(cwd: &Path, changed: Vec<String>, Tree { files: after, state, .. }: Tree, commits: &Commits) -> Value {
    // only the files that differ from HEAD can be in the diff, and `after` names them all (none but new ones: no diff): the whole tree's
    // stat took 70 ms of the screen at every turn's end at 100,000 files (2026-12-16). ponytail: a staged rename is counted
    // as its new file, without the old one's lines
    let root = &crate::ui::repo_root(&cwd.to_string_lossy()).map_or(cwd.to_path_buf(), PathBuf::from);
    let stat = match (state, state.and_then(|now| kept(root, |k| k.stat.as_ref().filter(|(at, _)| *at == now).map(|(_, stat)| stat.clone())))) {
        (None, _) => String::new(),
        (_, Some(known)) => known,
        (Some(state), None) => {
            let only: Vec<String> = after.keys().filter(|_| after.len() <= 500).map(|p| format!(":(top,literal){p}")).collect();
            let stat = git(cwd, &[&["diff", "--shortstat", "HEAD", "--"][..], &only.iter().map(String::as_str).collect::<Vec<_>>()].concat());
            // (a failure is not kept: a repository without a commit gets its first)
            if let Some(stat) = &stat {
                kept(root, |k| k.stat = Some((state, stat.clone())));
            }
            stat.unwrap_or_default()
        }
    };
    let num = |word: &str| stat.split(',').find(|p| p.contains(word)).and_then(|p| p.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0);
    let mut v = json!({
        "files_changed": changed.len(),
        "files": changed.iter().take(20).collect::<Vec<_>>(),
        // content hash of each changed file after the run: lets `--label-git` find it in later commits
        "after": changed.iter().take(200).map(|p| (p.clone(), json!(after.get(p).or(commits.moved.get(p).map(|(_, now)| now)).map_or("deleted", |h| h.as_str())))).collect::<serde_json::Map<_, _>>(),
        "worktree_vs_head": {"insertions": num("insertion"), "deletions": num("deletion")},
    });
    if let Some(base) = &commits.base {
        v["committed_on"] = json!(base); // the work tree's diff is against its own commits then
    }
    v
}

/// `tazuna --log [N]`: the last N runs as a table.
pub fn print_recent(base: &Path, n: usize) -> anyhow::Result<()> {
    let rows = crate::labels::runs(base);
    let labels = crate::labels::load(base);
    println!("{:<6} {:<18} {:<16} {:<10} {:<13} {:<10} {:>6} {:>5} {:>8} {:>6} {:>6} {:>5}  prompt", "ago", "repo", "model", "stop", "verify", "verdict", "secs", "turns", "cost", "cache", "misses", "files");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    for r in rows.iter().rev().take(n).rev() {
        let ago = now.saturating_sub(r["ts"].as_u64().unwrap_or(now));
        let ago = if ago < 3600 { format!("{}m", ago / 60) } else if ago < 86400 { format!("{}h", ago / 3600) } else { format!("{}d", ago / 86400) };
        let repo = r["meta"]["cwd"].as_str().unwrap_or_default().rsplit('/').next().unwrap_or_default().chars().take(18).collect::<String>();
        let model = r["meta"]["model"].as_str().unwrap_or_default().trim_start_matches("claude-").chars().take(16).collect::<String>();
        println!(
            "{:<6} {:<18} {:<16} {:<10} {:<13} {:<10} {:>6.0} {:>5} {:>8} {:>5.0}% {:>6} {:>5}  {}",
            ago,
            repo,
            model,
            r["stop"].as_str().unwrap_or("?"),
            r["verify"]["status"].as_str().unwrap_or("-"),
            r["id"].as_str().and_then(|id| labels.get(id)).and_then(|l| l["verdict"].as_str()).unwrap_or("-"),
            r["secs"].as_f64().unwrap_or(0.0),
            r["turns"],
            format!("${:.3}", r["cost_usd"].as_f64().unwrap_or(0.0)),
            r["cache_hit"].as_f64().unwrap_or(0.0) * 100.0,
            r["cache_misses"].as_array().map_or(0, |a| a.len()),
            r["git"]["files_changed"].as_u64().map_or("-".into(), |f| f.to_string()),
            r["prompt"].as_str().unwrap_or_default().chars().take(50).collect::<String>(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cost that comes after its line: the line changes in its place and at its length, the others not at all, and no
    /// other window takes it for a new turn.
    #[test]
    fn the_log_is_read_a_line_at_a_time_from_either_end() {
        let log = std::env::temp_dir().join(format!("tazuna-rows-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&log);
        assert_eq!((rows::<Row>(&log).count(), rows_back::<Row>(&log).count()), (0, 0), "no log yet");
        // a line of another shape is passed over; a field of another kind is not there; ä in two pieces of the way back
        let text = |i: u64| format!("{{\"id\":\"{i}\",\"ts\":{i},\"prompt\":\"ä{}\",\"meta\":{{\"cwd\":7,\"claude_version\":null}}}}", "ö".repeat(i as usize % 40));
        let mut all: Vec<String> = (0..300).map(text).collect();
        all.insert(7, "{\"cut\": ".into());
        all.insert(20, String::new());
        all.push("{\"id\": 5, \"ts\": \"x\", \"meta\": {\"plan\": true}}".into());
        for end in ["", "\n"] {
            std::fs::write(&log, all.join("\n") + end).unwrap();
            let there: Vec<Option<String>> = rows::<Row>(&log).map(|r| r.id).collect();
            assert_eq!((there.len(), &there[299], &there[300]), (301, &Some("299".to_string()), &None));
            for piece in [1, 7, 64, 1 << 20] {
                let mut back: Vec<Option<String>> = back::<Row>(&log, piece).map(|r| r.id).collect();
                back.reverse();
                assert_eq!(back, there, "in pieces of {piece}");
            }
        }
        let (first, last) = (rows::<Row>(&log).next().unwrap(), rows_back::<Row>(&log).next().unwrap());
        assert_eq!((first.prompt.as_deref(), first.meta.cwd, first.meta.own, first.meta.plan), (Some("ä"), None, true, false));
        assert_eq!((last.ts, last.meta.own, last.meta.plan), (None, false, true));
        // since: those a crash left behind are logged late, and what ran before them is still found
        let ids = |since| rows_since(&log, since).map(|r| r.ts.unwrap()).collect::<Vec<_>>();
        assert_eq!(ids(297), [299, 298, 297]);
        std::fs::write(&log, [text(500), text(3), text(501), text(4)].join("\n")).unwrap();
        assert_eq!(ids(400), [501, 500]);
        std::fs::remove_file(&log).unwrap();
    }

    /// The run after a line that was cut off (the disk was full, the power went) is a line of its own.
    #[test]
    fn a_cut_line_takes_no_other_with_it() {
        let log = std::env::temp_dir().join(format!("tazuna-cut-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&log);
        append(&log, "{\"id\":\"a\"}").unwrap();
        append(&log, "{\"id\":\"b\"}").unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "{\"id\":\"a\"}\n{\"id\":\"b\"}\n");
        std::fs::OpenOptions::new().write(true).open(&log).unwrap().set_len(17).unwrap();
        append(&log, "{\"id\":\"c\"}").unwrap();
        assert_eq!(rows::<Row>(&log).map(|r| r.id.unwrap()).collect::<Vec<_>>(), ["a", "c"]);
        std::fs::remove_file(&log).unwrap();
    }

    #[test]
    fn two_runs_that_end_in_the_same_millisecond_have_their_own_ids() {
        let ids: std::collections::HashSet<String> = (0..100).map(|_| next_id(1_798_000_000_000)).collect();
        assert_eq!(ids.len(), 100);
    }

    #[test]
    fn a_late_cost_changes_its_own_line_alone() {
        let dir = std::env::temp_dir().join(format!("tazuna-amend-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("runs.jsonl");
        let line = |id: &str, prompt: &str| json!({"id": id, "prompt": prompt, "cost_usd": 0.5, "meta": {"session_id": "s", "recording": "other"}}).to_string();
        std::fs::write(&log, format!("{}\n{}{ROOM}\n{}\n", line("a", "one"), line("b", "zwei – ünï"), line("c", "three"))).unwrap();
        let (before, len) = (std::fs::read_to_string(&log).unwrap(), std::fs::metadata(&log).unwrap().len());
        amend(&log, "b", 0.123456789);
        let after = std::fs::read_to_string(&log).unwrap();
        let rows: Vec<Value> = after.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!((rows.len(), after.len() as u64, rows[1]["cost_usd"].as_f64(), rows[1]["prompt"].as_str()), (3, len, Some(0.623457), Some("zwei – ünï")));
        assert_eq!((after.lines().next(), after.lines().last()), (before.lines().next(), before.lines().last()));
        assert_eq!(newer(&log, len, "s", Path::new("mine")), (0, len));
        // a run that moved on to claude: the cheaper lane's part of it too
        let mut run = Run::chat("t", 0.0);
        run.add_cost(0.1);
        run.escalated(false, Some(("SubRouter".into(), "K".into())));
        run.add_cost(1.0);
        run.add_late(0.2);
        let mut l = run.cut(0.0, &json!({}));
        assert_eq!((l["cost_usd"].as_f64(), l["lane"]["cost_usd"].as_f64()), (Some(1.3), Some(0.3)));
        add_to(&mut l, 0.1);
        assert_eq!((l["cost_usd"].as_f64(), l["lane"]["cost_usd"].as_f64()), (Some(1.4), Some(0.4)));
        // a line without room for more digits, a run that is not there, a log that is gone: nothing is written
        for id in ["a", "x"] {
            amend(&log, id, 0.123456789);
        }
        assert_eq!(std::fs::read_to_string(&log).unwrap(), after);
        std::fs::remove_dir_all(&dir).unwrap();
        amend(&log, "a", 1.0);
        assert!(!log.exists());
    }

    #[test]
    fn baseline_keeps_the_joined_output_for_later_checks() {
        let mut baseline = Baseline::Pending(std::thread::spawn(|| Some("known error".to_string())));
        assert_eq!(baseline.get().as_deref(), Some("known error"));
        assert_eq!(baseline.get().as_deref(), Some("known error"));
    }

    /// The end of a turn reads the work tree once: a second ask right after gets the same tree; after the run's next event,
    /// or once FRESH has passed, git is asked again.
    #[test]
    fn a_turns_end_reads_the_work_tree_once() {
        let repo = std::env::temp_dir().join(format!("tazuna-snapshot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        let git = |a: &[&str]| assert!(std::process::Command::new("git").args(a).current_dir(&repo).output().unwrap().status.success());
        git(&["init", "-q"]);
        let mut run = Run::new("task", 0.0, &repo);
        // the start's tree is read on a thread; an agent's first edit comes after it (it needs the message and a reply)
        assert!(run.git_before.with(|t| t.is_some_and(|t| t.files.is_empty())), "a clean tree at the start");
        std::fs::write(repo.join("a.txt"), "a").unwrap();
        assert_eq!(run.changed_files(&repo), ["a.txt"]);
        std::fs::write(repo.join("b.txt"), "b").unwrap();
        assert_eq!(run.changed_files(&repo), ["a.txt"], "the same turn end: the tree read a moment ago");
        run.observe(&json!({"type": "assistant", "message": {"content": []}}));
        assert_eq!(run.changed_files(&repo), ["a.txt", "b.txt"], "the run went on: read again");
        std::fs::write(repo.join("c.txt"), "c").unwrap();
        std::thread::sleep(FRESH);
        assert_eq!(run.changed_files(&repo).len(), 3, "too old: read again");
        let _ = std::fs::remove_dir_all(&repo);
    }

    /// An agent quicker than git: its first command has written, changed and deleted files before the start's tree is read.
    #[test]
    fn what_was_written_while_the_start_was_read_is_the_runs() {
        let repo = std::env::temp_dir().join(format!("tazuna-since-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        for d in ["sub", "old"] {
            std::fs::create_dir_all(repo.join(d)).unwrap();
        }
        let git = |a: &[&str]| assert!(std::process::Command::new("git").args(a).current_dir(&repo).output().unwrap().status.success());
        let write = |p: &str, t: &str| std::fs::write(repo.join(p), t).unwrap();
        for f in ["kept.txt", "mine.txt", "both.txt", "sub/gone.txt", "old/gone.txt"] {
            write(f, "1\n");
        }
        git(&["init", "-q"]);
        git(&["add", "-A"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base"]);
        // the user's own, before the message
        write("mine.txt", "2\n");
        write("both.txt", "2\n");
        write("tomorrow.txt", "a wrong clock\n");
        std::fs::File::options().write(true).open(repo.join("tomorrow.txt")).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(86_400)).unwrap();
        std::fs::remove_file(repo.join("old/gone.txt")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let began = std::time::SystemTime::now();
        std::thread::sleep(std::time::Duration::from_millis(20));
        // the run's
        write("kept.txt", "3\n");
        write("both.txt", "3\n");
        write("sub/new.txt", "3\n");
        std::fs::remove_file(repo.join("sub/gone.txt")).unwrap();
        for at in [repo.clone(), repo.join("sub")] {
            let mut run = Run::new("task", 0.0, &at);
            run.git_before = Before::known(Start::now(&at, began));
            assert_eq!(run.changed_files(&at), ["both.txt", "kept.txt", "sub/gone.txt", "sub/new.txt"]);
            // whether both.txt had changes of the user's before it is not known: no count of git's for it
            assert!(run.written(&at).iter().all(|(_, clean)| !clean));
        }
        // the user's changes taken back right away are the run's doing too
        let mut run = Run::new("task", 0.0, &repo);
        run.git_before = Before::known(Start::now(&repo, began));
        git(&["checkout", "both.txt"]);
        assert!(run.changed_files(&repo).contains(&"both.txt".to_string()));
        let _ = std::fs::remove_dir_all(&repo);
    }

    /// A run that commits leaves a clean tree: what it committed is its change all the same, and what others did is not.
    #[test]
    fn what_a_run_committed_is_its_change() {
        let top = std::env::temp_dir().join(format!("tazuna-commits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        // a repository with one commit from long ago; `git` at `at`, `later` with that date on its commits
        let git_at = |at: &Path, date: Option<&str>, a: &[&str]| {
            let mut c = std::process::Command::new("git");
            c.args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"]).args(a).current_dir(at);
            if let Some(d) = date {
                c.env("GIT_COMMITTER_DATE", d).env("GIT_AUTHOR_DATE", d);
            }
            let o = c.output().unwrap();
            assert!(o.status.success(), "{a:?}: {}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8(o.stdout).unwrap().trim().to_string()
        };
        const OLD: Option<&str> = Some("2020-01-01T00:00:00Z");
        let repo = |name: &str| {
            let at = top.join(name);
            std::fs::create_dir_all(at.join("sub")).unwrap();
            for f in ["a.txt", "gone.txt", "mine.txt", "sub/c.txt"] {
                std::fs::write(at.join(f), "1\n").unwrap();
            }
            git_at(&at, None, &["init", "-q", "-b", "main"]);
            git_at(&at, None, &["add", "-A"]);
            git_at(&at, OLD, &["commit", "-qm", "base"]);
            let base = git_at(&at, None, &["rev-parse", "HEAD"]);
            (at.canonicalize().unwrap(), base)
        };
        let start = |at: &Path| {
            let run = Run::new("task", 0.0, at);
            run.git_before.with(|t| assert!(t.is_some()));
            run
        };
        let commit = |at: &Path, name: &str| {
            git_at(at, None, &["add", "-A"]);
            git_at(at, None, &["commit", "-qm", name]);
        };

        // on a branch of its own, in two commits, asked from the root and from a folder; then more on top, not committed
        let (at, base) = repo("own");
        for from in [at.clone(), at.join("sub")] {
            git_at(&at, None, &["checkout", "-q", "--detach", &base]);
            let mut run = start(&from);
            assert_eq!((run.changed_files(&from).len(), run.base(&from)), (0, None));
            git_at(&at, None, &["checkout", "-q", "-B", "work"]);
            std::fs::write(at.join("a.txt"), "2\n").unwrap();
            commit(&at, "one");
            std::fs::write(at.join("sub/ü.txt"), "new\n").unwrap();
            std::fs::remove_file(at.join("gone.txt")).unwrap();
            commit(&at, "two");
            run.observe(&json!({"type": "assistant", "message": {"content": []}}));
            assert_eq!(run.changed_files(&from), ["a.txt", "gone.txt", "sub/ü.txt"]);
            assert_eq!(run.base(&from).as_deref(), Some(base.as_str()));
            std::fs::write(at.join("sub/c.txt"), "2\n").unwrap();
            std::fs::write(at.join("a.txt"), "1\n").unwrap();
            run.observe(&json!({"type": "assistant", "message": {"content": []}}));
            assert_eq!(run.changed_files(&from), ["gone.txt", "sub/c.txt", "sub/ü.txt"], "a.txt is back as it was at the start");
            let line = run.finish(None, 1.0, &json!({}), &from);
            assert_eq!((line["git"]["files_changed"].as_u64(), line["git"]["committed_on"].as_str()), (Some(3), Some(base.as_str())));
            let blob = git_at(&at, None, &["rev-parse", "HEAD:sub/ü.txt"]);
            assert_eq!((line["git"]["after"]["sub/ü.txt"].as_str(), line["git"]["after"]["gone.txt"].as_str()), (Some(blob.as_str()), Some("deleted")));
            git_at(&at, None, &["checkout", "-qf", "--detach", &base]);
        }

        // "commit this": the user's changes from before are as they were
        let (at, base) = repo("theirs");
        std::fs::write(at.join("mine.txt"), "2\n").unwrap();
        std::fs::write(at.join("new.txt"), "2\n").unwrap();
        std::fs::remove_file(at.join("gone.txt")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let run = start(&at);
        commit(&at, "as asked");
        assert!(run.changed_files(&at).is_empty(), "{:?}", run.changed_files(&at));
        // one it changed further is its own
        git_at(&at, None, &["reset", "-q", "--soft", &base]);
        let run = start(&at);
        std::fs::write(at.join("mine.txt"), "3\n").unwrap();
        commit(&at, "with a fix");
        assert_eq!(run.changed_files(&at), ["mine.txt"]);

        // other people's commits, pulled: not the run's; what it commits on top is, against them
        let (at, base) = repo("pulled");
        git_at(&at, None, &["checkout", "-q", "-b", "upstream"]);
        std::fs::write(at.join("a.txt"), "theirs\n").unwrap();
        git_at(&at, OLD, &["commit", "-qam", "theirs"]);
        let theirs = git_at(&at, None, &["rev-parse", "HEAD"]);
        git_at(&at, None, &["checkout", "-q", "main"]);
        let mut run = start(&at);
        git_at(&at, None, &["merge", "-q", "--ff-only", "upstream"]);
        assert_eq!((run.changed_files(&at).len(), run.base(&at)), (0, None));
        std::fs::write(at.join("sub/c.txt"), "2\n").unwrap();
        commit(&at, "mine");
        run.observe(&json!({"type": "assistant", "message": {"content": []}}));
        assert_eq!((run.changed_files(&at), run.base(&at)), (vec!["sub/c.txt".to_string()], Some(theirs.clone())));

        // a rebase of commits that were there gives them a new date and nothing else
        git_at(&at, None, &["checkout", "-q", "-b", "older", &base]);
        std::fs::write(at.join("mine.txt"), "older\n").unwrap();
        git_at(&at, OLD, &["commit", "-qam", "older"]);
        let run = start(&at);
        git_at(&at, None, &["rebase", "-q", "upstream"]);
        assert_eq!((run.changed_files(&at).len(), run.base(&at)), (0, None));
        // with a conflict it resolved in a merge, that file is its own
        git_at(&at, None, &["checkout", "-q", "-b", "side", &base]);
        std::fs::write(at.join("a.txt"), "side\n").unwrap();
        git_at(&at, OLD, &["commit", "-qam", "side"]);
        let run = start(&at);
        let merge = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "merge", "-q", "upstream"]).current_dir(&at).output().unwrap();
        assert!(!merge.status.success(), "a conflict");
        std::fs::write(at.join("a.txt"), "both\n").unwrap();
        commit(&at, "merged");
        assert_eq!(run.changed_files(&at), ["a.txt"]);

        // an amended commit: what is new in it, against it as it was; a commit taken back again: nothing
        let (at, _) = repo("amended");
        std::fs::write(at.join("a.txt"), "2\n").unwrap();
        git_at(&at, OLD, &["commit", "-qam", "theirs"]);
        let was = git_at(&at, None, &["rev-parse", "HEAD"]);
        let mut run = start(&at);
        std::fs::write(at.join("sub/c.txt"), "2\n").unwrap();
        git_at(&at, None, &["commit", "-qa", "--amend", "--no-edit"]);
        assert_eq!((run.changed_files(&at), run.base(&at)), (vec!["sub/c.txt".to_string()], Some(was)));
        git_at(&at, None, &["revert", "--no-edit", "HEAD"]);
        git_at(&at, None, &["checkout", "HEAD~1", "--", "a.txt"]);
        std::fs::write(at.join("sub/c.txt"), "1\n").unwrap();
        commit(&at, "all back");
        run.observe(&json!({"type": "assistant", "message": {"content": []}}));
        assert!(run.changed_files(&at).is_empty(), "{:?}", run.changed_files(&at));

        // a repository's first commit: against git's empty tree
        let at = top.join("first");
        std::fs::create_dir_all(&at).unwrap();
        git_at(&at, None, &["init", "-q"]);
        std::fs::write(at.join("notes.txt"), "the user's\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let run = start(&at);
        std::fs::write(at.join("main.go"), "package main\n").unwrap();
        commit(&at, "first");
        assert_eq!(run.changed_files(&at), ["main.go"]);
        assert_eq!(git_at(&at, None, &["diff", "--name-only", &run.base(&at).unwrap()]), "main.go\nnotes.txt");
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn the_logs_line_counts_match_the_whole_trees() {
        let repo = std::env::temp_dir().join(format!("tazuna-shortstat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join("sub")).unwrap();
        let git = |a: &[&str]| String::from_utf8(std::process::Command::new("git").args(a).current_dir(&repo).output().unwrap().stdout).unwrap();
        for f in ["a.txt", "b.txt", "gone.txt", "sub/c.txt", "same.txt"] {
            std::fs::write(repo.join(f), "1\n2\n3\n").unwrap();
        }
        git(&["init", "-q"]);
        git(&["add", "-A"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base"]);
        let before = git_snapshot(&repo).unwrap();
        let git_changes = |repo: &Path, before: Option<&BTreeMap<String, String>>, after: Option<Tree>| super::git_changes(repo, changed(before.unwrap(), &after.as_ref().unwrap().files).into_iter().cloned().collect(), after.unwrap(), &Commits::default());
        let worktree = |r: &Value| (r["worktree_vs_head"]["insertions"].as_u64().unwrap(), r["worktree_vs_head"]["deletions"].as_u64().unwrap());
        assert_eq!(worktree(&git_changes(&repo, Some(&before), read_tree(&repo))), (0, 0), "a clean tree");
        std::fs::write(repo.join("a.txt"), "1\ntwo\n3\n4\n").unwrap();
        std::fs::write(repo.join("sub/c.txt"), "x\n").unwrap();
        std::fs::write(repo.join("b.txt"), "1\n2\n3\nstaged\n").unwrap();
        git(&["add", "b.txt"]);
        std::fs::remove_file(repo.join("gone.txt")).unwrap();
        std::fs::write(repo.join("new.txt"), "untracked\n").unwrap();
        let whole = git(&["diff", "--shortstat", "HEAD"]);
        let num = |w: &str| whole.split(',').find(|p| p.contains(w)).and_then(|p| p.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0);
        let line = git_changes(&repo, Some(&before), read_tree(&repo));
        assert_eq!(worktree(&line), (num("insertion"), num("deletion")), "{whole}");
        assert_eq!(worktree(&line), (4, 7));
        let _ = std::fs::remove_dir_all(&repo);
    }

    /// What git said is kept while it is true, and no longer: for each kind of change, from the root and from a folder in it.
    #[test]
    fn git_is_asked_again_only_for_what_changed() {
        let repo = std::env::temp_dir().join(format!("tazuna-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join("sub")).unwrap();
        let repo = repo.canonicalize().unwrap();
        let run = |a: &[&str]| std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=false"]).args(a).current_dir(&repo).output().unwrap();
        let git = |a: &[&str]| {
            let o = run(a);
            assert!(o.status.success(), "{a:?}: {}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8(o.stdout).unwrap()
        };
        // written `secs` ago, as far as its time says
        let write = |p: &str, t: &str, secs: u64| {
            std::fs::write(repo.join(p), t).unwrap();
            std::fs::File::options().write(true).open(repo.join(p)).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(secs)).unwrap();
        };
        let counts = |t: Option<Tree>| {
            let v = git_changes(&repo, vec![], t.unwrap(), &Commits::default());
            (v["worktree_vs_head"]["insertions"].as_u64().unwrap(), v["worktree_vs_head"]["deletions"].as_u64().unwrap())
        };
        let root = PathBuf::from(crate::ui::repo_root(&repo.to_string_lossy()).unwrap_or_default());
        git(&["init", "-q"]);
        // no commit yet: nothing to compare with, and that is not kept
        write("a.txt", "1\n2\n", 60);
        let tree = read_tree(&repo).unwrap();
        assert!(tree.files.contains_key("a.txt") && tree.state.is_none() && counts(Some(tree)) == (0, 0), "only new files: no diff");
        git(&["add", "-A"]);
        let root = if root.as_os_str().is_empty() { repo.clone() } else { root };
        assert_eq!(counts(read_tree(&repo)), (0, 0));
        assert!(kept(&root, |k| k.stat.is_none()));
        for f in ["staged.txt", "gone.txt", "old name.txt", "both.txt", "same.txt", "sub/\u{fc}ber alles.txt"] {
            write(f, "1\n2\n", 60);
        }
        git(&["add", "-A"]);
        git(&["commit", "-qm", "base"]);
        let main = git(&["branch", "--show-current"]).trim().to_string();
        git(&["checkout", "-qb", "other"]);
        write("both.txt", "theirs\n", 60);
        git(&["commit", "-qam", "theirs"]);
        git(&["checkout", "-q", &main]);
        write("both.txt", "ours\n", 60);
        git(&["commit", "-qam", "ours"]);
        assert!(read_tree(&repo).unwrap().files.is_empty(), "a clean tree");
        assert!(!run(&["merge", "other"]).status.success(), "a conflict");
        write("a.txt", "1\n2\n3\n", 60);
        write("staged.txt", "1\n2\n3\n", 60);
        write("new file.txt", "x\n", 60);
        write("sub/\u{fc}ber alles.txt", "1\n", 60);
        std::fs::remove_file(repo.join("gone.txt")).unwrap();
        git(&["add", "staged.txt"]);
        git(&["mv", "old name.txt", "sub/new name.txt"]);
        let all = ["a.txt", "both.txt", "gone.txt", "new file.txt", "staged.txt", "sub/new name.txt", "sub/\u{fc}ber alles.txt"];
        for at in [repo.clone(), repo.join("sub")] {
            let tree = read_tree(&at).unwrap();
            assert_eq!(tree.files.keys().collect::<Vec<_>>(), all);
            for (p, h) in &tree.files {
                assert_eq!(h, if p == "gone.txt" { "deleted".to_string() } else { git(&["hash-object", "--", p]).trim().to_string() }.as_str(), "{p}");
            }
            let again = read_tree(&at).unwrap();
            assert_eq!((&again.files, again.state), (&tree.files, tree.state));
        }
        // kept: an answer only the kept one can be comes back, until its file is written, at its old length too
        let tamper = |p: &str| kept(&root, |k| k.hashes.get_mut(p).map(|h| h.1 = "kept".into()).is_some());
        assert!(tamper("a.txt") && tamper("new file.txt"));
        let files = read_tree(&repo).unwrap().files;
        assert_eq!((&*files["a.txt"], &*files["new file.txt"]), ("kept", "kept"));
        write("a.txt", "1\n2\n4\n", 30);
        let files = read_tree(&repo).unwrap().files;
        assert_eq!((&*files["a.txt"], &*files["new file.txt"]), (git(&["hash-object", "a.txt"]).trim(), "kept"));
        // written a moment ago, or tomorrow by a wrong clock: the next write may have the same time, so it is read each time
        write("a.txt", "1\n2\n5\n", 0);
        read_tree(&repo).unwrap();
        assert!(!tamper("a.txt") && tamper("staged.txt"));
        std::fs::File::options().write(true).open(repo.join("a.txt")).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(86_400)).unwrap();
        read_tree(&repo).unwrap();
        assert!(!tamper("a.txt"));
        // the line count: kept at the same tree, asked again after an edit, and after a commit that leaves the files as they are
        git(&["reset", "-q", "--hard"]);
        write("a.txt", "1\n2\n3\n", 60);
        write("same.txt", "1\n", 60);
        assert_eq!(counts(read_tree(&repo)), (1, 1));
        kept(&root, |k| k.stat.as_mut().unwrap().1 = " 1 file changed, 70 insertions(+), 7 deletions(-)".into());
        assert_eq!(counts(read_tree(&repo)), (70, 7));
        write("a.txt", "1\n2\n3\n4\n", 60);
        assert_eq!(counts(read_tree(&repo)), (2, 1));
        git(&["commit", "-qm", "two of the lines", "a.txt"]);
        write("a.txt", "1\n2\n3\n4\n5\n", 60);
        let tree = read_tree(&repo).unwrap();
        assert_eq!(counts(Some(tree.clone())), (1, 1));
        git(&["commit", "-qm", "the last", "a.txt"]);
        git(&["reset", "-q", "--soft", "HEAD~2"]);
        let moved = read_tree(&repo).unwrap();
        assert!(moved.files == tree.files && moved.state != tree.state, "the same files against another commit");
        assert_eq!(counts(Some(moved)), (3, 1));
        // more files than are named to git one by one
        for i in 0..501 {
            write(&format!("sub/{i}"), "x\n", 60);
        }
        let tree = read_tree(&repo).unwrap();
        assert_eq!((tree.files.len(), counts(Some(tree))), (504, (3, 1)));
        let _ = std::fs::remove_dir_all(&repo);
        assert!(read_tree(&repo).is_none(), "no folder");
        std::fs::create_dir_all(&repo).unwrap();
        assert!(read_tree(&repo).is_none(), "no repository");
        let _ = std::fs::remove_dir_all(&repo);
    }

    /// A run is in `open/` while its process works at it. One whose process is gone is logged by the next tazuna, once; one
    /// still locked, or that ended in order, is not.
    #[test]
    fn a_run_left_by_a_crash_is_logged_by_the_next_tazuna() {
        let base = std::env::temp_dir().join(format!("tazuna-open-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let logged = || std::fs::read_to_string(base.join("runs.jsonl")).unwrap_or_default();
        let left = |name: &str| base.join("open").join(name);
        let row = |id: &str| json!({"prompt": "hi", "meta": {"session_id": id}});
        let mut run = OpenRun::default();
        run.set(&left("a.json"), Some(row("s-1")));
        run.set(&left("a.json"), Some(row("s-2"))); // the next run's, in place of the first
        recover_open(&base);
        assert!(logged().is_empty() && left("a.json").exists(), "a run at work is its own process's to log");
        let mut ended = OpenRun::default();
        ended.set(&left("b.json"), Some(row("s-3")));
        ended.set(&left("b.json"), None);
        drop(ended);
        assert!(!left("b.json").exists(), "ended in order: nothing left");
        // a crash: the file stays, and nobody holds it (read only now: a locked file cannot be read on Windows)
        drop(run.0.take());
        std::fs::write(left("c.json"), "{\"meta\": {\"sess").unwrap(); // cut off in the middle of a write
        std::fs::write(left("d.json"), "").unwrap(); // just made: another process is about to lock it
        // (a program another test starts at this moment holds the lock until it runs: a few tries)
        for _ in 0..200 {
            recover_open(&base);
            if !left("a.json").exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        recover_open(&base);
        assert_eq!(logged().lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).collect::<Vec<_>>(), [row("s-2")]);
        assert!(!left("a.json").exists() && !left("c.json").exists() && left("d.json").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Another process's work on a conversation is seen by its file's name while it is locked and holds a run, never this
    /// process's own; and its finished messages by the run log's new whole lines, a session that goes on from it included.
    #[test]
    fn another_process_on_the_same_conversation_is_seen() {
        use std::io::Write;
        let base = std::env::temp_dir().join(format!("tazuna-elsewhere-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let open = base.join("open");
        assert!(!at_work(&open, "c-1", "1-app-7"), "no folder yet");
        let mut run = OpenRun::default();
        run.set(&open.join("1-my@app-7@c-2@c-1.json"), Some(json!({"prompt": "hi"})));
        assert!(at_work(&open, "c-1", "1-app-7") && at_work(&open, "c-2", "1-my@app-70") && !at_work(&open, "c-3", "x"));
        assert!(!at_work(&open, "c-1", "1-my@app-7"), "its own");
        run.set(&open.join("1-my@app-7@c-2@c-1.json"), None);
        assert!(!at_work(&open, "c-1", "x"), "open there, nothing running");
        run.set(&open.join("1-my@app-7@c-5.json"), Some(json!({"prompt": "hi"})));
        assert!(!at_work(&open, "c-1", "x") && at_work(&open, "c-5", "x") && std::fs::read_dir(&open).unwrap().count() == 1, "another conversation there now");
        drop(run);
        let log = base.join("runs.jsonl");
        let row = |sid: &str, from: Option<&str>, rec: &str| format!("{}\n", json!({"prompt": "hi", "meta": {"session_id": sid, "continues": from, "recording": rec}}));
        std::fs::write(&log, row("c-1", None, "other")).unwrap();
        let (n, end) = newer(&log, 0, "c-1", Path::new("mine"));
        assert_eq!((n, newer(&log, end, "c-1", Path::new("mine"))), (1, (0, end)));
        let more = [row("c-1", None, "mine"), row("c-7", None, "other"), row("c-2", Some("c-1"), "other"), row("c-3", Some("c-2"), "other")].concat();
        std::fs::OpenOptions::new().append(true).open(&log).unwrap().write_all(format!("{more}{{\"cut").as_bytes()).unwrap();
        let (n, to) = newer(&log, end, "c-1", Path::new("mine"));
        assert_eq!((n, to), (2, end + more.len() as u64), "the line being written waits");
        assert_eq!(newer(&log, to + 1_000, "c-1", Path::new("mine")).0, 0, "a shorter log is another one");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn logs_a_recorded_run() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/recordings/caddy-opus-medium.jsonl");
        let mut r = crate::replay::Replay::load(Path::new(path), false).unwrap();
        let mut run = Run::new(&r.prompt.clone(), 0.0, Path::new("/nonexistent"));
        let mut result = None;
        for (_, e) in r.take(usize::MAX) {
            run.observe(e);
            if e["type"] == "result" {
                result = Some(e.clone());
            }
        }
        run.add_cost(result.as_ref().unwrap()["total_cost_usd"].as_f64().unwrap());
        let line = run.finish(result.as_ref(), 89_000.0, &json!({"model": "claude-opus-5-5"}), Path::new("/nonexistent"));
        assert_eq!(line["verify"]["status"], "claimed");
        assert!((line["cost_usd"].as_f64().unwrap() - 0.308).abs() < 0.001);
        assert_eq!(line["stop"], "completed");
        assert_eq!(line["turns"], 16);
        assert_eq!(line["tools"]["bash"]["calls"], 15);
        assert_eq!(line["tokens"]["output"], 5988);
        assert!(line["cache_hit"].as_f64().unwrap() > 0.85);
        assert_eq!(line["git"], Value::Null); // not a repo
    }

    /// Compactions in a run are counted (claude's `compact_boundary` and the own loop's, the same event), so benchmarks see them.
    #[test]
    fn counts_the_runs_compactions() {
        let mut run = Run::new("long task", 0.0, Path::new("/nonexistent"));
        let boundary = json!({"type": "system", "subtype": "compact_boundary", "compact_metadata": {"trigger": "auto", "pre_tokens": 900, "post_tokens": 40}});
        assert_eq!(Run::new("x", 0.0, Path::new("/nonexistent")).finish(None, 1.0, &json!({}), Path::new("/nonexistent"))["compactions"], 0);
        run.observe(&boundary);
        run.observe(&json!({"type": "system", "subtype": "init"}));
        run.observe(&boundary);
        assert_eq!(run.finish(None, 1.0, &json!({}), Path::new("/nonexistent"))["compactions"], 2);
    }

    #[test]
    fn a_plans_run_that_escalates_keeps_the_plans_share_apart() {
        // Mistral Vibe gave up, claude on an API key took over: $0.30 at the plan's reference price is not paid money
        let mut run = Run::new("fix it", 0.0, Path::new("/nonexistent"));
        run.add_cost(0.3);
        run.turns = vec![[100, 0, 50, 10], [200, 0, 150, 20]];
        run.escalated(true, Some(("Mistral Vibe".into(), "MISTRAL_VIBE_API_KEY".into())));
        run.add_cost(0.5);
        run.turns.push([1, 2, 3, 4]);
        let line = run.finish(None, 1_000.0, &json!({}), Path::new("/nonexistent"));
        assert_eq!((line["cost_usd"].as_f64(), line["plan_cost_usd"].as_f64(), &line["escalated"]), (Some(0.8), Some(0.3), &json!(true)));
        assert_eq!(line["lane"], json!({"provider": "Mistral Vibe", "key_env": "MISTRAL_VIBE_API_KEY", "turns": 2, "cost_usd": 0.3,
            "tokens": {"input": 300, "cache_write": 0, "cache_read": 200, "output": 30}}), "the lane's part, before claude took over");
        let mut paid = Run::new("fix it", 0.0, Path::new("/nonexistent"));
        paid.add_cost(0.3);
        paid.escalated(false, None);
        assert!(paid.finish(None, 1_000.0, &json!({}), Path::new("/nonexistent")).get("plan_cost_usd").is_none());
    }

    #[test]
    fn flags_cache_misses() {
        let mut run = Run::new("x", 0.0, Path::new("/nonexistent"));
        run.turns = vec![[2, 3000, 0, 50], [2, 200, 3000, 40], [2, 3300, 0, 40], [2, 100, 3300, 10]];
        assert_eq!(run.cache_misses(), vec![2]); // turn 2 re-read nothing of a 3.2k cached context
        run.turns = vec![[2900, 0, 0, 50], [3000, 0, 0, 40]];
        assert!(run.cache_misses().is_empty(), "nothing was cacheable, so nothing was missed");
        // a compaction's smaller context is no miss, its summary's call and one without usage are no turn to compare with
        let mut run = Run::new("x", 0.0, Path::new("/nonexistent"));
        let end = |role: Value, write: u64, read: u64| json!({"type": "stream_event", "event": {"type": "message_delta", "tazuna_role": role, "usage": {"input_tokens": u64::from(write + read > 0), "cache_creation_input_tokens": write, "cache_read_input_tokens": read}}});
        for e in [end(Value::Null, 9_000, 0), end(Value::Null, 0, 0), end(Value::Null, 100, 9_000), end(json!("compaction"), 0, 0), json!({"type": "system", "subtype": "compact_boundary"}), end(Value::Null, 2_000, 1_000), end(Value::Null, 100, 3_000)] {
            run.observe(&e);
        }
        assert!(run.cache_misses().is_empty(), "{:?}", run.cache_misses());
        run.observe(&end(Value::Null, 3_000, 0));
        assert_eq!(run.cache_misses(), vec![6], "and a real one still counts");
    }
}
