//! Claude's subagents in a conversation, for the desktop's pill, Subagents tab and transcript rows (desktop/mockups/v15.html):
//! each from claude's task events (system/task_started, task_progress, task_updated, task_notification) and its transcript
//! on disk (<claude's config>/projects/<folder>/<session>/subagents/agent-<task id>.jsonl): its model, model calls, tokens,
//! a cost at list prices and its last words. The Session keeps them, so a replayed conversation has them again; a replay
//! reads no transcript (`read`: the window asks for one's when it shows it, `Session::read_sub`).

use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// One subagent: claude's `local_agent` task (a subagent's own tasks, its commands and its subagents, are not listed).
pub struct Sub {
    pub id: String,
    /// The calls that started it: the Agent call, then each that continued it (SendMessage). Its rows in the transcript.
    pub calls: Vec<String>,
    pub title: String,
    pub kind: String,
    pub background: bool,
    /// running, done, failed, stopped
    pub status: &'static str,
    /// Stopped by the user's Stop (`harness_task_stop`), not by claude.
    pub by_you: bool,
    /// The user's Stop went to claude and no end came yet (the window says "Stopping…" and offers no second one).
    stop_asked: bool,
    /// Unix ms: when it started (the event's `tazuna_w`, live.rs; for one continued, as if it had worked since without a
    /// pause) and ended (claude's `end_time` where it says it).
    pub started_w: f64,
    pub ended_w: Option<f64>,
    /// No stamp on its start (a recording from before them): its start is worked out from its end and duration.
    guessed: bool,
    /// The blocks there were when it started and when it ended: its batch (started since which message) and where claude
    /// went on after it. Moved with the blocks when some go (`Session::unmark`).
    pub block: usize,
    pub ended_block: Option<usize>,
    /// Each step it reported: seconds from its start (its usage's duration then), the tool, claude's words for it
    /// ("Reading src/a.ts"). A step's time is when its report came, not when its tool started.
    pub steps: Vec<(f64, String, String)>,
    /// Its whole context (usage.total_tokens), its tool calls, the seconds it worked (usage.duration_ms).
    pub tokens: u64,
    pub tools: u64,
    pub secs: Option<f64>,
    pub prompt: String,
    /// What claude reported when it ended (task_notification's summary: its final answer).
    pub summary: String,
    /// Its transcript on disk, where claude writes one.
    pub path: Option<PathBuf>,
    pub log: Log,
}

/// What its transcript says, read as it grows (from where the last read stopped).
#[derive(Default)]
pub struct Log {
    read: u64,
    seen: HashSet<String>,
    pub model: String,
    /// Model calls, and their input (the cached part included), cached input and output tokens.
    pub calls: u64,
    pub input: u64,
    pub cached: u64,
    pub out: u64,
    /// At list prices; None once a call's model has no price here.
    pub cost: Option<f64>,
    /// Its last words (the text of its last answer).
    pub last: String,
}

/// Claude's list prices per million (input, cache read, output; Anthropic's, 2026-12), the cache write at 1.25x input for 5
/// minutes and 2x for an hour: claude's own figures (a result's modelUsage costUSD) price Opus 5.5 and Sonnet 5.5 exactly so.
/// Opus 5.6 and Sonnet 5.6 cost the same; until 2026-12-29 they fell to the older 5 line's prices.
/// Haiku 5.5 costs five times as much past 100k of input. None for a model not here (an older Opus at another price).
pub fn list(model: &str, input: u64) -> Option<(f64, f64, f64)> {
    let m = model.trim_start_matches("claude-");
    let p = |s: &[&str]| s.iter().any(|x| m.starts_with(x));
    Some(if p(&["opus-5-6", "opus-5-5"]) {
        (4.0, 0.2, 20.0)
    } else if p(&["opus-5", "opus-4-8", "opus-4-7", "opus-4-6", "opus-4-5"]) {
        (5.0, 0.5, 25.0)
    } else if p(&["sonnet-5-6", "sonnet-5-5"]) {
        (2.0, 0.1, 10.0)
    } else if p(&["sonnet-5"]) {
        (2.0, 0.2, 10.0)
    } else if p(&["sonnet-4-6"]) {
        (3.0, 0.3, 15.0)
    } else if p(&["haiku-5-5"]) {
        if input > 100_000 { (0.5, 0.05, 2.5) } else { (0.1, 0.01, 0.5) }
    } else if p(&["haiku-4-5"]) {
        (1.0, 0.1, 5.0)
    } else if p(&["fable-5-2", "mythos-5-2"]) {
        (8.0, 0.2, 40.0)
    } else {
        return None;
    })
}

/// The complete lines of `path` from byte `offset` (one still being written waits for the next read), read lossily (a
/// character cut by an append is no error), and the offset after them; None where nothing new is complete.
pub fn read_from(path: &Path, offset: u64) -> Option<(u64, String)> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    f.seek(SeekFrom::Start(offset)).ok()?;
    f.read_to_end(&mut buf).ok()?;
    let end = buf.iter().rposition(|&b| b == b'\n')?;
    Some((offset + end as u64 + 1, String::from_utf8_lossy(&buf[..end]).into_owned()))
}

impl Log {
    /// The lines added since the last read.
    fn read(&mut self, path: &Path) {
        let Some((to, text)) = read_from(path, self.read) else { return };
        self.read = to;
        // its model's answers only: the file holds each request whole too (megabytes)
        for line in text.lines().filter(|l| l.contains("\"type\":\"assistant\"")) {
            if let Ok(e) = serde_json::from_str::<Value>(line) {
                self.message(&e["message"]);
            }
        }
    }

    /// One line of an answer: claude writes each of its parts as a line with the same id and the same usage.
    fn message(&mut self, m: &Value) {
        let text: Vec<&str> = m["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "text").filter_map(|c| c["text"].as_str()).collect();
        if !text.concat().trim().is_empty() {
            self.last = text.join("\n\n");
        }
        let (Some(id), Some(model)) = (m["id"].as_str(), m["model"].as_str()) else { return };
        // claude's own error lines say "<synthetic>" and carry no usage
        if model.starts_with('<') || !self.seen.insert(id.to_string()) {
            return;
        }
        if self.model.is_empty() {
            self.model = model.to_string();
        }
        let u = &m["usage"];
        let n = |v: &Value| v.as_u64().unwrap_or(0);
        let (fresh, read, out) = (n(&u["input_tokens"]), n(&u["cache_read_input_tokens"]), n(&u["output_tokens"]));
        let (w5, w1) = match u["cache_creation"].is_object() {
            true => (n(&u["cache_creation"]["ephemeral_5m_input_tokens"]), n(&u["cache_creation"]["ephemeral_1h_input_tokens"])),
            false => (n(&u["cache_creation_input_tokens"]), 0),
        };
        let input = fresh + w5 + w1 + read;
        self.calls += 1;
        (self.input, self.cached, self.out) = (self.input + input, self.cached + read, self.out + out);
        let cost = list(model, input).map(|(i, c, o)| (fresh as f64 * i + w5 as f64 * i * 1.25 + w1 as f64 * i * 2.0 + read as f64 * c + out as f64 * o) / 1e6);
        self.cost = if self.calls == 1 { cost } else { self.cost.zip(cost).map(|(a, b)| a + b) };
    }
}

/// Where claude writes a subagent's transcript: its config folder (CLAUDE_CONFIG_DIR, else ~/.claude), then `transcript_in`.
fn transcript(cwd: &str, session: Option<&str>, id: &str) -> Option<PathBuf> {
    let base = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(|| crate::platform::home().map(|h| h.join(".claude")))?;
    transcript_in(&base, cwd, session, id)
}

/// Its transcript under claude's config folder `base`: the project's folder named by its real path (Windows' without its
/// \\?\ prefix) with every character but a letter or digit as "-", the session, the task. None for a session or task id
/// that is not plain letters, digits and dashes (it is a path's part).
fn transcript_in(base: &Path, cwd: &str, session: Option<&str>, id: &str) -> Option<PathBuf> {
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let session = session.filter(|s| plain(s))?;
    if cwd.is_empty() || !plain(id) {
        return None;
    }
    let real = std::fs::canonicalize(cwd).unwrap_or_else(|_| PathBuf::from(cwd));
    let folder: String = crate::platform::plain(&real).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    Some(base.join("projects").join(folder).join(session).join("subagents").join(format!("agent-{id}.jsonl")))
}

/// claude's status words in the window's four.
fn status(s: &str) -> &'static str {
    match s {
        "running" => "running",
        "completed" => "done",
        "failed" => "failed",
        _ => "stopped",
    }
}

impl Sub {
    fn end(&mut self, st: &str, at: f64, block: usize) {
        self.status = status(st);
        self.by_you = self.status == "stopped" && self.stop_asked;
        self.stop_asked = false;
        let at = *self.ended_w.get_or_insert(at);
        self.ended_block.get_or_insert(block);
        if let (true, Some(secs)) = (self.guessed, self.secs) {
            self.started_w = at - secs * 1000.0;
        }
    }

    /// Its transcript read on from where the last read stopped.
    pub fn read(&mut self) {
        if let Some(p) = &self.path {
            self.log.read(p);
        }
    }

    /// Its answer: what claude reported, or its transcript's last words where that is only its title (a skill's run) or
    /// nothing. None while it runs.
    pub fn result(&self) -> &str {
        let s = self.summary.trim();
        match self.status {
            "running" => "",
            _ if s.is_empty() || s == self.title.trim() => self.log.last.trim(),
            _ => s,
        }
    }

    /// As the list shows it (the conversation's view, sent at every change): its newest step and their count, its result's
    /// first line; the steps, the prompt and the result whole come with `detail`, asked for when it is shown.
    pub fn view(&self) -> Value {
        let tenth = |s: f64| (s * 10.0).round() / 10.0;
        let l = &self.log;
        let first: String = self.result().lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().chars().take(300).collect();
        json!({"id": self.id, "calls": self.calls, "title": crate::team::plain(&self.title), "type": self.kind, "background": self.background, "status": self.status,
            "by_you": self.by_you, "stopping": self.stop_asked && self.status == "running", "started_at": self.started_w.round() as u64,
            "ended_at": self.ended_w.map(|w| w.round() as u64), "secs": self.secs.map(tenth), "block": self.block, "ended_block": self.ended_block,
            "step": self.steps.last().map(|(t, tool, d)| json!([tenth(*t), tool, d])), "steps_n": self.steps.len(),
            "tokens": self.tokens, "tools": self.tools, "first": first,
            "model": (!l.model.is_empty()).then_some(&l.model),
            "usage": (l.calls > 0).then(|| json!({"calls": l.calls, "in": l.input, "cached": l.cached, "out": l.out, "cost": l.cost}))})
    }

    /// Whole, for its detail: the list's view with its steps from `from` on (the window keeps those it has), the prompt and
    /// the result.
    pub fn detail(&self, from: usize) -> Value {
        let tenth = |s: f64| (s * 10.0).round() / 10.0;
        let mut v = self.view();
        let from = from.min(self.steps.len());
        v["steps_from"] = json!(from);
        v["steps"] = json!(self.steps[from..].iter().map(|(t, tool, d)| json!([tenth(*t), tool, d])).collect::<Vec<_>>());
        (v["prompt"], v["result"]) = (json!(self.prompt), json!(self.result()));
        v
    }
}

/// A task event (a `system` event whose subtype starts with "task_") or the user's stop of one (`harness_task_stop`, and
/// `harness_task_stop_failed` when claude refused it) into the list. `block`: the session's blocks now; `now_w`: the wall
/// clock where the event has no stamp of its own (Unix ms); `cwd`: where claude runs (its transcripts' folder); `read`: its
/// transcript is read on (not in a replay).
pub fn apply(subs: &mut Vec<Sub>, e: &Value, block: usize, now_w: f64, cwd: &str, read: bool) {
    let w = e["tazuna_w"].as_f64();
    let at = w.unwrap_or(now_w);
    let id = e["task_id"].as_str().or(e["task"].as_str()).unwrap_or_default();
    let n = |v: &Value| v.as_u64();
    let i = subs.iter().position(|s| s.id == id);
    match (e["type"].as_str(), e["subtype"].as_str(), i) {
        // a stop for one that ended already is no stop
        (Some("harness_task_stop"), _, Some(i)) => subs[i].stop_asked = subs[i].status == "running",
        (Some("harness_task_stop_failed"), _, Some(i)) => subs[i].stop_asked = false,
        (_, Some("task_started"), _) if e["task_type"] == "local_agent" && e["owned_by_subagent"] != true => {
            let call = e["tool_use_id"].as_str().unwrap_or_default().to_string();
            let title = e["description"].as_str().unwrap_or_default().to_string();
            match i {
                // continued (SendMessage): running again under its id, its steps going on; its start as if it had worked
                // since without the pause (claude's duration goes on from where it stood), so it does not read "1 h"
                Some(i) => {
                    let s = &mut subs[i];
                    (s.status, s.ended_w, s.ended_block, s.block, s.by_you, s.stop_asked) = ("running", None, None, block, false, false);
                    (s.started_w, s.guessed) = (at - s.secs.unwrap_or(0.0) * 1000.0, w.is_none());
                    if !call.is_empty() && !s.calls.contains(&call) {
                        s.calls.push(call);
                    }
                    if !title.is_empty() {
                        s.title = title;
                    }
                }
                None => subs.push(Sub { id: id.to_string(), calls: vec![call].into_iter().filter(|c| !c.is_empty()).collect(), title,
                    kind: e["subagent_type"].as_str().unwrap_or_default().to_string(), background: e["is_backgrounded"] == true, status: "running",
                    by_you: false, stop_asked: false, started_w: at, ended_w: None, guessed: w.is_none(), block, ended_block: None, steps: vec![],
                    tokens: 0, tools: 0, secs: None, prompt: e["prompt"].as_str().unwrap_or_default().to_string(), summary: String::new(),
                    path: transcript(cwd, e["session_id"].as_str(), id), log: Log::default() }),
            }
        }
        (_, Some("task_progress"), Some(i)) => {
            let s = &mut subs[i];
            let u = &e["usage"];
            (s.tokens, s.tools) = (n(&u["total_tokens"]).unwrap_or(s.tokens), n(&u["tool_uses"]).unwrap_or(s.tools));
            let secs = n(&u["duration_ms"]).map_or((at - s.started_w) / 1000.0, |d| d as f64 / 1000.0).max(0.0);
            s.secs = Some(secs);
            let (tool, said) = (e["last_tool_name"].as_str().unwrap_or_default(), e["description"].as_str().unwrap_or_default());
            // ToolSearch is claude loading a tool, no step of the agent's (it reports the agent's title for it)
            if !said.is_empty() && tool != "ToolSearch" {
                s.steps.push((secs, tool.to_string(), said.to_string()));
            }
            // one tazuna runs (team.rs) has no transcript of claude's: it says its model and its sums itself
            if let l @ Value::Object(_) = &e["tazuna_log"] {
                let g = &mut s.log;
                (g.model, g.calls, g.input, g.cached, g.out) = (l["model"].as_str().unwrap_or_default().into(), n(&l["calls"]).unwrap_or(0), n(&l["in"]).unwrap_or(0), n(&l["cached"]).unwrap_or(0), n(&l["out"]).unwrap_or(0));
                g.cost = l["cost"].as_f64();
            }
            if read {
                s.read();
            }
        }
        (_, Some("task_updated"), Some(i)) => {
            if let Some(st) = e["patch"]["status"].as_str().filter(|st| *st != "running") {
                subs[i].end(st, e["patch"]["end_time"].as_f64().unwrap_or(at), block);
            }
        }
        (_, Some("task_notification"), Some(i)) => {
            let s = &mut subs[i];
            let u = &e["usage"];
            s.tokens = n(&u["total_tokens"]).unwrap_or(s.tokens);
            s.tools = n(&u["tool_uses"]).unwrap_or(s.tools);
            s.secs = n(&u["duration_ms"]).map(|d| d as f64 / 1000.0).or(s.secs);
            s.summary = e["summary"].as_str().unwrap_or_default().to_string();
            // the output file is a link to its transcript
            if let Some(p) = e["output_file"].as_str().filter(|p| !p.is_empty()).and_then(|p| std::fs::canonicalize(p).ok()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")) {
                s.path = Some(p);
            }
            if s.secs.is_none() {
                s.secs = Some(((at - s.started_w) / 1000.0).max(0.0));
            }
            s.end(e["status"].as_str().unwrap_or("stopped"), at, block);
            if read {
                s.read();
            }
        }
        _ => {}
    }
}

/// claude's process ended (a kill, a crash, a hand-off's end; a replayed recording's end): what still ran in it ended with
/// it, at `w` (Unix ms) where the end says when, else where it was last known to work (its start and the seconds it had
/// reported): a replay's clock is the reading's, which said "Stopped after 48 h" and more at each reopening.
pub fn process_end(subs: &mut [Sub], block: usize, w: Option<f64>) {
    for s in subs.iter_mut().filter(|s| s.status == "running") {
        let at = w.unwrap_or(s.started_w + s.secs.unwrap_or(0.0) * 1000.0);
        s.secs.get_or_insert(((at - s.started_w) / 1000.0).max(0.0));
        s.end("stopped", at, block);
    }
}

/// Unix ms of an ISO time in UTC ("2026-11-30T12:34:54.752Z"), for a transcript's line.
pub fn iso_ms(iso: &str) -> Option<f64> {
    let ms = iso.get(20..23).and_then(|m| m.parse::<f64>().ok()).unwrap_or(0.0);
    Some(crate::accounts::iso_secs(iso)? as f64 * 1000.0 + ms)
}

#[cfg(test)]
mod tests {
    use crate::session::Session;
    use serde_json::{Value, json};

    fn started(id: &str, call: &str, bg: bool, w: u64) -> Value {
        json!({"type": "system", "subtype": "task_started", "task_id": id, "tool_use_id": call, "description": format!("Look at {id}"), "subagent_type": "Explore",
            "is_backgrounded": bg, "task_type": "local_agent", "prompt": "Find the upload tests.", "session_id": "s-1", "tazuna_w": w})
    }
    fn progress(id: &str, tool: &str, said: &str, ms: u64, tools: u64) -> Value {
        json!({"type": "system", "subtype": "task_progress", "task_id": id, "description": said, "last_tool_name": tool,
            "usage": {"total_tokens": 1000 * tools, "tool_uses": tools, "duration_ms": ms}})
    }
    fn ended(id: &str, status: &str, summary: &str, ms: u64) -> Value {
        json!({"type": "system", "subtype": "task_notification", "task_id": id, "status": status, "summary": summary, "output_file": "",
            "usage": {"total_tokens": 9000, "tool_uses": 3, "duration_ms": ms}})
    }
    fn sub(s: &Session, i: usize) -> Value {
        s.view()["subagents"][i].clone()
    }

    /// Two subagents and a bash task: the bash task and a subagent's own command are not listed; steps, times, the result,
    /// a stop asked for and the batch come through to the view.
    fn conversation(s: &mut Session) {
        s.apply(&json!({"type": "harness_user", "text": "why is it flaky?"}), 0.0);
        s.apply(&started("a1", "t1", false, 1_000_000), 1.0);
        s.apply(&json!({"type": "system", "subtype": "task_started", "task_id": "b1", "task_type": "local_bash", "description": "npm test"}), 1.5);
        s.apply(&json!({"type": "system", "subtype": "task_started", "task_id": "b2", "task_type": "local_agent", "owned_by_subagent": true, "parent_task_id": "a1"}), 1.6);
        s.apply(&progress("a1", "Grep", "Searching for upload in tests", 2000, 1), 2.0);
        s.apply(&progress("a1", "ToolSearch", "Look at a1", 2500, 2), 2.5);
        s.apply(&progress("a1", "Read", "Reading tests/e2e/upload.e2e.ts", 5000, 3), 3.0);
        s.apply(&json!({"type": "system", "subtype": "task_updated", "task_id": "a1", "patch": {"status": "completed", "end_time": 1_031_000}}), 4.0);
        s.apply(&ended("a1", "completed", "**Four tests** cover uploads.\n\n- retry.test.ts", 31_000), 4.1);
        s.apply(&started("a2", "t2", true, 1_040_000), 5.0);
        s.apply(&json!({"type": "harness_task_stop", "task": "a2"}), 6.0);
        // claude's task events carry the wall clock (live.rs stamps them), so the replay ends it where the live run did
        let mut stopped = ended("a2", "stopped", "", 9_000);
        stopped["tazuna_w"] = json!(1_049_000);
        s.apply(&stopped, 7.0);
    }

    #[test]
    fn subagents_from_task_events() {
        let mut s = Session::new("", "");
        conversation(&mut s);
        let v = s.view();
        let subs = v["subagents"].as_array().unwrap();
        assert_eq!(subs.len(), 2, "{subs:?}");
        let a = &subs[0];
        assert_eq!((a["id"].as_str(), a["status"].as_str(), a["background"].as_bool(), a["type"].as_str()), (Some("a1"), Some("done"), Some(false), Some("Explore")));
        assert_eq!(a["calls"], json!(["t1"]));
        // the list carries its newest step and their count, its result's first line; the detail all of them
        assert_eq!((a["step"].clone(), a["steps_n"].as_u64()), (json!([5.0, "Read", "Reading tests/e2e/upload.e2e.ts"]), Some(2)));
        assert_eq!(a["first"], "**Four tests** cover uploads.");
        assert!(a.get("steps").is_none() && a.get("prompt").is_none() && a.get("result").is_none(), "the list sends no whole steps, prompt or result");
        let d = s.read_sub("a1", 0).unwrap();
        assert_eq!(d["steps"], json!([[2.0, "Grep", "Searching for upload in tests"], [5.0, "Read", "Reading tests/e2e/upload.e2e.ts"]]));
        assert_eq!((d["prompt"].as_str(), d["result"].as_str()), (Some("Find the upload tests."), Some("**Four tests** cover uploads.\n\n- retry.test.ts")));
        assert_eq!(s.read_sub("a1", 1).unwrap()["steps"], json!([[5.0, "Read", "Reading tests/e2e/upload.e2e.ts"]]), "the steps from those the window has");
        assert_eq!((a["started_at"].as_u64(), a["ended_at"].as_u64(), a["secs"].as_f64()), (Some(1_000_000), Some(1_031_000), Some(31.0)));
        assert_eq!((a["tokens"].as_u64(), a["tools"].as_u64()), (Some(9000), Some(3)));
        // started after the message (block 0): the batch since it
        assert_eq!(a["block"], 1);
        let b = &subs[1];
        assert_eq!((b["status"].as_str(), b["by_you"].as_bool(), b["background"].as_bool(), b["stopping"].as_bool()), (Some("stopped"), Some(true), Some(true), Some(false)));
        // no transcript on disk: no model, no usage
        assert!(b["model"].is_null() && b["usage"].is_null());
        // the user's stop is no notice in the conversation
        assert!(!v["blocks"].as_array().unwrap().iter().any(|b| b["kind"] == "notice"));
    }

    /// Stop: "Stopping…" until claude says it ended; none for one that ended already; claude's refusal said, Stop again.
    #[test]
    fn a_stop_waits_for_claude_and_a_refusal_is_said() {
        let mut s = Session::new("", "");
        s.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        s.apply(&started("a1", "t1", true, 1_000), 1.0);
        s.apply(&json!({"type": "harness_task_stop", "task": "a1"}), 2.0);
        assert_eq!(sub(&s, 0)["stopping"], true);
        s.apply(&json!({"type": "harness_task_stop_failed", "task": "a1", "error": "No task found with ID: a1"}), 3.0);
        assert_eq!((sub(&s, 0)["stopping"].as_bool(), sub(&s, 0)["status"].as_str()), (Some(false), Some("running")));
        assert!(matches!(s.blocks.last(), Some(crate::session::Block::Notice { text, error: true, .. }) if text == "Couldn't stop Look at a1: No task found with ID: a1"));
        s.apply(&ended("a1", "completed", "done", 4_000), 4.0);
        s.apply(&json!({"type": "harness_task_stop", "task": "a1"}), 5.0);
        assert_eq!((sub(&s, 0)["stopping"].as_bool(), sub(&s, 0)["by_you"].as_bool()), (Some(false), Some(false)), "a stop of one that ended is none");
    }

    /// A conversation read back from its recordings has the same list; one still running when its process ended stopped
    /// where it was last known to work (its stamp and its reported seconds), not at the reading's clock; continued with
    /// SendMessage it runs again, its time going on from where it stood.
    #[test]
    fn subagents_come_back_with_a_replay() {
        let mut live = Session::new("", "");
        conversation(&mut live);
        let mut again = live.fresh();
        assert!(again.view()["subagents"].as_array().unwrap().is_empty());
        again.replaying = true;
        conversation(&mut again);
        again.apply(&json!({"type": "harness_process_end"}), 8.0);
        assert_eq!(live.view()["subagents"], again.view()["subagents"]);
        // running at its recording's end (real stamps): stopped at its start plus the 4 s it reported, whatever the clock
        let mut s = Session::new("", "");
        s.replaying = true;
        s.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        s.apply(&started("a3", "t3", true, 1_796_000_000_000), 1.0);
        s.apply(&progress("a3", "Bash", "Running Start the dev server", 4000, 1), 2.0);
        s.apply(&json!({"type": "harness_process_end"}), 3.0);
        let a = sub(&s, 0);
        assert_eq!((a["status"].as_str(), a["by_you"].as_bool(), a["secs"].as_f64()), (Some("stopped"), Some(false), Some(4.0)));
        assert_eq!(a["ended_at"].as_u64(), Some(1_796_000_004_000));
        // claude's process killed or gone live: its end says when
        let mut k = Session::new("", "");
        k.apply(&started("a4", "t4", true, 5_000), 1.0);
        k.apply(&json!({"type": "harness_tasks_end", "tazuna_w": 65_000}), 2.0);
        assert_eq!((sub(&k, 0)["status"].as_str(), sub(&k, 0)["ended_at"].as_u64(), sub(&k, 0)["secs"].as_f64()), (Some("stopped"), Some(65_000), Some(60.0)));
        // continued an hour after it ended: running, both calls, its steps kept, and "Working 31 s", not an hour
        let mut c = Session::new("", "");
        conversation(&mut c);
        c.apply(&started("a1", "t9", false, 4_631_000), 9.0);
        let a = sub(&c, 0);
        assert_eq!((a["status"].as_str(), a["calls"].clone(), a["steps_n"].as_u64()), (Some("running"), json!(["t1", "t9"]), Some(2)));
        assert_eq!(a["started_at"].as_u64(), Some(4_600_000), "its start as if it had worked the 31 s it had, since");
        assert!(a["ended_at"].is_null() && a["first"] == "");
    }

    /// An edited message, a retried reply and a chat's hand-off take blocks out: a subagent's places move with them.
    #[test]
    fn subagents_move_with_the_blocks() {
        let mut s = Session::new("", "");
        conversation(&mut s);
        let at = |s: &Session, i: usize| (sub(s, i)["block"].as_u64(), sub(s, i)["ended_block"].as_u64());
        assert_eq!((at(&s, 0), at(&s, 1)), ((Some(1), Some(1)), (Some(1), Some(1))));
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Fixed."}]}}), 8.0);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "Fixed.", "total_cost_usd": 0.01}), 9.0);
        s.apply(&json!({"type": "harness_user", "text": "and the docs?"}), 10.0);
        s.apply(&started("a5", "t5", true, 2_000_000), 11.0);
        s.apply(&ended("a5", "completed", "ok", 1000), 12.0);
        assert_eq!(at(&s, 2), (Some(4), Some(4)));
        // edit from "and the docs?" (block 3): cut back to it, the later subagent clamped there, not past the end
        s.truncate(3);
        assert_eq!((at(&s, 0), at(&s, 2)), ((Some(1), Some(1)), (Some(3), Some(3))));
        // a retried reply: its failed try's blocks go, what came after moves up
        let mut r = Session::new("", "");
        r.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        r.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Trying."}]}}), 1.0);
        r.apply(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "total_cost_usd": 0.0}), 2.0);
        r.apply(&started("a6", "t6", true, 3_000), 3.0);
        let n0 = r.blocks.len();
        assert_eq!(at(&r, 0).0, Some(n0 as u64));
        r.apply(&json!({"type": "harness_retry"}), 4.0);
        assert!(r.blocks.len() < n0, "the failed try went");
        assert_eq!(at(&r, 0).0, Some(r.blocks.len() as u64), "after the retry its place is the end again, the failed try gone");
        // a chat's hand-off: the [[agent]] reply and its receipt go
        let mut h = Session::new("", "high");
        h.profile = "chat".into();
        h.apply(&json!({"type": "harness_user", "text": "weather in Berlin now?"}), 0.0);
        h.apply(&started("a7", "t7", true, 3_000), 0.5);
        h.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "[[agent]]"}]}}), 1.0);
        h.apply(&json!({"type": "result", "subtype": "success", "result": "[[agent]]", "total_cost_usd": 0.001}), 2.0);
        h.apply(&ended("a7", "completed", "ok", 1000), 3.0);
        assert_eq!(at(&h, 0), (Some(1), Some(3)));
        h.apply(&json!({"type": "harness_handoff", "text": crate::live::HANDOFF_NEEDS}), 4.0);
        assert_eq!(at(&h, 0), (Some(1), Some(1)));
    }

    /// Its transcript on disk: the model, calls counted once per message id, tokens, the cost at list prices (a cache write at
    /// its life's rate) and its last words where claude's summary is only its title; read on as it grows, a half-written
    /// line left for later; a replay reads none until the window shows it.
    #[test]
    fn subagent_transcript_gives_model_and_cost() {
        let dir = std::env::temp_dir().join(format!("tazuna-subs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent-a7.jsonl");
        let usage = json!({"input_tokens": 10, "cache_creation_input_tokens": 1000, "cache_read_input_tokens": 9000, "output_tokens": 200,
            "cache_creation": {"ephemeral_5m_input_tokens": 0, "ephemeral_1h_input_tokens": 1000}});
        let line = |id: &str, content: Value| json!({"type": "assistant", "message": {"id": id, "model": "claude-opus-5-5", "usage": usage, "content": content}}).to_string();
        let first = [json!({"type": "user", "message": {"role": "user", "content": "Find it."}}).to_string(),
            line("m1", json!([{"type": "text", "text": "I'll look."}])), line("m1", json!([{"type": "tool_use", "id": "x", "name": "Read", "input": {}}]))].join("\n") + "\n";
        std::fs::write(&path, &first).unwrap();
        let note = json!({"type": "system", "subtype": "task_notification", "task_id": "a7", "status": "completed", "summary": "Look at a7",
            "output_file": path.to_string_lossy(), "usage": {"duration_ms": 3000}});
        let mut s = Session::new("", "");
        s.apply(&started("a7", "t7", false, 5_000), 0.0);
        s.apply(&note, 1.0);
        let a = sub(&s, 0);
        assert_eq!(a["model"], "claude-opus-5-5");
        assert_eq!(a["usage"]["calls"], 1);
        assert_eq!((a["usage"]["in"].as_u64(), a["usage"]["cached"].as_u64(), a["usage"]["out"].as_u64()), (Some(10_010), Some(9000), Some(200)));
        // 10 x $4 + 1,000 written for an hour x $8 + 9,000 read x $0.20 + 200 out x $20, per million
        let cost = a["usage"]["cost"].as_f64().unwrap();
        assert!((cost - (10.0 * 4.0 + 1000.0 * 8.0 + 9000.0 * 0.2 + 200.0 * 20.0) / 1e6).abs() < 1e-9, "{cost}");
        assert_eq!(a["first"], "I'll look.");
        // lines written after its end, and a half-written one: read when the window shows it, the half line later
        let more = line("m2", json!([{"type": "text", "text": "Found it: upload.e2e.ts."}])) + "\n" + "{\"type\":\"assistant\",\"mess";
        std::fs::write(&path, first.clone() + &more).unwrap();
        let d = s.read_sub("a7", 0).unwrap();
        assert_eq!((d["usage"]["calls"].as_u64(), d["result"].as_str()), (Some(2), Some("Found it: upload.e2e.ts.")));
        // a replay reads no transcript before the window asks
        let mut r = Session::new("", "");
        r.replaying = true;
        r.apply(&started("a7", "t7", false, 5_000), 0.0);
        r.apply(&note, 1.0);
        assert!(sub(&r, 0)["usage"].is_null());
        assert_eq!(r.read_sub("a7", 0).unwrap()["usage"]["calls"], 2);
        // a model without a price here: no cost, never $0; an older Opus at its own price is none of the 4.5 line's
        let mut l = super::Log::default();
        l.message(&json!({"id": "z", "model": "claude-unknown-9", "usage": {"input_tokens": 5}}));
        assert!(l.cost.is_none() && l.calls == 1);
        assert_eq!((super::list("claude-opus-4-1-20250805", 1), super::list("claude-opus-4-20250514", 1)), (None, None));
        assert_eq!((super::list("claude-opus-4-5", 1), super::list("claude-opus-5-5", 1)), (Some((5.0, 0.5, 25.0)), Some((4.0, 0.2, 20.0))));
        assert_eq!((super::list("claude-opus-5-6", 1), super::list("claude-sonnet-5-6", 1)), (Some((4.0, 0.2, 20.0)), Some((2.0, 0.1, 10.0))));
        assert_eq!((super::list("claude-opus-5", 1), super::list("claude-sonnet-5", 1)), (Some((5.0, 0.5, 25.0)), Some((2.0, 0.2, 10.0))), "the older 5 line keeps its own");
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(super::iso_ms("2026-11-30T12:34:54.752Z"), Some(1_796_042_094_752.0));
    }

    /// Where claude keeps a transcript: its project's folder named by the real path (a link resolved), every character but a
    /// letter or digit a dash; nothing for a session or task id that would step out of it.
    #[test]
    fn a_transcript_path_from_a_real_folder() {
        let root = std::env::temp_dir().join(format!("tazuna-tpath-{}", std::process::id()));
        let cwd = root.join("my app.v2");
        std::fs::create_dir_all(&cwd).unwrap();
        let base = std::path::Path::new("/cfg");
        let p = super::transcript_in(base, &cwd.to_string_lossy(), Some("9b95e9b4-d5cb"), "a76a024f").unwrap();
        let real = crate::platform::plain(&std::fs::canonicalize(&cwd).unwrap());
        let folder: String = real.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        assert!(folder.ends_with("-my-app-v2") && !folder.contains('/'), "{folder}");
        assert_eq!(p, base.join("projects").join(&folder).join("9b95e9b4-d5cb").join("subagents").join("agent-a76a024f.jsonl"));
        assert_eq!(super::transcript_in(base, &cwd.to_string_lossy(), Some("../x"), "a1"), None);
        assert_eq!(super::transcript_in(base, &cwd.to_string_lossy(), Some("s1"), "../../a"), None);
        assert_eq!(super::transcript_in(base, "", Some("s1"), "a1"), None);
        std::fs::remove_dir_all(&root).ok();
    }
}
