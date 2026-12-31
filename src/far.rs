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

pub mod list;
pub mod term;

/// Says that a tazuna shows another computer's conversation, and where that works: `@COMPUTER|FOLDER`, or `@COMPUTER|~` for
/// its plain chats.
pub const FAR: &str = "TAZUNA_FAR";
/// The conversations kept of a computer, newest first.
const KEPT: usize = 50;
/// While it runs it is kept this often.
const EACH: Duration = Duration::from_secs(5);
/// What is done before it is known how the other computer stands waits this long; then that one cannot be reached.
const PATIENT: Duration = Duration::from_secs(12);
/// A message is shown here at once, and this long after it arrived there at the most: its conversation shows it by then.
const SEEN: Duration = Duration::from_millis(500);
/// After a start, the window's word which conversation it is comes at once; without one it is a new one.
const NEW: Duration = Duration::from_millis(250);

/// A folder's name in two: whose, and where there.
pub fn split(dir: &str) -> Option<(&str, &str)> {
    dir.strip_prefix('@')?.split_once('|')
}

/// What is done in the conversation, there: read, and written (the host there looks at both again, link.rs `may_pc`).
const READS: [&str; 9] = ["models", "seller_costs", "seller_facts", "complete", "agent", "sub", "review", "diff", "context_info"];
const WRITES: [&str; 14] = ["send", "interrupt", "go_on", "retry", "model", "effort", "mode", "answer", "undo", "redo", "rewind", "task_stop", "make", "refresh_model_list"];
/// What only the computer itself does with a conversation of its own. (`pr` and `hook` are asked by the window by itself.)
const THERE: [&str; 15] = ["trust", "allow_checks", "add_dir", "profile", "fork", "fork_branch", "piece", "git", "allow_root", "worktree_new", "worktree_remove", "create", "create_enable", "create_discard", "new"];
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
    /// the messages of the conversation when it was sent; when it arrived there
    after: usize,
    there: Option<Instant>,
    /// what it is called there, so that it is not done twice
    once: Option<String>,
}

pub struct Far {
    base: PathBuf,
    pc: String,
    dir: String,
    /// the conversation by its name there: one of the list, or a new one's once that is up
    c: Option<String>,
    began: Instant,
    asked_new: bool,
    /// it could not be started
    failed: bool,
    whole: Whole,
    told: All,
    /// what is said here beside it
    notes: Vec<Value>,
    /// this host was asked for the conversation
    begun: bool,
    /// None: not heard yet since the host is there
    on: Option<bool>,
    since: Instant,
    may: String,
    name: String,
    /// what was done before that, or before a new conversation was up there; what no answer came to so far (a host that ends
    /// meanwhile is told again: `once` keeps it from being done twice)
    held: Vec<Value>,
    open: Vec<Value>,
    /// the window was told that the conversation it wants is there
    resumed: bool,
    sending: Vec<Sending>,
    /// a message that may have arrived there, and what it was called: the same one again is not done twice
    unsure: Option<(String, String)>,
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
        let name = crate::sync::computers(base).and_then(|k| k.all.iter().find(|c| c["id"] == pc).map(|c| text(c, "name"))).unwrap_or_else(|| "That computer".into());
        let mut f = Self { base: base.into(), pc: pc.into(), dir: dir.into(), c: None, began: Instant::now(), asked_new: false, failed: false, whole: Whole::default(), told: All::default(), notes: vec![], begun: false, on: None, since: Instant::now(),
            may: "write".into(), name, held: vec![], open: vec![], resumed: false, sending: vec![], unsure: None, dirty: false, kept_at: Instant::now(), changed: true };
        // (an empty one until it says something: its page is there at once)
        let mut v = Session::new("", "").view();
        (v["cwd"], v["profile"]) = (json!(if dir == "~" { "" } else { dir }), json!(if dir == "~" { "chat" } else { "repo" }));
        f.whole.take(v);
        Some(f)
    }

    /// The host is there, or again: the conversation is asked for (all of it), and what it had no answer to.
    pub fn begin(&mut self) -> Vec<Value> {
        self.begun = true;
        self.c.iter().map(|c| self.to("open", json!({"c": c, "dir": self.dir}))).chain(self.open.iter().cloned()).collect()
    }

    fn to(&self, what: &str, mut v: Value) -> Value {
        (v["op"], v["do"], v["pc"]) = (json!("far"), json!(what), json!(self.pc));
        v
    }

    /// Asks there: the answer comes back as `re`, with `req`.
    fn ask(&mut self, mut v: Value, req: Value) -> Value {
        if v["once"].is_null() {
            v["once"] = json!(crate::mcpc::b64url(&crate::phone::seal::random::<9>()));
        }
        let v = self.to("ask", json!({"req": req, "v": v}));
        self.open.push(v.clone());
        v
    }

    /// The conversation shown here, by its name on `pc`, where it is one of its.
    pub fn here(&self, pc: &str) -> Value {
        json!(self.c.as_ref().filter(|_| self.pc == pc))
    }

    /// Something done in the conversation.
    fn talk(&mut self, d: Value, req: Value) -> Value {
        self.ask(json!({"op": "talk", "c": self.c, "dir": self.dir, "do": d}), req)
    }

    /// A conversation that was new has a name of its own by now, and its computer knows no other once tazuna started again
    /// there.
    fn renamed(&mut self) -> bool {
        let id = self.whole.top.get("session_id").and_then(Value::as_str).filter(|i| !i.is_empty()).map(String::from);
        let Some(id) = id.filter(|_| self.c.as_ref().is_some_and(|c| c.starts_with("new-"))) else { return false };
        self.c = Some(id);
        true
    }

    fn note(&mut self, t: String) {
        self.notes.push(json!({"kind": "notice", "error": true, "text": t}));
        self.changed = true;
    }

    /// Each pass of the loop (`up`: the host is there): a new conversation is started there once it is clear that it is one,
    /// what waited goes, and what changed is kept.
    pub fn pass(&mut self, up: bool) -> Out {
        let mut out = Out::default();
        if !up && std::mem::take(&mut self.begun) {
            (self.on, self.since) = (None, Instant::now());
        }
        if self.on.is_none() && self.since.elapsed() > PATIENT {
            self.on = Some(false);
            self.whole.still();
            self.changed = true;
        }
        if up && self.c.is_none() && !self.asked_new && self.began.elapsed() > NEW {
            self.asked_new = true;
            out.host.push(self.ask(json!({"op": "new", "dir": self.dir}), json!({"new": true})));
        }
        if !self.held.is_empty() && !self.waits() {
            for cmd in std::mem::take(&mut self.held) {
                let o = self.op(&cmd).unwrap_or_default();
                out.window.extend(o.window);
                out.host.extend(o.host);
            }
        }
        // (a message that arrived is in the conversation by now)
        let seen = self.prompts();
        for m in self.sending.iter_mut().filter(|m| m.there.is_some_and(|t| t.elapsed() > SEEN || seen > m.after)) {
            m.text.clear();
            m.there = None;
            self.changed = true;
        }
        let busy = self.whole.blocks.last().is_some_and(|b| b["kind"] != "done") && self.on == Some(true);
        if self.dirty && self.kept_at.elapsed() > if busy { EACH } else { Duration::from_millis(500) } {
            (self.dirty, self.kept_at) = (false, Instant::now());
            out.host.extend(self.keep());
        }
        out
    }

    /// Whether it is too early to say what becomes of something that is done now.
    fn waits(&self) -> bool {
        self.on.is_none() || self.on == Some(true) && self.c.is_none() && self.may != "off"
    }

    fn prompts(&self) -> usize {
        self.whole.blocks.iter().filter(|b| b["kind"] == "prompt").count()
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
        if op == "send" && !self.notes.is_empty() {
            self.notes.clear();
            self.changed = true;
        }
        if self.waits() && (READS.contains(&op) || WRITES.contains(&op) || op == "pic") && cmd["restore"] != true && cmd["mode"] != "full" {
            // (a new one that could not be started there is tried again with the next message)
            if op == "send" && std::mem::take(&mut self.failed) {
                (self.asked_new, self.began) = (false, Instant::now());
            }
            self.changed |= op == "send";
            self.held.push(cmd.clone());
            return Some(out);
        }
        match op {
            "resume" => {
                let id = text(cmd, "id");
                // (a new one, there already or asked for a moment before, is not wanted any more)
                let was = self.c.replace(id.clone()).filter(|c| *c != id && self.begun);
                out.host.extend(was.map(|c| self.to("close", json!({"c": c}))));
                (self.asked_new, self.failed, self.resumed) = (true, false, false);
                self.open.retain(|o| o["req"]["new"] != true);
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
                // (else once the host is there: `begin`)
                if self.begun {
                    out.host.extend(self.begin());
                }
            }
            "full" => (self.told, self.changed) = (All::default(), true),
            "send" => {
                let t = text(cmd, "text");
                if let Some(why) = self.shut() {
                    self.note(why);
                    out.window.extend(crate::send_rejected(&cmd["draft"]).or_else(|| Some(json!({"type": "send_rejected", "text": t}))));
                    return Some(out);
                }
                let files: Vec<(String, Option<String>)> = files_of(&t).into_iter().map(|p| (p, None)).collect();
                let (n, again) = (self.sending.len(), self.unsure.take().filter(|u| u.0 == t).map(|u| u.1));
                for (i, (p, _)) in files.iter().enumerate() {
                    let f = self.to("file", json!({"req": {"file": [n, i]}, "f": crate::mcpc::b64url(&crate::phone::seal::random::<12>()).replace(['-', '_'], "x"), "path": p}));
                    self.open.push(f.clone());
                    out.host.push(f);
                }
                self.sending.push(Sending { text: t, draft: cmd["draft"].clone(), cmd: cmd.clone(), files, after: self.prompts(), there: None, once: again });
                self.changed = true;
                out.host.extend(self.go(n));
            }
            // (its own start chooses the model there)
            "model" if cmd["restore"] == true => {}
            "mode" if cmd["mode"] == "full" => self.note(format!("Full is chosen on {} itself.", self.name)),
            // a picture that the conversation shows, a piece at a time
            "pic" => {
                let req = json!({"pic": cmd["req"]});
                match self.on == Some(true) {
                    true => out.host.push(self.ask(json!({"op": "pic", "c": self.c, "path": cmd["path"], "at": cmd["at"]}), req)),
                    false => out.window.push(json!({"type": "pic", "req": cmd["req"], "ok": false, "error": format!("{} cannot be reached now.", self.name)})),
                }
            }
            _ if READS.contains(&op) || WRITES.contains(&op) => {
                if self.on == Some(true) {
                    let d = if op == "refresh_model_list" { json!({"op": "models"}) } else { cmd.clone() };
                    // (which one could not be looked at is said with why)
                    let req = match op {
                        "review" => json!({"op": op, "scope": cmd["scope"], "file": cmd["file"]}),
                        "seller_costs" | "seller_facts" => json!({"op": op, "req": cmd["req"]}),
                        _ => json!({"op": op}),
                    };
                    out.host.push(self.talk(d, req));
                } else if op == "review" {
                    // (who waits for it is told)
                    out.window.push(json!({"type": "review", "scope": cmd["scope"], "turn": cmd["turn"], "path": cmd["path"], "file": cmd["file"], "text": "", "error": format!("{} cannot be reached now.", self.name)}));
                } else if op.starts_with("seller_") {
                    out.window.push(no_sellers(op, &cmd["req"], &format!("{} cannot be reached now.", self.name)));
                } else if WRITES.contains(&op) {
                    let why = self.shut().unwrap_or_default();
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
        match (self.on == Some(true), self.may.as_str()) {
            (_, "off") => Some(format!("{} does not show its chats here any more.", self.name)),
            (false, _) => Some(format!("{} cannot be reached now.", self.name)),
            (_, "read") => Some(format!("{} lets this computer only read.", self.name)),
            _ => None,
        }
    }

    /// Message `n` goes, once its files are there and the conversation is.
    fn go(&mut self, n: usize) -> Option<Value> {
        let s = self.sending.get(n).filter(|s| !s.cmd.is_null() && s.files.iter().all(|f| f.1.is_some()))?;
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
        let v = self.ask(json!({"op": "talk", "c": self.c, "dir": self.dir, "do": d, "once": self.sending[n].once}), json!({"send": n}));
        self.sending[n].once = v["v"]["once"].as_str().map(String::from);
        Some(v)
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
                // (null: it is being called)
                let was = self.on == Some(true);
                self.on = v["on"].as_bool().or(self.on);
                (self.may, self.name) = (text(v, "may"), text(v, "name"));
                if self.may == "off" {
                    // nothing of it stays here
                    let _ = std::fs::remove_dir_all(far_dir(&self.base, &self.pc));
                    (self.dirty, self.on) = (false, Some(false));
                }
                if was && self.on == Some(false) {
                    self.whole.still();
                    self.changed = true;
                } else if !was && self.on == Some(true) && std::mem::take(&mut self.failed) {
                    (self.asked_new, self.began) = (false, Instant::now());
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
            Some("back") => {
                // (it is in the box again, not in the conversation)
                self.sending.iter_mut().for_each(|m| if m.there.take().is_some() { m.text.clear() });
                self.changed = true;
                out.window.push(json!({"type": "send_rejected", "text": v["text"]}));
            }
            Some("lost") => {
                let old = self.c.clone();
                if self.renamed() {
                    // (what was asked by the old name is answered with no, and a message is back in the box)
                    out.host.extend([self.to("close", json!({"c": old})), self.to("open", json!({"c": self.c, "dir": self.dir}))]);
                } else {
                    self.note(text(v, "why"));
                }
            }
            Some("re") => {
                let (req, error) = (&v["req"], v["error"].as_str().map(String::from));
                if let Some(i) = self.open.iter().position(|o| o["req"] == *req) {
                    self.open.remove(i);
                }
                if req["new"] == true {
                    match (v["v"]["c"].as_str(), error) {
                        // (one of the list was chosen meanwhile: that one stays, and the empty one ends there)
                        (new, _) if self.c.is_some() => out.host.extend(new.filter(|c| self.c.as_deref() != Some(c)).map(|c| self.to("close", json!({"c": c})))),
                        // (what was written while it started goes now: `pass`)
                        (Some(c), _) => (self.c, self.resumed) = (Some(c.into()), true),
                        (None, why) => {
                            self.failed = true;
                            for cmd in std::mem::take(&mut self.held).into_iter().filter(|c| c["op"] == "send") {
                                out.window.push(crate::send_rejected(&cmd["draft"]).unwrap_or_else(|| json!({"type": "send_rejected", "text": cmd["text"]})));
                            }
                            self.note(why.unwrap_or_default());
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
                } else if req["pic"].is_u64() {
                    out.window.push(json!({"type": "pic", "req": req["pic"], "ok": error.is_none(), "error": error, "part": v["v"]}));
                } else if let Some(n) = req["send"].as_u64() {
                    match error {
                        // (no answer: it may be there all the same)
                        Some(_) if v["went"] == true => {
                            self.unsure = self.sending.get(n as usize).and_then(|m| Some((m.text.clone(), m.once.clone()?)));
                            let why = format!("{} went away before it could answer. Look whether your message arrived there before you send it again.", self.name);
                            out.window.extend(self.back(n as usize, why));
                        }
                        Some(why) => out.window.extend(self.back(n as usize, format!("not sent: {why}"))),
                        None => if let Some(m) = self.sending.get_mut(n as usize) {
                            m.there = Some(Instant::now());
                        },
                    }
                } else if let (Some(op), Some(why)) = (req["op"].as_str(), error) {
                    if op == "review" {
                        out.window.push(json!({"type": "review", "scope": req["scope"], "file": req["file"], "text": "", "error": why}));
                    } else if op.starts_with("seller_") {
                        // (an older tazuna there: it is said in the list of sellers, not in the conversation)
                        out.window.push(no_sellers(op, &req["req"], &format!("{} cannot tell yet what is known of its sellers. Update tazuna there.", self.name)));
                    } else {
                        self.note(why);
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// The view for the window, where something changed. `here`: what this tazuna itself said (`Session::view`'s blocks): its
    /// errors, not the model and mode it would run on.
    pub fn view(&mut self, here: &Value) -> Option<Value> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        let more: Vec<Value> = self.sent().into_iter().chain(here.as_array().into_iter().flatten().filter(|b| b["kind"] == "notice" && b["error"] == true).chain(&self.notes).cloned()).collect();
        Some(self.told.line(&self.whole, &more))
    }

    /// The same for the terminal, which keeps apart what is said here: the view, and what goes behind it.
    fn said(&mut self) -> Option<(Value, Vec<Value>)> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        let more = self.sent().into_iter().chain(self.notes.iter().cloned()).collect();
        Some((self.told.line(&self.whole, &[]), more))
    }

    /// The messages on their way: each is there at once, not only once it was there and back.
    fn sent(&self) -> Vec<Value> {
        let sent = self.sending.iter().filter(|m| !m.text.is_empty()).map(|m| &m.text).map(|t| json!({"kind": "prompt", "text": t}));
        let held = self.held.iter().filter(|c| c["op"] == "send").map(|c| json!({"kind": "prompt", "text": c["text"]}));
        sent.chain(held).collect()
    }

    pub fn touch(&mut self) {
        self.changed = true;
    }
}

/// The answer to the window's list of sellers when none comes from there.
fn no_sellers(op: &str, req: &Value, why: &str) -> Value {
    json!({"type": op, "req": req, "ok": false, "costs": null, "waits": null, "facts": null, "done": true, "error": why})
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

/// A folder as its computer's list writes it: on Windows with forward slashes (platform.rs `plain`), whoever asks.
fn listed(at: &str) -> String {
    if at.as_bytes().get(1) == Some(&b':') || at.starts_with(r"\\") { at.replace('\\', "/") } else { at.into() }
}

/// The window's lists of the folders of other computers, as those were heard last: as `sessions_reply` answers for the ones
/// here.
pub fn lists(base: &Path, dirs: &[&str]) -> Vec<Value> {
    dirs.iter().filter_map(|d| Some((d, split(d)?))).map(|(d, (pc, at))| {
        let v = list_of(base, pc);
        let folder = if at == "~" { text(&v, "root") } else { listed(at) };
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
