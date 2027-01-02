//! A conversation of another of the user's computers on the terminal's screen (main.rs `run_live`). The terminal's own
//! stays open behind it and goes on working: at the top of each pass of the loop its session, its message box and its place
//! are the loop's own, and before anything is drawn or typed the other one takes their place (`Away::show`).

use super::{Far, Out, list::{ago, short_name}, text};
use crate::{Choosing, Picker, PickerIndex, editor::{self, Editor}, models, phone::door::Door, session::{self, Block, Came, On, Session}, ui::{self, View}};
use ratatui::crossterm::event::KeyCode;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// An agent's conversation that is open is asked for again so often while the agent runs.
const AGAIN: Duration = Duration::from_millis(1500);
/// A mode just picked is shown until the other computer says it.
const MODE: Duration = Duration::from_secs(3);
/// tazuna's commands that are about this computer or this screen: they do what they always do. (`exit`, `quit`: main.rs.)
const HERE: [&str; 14] = ["keys", "help", "?", "vim", "copy", "usage", "changelog", "update", "upgrade", "sync", "phone", "automations", "exit", "quit"];
/// The ones that are done there, beside what the agent there takes.
const THERE: [&str; 10] = ["back", "diff", "effort", "mode", "model", "new", "open", "resume", "rewind", "terminal"];

/// What the message box and the transcript of a conversation hold, while the other one is on screen.
#[derive(Default)]
struct Place {
    input: String,
    cursor: usize,
    select: Option<(usize, usize)>,
    menu: Vec<(String, String)>,
    menu_sel: usize,
    hints: Vec<String>,
    changed: Vec<ui::Changed>,
    scroll: usize,
    open: HashSet<usize>,
    questions: Option<ui::ask::Questions>,
    last_here: Option<(String, String)>,
    cant_run: Option<ui::CantRun>,
    since_ms: f64,
}

/// An agent's conversation, opened from the list of tasks.
struct Sub {
    call: String,
    title: String,
    s: Session,
    came: Came,
    asked: Instant,
    /// it ran when it was asked for last: its end is still to come
    ran: bool,
    /// the main transcript's scroll and what was open in it
    place: (usize, HashSet<usize>),
}

/// The loop's part of a key.
pub struct Key {
    pub code: KeyCode,
    pub ctrl: bool,
    /// with alt or cmd held
    pub other: bool,
    /// a question takes its answer from it (main.rs `answer_key_counts`), by how long it has been on screen
    pub since_key: Option<Duration>,
    pub page: usize,
    /// vim mode types a letter, and esc is its own
    pub inserts: bool,
    /// the clipboard is being read, and esc lets go of it
    pub clip: bool,
}

impl Key {
    /// A letter that may have answered a question: one pressed twice is no draft (main.rs `after_answer`).
    pub fn answers(&self) -> bool {
        matches!(self.code, KeyCode::Char('y' | 'a' | 'n'))
    }
}

/// What a key or a message did.
#[derive(Debug, PartialEq)]
pub enum Did {
    /// the terminal does with it what it always does
    Not,
    Yes,
    /// back to the terminal's own conversation
    Back,
    Resume(String),
    New,
    /// a terminal on that computer
    Shell,
}

pub struct Away {
    far: Far,
    pub pc: String,
    s: Session,
    ed: Editor,
    place: Place,
    shown: bool,
    came: Came,
    up: bool,
    now_ms: f64,
    seen: u64,
    /// the view without its blocks: what asks, the tasks, where it can go back to
    top: Value,
    names: Vec<(String, String)>,
    files: Vec<String>,
    named: bool,
    /// the box as the menu was made for it
    typed: Option<String>,
    /// the question in front, since when, and whether "allow once" is chosen; the one that was just answered
    asked: Option<(Value, Instant)>,
    confirm: bool,
    answered: Value,
    mode: Option<(String, Instant)>,
    tasks: Option<usize>,
    began: HashMap<String, Instant>,
    sub: Option<Sub>,
    rewind: Option<usize>,
    /// the files that changed there as that computer counts them, each one's diff by its git once it was asked for, and the
    /// ones that are asked for since something changed
    told: HashSet<String>,
    diffs: HashMap<String, Vec<String>>,
    diffs_asked: HashSet<String>,
    recount: bool,
    /// an answer came that is on the screen
    drew: bool,
    /// `/model` or `/effort` (true) waits for the list of models there
    wants: Option<bool>,
    /// a terminal there was asked for, and its user has not answered
    shell: bool,
    /// the page that is on its way, by the question's number, and the pages this conversation made (`/open`)
    page: (u64, String),
    made: Vec<String>,
    pick: Option<Picker>,
    out: Vec<Value>,
    back: Vec<String>,
}

/// What opens as a page, as in the window (desktop/src/lib/farpages.tsx).
fn is_page(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, e)| ["html", "htm", "xhtml", "svg", "pdf"].contains(&e.to_lowercase().as_str()))
}

/// A port or an address of a computer's own: as "localhost:PORT", and the path.
fn server(typed: &str) -> Option<(String, String)> {
    let t = typed.trim();
    if (2..=5).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()) {
        return Some((format!("localhost:{t}"), "/".into()));
    }
    let t = t.strip_prefix("http://").or_else(|| t.strip_prefix("https://")).unwrap_or(t);
    let (host, rest) = t.split_at(t.find(['/', '?', '#']).unwrap_or(t.len()));
    let path = if rest.starts_with('/') { rest.to_string() } else { format!("/{rest}") };
    let port = ["localhost", "127.0.0.1", "0.0.0.0", "[::1]"].iter().find_map(|h| host.strip_prefix(h))?;
    match port.strip_prefix(':') {
        Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => Some((format!("localhost:{p}"), path)),
        None if port.is_empty() => Some(("localhost:80".into(), path)),
        _ => None,
    }
}

fn notice(t: &str) -> Value {
    json!({"kind": "notice", "error": false, "text": t})
}

impl Away {
    /// Opens `dir` (`@ID|PATH`) there: conversation `id`, or a new one. `ed`: an empty box with the history in it.
    pub fn open(base: &Path, dir: &str, id: Option<&str>, ed: Editor, since_ms: f64) -> Option<Self> {
        let mut far = Far::of(base, dir)?;
        let mut a = Out::default();
        if let Some(id) = id {
            a = far.op(&json!({"op": "resume", "id": id}))?;
        }
        far.changed = true;
        let pc = far.pc.clone();
        Some(Self { far, pc, s: Session::new("", ""), ed, place: Place { since_ms, ..Default::default() }, shown: false, came: Came::default(), up: false, now_ms: since_ms, seen: 0, top: Value::Null, names: vec![], files: vec![], named: false, typed: None, asked: None, confirm: false,
            answered: Value::Null, mode: None, tasks: None, began: HashMap::new(), sub: None, rewind: None, told: HashSet::new(), diffs: HashMap::new(), diffs_asked: HashSet::new(), recount: false, drew: false, wants: None, shell: false, page: (0, String::new()), made: vec![], pick: None, out: a.host, back: vec![] })
    }

    pub fn name(&self) -> String {
        short_name(&self.far.name)
    }

    /// Whether it is conversation `id` of folder `dir`.
    pub fn shows(&self, dir: &str, id: Option<&str>) -> bool {
        self.folder() == dir && id.is_some() && self.far.c.as_deref() == id
    }

    /// Something said here under the conversation, until the next message.
    pub fn say(&mut self, t: &str) {
        self.far.notes.push(notice(t));
        self.far.changed = true;
    }

    fn no(&mut self, t: String) {
        self.far.note(t);
    }

    /// The other computer's on screen (`on`), or the terminal's own.
    pub fn show(&mut self, on: bool, s: &mut Session, ed: &mut Editor, v: &mut View) {
        if std::mem::replace(&mut self.shown, on) == on {
            return;
        }
        std::mem::swap(&mut self.s, s);
        std::mem::swap(&mut self.ed, ed);
        let p = &mut self.place;
        (std::mem::swap(&mut p.input, &mut v.input), std::mem::swap(&mut p.cursor, &mut v.cursor), std::mem::swap(&mut p.select, &mut v.select));
        (std::mem::swap(&mut p.menu, &mut v.menu), std::mem::swap(&mut p.menu_sel, &mut v.menu_sel), std::mem::swap(&mut p.hints, &mut v.hints));
        (std::mem::swap(&mut p.changed, &mut v.changed), std::mem::swap(&mut p.scroll, &mut v.scroll), std::mem::swap(&mut p.open, &mut v.open));
        (std::mem::swap(&mut p.questions, &mut v.questions), std::mem::swap(&mut p.last_here, &mut v.last_here), std::mem::swap(&mut p.cant_run, &mut v.cant_run));
        std::mem::swap(&mut p.since_ms, &mut v.since_ms);
    }

    /// The message box on screen, while the loop has its own in hand.
    pub fn box_shown(&mut self) -> &mut Editor {
        &mut self.ed
    }

    /// What is drawn: the conversation, or an agent's of it.
    pub fn drawn<'a>(&'a self, s: &'a Session) -> &'a Session {
        self.sub.as_ref().map_or(s, |x| &x.s)
    }

    fn take(&mut self, o: Out) {
        self.out.extend(o.host);
        o.window.iter().for_each(|v| self.line(v));
    }

    fn send(&mut self, cmd: Value) {
        if let Some(o) = self.far.op(&cmd) {
            self.take(o);
        }
    }

    /// News of the host's (`tazuna_far`).
    pub fn hear(&mut self, v: &Value) {
        let o = self.far.hear(v);
        self.take(o);
    }

    /// A terminal there: whether it may be opened now. Else what is in its way is said, or its user asked (`ask`).
    pub fn shell(&mut self, c: Option<&Value>, ask: impl FnOnce(Value)) -> bool {
        let (n, null) = (self.name(), Value::Null);
        let c = c.unwrap_or(&null);
        self.shell = false;
        match (c["term"].as_str(), c["may"].as_str()) {
            _ if c["on"] != true => self.no(format!("{n} is offline. A terminal opens there once it is back.")),
            (_, Some("read")) => self.no(format!("{n} lets this computer only read. More is chosen there: in Settings, Sync, or under /resume.")),
            (None, _) => self.no(format!("First update tazuna on {n}. The one there has no terminal to give yet.")),
            (Some("yes"), _) => return true,
            (term, _) => {
                self.shell = true;
                if term != Some("asks") {
                    ask(json!({"op": "computers", "do": "term", "id": self.pc}));
                }
                self.say(&format!("Say yes on {n}: tazuna there asks whether this computer may have a terminal. What you type in it runs there, as you."));
            }
        }
        false
    }

    /// What became of that question.
    pub fn shell_said(&mut self, c: Option<&Value>) {
        let Some(c) = c.filter(|_| self.shell) else { return };
        match (c["term"].as_str(), c["term_note"].as_str().filter(|n| !n.is_empty())) {
            (Some("yes"), _) => self.say(&format!("{} said yes. /terminal opens it.", self.name())),
            (_, Some(why)) => self.no(session::shown(why, 200)),
            _ => return,
        }
        self.shell = false;
    }

    /// `/open`: a page of that computer's in the browser here: a file, a port, an address there. Nothing named: what there is.
    fn open_page(&mut self, what: &str) {
        self.page = (self.page.0 + 1, what.into());
        let mut v = json!({"op": "computers", "id": self.pc, "req": self.page.0});
        match server(what) {
            _ if what.is_empty() => v["do"] = json!("servers"),
            Some((at, path)) => (v["do"], v["server"], v["path"]) = (json!("page"), json!(at), json!(path)),
            None => (v["do"], v["dir"], v["file"], v["c"]) = (json!("page"), json!(self.folder()), json!(what), json!(self.far.c)),
        }
        self.out.push(v);
    }

    /// The answer to that: an address for the browser here.
    pub fn page_said(&mut self, v: &Value) -> Option<String> {
        if v["req"] != self.page.0 {
            return None;
        }
        let n = self.name();
        if let Some(e) = v["error"].as_str() {
            self.no(session::shown(e, 300));
        } else if let Some(all) = v["servers"].as_array() {
            let runs: Vec<String> = all.iter().filter_map(|s| Some(match s["what"].as_str().unwrap_or_default() { "" => s["port"].to_string(), w => format!("{} ({})", s["port"].as_u64()?, session::shown(w, 40)) })).collect();
            let list = |what: &str, l: &[String]| if l.is_empty() { String::new() } else { format!("\n{what}: {}", l.join(", ")) };
            self.say(&format!("/open FILE or PORT shows it in your browser, live from {n}.{}{}", list("Pages made here", &self.made.clone()), list("Runs there", &runs)));
        }
        v["url"].as_str().map(|u| {
            self.say(&format!("{} is open in your browser, live from {n}.", session::shown(&self.page.1.clone(), 100)));
            u.to_string()
        })
    }

    /// A link that was clicked: an address of that computer's own is opened from there ("localhost" here is this one).
    /// None: it is the web's.
    pub fn link(&mut self, url: &str) -> Option<String> {
        server(url)?;
        self.open_page(url);
        Some(format!("opening {url} from {}", self.name()))
    }

    /// A changed file that was chosen: a page opens here; anything else is only there.
    pub fn file(&mut self, path: &str) -> String {
        if is_page(path) {
            self.open_page(path);
            return format!("opening {} from {}", path.rsplit(['/', '\\']).next().unwrap_or(path), self.name());
        }
        format!("that file is on {}", self.name())
    }

    /// What an op there was answered with, as the window gets it.
    fn line(&mut self, v: &Value) {
        self.drew = true;
        match v["type"].as_str() {
            Some("send_rejected") => self.back.push(text(v, "text")),
            Some("complete") => {
                self.names = v["commands"].as_array().into_iter().flatten().filter_map(|c| Some((c[0].as_str()?.trim_start_matches('/').to_string(), c[1].as_str()?.to_string()))).collect();
                self.files = v["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).collect();
                self.typed = None;
            }
            Some("models") => if let Some(effort) = self.wants.take() {
                self.pick = Some(picker(v, effort));
                if effort && self.pick.as_ref().is_some_and(|p| p.effort_at.is_none()) {
                    self.pick = None;
                    let t = format!("{} has no effort levels to choose from", ui::model_short(&text(&self.top, "model")));
                    self.say(&t);
                }
            },
            Some("agent") => if let Some(x) = self.sub.as_mut().filter(|x| v["call"] == x.call.as_str()) {
                // (the line over it is this screen's own)
                let (mut w, from) = (v["view"].clone(), v["from"].as_u64().unwrap_or(0));
                if from == 0 && let Some(b) = w["blocks"].as_array_mut() {
                    b.insert(0, notice(&x.title));
                }
                w["from"] = json!(if from == 0 { 0 } else { from + 1 });
                x.s.take_view(&w, &[], &mut x.came, self.now_ms);
            },
            Some("review") => if let Some(f) = v["file"].as_str() {
                let left_out = v["files"][0]["left_out"].is_u64().then(|| (v["files"][0]["added"].as_u64().unwrap_or(0), v["files"][0]["removed"].as_u64().unwrap_or(0)));
                match (v["error"].as_str(), text(v, "text")) {
                    (Some(why), _) => drop(self.diffs.insert(f.into(), vec![why.into()])),
                    // (it is in the last commit by now: what the tools wrote stays, where they did)
                    (_, t) if t.is_empty() && left_out.is_none() => drop(self.diffs.insert(f.into(), vec![])),
                    (_, t) => drop(self.diffs.insert(f.into(), crate::changes::lines(&t, left_out))),
                }
                self.changed();
            },
            _ => {}
        }
    }

    /// Each pass of the loop, with the terminal's own conversation in the loop's hands: what goes to the host, and what came
    /// of it. Whether there is something new to draw; the question that just came; a picker that opens.
    pub fn pass(&mut self, door: &mut Option<Door>, tx: &Sender<Value>, seen: Option<u64>, now_ms: f64) -> (bool, Option<String>, Option<Picker>) {
        (self.seen, self.now_ms) = (seen.unwrap_or(self.seen), now_ms);
        let up = door.as_ref().is_some_and(Door::met);
        if up && !std::mem::replace(&mut self.up, true) {
            let v = self.far.begin();
            self.out.extend(v);
        }
        self.up = up;
        let o = self.far.pass(up);
        self.take(o);
        let on = self.far.on == Some(true);
        if on && !self.named && self.far.c.is_some() {
            self.named = true;
            self.send(json!({"op": "complete"}));
        }
        if let Some(call) = self.sub.as_ref().filter(|x| on && x.asked.elapsed() > AGAIN).map(|x| x.call.clone()) {
            let runs = self.running(&call);
            if self.sub.iter_mut().any(|x| { x.asked = Instant::now(); std::mem::replace(&mut x.ran, runs) || runs }) {
                self.send(json!({"op": "agent", "call": call}));
            }
        }
        if let Some(d) = door {
            self.out.drain(..).for_each(|v| d.pcs(v, tx));
        }
        for t in std::mem::take(&mut self.back) {
            self.ed.untake(t);
        }
        let mut news = std::mem::take(&mut self.drew);
        if let Some((mut v, beside)) = self.far.said() {
            news = true;
            self.s.take_view(&v, &beside, &mut self.came, now_ms);
            let wrote = |b: &Value| b["running"] != true && matches!(b["name"].as_str().map(ui::short_name), Some("edit" | "write" | "Edit" | "Write" | "MultiEdit" | "NotebookEdit"));
            let wrote = v["from"] == 0 || v["blocks"].as_array().is_some_and(|b| b.iter().any(wrote));
            v.as_object_mut().map(|o| ["blocks", "calls", "subagents"].iter().for_each(|k| drop(o.remove(*k))));
            let was = std::mem::replace(&mut self.top, v);
            if wrote || ["files", "changes"].iter().any(|k| was[*k] != self.top[*k]) {
                self.diffs_asked.clear();
                self.changed();
            }
        }
        if self.recount {
            self.changed();
        }
        let on = self.on();
        if self.s.on.as_ref() != Some(&on) {
            (self.s.on, news) = (Some(on), true);
        }
        (news, self.question(), self.pick.take())
    }

    /// The files this conversation changed: as its computer counts them, and what the agent's tools wrote beside those. None
    /// is looked for here (main.rs `diff_of`): each has something to say in place of its diff until that comes.
    fn changed(&mut self) {
        // (while it is on screen the terminal's own list is in its place: the next pass)
        self.recount = self.shown;
        if self.shown {
            return;
        }
        let name = self.name();
        // (a terminal there has its own list; a window a list for each turn)
        let files: Vec<&Value> = self.list("files").collect();
        let files = if files.is_empty() { self.list("changes").filter(|t| t["undone"] != true).flat_map(|t| t["files"].as_array().into_iter().flatten()).collect() } else { files };
        let mut all: Vec<ui::Changed> = vec![];
        for f in files {
            let (path, added, removed) = (text(f, "path"), f["added"].as_u64().unwrap_or(0), f["removed"].as_u64().unwrap_or(0));
            match all.iter_mut().find(|c| c.path == path) {
                Some(c) => (c.added, c.removed) = (c.added + added, c.removed + removed),
                None => all.push(ui::Changed { path, from: None, added, removed, diff: None }),
            }
        }
        self.told = all.iter().map(|c| c.path.clone()).collect();
        for mut w in ui::written_by_tools(&self.s, &[]) {
            if let Some(d) = w.diff.as_mut().and_then(|d| d.first_mut()) {
                *d = format!("as the agent wrote it on {name}");
            }
            // (the tools name it from the folder, git from the repository's)
            match all.iter_mut().find(|c| c.path == w.path || c.path.strip_suffix(&w.path).is_some_and(|r| r.ends_with('/'))) {
                Some(c) => c.diff = w.diff,
                None => all.push(w),
            }
        }
        for c in &mut all {
            match self.diffs.get(&c.path) {
                Some(d) if !d.is_empty() => c.diff = Some(d.clone()),
                Some(_) => drop(c.diff.get_or_insert_with(|| vec!["the same as in the last commit".into()])),
                None => drop(c.diff.get_or_insert_with(|| vec![if self.far.on == Some(true) { format!("asking {name}…") } else { format!("{name} cannot be reached now") }])),
            }
        }
        all.sort_by_key(|c| ui::is_generated(&c.path));
        self.place.changed = all;
    }

    fn on(&self) -> On {
        let away = self.far.on == Some(false);
        On { name: self.name(), off: away.then(|| if self.seen > 0 { ago(self.seen) } else { "last".into() }), reads: self.far.may == "read", shut: self.far.may == "off" }
    }

    /// The question in front, where it is another one than before.
    fn question(&mut self) -> Option<String> {
        let id = self.asking().map(|a| a["id"].clone());
        if id.as_ref() == self.asked.as_ref().map(|a| &a.0) {
            return None;
        }
        self.confirm = false;
        self.asked = id.map(|i| (i, Instant::now()));
        let a = self.asking().cloned();
        self.place.questions = a.as_ref().and_then(|a| ui::ask::Questions::of(&a["questions"], !self.ed.text.is_empty()));
        a.map(|a| self.asks(&a))
    }

    fn asking(&self) -> Option<&Value> {
        Some(&self.top["asking"]).filter(|a| a.is_object() && a["id"] != self.answered)
    }

    /// As the terminal's box asks its own (main.rs `question_in`).
    fn asks(&self, a: &Value) -> String {
        let (tool, what) = (text(a, "tool"), text(a, "what"));
        let what = if matches!(tool.as_str(), "Bash" | "bash") { ui::strip_cd(&what, self.top["cwd"].as_str().unwrap_or_default()).to_string() } else { what };
        format!("{tool}: {what}  ({})", text(a, "note"))
    }

    fn list(&self, k: &str) -> impl Iterator<Item = &Value> {
        self.top[k].as_array().into_iter().flatten()
    }

    fn running(&self, call: &str) -> bool {
        self.list("tasks").any(|t| t["running"] == true && t["calls"].as_array().is_some_and(|c| c.iter().any(|c| c == call)))
    }

    /// The messages it can go back to: each one's number there, and its text.
    fn points(&self, s: &Session) -> Vec<(u64, String)> {
        self.list("edit_points").filter_map(|p| match s.blocks.get(p["block"].as_u64()? as usize)? {
            Block::Prompt(t) => Some((p["cp"].as_u64()?, t.clone())),
            _ => None,
        }).collect()
    }

    /// The parts of the screen that are not in the session, as this conversation has them: it is on screen (`show`).
    pub fn dress(&mut self, s: &Session, v: &mut View, ed: &Editor) {
        if self.typed.as_ref() != Some(&ed.text) || v.cursor != ed.cursor {
            self.typed = Some(ed.text.clone());
            let menu = ed.text.strip_prefix('/').filter(|t| !t.contains(char::is_whitespace)).map(|t| {
                // (one of tazuna's own is what it is here, whatever the agent there calls so)
                let own: Vec<String> = HERE.iter().filter(|c| !matches!(**c, "?" | "help" | "upgrade" | "quit")).chain(&THERE).map(|c| c.to_string()).collect();
                let theirs: Vec<(String, String)> = self.names.iter().filter(|n| !own.contains(&n.0)).cloned().collect();
                editor::command_menu(t, &own, &theirs)
            }).unwrap_or_default();
            if menu.first().map(|m| &m.0) != v.menu.first().map(|m| &m.0) || menu.len() != v.menu.len() {
                v.menu_sel = 0;
            }
            v.menu = menu;
            let (start, token) = ed.token();
            v.hints = if v.menu.is_empty() { editor::suggest(token, start == 0, &[], &self.files) } else { vec![] };
        }
        (v.input, v.cursor, v.select) = (ed.text.clone(), ed.cursor, ed.anchor.map(|a| (a.min(ed.cursor), a.max(ed.cursor))));
        let a = self.asking().cloned();
        v.asking = a.as_ref().map(|a| self.asks(a));
        v.ask_more = a.as_ref().and_then(|a| a["queued"].as_u64()).unwrap_or(0) as usize;
        v.ask_by = a.as_ref().map_or(String::new(), |a| match a["by"].as_str() { Some(by) => format!("{by} on {}", self.name()), None => format!("on {}", self.name()) });
        v.ask_risky = a.as_ref().is_some_and(|a| a["risky"] == true);
        v.confirm = self.confirm;
        self.mode = self.mode.take().filter(|m| m.1.elapsed() < MODE && m.0 != s.mode);
        v.mode = self.mode.as_ref().map_or_else(|| s.mode.clone(), |m| m.0.clone());
        v.cant_run = None;
        v.last_here = None;
        if self.wants.is_some() {
            v.toast = Some((format!("asking {} for its models…", self.name()), Instant::now()));
        }
        let rows = self.tasks();
        v.running = rows.iter().filter(|r| r.0).map(|r| r.1.clone()).collect();
        v.bg_running = v.running.len();
        self.tasks = self.tasks.map(|i| i.min(rows.len().saturating_sub(1)));
        v.tasks = self.tasks.filter(|_| self.sub.is_none()).map(|i| ui::TasksPanel { selected: i, rows: rows.into_iter().map(|r| r.1).collect() });
        // the diff that is looked at: its git's, asked for once
        if let Some(p) = &mut v.diff && let Some(c) = v.changed.get(p.selected) {
            if self.far.on == Some(true) && self.told.contains(&c.path) && self.diffs_asked.insert(c.path.clone()) {
                self.send(json!({"op": "review", "scope": "uncommitted", "file": c.path}));
            }
            if c.diff.as_ref().is_some_and(|d| *d != p.diff) {
                p.diff = c.diff.clone().unwrap_or_default();
            }
        }
        v.rewind = self.rewind.map(|i| ui::RewindPanel { items: self.points(s).into_iter().map(|p| p.1).collect(), selected: i, far: true });
    }

    fn tasks(&mut self) -> Vec<(bool, ui::TaskRow)> {
        let all: Vec<Value> = self.list("tasks").cloned().collect();
        all.iter().map(|t| {
            // (no clock comes with a running one: from when it was seen here first)
            let since = self.began.entry(text(t, "id")).or_insert_with(Instant::now).elapsed().as_secs();
            (t["running"] == true, ui::TaskRow { kind: text(t, "kind"), description: text(t, "description"), status: text(t, "status"), secs: t["secs"].as_u64().unwrap_or(since), output: String::new(),
                agent: text(t, "agent"), tokens: t["tokens"].as_u64().unwrap_or(0), tools: t["tools"].as_u64().unwrap_or(0), doing: text(t, "doing") })
        }).collect()
    }

    /// Whether something of this conversation's own is open over the screen, whose clicks are not the transcript's.
    pub fn has_list(&self) -> bool {
        self.tasks.is_some() && self.sub.is_none()
    }

    /// A click on a task's row in the list.
    pub fn click_task(&mut self, i: usize, s: &Session, v: &mut View) {
        self.tasks = Some(i);
        self.open_task(s, v);
    }

    /// A click on the `n`th of the running ones under the transcript.
    pub fn click_running(&mut self, n: usize, s: &Session, v: &mut View) {
        let at = self.list("tasks").enumerate().filter(|(_, t)| t["running"] == true).nth(n).map(|(i, _)| i);
        if at.is_some() {
            self.tasks = at;
            self.open_task(s, v);
        }
    }

    pub fn click_rewind(&mut self, i: usize) {
        self.rewind = self.rewind.map(|_| i);
    }

    pub fn wheel_rewind(&mut self, s: &Session, step: impl Fn(usize, usize) -> usize) {
        let n = self.points(s).len();
        self.rewind = self.rewind.map(|i| step(i, n));
    }

    pub fn rewinds(&self) -> bool {
        self.rewind.is_some()
    }

    pub fn shut_rewind(&mut self) {
        self.rewind = None;
    }

    fn open_task(&mut self, s: &Session, v: &mut View) {
        let Some(t) = self.tasks.and_then(|i| self.list("tasks").nth(i).cloned()) else { return };
        let Some(call) = t["calls"][0].as_str().map(String::from) else { return };
        let what = if t["agent"].as_str().is_none_or(str::is_empty) { "agent".to_string() } else { format!("{} agent", text(&t, "agent")) };
        let title = format!("{what}: {}, esc back to the list", text(&t, "description"));
        let mut x = Session::new("", "");
        x.on = s.on.clone();
        let mut came = Came::default();
        x.take_view(&json!({"from": 0, "blocks": [notice(&title)], "activity": "Ready"}), &[], &mut came, self.now_ms);
        self.sub = Some(Sub { call: call.clone(), title, s: x, came, asked: Instant::now(), ran: t["running"] == true, place: (std::mem::take(&mut v.scroll), std::mem::take(&mut v.open)) });
        self.send(json!({"op": "agent", "call": call}));
    }

    /// A key, before the message box and the transcript get it.
    pub fn key(&mut self, k: &Key, s: &mut Session, ed: &mut Editor, v: &mut View) -> Did {
        let stop = k.ctrl && matches!(k.code, KeyCode::Char('c' | 'd'));
        // (the list of models is on its way: whoever goes on typing, or esc, wants it no more)
        if self.wants.take().is_some() {
            v.toast = None;
            if k.code == KeyCode::Esc {
                return Did::Yes;
            }
        }
        if let (Some(i), false) = (self.rewind, stop) {
            let points = self.points(s);
            let last = points.len().saturating_sub(1);
            match k.code {
                KeyCode::Up => self.rewind = Some(i.saturating_sub(1)),
                KeyCode::Down => self.rewind = Some((i + 1).min(last)),
                KeyCode::PageUp => self.rewind = Some(i.saturating_sub(12)),
                KeyCode::PageDown => self.rewind = Some((i + 12).min(last)),
                KeyCode::Home => self.rewind = Some(0),
                KeyCode::End => self.rewind = Some(last),
                KeyCode::Enter | KeyCode::Char('c') => {
                    self.rewind = None;
                    if let Some((cp, t)) = points.get(i) {
                        self.send(json!({"op": "rewind", "cp": cp, "files": k.code == KeyCode::Enter}));
                        ed.set(t.clone()); // (to edit and send again)
                    }
                }
                KeyCode::Esc => self.rewind = None,
                _ => {}
            }
            return Did::Yes;
        }
        let asks = self.asking().cloned();
        if self.sub.is_some() && !stop && asks.is_none() {
            match k.code {
                KeyCode::Esc | KeyCode::Left => self.leave_sub(v),
                KeyCode::Char('b') if k.ctrl => {
                    self.leave_sub(v);
                    self.tasks = None;
                }
                KeyCode::Up => v.scroll += 1,
                KeyCode::Down => v.scroll = v.scroll.saturating_sub(1),
                KeyCode::PageUp => v.scroll += k.page,
                KeyCode::PageDown => v.scroll = v.scroll.saturating_sub(k.page),
                KeyCode::End => v.scroll = 0,
                KeyCode::Char('o') if k.ctrl => v.expand_all = !v.expand_all,
                _ => {}
            }
            return Did::Yes;
        }
        if let (Some(i), false, None) = (self.tasks, stop, &asks) {
            let n = self.list("tasks").count();
            match k.code {
                KeyCode::Enter | KeyCode::Right => self.open_task(s, v),
                KeyCode::Up => self.tasks = Some(i.saturating_sub(1)),
                KeyCode::Down => self.tasks = Some((i + 1).min(n.saturating_sub(1))),
                KeyCode::Char('x') => {
                    let id = self.list("tasks").nth(i).filter(|t| t["running"] == true).map(|t| t["id"].clone());
                    if let Some(id) = id {
                        self.send(json!({"op": "task_stop", "task": id}));
                        v.toast = Some(("stopping it…".into(), Instant::now()));
                    }
                }
                KeyCode::Esc => self.tasks = None,
                KeyCode::Char('b') if k.ctrl => self.tasks = None,
                _ => {}
            }
            return Did::Yes;
        }
        if let Some(a) = asks.filter(|_| !stop && !k.ctrl && !k.other) && let Some(did) = self.answer(k, &a, ed, v) {
            return did;
        }
        let busy = crate::busy(s);
        match k.code {
            KeyCode::BackTab if self.asking().is_some() => v.toast = Some(("answer first: y allows, n declines".into(), Instant::now())),
            // (full is chosen where it runs)
            KeyCode::BackTab => {
                let cur = self.mode.as_ref().map_or(s.mode.clone(), |m| m.0.clone());
                let next = match crate::next_mode(session::mode_from(&cur).unwrap_or(&cur)) { "bypassPermissions" => "auto", m => m };
                self.to_mode(next);
            }
            KeyCode::Char('c') if k.ctrl && busy => self.send(json!({"op": "interrupt"})),
            KeyCode::Char('b') if k.ctrl => {
                let n = self.list("tasks").count();
                self.tasks = Some(self.list("tasks").enumerate().filter(|(_, t)| t["running"] == true).last().map_or(n.saturating_sub(1), |t| t.0));
            }
            // esc stops the run, as here; vim's own and the clipboard's come first
            KeyCode::Esc if ed.text.is_empty() && !k.inserts && !k.clip => if busy {
                self.send(json!({"op": "interrupt"}));
            },
            _ => return Did::Not,
        }
        Did::Yes
    }

    fn leave_sub(&mut self, v: &mut View) {
        if let Some(x) = self.sub.take() {
            (v.scroll, v.open) = x.place;
        }
    }

    fn to_mode(&mut self, m: &str) {
        self.mode = Some((session::mode_name(m).into(), Instant::now()));
        // (as the window names it to its tazuna)
        self.send(json!({"op": "mode", "mode": session::mode_name(m)}));
    }

    /// A key on the question in front, by the rules of the terminal's own. None: it is typing.
    fn answer(&mut self, k: &Key, a: &Value, ed: &mut Editor, v: &mut View) -> Option<Did> {
        use ui::ask::Press;
        let counts = crate::answer_key_counts(self.asked.as_ref().map_or(Duration::ZERO, |a| a.1.elapsed()), k.since_key);
        if let Some(q) = v.questions.as_mut() {
            let press = if ed.text.is_empty() {
                q.emptied();
                q.key(k.code, counts)
            } else if k.code == KeyCode::Enter && q.takes(&ed.text) {
                q.own(&ed.take())
            } else {
                Press::Typing
            };
            let said = match press {
                Press::Typing => return None,
                Press::Took => return Some(Did::Yes),
                Press::Done(said) => json!({"op": "answer", "id": a["id"], "answers": said}),
                Press::Skip => json!({"op": "answer", "id": a["id"], "allow": false}),
            };
            self.said(a, said);
            return Some(Did::Yes);
        }
        if !ed.text.is_empty() {
            return None;
        }
        let (answer, pick, typing) = crate::question_key(k.code, a["risky"] == true, self.confirm, counts);
        self.confirm = pick;
        if let Some((allow, always)) = answer {
            self.said(a, json!({"op": "answer", "id": a["id"], "allow": allow, "always": always && a["once"] != true}));
        }
        match typing {
            Some(first) => {
                ed.insert(first);
                None
            }
            None => Some(Did::Yes),
        }
    }

    fn said(&mut self, a: &Value, cmd: Value) {
        // (one that lets this computer only read has its question on screen still)
        if self.far.shut().is_none() {
            self.answered = a["id"].clone();
        }
        self.send(cmd);
    }

    /// Enter on what is in the box.
    pub fn enter(&mut self, s: &mut Session, ed: &mut Editor, v: &mut View) -> Did {
        let typed = v.menu.get(v.menu_sel.min(v.menu.len().saturating_sub(1))).map_or_else(|| ed.text.trim().to_string(), |m| m.0.clone());
        if matches!(typed.as_str(), "exit" | "quit") {
            return Did::Not;
        }
        let word = typed.strip_prefix('/').filter(|w| *w == "?" || crate::live::is_command(&typed)).map(|t| t.split_whitespace().next().unwrap_or_default().to_string());
        let Some(mut word) = word else {
            if typed.starts_with('!') {
                self.no(format!("That is only done on {} itself.", self.name()));
                return Did::Yes;
            }
            ed.take();
            s.drop_mine(&self.came);
            v.scroll = 0;
            self.send(json!({"op": "send", "text": typed, "draft": {"text": typed}}));
            return Did::Yes;
        };
        let rest = typed[1 + word.len()..].trim().to_string();
        // (typed short, as in the terminal's own: "/res")
        let all: Vec<String> = THERE.iter().chain(&HERE).map(|c| c.to_string()).chain(self.names.iter().map(|n| n.0.clone())).collect();
        if rest.is_empty() && let Some(whole) = crate::short_command(&word, &all) {
            word = whole.clone();
        }
        if HERE.contains(&word.as_str()) {
            // (the loop reads the box itself)
            if v.menu.is_empty() {
                ed.set(format!("/{word} {rest}").trim().to_string());
            }
            return Did::Not;
        }
        ed.take();
        v.menu.clear();
        match word.as_str() {
            "back" => return Did::Back,
            "resume" => return Did::Resume(rest),
            "new" => return Did::New,
            "terminal" => return Did::Shell,
            "open" => {
                self.made = v.changed.iter().map(|c| c.path.clone()).filter(|p| is_page(p)).collect();
                self.open_page(&rest);
            }
            "diff" => match v.changed.iter().position(|c| !ui::is_generated(&c.path)).or(if v.changed.is_empty() { None } else { Some(0) }) {
                Some(i) => v.diff = Some(ui::DiffPanel { selected: i, diff: v.changed[i].diff.clone().unwrap_or_default(), scroll: 0, show_gen: false, wrap: true }),
                None => self.say("no file changed in this conversation yet"),
            },
            "mode" => match session::mode_from(&rest) {
                Some("bypassPermissions") => self.no(format!("Full is chosen on {} itself.", self.name())),
                Some(m) => self.to_mode(m),
                None => self.say(&format!("mode: {}, /mode auto (asks only before destructive commands), ask, edits, review or plan", s.mode)),
            },
            "effort" if !rest.is_empty() => self.send(json!({"op": "effort", "effort": rest})),
            "model" | "effort" => {
                if let Some(why) = self.far.shut().filter(|_| !self.far.waits()) {
                    self.no(why);
                } else {
                    self.wants = Some(word == "effort");
                    self.send(json!({"op": "models"}));
                }
            }
            "rewind" => match self.points(s).len() {
                0 => self.say("nothing to rewind yet"),
                n => self.rewind = Some(n - 1),
            },
            w if self.names.iter().any(|n| n.0 == w) && !session::OWN_COMMANDS.contains(&w) || matches!(w, "compact" | "agent") => {
                s.drop_mine(&self.came);
                v.scroll = 0;
                let t = format!("/{w} {rest}").trim().to_string();
                self.send(json!({"op": "send", "text": t, "draft": {"text": t}}));
            }
            // (what it hands over is a chat of this computer's)
            "desktop" => self.say(&format!("tazuna Desktop shows {}'s chats too: choose it over the sidebar", self.name())),
            w if session::OWN_COMMANDS.contains(&w) => self.no(format!("That is only done on {} itself.", self.name())),
            w => {
                let near = all.iter().min_by_key(|c| crate::edit_distance(w, c)).filter(|c| crate::edit_distance(w, c) <= 2);
                let t = match near { Some(c) => format!("unknown command /{w}: did you mean /{c}?"), None => format!("unknown command /{w}: /keys lists them") };
                self.say(&t);
                ed.set(typed);
            }
        }
        Did::Yes
    }

    /// The model picked in the list of those there, or an effort for the one in use.
    pub fn choose(&mut self, c: &models::Choice, effort: Option<String>, only_effort: bool) {
        let r = c.route.as_ref();
        match effort {
            Some(e) if only_effort => self.send(json!({"op": "effort", "effort": e})),
            _ if only_effort => {}
            e => self.send(json!({"op": "model", "model": c.model, "url": r.map(|r| &r.0), "key_env": r.map(|r| &r.1), "effort": e})),
        }
    }

    /// The terminal's own conversation waits for an answer behind this one.
    pub fn needed(&mut self) {
        self.say(&format!("Your chat on {} needs you: /back goes to it.", if cfg!(target_os = "macos") { "this Mac" } else { "this computer" }));
    }

    /// The folder a new one starts in, as `open` takes it.
    pub fn folder(&self) -> String {
        format!("@{}|{}", self.pc, self.far.dir)
    }

    /// It is not looked at any more: the host lets go of it.
    pub fn close(&mut self, door: &mut Option<Door>, tx: &Sender<Value>) {
        self.ed.shelve();
        let mut all: Vec<Value> = std::mem::take(&mut self.out);
        if let Some(c) = self.far.c.clone() {
            all.push(self.far.to("close", json!({"c": c})));
        }
        if let Some(d) = door {
            all.into_iter().for_each(|v| d.pcs(v, tx));
        }
    }
}

/// The models that run on the other computer, as its tazuna lists them for its own window (`models`), in the picker here;
/// `effort`: only the levels of the one in use.
fn picker(v: &Value, effort: bool) -> Picker {
    let (mut cs, mut eff, mut at) = (vec![], vec![], None);
    for r in v["choices"].as_array().into_iter().flatten().filter(|r| r["why_not"].is_null()) {
        let efforts: Vec<String> = r["efforts"].as_array().into_iter().flatten().filter_map(|e| e.as_str().map(String::from)).collect();
        if r["current"] == true {
            at = Some(cs.len());
        }
        eff.push(efforts.iter().position(|e| r["effort"] == e.as_str()).unwrap_or(0));
        cs.push(models::Choice { model: text(r, "model"), label: r["label"].as_str().map_or_else(|| text(r, "model"), String::from), route: r["url"].as_str().map(|u| (u.into(), text(r, "key_env"), String::new())), place: text(r, "place"), efforts,
            price: text(r, "price"), note: String::new(), stale: false, state: models::State::Ready, bench: text(r, "bench"), aa: String::new(), pins: vec![] });
    }
    let mut index = PickerIndex::build(&cs);
    index.current = at;
    let psel = at.and_then(|i| index.groups.iter().position(|g| g.0 == index.providers[i])).unwrap_or(0);
    let there = Choosing { model: at.map_or(String::new(), |i| cs[i].model.clone()), at, rebuild: v["rebuild"].as_str().map(String::from) };
    let levels = at.filter(|&i| effort && cs[i].efforts.len() > 1);
    let mut p = Picker { prov: vec![0; cs.len()], cs, index, sel: 0, eff, filter: String::new(), psel, in_models: false, effort_at: levels, effort_only: effort, confirm: false, want: None, there: Some(there) };
    p.sel = at.and_then(|i| p.shown_rows().iter().position(|&x| x == i)).unwrap_or(0);
    p
}

#[cfg(test)]
#[path = "term_tests.rs"]
mod tests;
