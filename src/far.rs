//! A conversation of another of the user's computers, shown here (docs/COMPUTERS.md). The window starts a tazuna for it as
//! for any other, only that this one works on nothing: what is done in the conversation goes to the tazuna over there, and
//! the view comes from it. What belongs to this computer (its settings, its usage, its list) is answered here as always.
//!
//! The way there is the phone host's (phone/host/pcs.rs). What was opened here before is kept, so that it can be read while
//! the other computer is away.

use crate::{phone::{host::pcs::{far_dir, keep_far, list_of}, view::{All, Whole}}, session::Session};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Says that a tazuna shows another computer's conversation, and where that works: `@COMPUTER|FOLDER`, or `@COMPUTER|~` for
/// its plain chats.
pub const FAR: &str = "TAZUNA_FAR";
/// The conversations kept of a computer, newest first.
const KEPT: usize = 50;
/// While it runs it is kept this often.
const EACH: Duration = Duration::from_secs(5);
/// After a start, the window's word which conversation it is comes at once; without one it is a new one.
const NEW: Duration = Duration::from_millis(250);

/// A folder's name in two: whose, and where there.
pub fn split(dir: &str) -> Option<(&str, &str)> {
    dir.strip_prefix('@')?.split_once('|')
}

/// What is done in the conversation, there: read, and written (the host there looks at both again, link.rs `may_pc`).
const READS: [&str; 7] = ["models", "complete", "agent", "sub", "review", "diff", "context_info"];
const WRITES: [&str; 13] = ["send", "interrupt", "retry", "model", "effort", "mode", "answer", "undo", "redo", "rewind", "task_stop", "trust", "refresh_model_list"];
/// What only the computer itself does with a conversation of its own. (`pr` and `hook` are asked by the window by itself.)
const THERE: [&str; 13] = ["add_dir", "profile", "fork", "fork_branch", "piece", "git", "allow_root", "worktree_new", "worktree_remove", "create", "create_enable", "create_discard", "new"];
const QUIET: [&str; 3] = ["pr", "hook", "worktrees"];

/// What there is to do after something was heard or asked: lines for the window, and for the host.
#[derive(Default)]
pub struct Out {
    pub window: Vec<Value>,
    pub host: Vec<Value>,
}

/// A message whose files are on their way.
struct Sending {
    text: String,
    draft: Value,
    cmd: Value,
    /// each file as the text names it, and where it lies there once it does
    files: Vec<(String, Option<String>)>,
}

pub struct Far {
    base: PathBuf,
    pc: String,
    dir: String,
    /// the conversation by its name there: one of the list, or a new one's once that is up
    c: Option<String>,
    began: Instant,
    asked_new: bool,
    whole: Whole,
    told: All,
    /// what is said here beside it
    notes: Vec<Value>,
    on: bool,
    may: String,
    name: String,
    /// the window was told that the conversation it wants is there
    resumed: bool,
    sending: Vec<Sending>,
    dirty: bool,
    kept_at: Instant,
    changed: bool,
}

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_string()
}

impl Far {
    /// None: this tazuna works here.
    pub fn new(base: &Path) -> Option<Self> {
        let at = std::env::var(FAR).ok()?;
        Self::of(base, &at)
    }

    fn of(base: &Path, at: &str) -> Option<Self> {
        let (pc, dir) = split(at)?;
        let mut f = Self { base: base.into(), pc: pc.into(), dir: dir.into(), c: None, began: Instant::now(), asked_new: false, whole: Whole::default(), told: All::default(), notes: vec![], on: false,
            may: "write".into(), name: "that computer".into(), resumed: false, sending: vec![], dirty: false, kept_at: Instant::now(), changed: true };
        // (an empty one until it says something: its page is there at once)
        let mut v = Session::new("", "").view();
        (v["cwd"], v["profile"]) = (json!(if dir == "~" { "" } else { dir }), json!(if dir == "~" { "chat" } else { "repo" }));
        f.whole.take(v);
        Some(f)
    }

    /// The host is there, or again: the conversation is asked for (all of it).
    pub fn begin(&self) -> Vec<Value> {
        self.c.iter().map(|c| self.to("open", json!({"c": c, "dir": self.dir}))).collect()
    }

    fn to(&self, what: &str, mut v: Value) -> Value {
        (v["op"], v["do"], v["pc"]) = (json!("far"), json!(what), json!(self.pc));
        v
    }

    /// Something done in the conversation: its answer comes back as `re`, with `req`.
    fn talk(&self, d: Value, req: Value) -> Value {
        self.to("ask", json!({"req": req, "v": {"op": "talk", "c": self.c, "dir": self.dir, "do": d}}))
    }

    fn note(&mut self, t: String) {
        self.notes.push(json!({"kind": "notice", "error": true, "text": t}));
        self.changed = true;
    }

    /// Each pass of the loop: a new conversation is started there once it is clear that it is one, and what changed is kept.
    pub fn pass(&mut self) -> Out {
        let mut out = Out::default();
        if self.c.is_none() && !self.asked_new && self.began.elapsed() > NEW {
            self.asked_new = true;
            out.host.push(self.to("ask", json!({"req": {"new": true}, "v": {"op": "new", "dir": self.dir}})));
        }
        let busy = self.whole.blocks.last().is_some_and(|b| b["kind"] != "done") && self.on;
        if self.dirty && self.kept_at.elapsed() > if busy { EACH } else { Duration::from_millis(500) } {
            (self.dirty, self.kept_at) = (false, Instant::now());
            out.host.extend(self.keep());
        }
        out
    }

    /// It is read here while its computer is away.
    fn keep(&self) -> Option<Value> {
        let id = self.whole.top.get("session_id").and_then(Value::as_str).map(String::from).or_else(|| self.c.clone()).filter(|i| !i.starts_with("new-"))?;
        if self.whole.blocks.is_empty() || self.may == "off" || id == "list" {
            return None;
        }
        keep_far(&self.base, &self.pc, &format!("{id}.json"), &self.whole.all()).ok()?;
        let mut all: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(far_dir(&self.base, &self.pc)).ok()?.flatten().filter(|e| e.file_name() != "list.json")
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        all.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        for (_, p) in all.iter().skip(KEPT) {
            let _ = std::fs::remove_file(p);
        }
        Some(self.to("kept", json!({"c": id})))
    }

    /// The conversation as it was kept, by any of its names.
    fn kept(&self, id: &str) -> Option<Value> {
        let l = list_of(&self.base, &self.pc);
        let row = l["rows"].as_array().into_iter().flatten().find(|r| r["id"] == id);
        let names = row.and_then(|r| r["ids"].as_array()).into_iter().flatten().filter_map(Value::as_str).rev().chain([id]).filter(|n| !n.contains(['/', '\\']));
        names.filter_map(|n| std::fs::read(far_dir(&self.base, &self.pc).join(format!("{n}.json"))).ok()).find_map(|b| serde_json::from_slice(&b).ok())
    }

    /// One of the window's commands. None: it is about this computer, and answered here.
    pub fn op(&mut self, cmd: &Value) -> Option<Out> {
        let op = cmd["op"].as_str()?;
        let mut out = Out::default();
        match op {
            "resume" => {
                let id = text(cmd, "id");
                (self.c, self.asked_new, self.resumed) = (Some(id.clone()), true, false);
                // (what was seen last is there at once; what it is now comes in its place)
                if let Some(v) = self.kept(&id) {
                    self.whole = Whole::default();
                    self.whole.take(v);
                    self.whole.still();
                    self.told = All::default();
                    self.changed = true;
                    self.resumed = true;
                    out.window.push(json!({"type": "resumed", "id": id}));
                }
                out.host.extend(self.begin());
            }
            "full" => (self.told, self.changed) = (All::default(), true),
            "send" => {
                self.changed |= !self.notes.is_empty();
                self.notes.clear();
                let t = text(cmd, "text");
                if let Some(why) = self.shut() {
                    self.note(why);
                    out.window.extend(crate::send_rejected(&cmd["draft"]).or_else(|| Some(json!({"type": "send_rejected", "text": t}))));
                    return Some(out);
                }
                let files: Vec<(String, Option<String>)> = files_of(&t).into_iter().map(|p| (p, None)).collect();
                let n = self.sending.len();
                for (i, (p, _)) in files.iter().enumerate() {
                    out.host.push(self.to("file", json!({"req": {"file": [n, i]}, "f": crate::mcpc::b64url(&crate::phone::seal::random::<12>()).replace(['-', '_'], "x"), "path": p})));
                }
                self.sending.push(Sending { text: t, draft: cmd["draft"].clone(), cmd: cmd.clone(), files });
                out.host.extend(self.go(n));
            }
            // (its own start chooses the model there)
            "model" if cmd["restore"] == true => {}
            "mode" if cmd["mode"] == "full" => self.note(format!("Full is chosen on {} itself.", self.name)),
            _ if READS.contains(&op) || WRITES.contains(&op) => {
                if self.on && self.c.is_some() {
                    let d = if op == "refresh_model_list" { json!({"op": "models"}) } else { cmd.clone() };
                    out.host.push(self.talk(d, json!({"op": op})));
                } else if op == "review" {
                    // (who waits for it is told)
                    out.window.push(json!({"type": "review", "scope": cmd["scope"], "turn": cmd["turn"], "path": cmd["path"], "file": cmd["file"], "text": "", "error": format!("{} cannot be reached now.", self.name)}));
                } else if WRITES.contains(&op) {
                    let why = self.shut().unwrap_or_else(|| format!("{} is still opening this conversation.", self.name));
                    self.note(why);
                }
            }
            _ if THERE.contains(&op) => self.note(format!("That is only done on {} itself.", self.name)),
            _ if QUIET.contains(&op) => {}
            _ => return None,
        }
        Some(out)
    }

    /// Why nothing can be done in it now.
    fn shut(&self) -> Option<String> {
        match (self.on, self.may.as_str()) {
            (_, "off") => Some(format!("{} does not show its chats here any more.", self.name)),
            (false, _) => Some(format!("{} cannot be reached now.", self.name)),
            (_, "read") => Some(format!("{} lets this computer only read.", self.name)),
            _ => None,
        }
    }

    /// Message `n` goes, once its files are there and the conversation is.
    fn go(&mut self, n: usize) -> Option<Value> {
        let s = self.sending.get(n).filter(|s| self.c.is_some() && !s.cmd.is_null() && s.files.iter().all(|f| f.1.is_some()))?;
        let mut t = s.text.clone();
        // (from the end: each is named there, a short name may be a part of a longer one)
        for (here, there) in s.files.iter().rev() {
            if let (Some(at), Some(there)) = (t.rfind(here.as_str()), there) {
                t.replace_range(at..at + here.len(), there);
            }
        }
        let mut d = json!({"op": "send", "text": t, "draft": {"earlier": s.draft["earlier"]}});
        if !s.cmd["agent"].is_null() {
            d["agent"] = s.cmd["agent"].clone();
        }
        self.sending[n].cmd = Value::Null;
        Some(self.talk(d, json!({"send": n})))
    }

    /// Message `n` did not go: back into the box.
    fn back(&mut self, n: usize, why: String) -> Option<Value> {
        let s = self.sending.get_mut(n).filter(|s| !s.text.is_empty())?;
        let (t, draft) = (std::mem::take(&mut s.text), s.draft.take());
        s.cmd = Value::Null;
        self.note(why);
        crate::send_rejected(&draft).or_else(|| Some(json!({"type": "send_rejected", "text": t})))
    }

    /// What the host says: how the other computer stands, the conversation, and answers.
    pub fn hear(&mut self, v: &Value) -> Out {
        let mut out = Out::default();
        match v["t"].as_str() {
            Some("state") => {
                let was = std::mem::replace(&mut self.on, v["on"] == true);
                (self.may, self.name) = (text(v, "may"), text(v, "name"));
                if self.may == "off" {
                    // nothing of it stays here
                    let _ = std::fs::remove_dir_all(far_dir(&self.base, &self.pc));
                    (self.dirty, self.on) = (false, false);
                }
                if was && !self.on {
                    self.whole.still();
                    self.changed = true;
                }
            }
            Some("view") if v["c"].is_string() && v["c"].as_str() == self.c.as_deref() => {
                if !self.whole.hear(v) {
                    out.host.push(self.to("again", json!({"c": self.c, "dir": self.dir})));
                    return out;
                }
                if v["whole"] == true {
                    self.told = All::default();
                }
                if !std::mem::replace(&mut self.resumed, true) {
                    out.window.push(json!({"type": "resumed", "id": self.c}));
                }
                (self.changed, self.dirty) = (true, true);
            }
            Some("said") => out.window.push(v["line"].clone()),
            Some("back") => out.window.push(json!({"type": "send_rejected", "text": v["text"]})),
            Some("lost") => self.note(text(v, "why")),
            Some("re") => {
                let (req, error) = (&v["req"], v["error"].as_str().map(String::from));
                if req["new"] == true {
                    match (v["v"]["c"].as_str(), error) {
                        (Some(c), _) => {
                            self.c = Some(c.into());
                            self.resumed = true;
                            // (written while it started)
                            let n = self.sending.len();
                            out.host.extend((0..n).filter_map(|n| self.go(n)).collect::<Vec<_>>());
                        }
                        (None, why) => {
                            // (tried again with the next message, or once the computer is back)
                            self.asked_new = false;
                            self.began = Instant::now() + Duration::from_secs(5);
                            if let Some(why) = why.filter(|_| self.on) {
                                self.note(why);
                            }
                        }
                    }
                } else if let Some(at) = req["file"].as_array() {
                    let (n, i) = (at[0].as_u64().unwrap_or(0) as usize, at[1].as_u64().unwrap_or(0) as usize);
                    match (v["v"]["path"].as_str(), error) {
                        (Some(p), _) => {
                            if let Some(f) = self.sending.get_mut(n).and_then(|s| s.files.get_mut(i)) {
                                f.1 = Some(p.into());
                            }
                            out.host.extend(self.go(n));
                        }
                        (None, why) => out.window.extend(self.back(n, format!("not sent, its file did not arrive: {}", why.unwrap_or_default()))),
                    }
                } else if let (Some(n), Some(why)) = (req["send"].as_u64(), &error) {
                    out.window.extend(self.back(n as usize, format!("not sent: {why}")));
                } else if let (Some(op), Some(why)) = (req["op"].as_str(), error) {
                    if op == "review" {
                        out.window.push(json!({"type": "review", "text": "", "error": why}));
                    } else {
                        self.note(why);
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// The view for the window, where something changed. `here`: what this tazuna itself said (`Session::view`'s blocks).
    pub fn view(&mut self, here: &Value) -> Option<Value> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        let more: Vec<Value> = here.as_array().into_iter().flatten().filter(|b| b["kind"] == "notice").chain(&self.notes).cloned().collect();
        Some(self.told.line(&self.whole, &more))
    }

    pub fn touch(&mut self) {
        self.changed = true;
    }
}

/// The files at the end of a message, as the window and the terminal put them there: the ones that are on this computer.
fn files_of(t: &str) -> Vec<String> {
    let (mut t, mut files) = (t.trim_end(), vec![]);
    while let Some((rest, p)) = crate::phone::host::last_file(t).filter(|(_, p)| Path::new(p).is_file()) {
        files.push(p.to_string());
        t = rest.trim_end();
    }
    files.reverse();
    files
}

/// The window's lists of the folders of other computers, as those were heard last: as `sessions_reply` answers for the ones
/// here.
pub fn lists(base: &Path, dirs: &[&str]) -> Vec<Value> {
    dirs.iter().filter_map(|d| Some((d, split(d)?))).map(|(d, (pc, at))| {
        let v = list_of(base, pc);
        let folder = if at == "~" { text(&v, "root") } else { at.into() };
        let mut rows: Vec<&Value> = v["rows"].as_array().into_iter().flatten().filter(|r| r["dir"] == folder.as_str()).collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r["at"].as_u64()));
        json!({"dir": d, "folder": d, "projects": [], "counts": {"": rows.len()}, "list": rows.iter().map(|r| json!({"id": r["id"], "first": r["title"], "last_at": r["at"], "messages": r["n"], "handle": null, "model": r["model"], "named": true, "project": null, "pinned": null})).collect::<Vec<_>>()})
    }).collect()
}

/// What a search on another computer found, in this one's words for its folders.
pub fn found(base: &Path, pc: &str, hits: &Value) -> Value {
    let root = text(&list_of(base, pc), "root");
    hits.as_array().into_iter().flatten().map(|h| {
        let mut h = h.clone();
        h["dir"] = json!(if h["dir"] == root.as_str() { format!("@{pc}|~") } else { format!("@{pc}|{}", h["dir"].as_str().unwrap_or_default()) });
        h
    }).collect()
}

#[cfg(test)]
#[path = "far_tests.rs"]
mod tests;
