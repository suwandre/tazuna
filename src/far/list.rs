//! `/resume` with the user's other computers beside this one: whose conversations it lists, what is said over them, and its
//! keys there (docs/COMPUTERS.md). What the window has as the switch over its sidebar, with the same words.

use super::{list_of, text};
use crate::{session, ui::{self, Computer, SessionsPanel, pcs::AsksHere}};
use ratatui::crossterm::event::KeyCode;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Instant;

const MAC: bool = cfg!(target_os = "macos");

/// "Suwandre's MacBook Pro" is "MacBook Pro": whose it is says nothing among one's own.
pub fn short_name(name: &str) -> String {
    let own = |w: &str| ["'s", "’s", "'", "’"].iter().any(|e| w.ends_with(e));
    match name.split_once(char::is_whitespace).filter(|(w, rest)| own(w) && !rest.trim().is_empty()) {
        Some((_, rest)) => rest.trim().into(),
        None => name.into(),
    }
}

/// "just now", "4m ago"; `at`: seconds.
pub fn ago(at: u64) -> String {
    match session::unix_now().saturating_sub(at) / 60 { 0 => "just now".into(), m @ 1..60 => format!("{m}m ago"), m @ 60..1440 => format!("{}h ago", m / 60), m => format!("{}d ago", m / 1440) }
}

/// One of its conversations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub title: String,
    at: u64,
    n: u64,
    model: String,
    /// `@ID|PATH`, as the host takes it
    pub dir: String,
    /// its group in the list
    of: String,
    /// its computer is away, and it was never opened here
    shut: bool,
}

/// What a key in the list asks for.
#[derive(Debug, PartialEq)]
pub enum Act {
    /// the terminal's own list has it
    Mine,
    Stay,
    Close,
    Say(String),
    Host(Value, String),
    Open(Row),
    /// a new one, there
    New(String),
}

#[derive(Default)]
pub struct Others {
    /// as the host said it last (pcs.rs `others_view`)
    v: Value,
    /// whose conversations are listed; 0: this computer's
    at: usize,
    pub sel: usize,
    filter: Option<String>,
    name: Option<String>,
    /// what the computer's list held when it was read, and for which state of things
    read: Option<(String, u64, Value)>,
    gone: Vec<Value>,
    /// the question that was answered here
    answered: Value,
}

fn opens(c: &Value) -> bool {
    matches!(c["may"].as_str(), Some("read" | "write"))
}

impl Others {
    /// What the host says of them.
    pub fn hear(&mut self, base: &Path, v: &Value) {
        let was = self.pc().map(|c| text(c, "id"));
        self.v = v.clone();
        if was.is_some() && self.pc().map(|c| text(c, "id")) != was {
            self.to(0);
        }
        self.refresh(base);
    }

    fn pcs(&self) -> impl Iterator<Item = &Value> {
        self.v["list"].as_array().into_iter().flatten().filter(|c| c["here"] != true)
    }

    pub fn any(&self) -> bool {
        self.pcs().next().is_some()
    }

    /// The other computer whose conversations are listed.
    fn pc(&self) -> Option<&Value> {
        self.at.checked_sub(1).and_then(|i| self.pcs().nth(i))
    }

    pub fn of(&self, id: &str) -> Option<&Value> {
        self.pcs().find(|c| c["id"] == id)
    }

    pub fn is_other(&self) -> bool {
        self.pc().is_some()
    }

    fn to(&mut self, at: usize) {
        (self.at, self.sel, self.filter, self.name, self.gone) = (at, 0, None, None, vec![]);
    }

    /// `/resume` opens: on the computer whose conversation is on screen, else on this one.
    pub fn open(&mut self, base: &Path, on: Option<&str>) {
        let at = on.and_then(|id| self.pcs().position(|c| c["id"] == id)).map_or(0, |i| i + 1);
        self.to(at);
        self.refresh(base);
    }

    /// The list on disk, where another one is shown or it changed.
    fn refresh(&mut self, base: &Path) {
        let Some(id) = self.pc().map(|c| text(c, "id")) else { return };
        let rev = self.v["rev"].as_u64().unwrap_or(0);
        if self.read.as_ref().is_none_or(|(i, r, _)| *i != id || *r != rev) {
            let mut l = list_of(base, &id);
            // (one taken out a moment ago, before its computer said so)
            if let Some(rows) = l["rows"].as_array_mut() {
                rows.retain(|r| !self.gone.iter().any(|g| g["id"] == r["id"]));
            }
            self.read = Some((id, rev, l));
        }
    }

    /// Its conversations: the ones that wait for an answer, the ones at work, then by folder, each group's newest first.
    pub fn rows(&self) -> Vec<Row> {
        let (Some(c), Some((_, _, l))) = (self.pc().filter(|c| opens(c)), &self.read) else { return vec![] };
        let (pc, root) = (text(c, "id"), text(l, "root"));
        let kept: Vec<&str> = c["kept"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let away = c["on"] == false;
        let live: Vec<&Value> = self.v["live"].as_array().into_iter().flatten().filter(|_| !away).filter(|r| super::split(r["dir"].as_str().unwrap_or_default()).is_some_and(|d| d.0 == pc)).collect();
        let state = |id: &Value, ids: &Value| live.iter().find(|r| r["id"] == *id || ids.as_array().is_some_and(|a| a.contains(&r["id"]))).map(|r| r["state"].as_str().unwrap_or_default());
        let of = |state: Option<&str>, dir: &str| match state { Some("asking") => "needs you".into(), Some(_) => "working".into(), None => folder(dir) };
        let mut out: Vec<Row> = l["rows"].as_array().into_iter().flatten().map(|r| {
            let dir = text(r, "dir");
            let dir = format!("@{pc}|{}", if dir == root { "~" } else { &dir });
            Row { id: text(r, "id"), title: text(r, "title"), at: r["at"].as_u64().unwrap_or(0), n: r["n"].as_u64().unwrap_or(0), model: text(r, "model"), of: of(state(&r["id"], &r["ids"]), &dir), dir, shut: away && !kept.contains(&r["id"].as_str().unwrap_or_default()) }
        }).collect();
        // (a new one is at work before it is in the list)
        let known = |r: &Value| l["rows"].as_array().into_iter().flatten().any(|x| x["id"] == r["id"] || x["ids"].as_array().is_some_and(|a| a.contains(&r["id"])));
        out.extend(live.iter().filter(|r| !known(r)).map(|r| Row { id: text(r, "id"), title: text(r, "title"), at: session::unix_now(), dir: text(r, "dir"), of: of(r["state"].as_str(), ""), ..Default::default() }));
        let q = self.filter.as_deref().unwrap_or_default().to_lowercase();
        out.retain(|r| q.is_empty() || [&r.title, &r.dir, &r.model].iter().any(|t| t.to_lowercase().contains(&q)));
        let newest = |of: &str| out.iter().filter(|r| r.of == of).map(|r| r.at).max().unwrap_or(0);
        let place = |of: &str| match of { "needs you" => 0, "working" => 1, _ => 2 };
        let mut order: Vec<(u8, u64, String)> = out.iter().map(|r| (place(&r.of), u64::MAX - newest(&r.of), r.of.clone())).collect();
        order.sort();
        order.dedup();
        out.sort_by_key(|r| (order.iter().position(|o| o.2 == r.of), u64::MAX - r.at));
        out
    }

    /// The panel, where another computer is linked: the terminal's own list with them over it, or one of theirs. `asks`: the
    /// terminal's own conversation waits for an answer (another one is on screen).
    pub fn panel(&self, own: SessionsPanel, asks: bool) -> SessionsPanel {
        if !self.any() {
            return own;
        }
        let state = |c: &Value, s: &str| self.v["live"].as_array().into_iter().flatten().any(|r| r["state"] == s && super::split(r["dir"].as_str().unwrap_or_default()).is_some_and(|d| c["id"] == d.0));
        let here = Computer { name: if MAC { "This Mac" } else { "This computer" }.into(), asks, ..Default::default() };
        let computers = std::iter::once(here).chain(self.pcs().map(|c| Computer { name: short_name(&text(c, "name")), off: opens(c) && c["on"] == false, asks: state(c, "asking"), works: state(c, "working") })).collect();
        let Some(c) = self.pc() else { return SessionsPanel { computers, ..own } };
        let rows = self.rows();
        let total = self.read.as_ref().and_then(|r| r.2["rows"].as_array()).map_or(rows.len(), Vec::len);
        SessionsPanel {
            rows: rows.iter().map(|r| format!("{}\t{}\t{}\t{}", short(r.at), if r.n > 0 { format!("{} msg", r.n) } else { String::new() }, crate::short_resume_title(&r.title, true), if r.model.is_empty() { String::new() } else { ui::model_short(&r.model) })).collect(),
            groups: rows.iter().map(|r| r.of.clone()).collect(), shut: rows.iter().map(|r| r.shut).collect(), selected: self.sel.min(rows.len().saturating_sub(1)),
            rename: self.name.clone(), gone: self.gone.len(), filter: self.filter.clone(), total: total.max(rows.len()), computers, computer: self.at, about: self.about(c, rows.is_empty()),
            open: opens(c), asked: c["may"] == "asks", able: c["able"] == true, number: c["number"].as_str().filter(|_| c["may"] == "asks").map(String::from), writes: c["may"] == "write" && c["on"] != false, ..Default::default()
        }
    }

    fn about(&self, c: &Value, none: bool) -> String {
        let n = short_name(&text(c, "name"));
        let this = if MAC { "this Mac" } else { "this computer" };
        let note = text(c, "note");
        let first = match c["may"].as_str() {
            Some("asks") if c["number"].is_string() => format!("Say yes on {n}, if it shows this number too:"),
            Some("asks") => format!("Calling {n}. {}", if note.is_empty() { "tazuna has to be open there." } else { &note }),
            Some("read" | "write") if c["on"] == false => format!("{n} is offline{}. What you opened here before can still be read.", c["seen"].as_u64().filter(|s| *s > 0).map_or(String::new(), |s| format!(", last seen {}", ago(s)))),
            Some("read" | "write") if none && self.filter.is_none() => format!("No chats on {n} yet."),
            Some("read") => format!("They run on {n}. Enter opens one live, only for reading."),
            Some("write") => format!("They run on {n}. Enter opens one live."),
            _ if c["able"] != true => if c["old"] == true { format!("First update tazuna on {n}.") } else { format!("Open tazuna on {n} first. A moment later it can be asked.") },
            _ => format!("{n}'s chats are not open to {this} yet. They stay on {n} and run there; you read and answer them here. Enter asks {n}.{}{note}", if note.is_empty() { "" } else { " " }),
        };
        if c["known"] != true || c["may"] == "asks" {
            return first;
        }
        // (all that a terminal can do is more than any of these: it is said, and goes with one key)
        let term = if c["ours_term"] == true { format!(" It has a terminal {} (t takes it back).", if MAC { "on this Mac" } else { "here" }) } else { String::new() };
        format!("{first} {n} {} (o changes that).{term}", match c["ours"].as_str() { Some("write") => "may read and answer the chats here", Some("read") => "may read the chats here", _ => "does not see the chats here" })
    }

    /// Text pasted while it is open: into what is being typed, else it searches.
    pub fn paste(&mut self, t: &str) {
        match &mut self.name {
            Some(n) => n.push_str(t),
            None => {
                self.filter.get_or_insert_default().push_str(t);
                self.sel = 0;
            }
        }
    }

    /// A click on a row: on the one that is selected already, an enter.
    pub fn click(&mut self, k: usize) -> bool {
        self.name.is_none() && std::mem::replace(&mut self.sel, k) == k
    }

    /// A click on a computer, or the wheel.
    pub fn pick(&mut self, base: &Path, at: usize) {
        if at <= self.pcs().count() && at != self.at {
            self.to(at);
            self.refresh(base);
        }
    }

    /// `typing`: the terminal's own list has a name or a search open, whose keys these are.
    pub fn key(&mut self, base: &Path, k: KeyCode, ctrl: bool, typing: bool) -> Act {
        let n = self.pcs().count();
        if n == 0 || self.at == 0 && typing {
            return Act::Mine;
        }
        let mine = self.name.is_some() || self.filter.is_some();
        let step = match k {
            KeyCode::Tab => 1,
            KeyCode::BackTab => n,
            KeyCode::Right if !mine => 1,
            KeyCode::Left if !mine => n,
            _ => 0,
        };
        if step > 0 && self.name.is_none() {
            self.pick(base, (self.at + step) % (n + 1));
            return Act::Stay;
        }
        let Some(c) = self.pc().cloned() else { return Act::Mine };
        let (pc, name) = (text(&c, "id"), short_name(&text(&c, "name")));
        let to = |what: &str, more: Value| {
            let mut v = json!({"op": "computers", "do": what, "id": pc});
            more.as_object().into_iter().flatten().for_each(|(k, x)| v[k] = x.clone());
            v
        };
        if !opens(&c) {
            let asks = c["may"] == "asks";
            return match k {
                KeyCode::Enter if !asks && c["able"] == true => Act::Host(to("ask", json!({})), String::new()),
                KeyCode::Char('c') if asks => Act::Host(to("leave", json!({})), String::new()),
                KeyCode::Char('o') if c["known"] == true => self.lets(&c, &name, to),
                KeyCode::Char('t') if c["ours_term"] == true => Act::Host(to("ours_term", json!({"on": false})), format!("{name} has no terminal here any more")),
                KeyCode::Esc => Act::Close,
                _ => Act::Stay,
            };
        }
        let rows = self.rows();
        let (last, at) = (rows.len().saturating_sub(1), self.sel.min(rows.len().saturating_sub(1)));
        let row = rows.get(at);
        // a new name being typed (r)
        if let Some(new) = &mut self.name {
            match k {
                KeyCode::Enter => {
                    let new: String = self.name.take().unwrap_or_default().trim().chars().take(120).collect();
                    if let Some(r) = row.filter(|_| !new.is_empty()) {
                        self.change(&r.id, |x| x["title"] = json!(new));
                        return Act::Host(to("rename", json!({"c": r.id, "title": new})), String::new());
                    }
                }
                KeyCode::Esc => self.name = None,
                KeyCode::Backspace => drop(new.pop()),
                KeyCode::Char('u') if ctrl => new.clear(),
                KeyCode::Char(c) if !ctrl => new.push(c),
                _ => {}
            }
            return Act::Stay;
        }
        let away = c["on"] == false;
        let writes = || match (away, c["may"] == "write") {
            (true, _) => Some(Act::Say(format!("{name} is offline"))),
            (_, false) => Some(Act::Say(format!("{name} lets this computer only read"))),
            _ => None,
        };
        match k {
            KeyCode::Up => self.sel = at.saturating_sub(1),
            KeyCode::Down => self.sel = (at + 1).min(last),
            KeyCode::PageUp => self.sel = at.saturating_sub(12),
            KeyCode::PageDown => self.sel = (at + 12).min(last),
            KeyCode::Home => self.sel = 0,
            KeyCode::End => self.sel = last,
            KeyCode::Enter => return match row {
                Some(r) if r.shut => Act::Say(format!("{name} is offline, and this one was not opened here before")),
                Some(r) => Act::Open(r.clone()),
                None => Act::Stay,
            },
            KeyCode::Esc if self.filter.is_some() => (self.filter, self.sel) = (None, 0),
            KeyCode::Esc => return Act::Close,
            KeyCode::Backspace if let Some(q) = &mut self.filter => {
                if q.pop().is_none() {
                    self.filter = None;
                }
                self.sel = 0;
            }
            KeyCode::Char('u') if ctrl && self.filter.is_some() => (self.filter, self.sel) = (Some(String::new()), 0),
            KeyCode::Char(c) if !ctrl && let Some(q) = &mut self.filter => {
                q.push(c);
                self.sel = 0;
            }
            KeyCode::Char('/') if !ctrl => (self.filter, self.sel) = (Some(String::new()), 0),
            KeyCode::Char('o') if !ctrl && c["known"] == true => return self.lets(&c, &name, to),
            KeyCode::Char('t') if !ctrl && c["ours_term"] == true => return Act::Host(to("ours_term", json!({"on": false})), format!("{name} has no terminal here any more")),
            KeyCode::Char('n') if !ctrl => return writes().unwrap_or_else(|| Act::New(row.map_or(format!("@{pc}|~"), |r| r.dir.clone()))),
            KeyCode::Char('r') if !ctrl && let Some(r) = row => match writes() {
                Some(no) => return no,
                None => self.name = Some(r.title.clone()),
            },
            KeyCode::Char('d') | KeyCode::Delete if !ctrl && let Some(r) = row => {
                if let Some(no) = writes() {
                    return no;
                }
                let id = r.id.clone();
                if let Some((_, _, l)) = &mut self.read && let Some(rows) = l["rows"].as_array_mut() && let Some(i) = rows.iter().position(|x| x["id"] == id.as_str()) {
                    self.gone.push(rows.remove(i));
                }
                self.sel = at.min(last.saturating_sub(1));
                return Act::Host(to("hide", json!({"c": id, "hidden": true})), format!("removed “{}”", session::shown(&r.title, 40)));
            }
            KeyCode::Char('u') if !ctrl && let Some(r) = self.gone.pop() => {
                let (id, title) = (r["id"].clone(), text(&r, "title"));
                if let Some(rows) = self.read.as_mut().and_then(|x| x.2["rows"].as_array_mut()) {
                    rows.push(r);
                }
                return Act::Host(to("hide", json!({"c": id, "hidden": false})), format!("put back “{}”", session::shown(&title, 40)));
            }
            _ => {}
        }
        Act::Stay
    }

    fn change(&mut self, id: &str, f: impl Fn(&mut Value)) {
        if let Some(rows) = self.read.as_mut().and_then(|x| x.2["rows"].as_array_mut()) {
            rows.iter_mut().filter(|r| r["id"] == id).for_each(f);
        }
    }

    /// What it may do with the conversations here: the next of the three.
    fn lets(&self, c: &Value, name: &str, to: impl Fn(&str, Value) -> Value) -> Act {
        let (may, said) = match c["ours"].as_str() {
            Some("write") => ("read", "may only read the chats here now"),
            Some("read") => ("off", "does not see the chats here any more"),
            _ => ("write", "may read and answer the chats here now"),
        };
        Act::Host(to("ours", json!({"may": may})), format!("{name} {said}"))
    }

    /// Another computer asks to see the conversations here, and was not answered.
    pub fn asks_here(&self, now: Option<AsksHere>) -> Option<AsksHere> {
        let a = &self.v["asks"];
        if !a.is_object() || a["ask"] == self.answered {
            return None;
        }
        now.filter(|n| n.ask == a["ask"]).or_else(|| Some(AsksHere { name: short_name(&text(a, "name")), number: text(a, "number"), term: a["term"] == true, ask: a["ask"].clone(), since: Instant::now() }))
    }

    /// A key while it asks: what the host is told.
    pub fn answer(&mut self, ask: &Value, k: KeyCode) -> Option<Value> {
        let (yes, may) = match k {
            KeyCode::Char('y') => (true, "write"),
            KeyCode::Char('r') if self.v["asks"]["term"] != true => (true, "read"),
            KeyCode::Char('n') | KeyCode::Esc => (false, "read"),
            _ => return None,
        };
        self.answered = ask.clone();
        Some(json!({"op": "computers", "do": "answer", "ask": ask, "yes": yes, "may": may}))
    }
}

/// "now", "3h", "2d".
fn short(at: u64) -> String {
    match session::unix_now().saturating_sub(at) / 60 { 0 => "now".into(), m @ 1..60 => format!("{m}m"), m @ 60..1440 => format!("{}h", m / 60), m => format!("{}d", m / 1440) }
}

/// A folder's heading: its own name, or that its chats are in none.
fn folder(dir: &str) -> String {
    let d = super::split(dir).map_or(dir, |d| d.1);
    if d == "~" { "chats".into() } else { d.rsplit(['/', '\\']).find(|p| !p.is_empty()).unwrap_or(d).into() }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
