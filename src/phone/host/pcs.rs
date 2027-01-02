//! The user's other computers (docs/COMPUTERS.md): their conversations here and this one's there. Nothing is copied: a
//! conversation stays on the computer it runs on, and whoever shows it hears what changed, as a phone does, only all of it.
//!
//! The account that links them for usage (sync.rs) says who there is, each one's key and where it is reached; that alone
//! opens nothing. Who wants to see another one's conversations asks there, both screens show a number, and the user says yes
//! on that computer. What each may do is kept here (`pcs` in phone.json), by the key that was compared.
//!
//! This side answers another computer (`ask_pc`), and calls it while a window here shows it (`line.rs`): one line each.

use super::*;
use crate::{phone::{PCS, line::{self, Call, Line, Said}, link::may_pc, view::All}, platform, sync};
use std::sync::{Mutex, PoisonError};

const OFF: &str = "off";
pub(super) const PARTED: &str = "That computer does not show its chats here any more.";
/// Nobody here shows the other computers: their lines end after so long.
const IDLE: Duration = Duration::from_secs(60);
/// What is asked of another computer is worth an answer for so long; a part of a file, over a slow network, for longer.
const PATIENT: Duration = Duration::from_secs(25);
const PART: Duration = Duration::from_secs(90);
/// One that said no (another version, say) is called again after so long, and the account's server is asked this often
/// whether one that cannot be reached has moved.
const LATER: Duration = Duration::from_secs(300);
/// A file goes in parts of this size.
const PIECE: u64 = 192 << 10;
/// Another computer's relay is tried once in so long, where this one has none.
const TRY: Duration = Duration::from_secs(600);

/// What this computer knows of the others, and what is open of them here.
#[derive(Default)]
pub(super) struct Pcs {
    known: Option<sync::Computers>,
    read: Option<SystemTime>,
    there: BTreeMap<String, There>,
    /// the tazunas here that show them
    looks: HashSet<u64>,
    /// the ones that only want to know when another computer asks (a terminal without `/resume` open): nobody is called for
    /// them
    hears: HashSet<u64>,
    /// the conversations of others that are open here: in which tazuna, of whom, which, and where it works
    open: Vec<(u64, String, String, String)>,
    waits: BTreeMap<u64, Wait>,
    asked_so_far: u64,
    /// how often what is shown changed, and how it was told last
    rev: u64,
    told: Value,
    pub(super) dirty: bool,
    /// nobody shows them since
    idle: Option<Instant>,
    synced: Option<Instant>,
    /// how often the account's server was asked for one that has not said yet how it is reached
    waited: u32,
    /// how often it was asked because somebody unknown came here
    strange: u32,
    /// first words of who asks here, answered in a while
    firsts: Option<(Instant, usize)>,
    /// another computer's relay, tried here
    trial: Option<(String, Relay)>,
    tried: Option<Instant>,
    /// computers that ask for a terminal here: the question's number, who, and since when
    terms: Vec<(u64, String, Instant)>,
}

/// Another computer, as far as this one shows it.
#[derive(Default)]
struct There {
    line: Option<Line>,
    turn: u64,
    on: bool,
    /// it answered the line it has now, or did not
    tried: bool,
    /// it is being asked, since then, with this number once both know it
    asks: Option<Instant>,
    number: Option<String>,
    note: String,
    /// not called again before
    rest: Option<Instant>,
    /// where its plain chats are, its conversations by their id, and what works or asks there now
    root: String,
    rows: BTreeMap<String, Value>,
    live: Value,
    /// what was opened here before, and can be read while it is away
    kept: HashSet<String>,
    unsaved: Option<Instant>,
    /// a terminal there was asked for, and what came of it; the ports that answered a browser there last, and since when
    term_asks: Option<Instant>,
    term_note: String,
    servers: Vec<u16>,
    servers_at: Option<Instant>,
}

/// Something asked of another computer, until it answers.
struct Wait {
    core: u64,
    pc: String,
    /// what the tazuna here calls it
    req: Value,
    v: Value,
    until: Instant,
    file: Option<PathBuf>,
    /// it went to the other computer: without an answer nobody knows whether it was done there
    went: bool,
}

/// A computer's name in the account: also a folder's here, so nothing else is taken for one.
fn safe(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

/// Where the lists and the opened conversations of the others are kept.
pub fn far_dir(base: &Path, id: &str) -> PathBuf {
    base.join("far").join(if safe(id) { id } else { "none" })
}

/// A computer's conversations as they were heard last: {root, at, rows}.
const LIST: &str = "list.json";

pub fn list_of(base: &Path, id: &str) -> Value {
    std::fs::read(far_dir(base, id).join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Writes `v` where only this user reads it.
pub fn keep_far(base: &Path, id: &str, name: &str, v: &Value) -> Result<()> {
    anyhow::ensure!(safe(id) && !name.contains(['/', '\\']), "no such place");
    let d = far_dir(base, id);
    platform::private_dir(&base.join("far"), true)?;
    platform::private_dir(&d, true)?;
    let new = d.join(format!("{name}.{}.new", std::process::id()));
    let _ = std::fs::remove_file(&new);
    std::io::Write::write_all(&mut platform::private_file(&new, true)?, &serde_json::to_vec(v)?)?;
    Ok(std::fs::rename(new, d.join(name))?)
}

fn conf_of<'a>(conf: &'a Value, id: &str) -> Option<&'a Value> {
    conf["pcs"].as_array()?.iter().find(|p| p["id"] == id)
}

/// Whether another computer may see this one's conversations.
pub(super) fn lets_in(conf: &Value) -> bool {
    conf["pcs"].as_array().into_iter().flatten().any(|p| matches!(p["may"].as_str(), Some("read" | "write")))
}

impl There {
    fn load(base: &Path, id: &str) -> Self {
        let v = list_of(base, id);
        let kept = std::fs::read_dir(far_dir(base, id)).into_iter().flatten().flatten().filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".json")?.to_string())).filter(|n| n != "list").collect();
        Self { root: text(&v, "root"), rows: v["rows"].as_array().into_iter().flatten().map(|r| (text(r, "id"), r.clone())).collect(), kept, ..Self::default() }
    }

    fn send(&self, v: &Value) {
        if let Some(l) = self.line.as_ref().filter(|_| self.on) {
            l.send(v, b"");
        }
    }
}

impl Host {
    // Who there is

    /// Every pass: the account's computers as they are now, what is due on each line, and what the windows here have to hear.
    pub(super) fn others(&mut self) {
        self.know();
        self.publish();
        self.hold();
        let late: Vec<u64> = self.pcs.waits.iter().filter(|(_, w)| w.until < Instant::now()).map(|(i, _)| *i).collect();
        for i in late {
            let Some(w) = self.pcs.waits.remove(&i) else { continue };
            let name = self.name_of(&w.pc);
            if !self.beside_said(&w, &Value::Null, &json!(format!("{name} cannot be reached."))) {
                self.to_core(w.core, &json!({"t": "re", "req": w.req, "error": format!("{name} cannot be reached."), "went": w.went}));
            }
        }
        for (_, pc, _) in self.pcs.terms.extract_if(.., |t| t.2.elapsed() > CODE).collect::<Vec<_>>() {
            self.say_term(&pc, "Nobody answered there. Ask again.");
        }
        let due: Vec<String> = self.pcs.there.iter().filter(|(_, t)| t.unsaved.is_some_and(|u| u.elapsed() > Duration::from_secs(3))).map(|(i, _)| i.clone()).collect();
        due.into_iter().for_each(|i| self.save(&i));
        if std::mem::take(&mut self.pcs.dirty) {
            self.tell_others(None);
        }
    }

    pub(super) fn know(&mut self) {
        let at = sync::stamp(&self.base);
        if at == self.pcs.read {
            return;
        }
        self.pcs.read = at;
        self.pcs.known = sync::computers(&self.base);
        // one that is not the account's any more, or has another key now (tazuna was set up anew there), starts from nothing
        let lost: Vec<String> = self.conf["pcs"].as_array().into_iter().flatten().filter(|p| self.known(&text(p, "id")).is_none_or(|k| k["chats"]["key"] != p["key"])).map(|p| text(p, "id")).collect();
        lost.iter().for_each(|id| self.part(id));
        let moved: Vec<(String, String)> = self.pcs.there.keys().filter_map(|id| Some((id.clone(), text(&self.known(id)?["chats"], "at")))).filter(|(_, at)| !at.is_empty()).collect();
        for (id, at) in moved {
            self.moved(&id, &at);
        }
        self.pcs.dirty = true;
    }

    /// Another computer that is linked now, as the account has it.
    fn known(&self, id: &str) -> Option<&Value> {
        let k = self.pcs.known.as_ref().filter(|k| k.here != id)?;
        k.all.iter().find(|c| c["id"] == id && c["gone"].is_null())
    }

    fn name_of(&self, id: &str) -> String {
        self.known(id).map_or_else(|| "That computer".into(), |c| text(c, "name"))
    }

    /// Nothing of computer `id` is left here, and it is not let in any more.
    fn part(&mut self, id: &str) {
        self.keep(|c| if let Some(l) = c["pcs"].as_array_mut() {
            l.retain(|p| p["id"] != id);
        });
        self.forget_there(id);
        self.shut(id);
    }

    /// What was shown of `id` here goes.
    fn forget_there(&mut self, id: &str) {
        self.ways.set(id, None);
        self.near.tidy(Some(id));
        self.pcs.there.remove(id);
        self.pcs.waits.retain(|_, w| w.pc != id);
        self.tell_state(id);
        if safe(id) {
            let _ = std::fs::remove_dir_all(far_dir(&self.base, id));
        }
        (self.pcs.dirty, self.pcs.rev) = (true, self.pcs.rev + 1);
    }

    /// Whoever is connected as computer `id` is let go.
    fn shut(&mut self, id: &str) {
        self.shells.end_of(id);
        let here: Vec<u64> = self.phones.iter().filter(|(_, p)| match &p.stage {
            Stage::In(i) => i.pc.as_deref() == Some(id),
            Stage::Greeted(_, dev) => dev.strip_prefix("pc:") == Some(id),
            _ => false,
        }).map(|(i, _)| *i).collect();
        here.into_iter().for_each(|i| self.refuse(i, &End(PARTED).into()));
    }

    /// What is kept of `id`, changed.
    fn keep_pc(&mut self, id: &str, f: impl FnOnce(&mut Value)) {
        self.keep(|c| {
            if !c["pcs"].is_array() {
                c["pcs"] = json!([]);
            }
            let Some(l) = c["pcs"].as_array_mut() else { return };
            let i = l.iter().position(|p| p["id"] == id).unwrap_or_else(|| {
                l.push(json!({"id": id, "may": OFF, "calls": false, "gives": OFF}));
                l.len() - 1
            });
            f(&mut l[i]);
        });
        self.pcs.dirty = true;
    }

    /// Where this computer is reached, for the others: the account's record of it says so.
    fn publish(&mut self) {
        // (while it is worked on: straight to this process)
        let port = || std::env::var("TAZUNA_PHONE_PORT").ok().map(|p| format!("ws://127.0.0.1:{p}/ws"));
        let at = self.way().or_else(port).unwrap_or_else(|| text(&self.conf, "at"));
        if self.conf["at"].as_str() != Some(&at) {
            self.keep(|c| c["at"] = json!(at));
            self.synced();
        }
    }

    /// The account's server is asked, beside this thread: what it says comes in as a change of what is kept of it (`know`).
    fn synced(&mut self) {
        self.pcs.synced = Some(Instant::now());
        let base = self.base.clone();
        std::thread::spawn(move || sync::send(&base));
    }

    /// The relay another computer of the user's has, where this one has none and nothing was chosen: tried first, and set once
    /// that takes this computer. (One that serves chosen computers alone may not know it.)
    pub(super) fn borrow_relay(&mut self) {
        let free = self.conf["relay"].is_null() && self.conf["way"].is_null() && self.conf["phones"].as_array().is_none_or(Vec::is_empty) && std::env::var_os("TAZUNA_PHONE_RELAY").is_none();
        if !free || self.pcs.trial.is_some() || self.pcs.tried.is_some_and(|t| t.elapsed() < TRY) || self.relay.is_some() {
            return;
        }
        let site = self.pcs.known.iter().flat_map(|k| k.all.iter().filter(|c| c["id"] != k.here.as_str() && c["gone"].is_null())).find_map(|c| Some(c["chats"]["at"].as_str()?.split_once("/ws?r=")?.0.replacen("ws", "http", 1)));
        if let (Some(url), Ok(key)) = (site, crate::phone::key(&self.base)) {
            self.pcs.tried = Some(Instant::now());
            self.pcs.trial = Some((url.clone(), relay::keep(url, key, &self.tx, &self.next)));
        }
    }

    /// What became of it; true: it was the one on trial.
    pub(super) fn tried(&mut self, off: Option<&str>) -> bool {
        let Some((url, r)) = self.pcs.trial.take() else { return false };
        if off.is_some() {
            r.end();
        } else {
            self.keep(|c| c["relay"] = json!(url));
            (self.relay, self.relay_off) = (Some((url, r)), None);
            self.pcs.dirty = true;
        }
        true
    }

    // This computer's window on the others

    /// The lines that are wanted now, and no others.
    fn hold(&mut self) {
        let wanted = !self.pcs.looks.is_empty() || !self.pcs.open.is_empty() || !self.pcs.waits.is_empty() || self.ways.wanted();
        self.pcs.idle = if wanted { None } else { self.pcs.idle.or_else(|| Some(Instant::now())) };
        let mine: Vec<(String, bool)> = self.conf["pcs"].as_array().into_iter().flatten().map(|p| (text(p, "id"), p["calls"] == true && p["gives"] != OFF)).collect();
        for (id, shown) in &mine {
            if !*shown {
                continue;
            }
            let base = self.base.clone();
            let t = self.pcs.there.entry(id.clone()).or_insert_with(|| There::load(&base, id));
            if self.pcs.idle.is_some_and(|i| i.elapsed() > IDLE) && t.asks.is_none() {
                (t.line, t.on) = (None, false);
                self.ways.set(id, None);
            } else if wanted && t.line.is_none() && t.rest.is_none_or(|r| r < Instant::now()) {
                self.call(id);
            }
        }
        // a question nobody answered
        let old: Vec<String> = self.pcs.there.iter().filter(|(_, t)| t.asks.is_some_and(|a| a.elapsed() > CODE)).map(|(i, _)| i.clone()).collect();
        old.iter().for_each(|id| self.no_more(id, "Nobody answered there. Ask again."));
        // (it may have moved, and only the account's server knows)
        let away = wanted && self.pcs.there.values().any(|t| t.line.is_some() && !t.on && t.number.is_none());
        if away && self.pcs.synced.is_none_or(|s| s.elapsed() > LATER) {
            self.synced();
        }
        // (one linked a moment ago has not said how it is reached: its host starts once it heard of this one. After 4 seconds,
        // 8, 16, up to every half hour: it may be switched off)
        let new = !self.pcs.looks.is_empty() && self.pcs.known.as_ref().is_some_and(|k| k.all.iter().any(|c| c["id"] != k.here.as_str() && sync::shows(c) && c["chats"]["key"].is_null()));
        if !new {
            self.pcs.waited = 0;
        } else if self.pcs.synced.is_none_or(|s| s.elapsed() > Duration::from_secs(4 << self.pcs.waited.min(9))) {
            self.pcs.waited += 1;
            self.synced();
        }
    }

    /// A line to `id`, if it is known where that is.
    fn call(&mut self, id: &str) {
        let Some(k) = self.pcs.known.as_ref() else { return };
        let Some(c) = self.known(id) else { return };
        let (entry, asks) = (conf_of(&self.conf, id), self.pcs.there.get(id).is_some_and(|t| t.asks.is_some()));
        let at = entry.map(|e| text(e, "url")).filter(|u| !u.is_empty() && !asks).unwrap_or_else(|| text(&c["chats"], "at"));
        let (Ok(there), Ok(key), false) = (crate::oauth::unb64url(&text(&c["chats"], "key")), crate::phone::key(&self.base), at.is_empty()) else { return };
        let call = Call { me: k.here.clone(), name: self.name.clone(), key, there, at: Arc::new(Mutex::new(at)), ask: asks.then_some(k.secret) };
        let (turn, tx, who) = (self.next.fetch_add(1, Ordering::Relaxed) as u64, self.tx.clone(), id.to_string());
        let line = line::open(call, move |s| tx.send(Ev::Far(who.clone(), turn, s)).is_ok());
        let base = self.base.clone();
        let t = self.pcs.there.entry(id.into()).or_insert_with(|| There::load(&base, id));
        (t.line, t.turn, t.on, t.rest, t.tried) = (Some(line), turn, false, None, false);
    }

    /// It is reached at `at` from now on.
    fn moved(&mut self, id: &str, at: &str) {
        let Some(t) = self.pcs.there.get_mut(id) else { return };
        match &t.line {
            Some(l) => {
                let was = std::mem::replace(&mut *l.at.lock().unwrap_or_else(PoisonError::into_inner), at.into());
                if was != at && !t.on {
                    l.again();
                }
            }
            None if t.asks.is_some() => self.call(id),
            None => {}
        }
    }

    /// This computer slept: every line anew. (What was open over them waits for that from now on.)
    pub(super) fn woke(&self) {
        for (id, l) in self.pcs.there.iter().filter_map(|(id, t)| Some((id, t.line.as_ref()?))) {
            self.ways.set(id, None);
            l.again();
        }
    }

    /// The question is over, or it does not take this computer.
    fn no_more(&mut self, id: &str, why: &str) {
        if let Some(t) = self.pcs.there.get_mut(id) {
            (t.line, t.on, t.asks, t.number, t.note) = (None, false, None, None, why.into());
            t.rest = Some(Instant::now() + LATER);
        }
        self.ways.set(id, None);
        self.pcs.dirty = true;
        self.tell_state(id);
    }

    /// What a line said.
    pub(super) fn heard(&mut self, id: &str, turn: u64, s: Said) {
        let Some(t) = self.pcs.there.get_mut(id).filter(|t| t.turn == turn) else { return };
        match s {
            Said::On => {
                (t.on, t.tried, t.asks, t.number, t.note) = (true, true, None, None, String::new());
                // (a line can stand anew without a word that it was gone: after sleep, or where the other one came back to the
                // relay. What was open over the one before is known to nobody there)
                self.ways.set(id, None);
                let open: BTreeMap<String, String> = self.pcs.open.iter().filter(|o| o.1 == id).map(|o| (o.2.clone(), o.3.clone())).collect();
                for (c, dir) in open {
                    self.pcs.there[id].send(&json!({"op": "open", "c": c, "dir": dir}));
                }
                // (what it did already is not done twice: `once`)
                for (rid, w) in self.pcs.waits.iter_mut().filter(|(_, w)| w.pc == id && w.file.is_none()) {
                    w.went = true;
                    let mut v = w.v.clone();
                    v["rid"] = json!(rid);
                    self.pcs.there[id].send(&v);
                }
                let files: Vec<u64> = self.pcs.waits.iter().filter(|(_, w)| w.pc == id && w.file.is_some()).map(|(i, _)| *i).collect();
                files.into_iter().for_each(|rid| self.part_of(rid, 0));
                if self.pcs.there[id].term_asks.is_some() {
                    self.pcs.there[id].send(&json!({"op": "term"}));
                }
                self.keep_pc(id, |p| p["seen"] = json!(now()));
                self.tell_state(id);
            }
            Said::Off(why) => {
                let (was, first) = (std::mem::replace(&mut t.on, false), !std::mem::replace(&mut t.tried, true));
                if t.asks.is_some() {
                    t.note = why;
                }
                (t.number, t.live) = (None, Value::Null);
                self.ways.set(id, None);
                if was {
                    self.keep_pc(id, |p| p["seen"] = json!(now()));
                }
                if was || first {
                    self.tell_state(id);
                }
                self.pcs.dirty = true;
            }
            Said::No(_, true) => self.withdrawn(id),
            Said::No(why, false) => self.no_more(id, &why),
            Said::Number(n) => {
                (t.number, t.note) = (Some(n), String::new());
                self.pcs.dirty = true;
            }
            Said::Got(v) => self.said_there(id, v),
            Said::Net(b) => {
                // (nothing is opened from there; what cannot be read ends the connection's part of it alone)
                if let Some(m) = self.ways.has(id) && m.took(&b).is_err() {
                    self.ways.set(id, None);
                    self.pcs.there.get(id).and_then(|t| t.line.as_ref()).inspect(|l| l.again());
                }
            }
        }
    }

    /// Its conversations are not shown here any more: it said so.
    fn withdrawn(&mut self, id: &str) {
        self.keep_pc(id, |p| (p["gives"], p["calls"]) = (json!(OFF), json!(false)));
        self.forget_there(id);
    }

    fn said_there(&mut self, id: &str, v: Value) {
        let Some(t) = self.pcs.there.get_mut(id) else { return };
        match v["t"].as_str() {
            // the user there said yes
            Some("paired") => {
                let key = text(&self.known(id).cloned().unwrap_or_default()["chats"], "key");
                self.keep_pc(id, |p| (p["key"], p["calls"], p["gives"]) = (json!(key), json!(true), v["may"].clone()));
            }
            Some("home") => {
                let mut changed = false;
                for r in v["put"].as_array().into_iter().flatten() {
                    changed = true;
                    t.rows.insert(text(r, "id"), r.clone());
                }
                if v["whole"] == true {
                    let all: HashSet<String> = v["put"].as_array().into_iter().flatten().map(|r| text(r, "id")).collect();
                    t.rows.retain(|i, _| all.contains(i));
                    changed = true;
                }
                for d in v["drop"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    changed |= t.rows.remove(d).is_some();
                }
                if let Some(r) = v["root"].as_str() {
                    t.root = r.into();
                }
                if v["running"].is_array() {
                    t.live = v["running"].clone();
                }
                if changed {
                    t.unsaved = t.unsaved.or_else(|| Some(Instant::now()));
                    self.pcs.rev += 1;
                    // (a window asks for the list next, and reads it where it is kept)
                    self.save(id);
                }
                self.knows_term(id, v["term"].as_str());
                if let Some(may) = v["may"].as_str().filter(|m| conf_of(&self.conf, id).is_some_and(|p| p["gives"] != *m)) {
                    self.keep_pc(id, |p| p["gives"] = json!(may));
                    self.tell_state(id);
                }
                self.pcs.dirty = true;
            }
            Some("way") => {
                let url = text(&v, "url");
                if !url.is_empty() && conf_of(&self.conf, id).is_some_and(|p| p["url"] != url.as_str()) {
                    self.keep_pc(id, |p| p["url"] = json!(url));
                    self.moved(id, &url);
                }
            }
            Some("re") => self.answered_there(&v),
            Some("term") => {
                (t.term_asks, t.term_note) = (None, crate::session::shown(v["why"].as_str().unwrap_or_default(), 200));
                self.pcs.dirty = true;
            }
            Some("view" | "said" | "back" | "lost") => {
                let to: Vec<u64> = self.pcs.open.iter().filter(|o| o.1 == id && v["c"] == o.2.as_str()).map(|o| o.0).collect();
                to.into_iter().for_each(|c| self.to_core(c, &v));
            }
            _ => {}
        }
    }

    /// What it said of a terminal for this one: a tazuna that knows of them knows of pages too, and the way for both is open
    /// from then on.
    fn knows_term(&mut self, id: &str, term: Option<&str>) {
        let (Some(term), Some(t)) = (term, self.pcs.there.get_mut(id)) else { return };
        if term == "yes" {
            (t.term_asks, t.term_note) = (None, String::new());
        }
        if self.ways.has(id).is_none() && let Some(l) = &t.line {
            self.ways.set(id, Some(Arc::new(Mux::new(l.at.lock().unwrap_or_else(PoisonError::into_inner).contains("/ws?r="), l.net()))));
            let shut: Vec<String> = self.closed.lock().unwrap_or_else(PoisonError::into_inner).extract_if(.., |c| c.0 == id).map(|c| c.1).collect();
            if !shut.is_empty() {
                t.send(&json!({"op": "shut", "shells": shut}));
            }
        }
        if conf_of(&self.conf, id).is_some_and(|p| p["gives_term"] != term) {
            self.keep_pc(id, |p| p["gives_term"] = json!(term));
        }
    }

    fn save(&mut self, id: &str) {
        let Some(t) = self.pcs.there.get_mut(id) else { return };
        t.unsaved = None;
        let _ = keep_far(&self.base, id, LIST, &json!({"root": t.root, "at": now(), "rows": t.rows.values().collect::<Vec<_>>()}));
    }

    // What a window or a terminal here wants of the others

    fn to_core(&self, core: u64, v: &Value) {
        if let Some(c) = self.cores.get(&core) {
            let _ = c.out.try_send(json!({"type": "far", "v": v}).to_string());
        }
    }

    /// Whether `id` is reached, and what may be done there, to who has a conversation of it open.
    fn tell_state(&self, id: &str) {
        self.pcs.open.iter().filter(|o| o.1 == id).for_each(|o| self.to_core(o.0, &self.state(id)));
    }

    /// Whether computer `id` is reached now; null while it is being called for the first time.
    fn on_now(&self, id: &str) -> Value {
        match self.pcs.there.get(id) {
            Some(t) if t.line.is_some() && !t.on && !t.tried => Value::Null,
            t => json!(t.is_some_and(|t| t.on)),
        }
    }

    fn state(&self, id: &str) -> Value {
        let gives = conf_of(&self.conf, id).filter(|p| p["calls"] == true).map_or_else(|| json!(OFF), |p| p["gives"].clone());
        json!({"t": "state", "pc": id, "name": self.name_of(id), "on": self.on_now(id), "may": gives})
    }

    /// A tazuna here ended.
    pub(super) fn core_left(&mut self, core: u64) {
        self.pcs.looks.remove(&core);
        self.pcs.hears.remove(&core);
        self.pcs.waits.retain(|_, w| w.core != core);
        let its: Vec<(String, String)> = self.pcs.open.iter().filter(|o| o.0 == core).map(|o| (o.1.clone(), o.2.clone())).collect();
        for (pc, c) in its {
            self.close_there(core, &pc, &c);
        }
    }

    fn close_there(&mut self, core: u64, pc: &str, c: &str) {
        self.pcs.open.retain(|o| (o.0, o.1.as_str(), o.2.as_str()) != (core, pc, c));
        if !self.pcs.open.iter().any(|o| o.1 == pc && o.2 == c) && let Some(t) = self.pcs.there.get(pc) {
            t.send(&json!({"op": "close", "c": c}));
        }
    }

    /// Asks computer `pc` something for tazuna `core`: the answer comes as `re`, here and there.
    fn want(&mut self, core: u64, pc: &str, req: Value, mut v: Value, file: Option<PathBuf>) {
        self.pcs.asked_so_far += 1;
        let rid = self.pcs.asked_so_far;
        if v["once"].is_null() {
            v["once"] = json!(b64url(&seal::random::<9>()));
        }
        let (parts, went) = (file.is_some(), self.pcs.there.get(pc).is_some_and(|t| t.on));
        self.pcs.waits.insert(rid, Wait { core, pc: pc.into(), req, v: v.clone(), until: Instant::now() + if parts { PART } else { PATIENT }, file, went });
        if parts {
            return self.part_of(rid, 0);
        }
        v["rid"] = json!(rid);
        if let Some(t) = self.pcs.there.get(pc) {
            t.send(&v);
        }
    }

    /// The part of a file from byte `at` on.
    fn part_of(&mut self, rid: u64, at: u64) {
        use std::io::{Read, Seek, SeekFrom};
        let Some(w) = self.pcs.waits.get_mut(&rid) else { return };
        let Some(path) = &w.file else { return };
        w.until = Instant::now() + PART;
        let read = || -> Result<(u64, Vec<u8>)> {
            let (mut f, mut b) = (std::fs::File::open(path)?, vec![]);
            let of = f.metadata()?.len();
            f.seek(SeekFrom::Start(at))?;
            f.take(PIECE).read_to_end(&mut b)?;
            Ok((of, b))
        };
        match read() {
            Ok((of, part)) => {
                let v = json!({"op": "file", "rid": rid, "f": w.v["f"], "name": path.file_name().map(|n| n.to_string_lossy()), "at": at, "of": of});
                if let Some(l) = self.pcs.there.get(&w.pc).filter(|t| t.on).and_then(|t| t.line.as_ref()) {
                    l.send(&v, &part);
                }
            }
            Err(e) => {
                let (core, req) = (w.core, w.req.clone());
                self.pcs.waits.remove(&rid);
                self.to_core(core, &json!({"t": "re", "req": req, "error": format!("{e}")}));
            }
        }
    }

    fn answered_there(&mut self, v: &Value) {
        let Some(rid) = v["rid"].as_u64() else { return };
        // (a file: the other computer says how far it is, and at the end where it lies)
        if let (Some(at), Some(true)) = (v["v"]["at"].as_u64(), self.pcs.waits.get(&rid).map(|w| w.file.is_some())) {
            return self.part_of(rid, at);
        }
        let Some(w) = self.pcs.waits.remove(&rid) else { return };
        // a new conversation is there: it is open here from now on
        if let (Some("new"), Some(c)) = (w.v["op"].as_str(), v["v"]["c"].as_str()) {
            self.open_there(w.core, &w.pc, c, &text(&w.v, "dir"));
        }
        if !self.beside_said(&w, &v["v"], &v["error"]) {
            self.to_core(w.core, &json!({"t": "re", "req": w.req, "v": v["v"], "error": v["error"]}));
        }
    }

    /// The answer to what a window asked beside a conversation: a page there by an address here, what runs there, whether
    /// something of a page changed, a terminal. False: it was none of these.
    fn beside_said(&mut self, w: &Wait, v: &Value, error: &Value) -> bool {
        let Some(op) = w.v["op"].as_str().filter(|o| matches!(*o, "page" | "servers" | "changed" | "term")) else { return false };
        let name = crate::far::list::short_name(&self.name_of(&w.pc));
        let done = (|| -> Result<Value> {
            if let Some(e) = error.as_str() {
                bail!("{}", crate::session::shown(e, 300));
            }
            Ok(match (op, w.v["port"].as_u64().and_then(|p| u16::try_from(p).ok())) {
                ("page", Some(port)) => {
                    let (page, url) = self.near.port(&w.pc, &name, port, w.v["path"].as_str().unwrap_or("/"))?;
                    // (a page of one server asks another one there: what else runs is opened here too)
                    let t = self.pcs.there.get(&w.pc);
                    self.near.beside(&w.pc, &name, t.iter().flat_map(|t| t.servers.iter().copied()));
                    if t.is_some_and(|t| t.servers_at.is_none_or(|t| t.elapsed() > Duration::from_secs(20))) {
                        self.want(0, &w.pc, Value::Null, json!({"op": "servers"}), None);
                    }
                    json!({"page": page, "url": url})
                }
                ("page", None) => {
                    let (page, url) = self.near.files(&w.pc, &name, v)?;
                    json!({"page": page, "url": url})
                }
                ("servers", _) => {
                    // (as many as that computer's tazuna says at most; each has a listener here)
                    let v = json!(v.as_array().map(|a| &a[..a.len().min(12)]).unwrap_or_default());
                    let ports = v.as_array().into_iter().flatten().filter_map(|s| s["port"].as_u64().and_then(|p| u16::try_from(p).ok())).filter(|p| *p >= 1024).collect();
                    if let Some(t) = self.pcs.there.get_mut(&w.pc) {
                        (t.servers, t.servers_at) = (ports, Some(Instant::now()));
                        if w.core == 0 {
                            self.near.beside(&w.pc, &name, t.servers.iter().copied());
                        }
                    }
                    json!({"servers": v})
                }
                ("changed", _) => json!({"yes": *v == true}),
                _ => json!({}),
            })
        })();
        if op == "term" {
            if let (Err(e), Some(t)) = (done, self.pcs.there.get_mut(&w.pc)) {
                (t.term_asks, t.term_note) = (None, format!("{e:#}"));
            }
            self.pcs.dirty = true;
            return true;
        }
        let mut m = done.unwrap_or_else(|e| json!({"error": format!("{e:#}")}));
        (m["type"], m["ok"], m["req"]) = (json!(format!("far_{op}")), json!(m["error"].is_null()), w.req.clone());
        if let Some(c) = self.cores.get(&w.core) {
            let _ = c.out.try_send(m.to_string());
        }
        true
    }

    fn open_there(&mut self, core: u64, pc: &str, c: &str, dir: &str) {
        if !self.pcs.open.iter().any(|o| (o.0, o.1.as_str(), o.2.as_str()) == (core, pc, c)) {
            self.pcs.open.push((core, pc.into(), c.into(), dir.into()));
        }
        // (asked again it says all of it, to every window that has it open)
        if let Some(t) = self.pcs.there.get(pc) {
            t.send(&json!({"op": "open", "c": c, "dir": dir}));
        }
        self.hold();
        self.to_core(core, &self.state(pc));
    }

    /// `far`: a conversation of another computer's, from the tazuna here that shows it (far.rs).
    pub(super) fn far(&mut self, core: u64, v: &Value) {
        self.know();
        let (pc, c, dir) = (text(v, "pc"), text(v, "c"), text(v, "dir"));
        match v["do"].as_str() {
            Some("open") => {
                self.open_there(core, &pc, &c, &dir);
                self.hold();
            }
            Some("close") => self.close_there(core, &pc, &c),
            Some("again") => {
                if let Some(t) = self.pcs.there.get(&pc) {
                    t.send(&json!({"op": "open", "c": c, "dir": dir}));
                }
            }
            Some("kept") => {
                if let Some(t) = self.pcs.there.get_mut(&pc) {
                    self.pcs.dirty |= t.kept.insert(c);
                }
            }
            Some("file") => self.want(core, &pc, v["req"].clone(), json!({"op": "file", "f": v["f"]}), Some(PathBuf::from(text(v, "path")))),
            Some("ask") => {
                self.want(core, &pc, v["req"].clone(), v["v"].clone(), None);
                self.hold();
                if v["v"]["op"] == "new" {
                    self.to_core(core, &self.state(&pc));
                }
            }
            _ => {}
        }
    }

    /// `computers`: who there is, and what is allowed between them, from a window or a terminal here.
    pub(super) fn computers(&mut self, core: u64, v: &Value) {
        self.know();
        let id = text(v, "id");
        let done = match v["do"].as_str() {
            Some("look") => {
                self.pcs.looks.insert(core);
                self.hold();
                return self.tell_others(Some(core));
            }
            Some("hear") => {
                self.pcs.looks.remove(&core);
                self.pcs.hears.insert(core);
                self.hold();
                return self.tell_others(Some(core));
            }
            Some("ask") => self.ask_there(&id),
            Some("leave") => {
                self.leave_there(&id);
                Ok(())
            }
            Some("ours") => self.allow_pc(&id, &text(v, "may")),
            Some("answer") if self.pcs.terms.iter().any(|t| v["ask"] == t.0) => self.answer_term(v["ask"].as_u64().unwrap_or(0), v["yes"] == true),
            Some("answer") => self.answer_pc(v["ask"].as_u64().unwrap_or(0), v["yes"] == true, &text(v, "may")),
            // (as for a phone: what the system starts at login)
            Some("closed") => self.setting(core, &json!({"do": "closed", "on": v["on"], "req": v["req"]})).map(|_| {
                self.settings.remove(&core);
            }),
            Some("rename" | "hide" | "search") => {
                let (mut ask, req) = (v.clone(), v["req"].clone());
                ask["op"] = v["do"].clone();
                ask.as_object_mut().map(|o| ["do", "id", "req"].iter().for_each(|k| drop(o.remove(*k))));
                self.want(core, &id, req, ask, None);
                Ok(())
            }
            // a page there: a file as conversation `c` in `dir` names it, or what runs on a port
            Some("page") => {
                let port = v["server"].as_str().map(|s| s.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()).unwrap_or(80));
                let ask = match port {
                    Some(p) => json!({"op": "page", "port": p, "path": v["path"]}),
                    None => json!({"op": "page", "dir": crate::far::split(&text(v, "dir")).map_or_else(|| text(v, "dir"), |d| d.1.into()), "file": v["file"], "c": v["c"]}),
                };
                return self.want(core, &id, v["req"].clone(), ask, None);
            }
            Some("servers") => return self.want(core, &id, v["req"].clone(), json!({"op": "servers"}), None),
            Some("changed") => {
                let ask = self.near.loaded(&id, &text(v, "origin")).map(|mut l| {
                    l["op"] = json!("changed");
                    l
                });
                return match ask {
                    Some(ask) => self.want(core, &id, v["req"].clone(), ask, None),
                    // (one of a server's: that tells its page itself)
                    None => self.cores.get(&core).into_iter().for_each(|c| drop(c.out.try_send(json!({"type": "far_changed", "ok": true, "req": v["req"], "yes": false}).to_string()))),
                };
            }
            // a terminal there: the user says yes there; and one of theirs here
            Some("term") => {
                if let Some(t) = self.pcs.there.get_mut(&id) {
                    (t.term_asks, t.term_note) = (Some(Instant::now()), String::new());
                    self.want(core, &id, Value::Null, json!({"op": "term"}), None);
                }
                Ok(())
            }
            Some("term_leave") => {
                if let Some(t) = self.pcs.there.get_mut(&id) {
                    (t.term_asks, t.term_note) = (None, String::new());
                    t.send(&json!({"op": "term_leave"}));
                }
                Ok(())
            }
            Some("ours_term") => self.allow_term(&id, v["on"] == true),
            _ => Err(anyhow::anyhow!("unknown: {}", v["do"])),
        };
        if let Err(e) = done && safe(&id) {
            let base = self.base.clone();
            self.pcs.there.entry(id.clone()).or_insert_with(|| There::load(&base, &id)).note = format!("{e:#}");
        }
        self.tell_others(Some(core));
        self.pcs.dirty = true;
    }

    /// This one wants to see `id`'s conversations: the user says yes there.
    fn ask_there(&mut self, id: &str) -> Result<()> {
        self.known(id).context("That computer is not linked any more.")?;
        let base = self.base.clone();
        let t = self.pcs.there.entry(id.into()).or_insert_with(|| There::load(&base, id));
        (t.asks, t.number, t.note, t.line, t.on) = (Some(Instant::now()), None, String::new(), None, false);
        // (where it is reached may be a while old, or new: `know` calls once that is heard)
        self.synced();
        self.call(id);
        Ok(())
    }

    /// Not asked any more, or not shown. What it allowed stays its own to take back.
    fn leave_there(&mut self, id: &str) {
        if self.pcs.there.get(id).is_some_and(|t| t.asks.is_some()) && conf_of(&self.conf, id).is_none_or(|p| p["calls"] != true) {
            self.pcs.there.remove(id);
            self.pcs.dirty = true;
            return;
        }
        self.keep_pc(id, |p| p["calls"] = json!(false));
        self.forget_there(id);
    }

    /// What `id` may do with the conversations here: once its key was compared, in either direction.
    fn allow_pc(&mut self, id: &str, may: &str) -> Result<()> {
        ensure!(matches!(may, OFF | "read" | "write"), "unknown: {may}");
        ensure!(conf_of(&self.conf, id).is_some_and(|p| p["key"].is_string()), "{} asks for them there first.", self.name_of(id));
        self.keep_pc(id, |p| {
            p["may"] = json!(may);
            // (a terminal can do all of it: only beside the yes to more than reading, and not back by itself with that)
            if may != "write" {
                p["term"] = json!(false);
            }
        });
        if may != "write" {
            self.shells.end_of(id);
            self.pcs.terms.retain(|t| t.1 != id);
            // (what it has open of the servers here breaks off; its pages come again by themselves)
            self.phones.values().for_each(|p| if let Stage::In(i) = &p.stage && i.pc.as_deref() == Some(id) && let Some(m) = &i.net {
                m.cut();
            });
        }
        if may == OFF {
            self.shut(id);
        } else if let Some(t) = self.pcs.there.get(id) {
            // (it shows them from now on, without a question of its own)
            t.send(&json!({"op": "gives", "may": may, "rid": 1_u64 << 40}));
        }
        self.dirty = true;
        Ok(())
    }

    /// Whether computer `id` may have a terminal here: every command, as this user.
    fn allow_term(&mut self, id: &str, on: bool) -> Result<()> {
        ensure!(!on || conf_of(&self.conf, id).is_some_and(|p| p["key"].is_string() && p["may"] == "write"), "Let {} read and answer first.", self.name_of(id));
        self.pcs.terms.retain(|t| t.1 != id);
        self.keep_pc(id, |p| p["term"] = json!(on));
        if !on {
            self.shells.end_of(id);
        }
        self.dirty = true;
        Ok(())
    }

    /// The user's word on the question for a terminal here.
    fn answer_term(&mut self, ask: u64, yes: bool) -> Result<()> {
        let i = self.pcs.terms.iter().position(|t| t.0 == ask).context("It does not ask any more.")?;
        let (_, pc, _) = self.pcs.terms.remove(i);
        if yes {
            return self.allow_term(&pc, true);
        }
        self.say_term(&pc, &format!("{} said no.", crate::far::list::short_name(&self.name)));
        Ok(())
    }

    /// What became of its question, to computer `pc`.
    fn say_term(&mut self, pc: &str, why: &str) {
        let at: Vec<u64> = self.phones.iter().filter(|(_, p)| matches!(&p.stage, Stage::In(i) if i.pc.as_deref() == Some(pc))).map(|(i, _)| *i).collect();
        at.into_iter().for_each(|i| self.send(i, &json!({"t": "term", "why": why})));
        self.pcs.dirty = true;
    }

    /// The user's word to a computer that asks here.
    fn answer_pc(&mut self, asker: u64, yes: bool, may: &str) -> Result<()> {
        let Some(p) = self.phones.get_mut(&asker).filter(|p| matches!(p.stage, Stage::Asking(.., Some(_)))) else { bail!("It does not ask any more.") };
        if !yes {
            self.refuse(asker, &End("The user there said no.").into());
            self.pcs.dirty = true;
            return Ok(());
        }
        let Stage::Asking(mut seal, open, met, Some(id)) = std::mem::replace(&mut p.stage, Stage::New) else { return Ok(()) };
        let may = if may == READ { READ } else { "write" };
        p.out.send(Got::Bytes(seal.seal(json!({"t": "paired", "may": may}).to_string().as_bytes())));
        self.keep_pc(&id, |p| (p["key"], p["may"], p["seen"]) = (json!(b64url(&met.device)), json!(may), json!(now())));
        self.enter(asker, seal, open, format!("pc:{id}"))
    }

    /// How it all stands, to every tazuna here that shows it, where that changed; to `one` in any case.
    pub(super) fn tell_others(&mut self, one: Option<u64>) {
        let v = self.others_view();
        let changed = v != self.pcs.told;
        for id in self.pcs.looks.union(&self.pcs.hears).filter(|id| changed || Some(**id) == one) {
            if let Some(c) = self.cores.get(id) {
                let _ = c.out.try_send(v.to_string());
            }
        }
        self.pcs.told = v;
    }

    fn others_view(&self) -> Value {
        let k = self.pcs.known.as_ref();
        let (mut list, mut live) = (vec![], vec![]);
        for c in k.iter().flat_map(|k| k.all.iter()).filter(|c| c["gone"].is_null()) {
            let id = text(c, "id");
            if k.is_some_and(|k| k.here == id) {
                list.insert(0, json!({"id": id, "name": c["name"], "system": c["system"], "here": true, "on": true, "may": "write", "ours": "write", "known": true, "home": "", "folders": [], "kept": []}));
                continue;
            }
            let (e, t) = (conf_of(&self.conf, &id), self.pcs.there.get(&id));
            let gives = e.filter(|p| p["calls"] == true).and_then(|p| p["gives"].as_str()).unwrap_or(OFF);
            let (mut folders, mut seen): (Vec<String>, HashSet<&str>) = (vec![], HashSet::new());
            let mut rows: Vec<&Value> = t.map(|t| t.rows.values().collect()).unwrap_or_default();
            rows.sort_by_key(|r| std::cmp::Reverse(r["at"].as_u64()));
            let root = t.map_or("", |t| &t.root);
            for d in rows.iter().filter_map(|r| r["dir"].as_str()).filter(|d| *d != root) {
                if seen.insert(d) {
                    folders.push(format!("@{id}|{d}"));
                }
            }
            let kept: Vec<&Value> = t.map(|t| rows.iter().filter(|r| r["ids"].as_array().into_iter().flatten().chain([&r["id"]]).filter_map(Value::as_str).any(|i| t.kept.contains(i))).map(|r| &r["id"]).collect()).unwrap_or_default();
            // (heard last by this computer itself, or by the account's server)
            let at = e.and_then(|p| p["seen"].as_u64()).unwrap_or(0).max(c["seen"].as_u64().unwrap_or(0) / 1000);
            let asks = t.is_some_and(|t| t.asks.is_some());
            list.push(json!({"id": id, "name": c["name"], "system": c["system"], "on": self.on_now(&id), "seen": at, "may": if asks { "asks" } else { gives },
                "number": t.and_then(|t| t.number.as_ref()), "ours": e.map_or_else(|| json!(OFF), |p| p["may"].clone()), "known": e.is_some_and(|p| p["key"].is_string()),
                "able": c["chats"]["key"].is_string(), "old": !sync::shows(c), "home": format!("@{id}|~"), "folders": folders, "kept": kept, "note": t.map_or("", |t| &t.note)}));
            if let (Some(c), Some(e)) = (list.last_mut(), e) {
                c["ours_term"] = json!(e["term"] == true);
                // (one that says nothing of it is an earlier version)
                if gives != OFF && let Some(has) = e["gives_term"].as_str() {
                    c["term"] = json!(if has != "yes" && t.is_some_and(|t| t.term_asks.is_some()) { "asks" } else { has });
                    c["term_note"] = json!(t.map_or("", |t| &t.term_note));
                }
            }
            for r in t.and_then(|t| t.live.as_array()).into_iter().flatten() {
                let d = text(r, "dir");
                live.push(json!({"id": r["c"], "dir": if d == root { format!("@{id}|~") } else { format!("@{id}|{d}") }, "title": r["title"], "state": r["state"]}));
            }
        }
        let asks = self.phones.iter().find_map(|(i, p)| if let Stage::Asking(_, _, m, Some(id)) = &p.stage { Some(json!({"ask": i, "id": id, "name": self.name_of(id), "number": m.number})) } else { None });
        let asks = asks.or_else(|| self.pcs.terms.first().map(|(i, pc, _)| json!({"ask": i, "id": pc, "name": self.name_of(pc), "term": true})));
        json!({"type": "computers", "list": list, "live": live, "asks": asks, "closed": self.conf["closed"] == true, "rev": self.pcs.rev})
    }

    // This computer, for another one

    /// The first word of a computer that wants to see the conversations here: who it is, by the account, and the way to go on.
    pub(super) fn asks_pc(&mut self, m: &Value) -> Result<(Value, seal::Meeting)> {
        self.know();
        let id = text(m, "pc");
        if self.known(&id).is_none_or(|k| k["chats"]["key"].is_null()) {
            // (linked a moment ago: heard with the next look at the account. 3 seconds after the last one, 6, 12: anybody can
            // come here, and is not to make this computer ask all the time)
            let since = self.pcs.synced.map(|s| s.elapsed());
            if since.is_none_or(|s| s > LATER) {
                self.pcs.strange = 0;
            }
            if since.is_none_or(|s| s > Duration::from_secs(3 << self.pcs.strange.min(9))) {
                self.pcs.strange += 1;
                self.synced();
            }
            return Err(Soon(format!("{} has not heard of this computer yet. It looks now.", self.name)).into());
        }
        let (since, n) = self.pcs.firsts.filter(|(t, _)| t.elapsed() < CODE).unwrap_or((Instant::now(), 0));
        ensure!(n < ASKED, "Too many questions in a short time. Wait ten minutes.");
        self.pcs.firsts = Some((since, n + 1));
        seal::meet(&self.key, m)
    }

    /// It knows what the account's computers know, and is the one it says: the user is asked, or was before.
    pub(super) fn met_pc(&mut self, at: u64, meeting: seal::Meeting, id: String, m: &Value) -> Result<()> {
        let secret = self.pcs.known.as_ref().context("This computer is not linked any more.")?.secret;
        let (answer, seal, open, met) = meeting.done(&self.key, &secret, m)?;
        ensure!(self.known(&id).is_some_and(|k| k["chats"]["key"] == b64url(&met.device)), "That is not the computer it says it is.");
        let Some(p) = self.phones.get_mut(&at) else { return Ok(()) };
        p.stage = Stage::Asking(seal, open, met, Some(id.clone()));
        p.out.send(Got::Text(answer.to_string()));
        self.pcs.dirty = true;
        // (let in already: it stopped showing them for a while)
        match conf_of(&self.conf, &id).filter(|p| p["key"].is_string()).and_then(|p| p["may"].as_str()).map(String::from) {
            Some(may) if may != OFF => self.answer_pc(at, true, &may),
            _ => {
                // one question of a computer at a time
                let old: Vec<u64> = self.phones.iter().filter(|(i, p)| **i != at && matches!(&p.stage, Stage::Asking(.., Some(o)) if *o == id)).map(|(i, _)| *i).collect();
                old.into_iter().for_each(|i| self.refuse(i, &End("It asked again.").into()));
                Ok(())
            }
        }
    }

    /// The key computer `id` proves itself with, if it is let in.
    pub(super) fn key_of_pc(&mut self, id: &str) -> Result<Vec<u8>> {
        self.know();
        // (whether it still is the account's: asked again now and then)
        if self.pcs.synced.is_none_or(|s| s.elapsed() > LATER) {
            self.synced();
        }
        let e = conf_of(&self.conf, id).filter(|p| p["may"].as_str().is_some_and(|m| m != OFF)).context(End(PARTED))?;
        crate::oauth::unb64url(&text(e, "key"))
    }

    pub(super) fn lets_pc(&self, id: &str) -> bool {
        conf_of(&self.conf, id).is_some_and(|p| p["key"].is_string() && p["may"].as_str().is_some_and(|m| m != OFF))
    }

    /// What another computer asks: this list, and nothing else.
    pub(super) fn ask_pc(&mut self, id: u64, pc: &str, v: &Value, more: &[u8]) -> Result<()> {
        ensure!(self.lets_pc(pc), End(PARTED));
        let writes = conf_of(&self.conf, pc).is_some_and(|p| p["may"] == "write");
        let by = pages::By { pc: pc.into(), writes };
        let (key, rid) = (text(v, "c"), v["rid"].clone());
        let dir = if v["dir"] == "~" { platform::home().unwrap_or_default().to_string_lossy().into_owned() } else { text(v, "dir") };
        let Some(Phone { stage: Stage::In(me), .. }) = self.phones.get_mut(&id) else { return Ok(()) };
        let done: Result<Value> = match v["op"].as_str() {
            Some("ping") => Ok(json!(true)),
            Some("net") => return self.net(id, by, more),
            // a page of a conversation's folder, or of what runs here (pages.rs)
            Some("page") if v["port"].is_u64() => {
                let port = v["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(0);
                if writes {
                    return self.beside(id, rid, move |_| pages::answers_at(port));
                }
                Err(anyhow::anyhow!("{} lets this computer only read: what runs there opens with \"Read and answer\".", self.name))
            }
            Some("page") => {
                let (folder, file, secret) = (PathBuf::from(&dir), text(v, "file"), self.secret);
                let known = v["dir"] == "~" || self.folders().contains(&folder) || self.briefs().any(|b| b["dir"] == dir.as_str());
                let shown = self.core_of(&key).is_some_and(|c| files::names(&self.cores[&c].whole.blocks, &file));
                if known {
                    return self.beside(id, rid, move |_| pages::page(&secret, &by, &folder, &file, shown));
                }
                Err(anyhow::anyhow!("tazuna has not worked in that folder there."))
            }
            Some("changed") => {
                let (secret, v) = (self.secret, v.clone());
                return self.beside(id, rid, move |_| pages::changed(&secret, &by, &v));
            }
            Some("servers") if writes => {
                let known = self.folders();
                return self.beside(id, rid, move |_| Ok(json!(pages::servers(&known))));
            }
            Some("servers") => Ok(json!([])),
            Some("term") if !writes => Err(anyhow::anyhow!("{} lets this computer only read.", self.name)),
            Some("term") => {
                if conf_of(&self.conf, pc).is_none_or(|p| p["term"] != true) && !self.pcs.terms.iter().any(|t| t.1 == pc) {
                    self.pcs.terms.push((self.next.fetch_add(1, Ordering::Relaxed) as u64, pc.into(), Instant::now()));
                    self.pcs.dirty = true;
                }
                // (it may have been allowed by now: that alone is said again)
                me.home.as_object_mut().into_iter().for_each(|h| drop(h.remove("term")));
                self.dirty = true;
                Ok(json!(true))
            }
            Some("term_leave") => {
                self.pcs.terms.retain(|t| t.1 != pc);
                self.pcs.dirty = true;
                Ok(json!(true))
            }
            Some("shut") => {
                v["shells"].as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|s| self.shells.close(pc, s));
                Ok(json!(true))
            }
            Some("open") => {
                me.chats.insert(key.clone(), All::default());
                if let Err(e) = self.bring(&key, &dir) {
                    self.send(id, &json!({"t": "lost", "c": key, "why": format!("{e:#}")}));
                }
                return Ok(self.look());
            }
            Some("close") => {
                me.chats.remove(&key);
                self.end_new(&key);
                return Ok(self.look());
            }
            Some("talk" | "new" | "rename" | "hide") if self.once.iter().any(|(o, _)| v["once"] == o.as_str()) => Ok(self.once.iter().find(|(o, _)| v["once"] == o.as_str()).map(|(_, a)| a.clone()).unwrap_or_default()),
            Some("talk") if !may_pc(&v["do"], true) => Err(anyhow::anyhow!("That is only done on {} itself.", self.name)),
            Some("talk") if !may_pc(&v["do"], writes) => Err(anyhow::anyhow!("{} lets this computer only read.", self.name)),
            Some("new" | "file" | "rename" | "hide") if !writes => Err(anyhow::anyhow!("{} lets this computer only read.", self.name)),
            Some("talk") => {
                let mut d = v["do"].clone();
                d["pc"] = json!(id);
                let r = if d["op"] == "send" { self.bring(&key, &dir) } else { Ok(()) }.and_then(|()| match self.core_of(&key) {
                    Some(c) => self.cores[&c].out.try_send(d.to_string()).ok().with_context(|| format!("tazuna does not answer on {}", self.name)),
                    None => self.mine.get_mut(&key).map(|m| m.first.push(d)).with_context(|| format!("{} is still opening this conversation.", self.name)),
                });
                self.did(v, r.map(|()| json!(true)))
            }
            // a tazuna for a new conversation, there while that is looked at or once something was sent
            Some("new") => {
                self.started += 1;
                let (key, folder) = (format!("new-{}-{}", now(), self.started), PathBuf::from(&dir));
                let known = v["dir"] == "~" || self.folders().contains(&folder);
                let r = if known { Ok(()) } else { Err(anyhow::anyhow!("tazuna has not worked in that folder yet. Start there on {} once.", self.name)) };
                // (on the model that new conversations start on in the window here)
                let pick = &self.conf["start"];
                let first = pick["model"].is_string().then(|| json!({"op": "model", "model": pick["model"], "url": pick["url"], "key_env": pick["key_env"], "effort": pick["effort"], "restore": true}));
                let r = r.and_then(|()| self.start(&key, &folder, None, first.into_iter().collect())).map(|()| json!({"c": key}));
                self.did(v, r)
            }
            Some("file") => files::take(&self.base, v, more),
            Some("pic") => {
                let (path, v) = (text(v, "path"), v.clone());
                match self.core_of(&key).map(|c| &self.cores[&c]).filter(|c| files::shows_all(&c.whole.blocks, &path)).map(|c| PathBuf::from(text(&c.brief, "dir"))) {
                    Some(cwd) => return self.beside(id, rid, move |_| files::picture(&cwd, &path, &v)),
                    None => Err(anyhow::anyhow!("This conversation does not show that picture.")),
                }
            }
            Some("search") => {
                let (q, dirs) = (text(v, "q"), self.folders().iter().map(|f| f.to_string_lossy().into_owned()).collect::<Vec<_>>());
                return self.beside(id, rid, move |b| Ok(json!(crate::search_conversations(&b, &dirs, q.trim()).unwrap_or_default())));
            }
            Some(op @ ("rename" | "hide")) => {
                // (one taken off the list is not in it: it can be put back)
                let gone = op == "hide" && v["hidden"] == false && crate::conversation_names(&self.base)[key.as_str()]["hidden"] == true;
                let r = if key.is_empty() || key.contains(['/', '\\']) || !gone && !self.list.iter().any(|r| r["id"] == key.as_str()) { Err(anyhow::anyhow!("That conversation is not on {} any more.", self.name)) } else {
                    let (field, value) = if op == "rename" { ("title", json!(text(v, "title").trim().chars().take(120).collect::<String>())) } else { ("hidden", json!(v["hidden"] != false)) };
                    crate::name_conversation(&self.base, &key, field, value)
                };
                self.list_of = None;
                self.read_list();
                self.did(v, r.map(|()| json!(true)))
            }
            // it lets this one see its own from now on, or more or less than before
            Some("gives") => {
                let was = conf_of(&self.conf, pc).map(|p| text(p, "gives")).unwrap_or_default();
                let may = text(v, "may");
                if matches!(may.as_str(), "read" | "write") {
                    self.keep_pc(pc, |p| {
                        p["gives"] = json!(may);
                        if was == OFF {
                            p["calls"] = json!(true);
                        }
                    });
                    self.tell_state(pc);
                }
                Ok(json!(true))
            }
            _ => Err(anyhow::anyhow!("{}'s tazuna does not know this. Update it there.", self.name)),
        };
        let answer = match done {
            Ok(x) => json!({"t": "re", "rid": rid, "v": x}),
            Err(e) => json!({"t": "re", "rid": rid, "error": format!("{e:#}")}),
        };
        self.send(id, &answer);
        Ok(())
    }

    /// A packet of its pages and terminals (tunnel.rs). What it opens is answered on a thread of its own.
    fn net(&mut self, id: u64, by: pages::By, packet: &[u8]) -> Result<()> {
        let Some(Phone { stage: Stage::In(me), out, .. }) = self.phones.get_mut(&id) else { return Ok(()) };
        let (tx, relay) = (self.tx.clone(), out.relayed());
        let new = me.net.get_or_insert_with(|| Mux::new(relay, move |b| tx.send(Ev::Net(id, b)).is_ok())).took(packet)?;
        let leave = (by.writes && conf_of(&self.conf, &by.pc).is_some_and(|p| p["term"] == true)).then(|| self.shells.leave(&by.pc));
        for (what, s) in new {
            let (shells, secret, by, name) = (self.shells.clone(), self.secret, by.clone(), self.name.clone());
            std::thread::spawn(move || {
                let what: Value = serde_json::from_str(&what).unwrap_or_default();
                match (what["shell"].is_string(), leave) {
                    (true, Some(l)) => shells.serve(&by.pc, l, &what, s),
                    (true, None) => {
                        let s: Stream = s;
                        let _ = crate::pty::put(&mut &s, crate::pty::NONE, format!("{name} gives this computer no terminal.").as_bytes());
                        s.done();
                    }
                    (false, _) => drop(pages::serve(&secret, &by, &what, s)),
                }
            });
        }
        Ok(())
    }

    /// A new conversation nobody looks at any more, and nothing was said in it: its tazuna ends now.
    pub(super) fn end_new(&mut self, key: &str) {
        let looked = self.phones.values().any(|p| matches!(&p.stage, Stage::In(i) if i.chats.contains_key(key)));
        let empty = self.core_of(key).is_none_or(|c| self.cores[&c].brief["id"].is_null() && self.cores[&c].brief["busy"] != true && self.cores[&c].brief["last"].as_str().is_none_or(str::is_empty));
        if !looked && empty && key.starts_with("new-") && let Some(mut m) = self.mine.remove(key) {
            use std::io::Write;
            let _ = writeln!(m.stdin, "{}", json!({"op": "quit"}));
            // (it is waited for beside this thread, so that nothing of it is left)
            std::thread::spawn(move || m.child.wait());
        }
    }

    /// What the other computers get of the list: which conversations there are, and which work or wait for an answer.
    pub(super) fn home_pc(&self) -> (Value, HashMap<String, Value>) {
        let running: Vec<Value> = self.briefs().filter(|b| b["busy"] == true || !b["asking"].is_null()).map(|b| {
            let ids = names_of(b);
            let row = self.list.iter().find(|r| r["ids"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|i| ids.contains(i)));
            let c = row.map(|r| r["id"].clone()).or_else(|| Some(b["id"].clone()).filter(Value::is_string)).unwrap_or_else(|| b["of"].clone());
            json!({"c": c, "dir": b["dir"], "title": self.titled(b), "state": if b["asking"].is_null() { "working" } else { "asking" }})
        }).collect();
        let root = platform::home().map(|h| crate::platform::plain(&session_folder(&h)).to_string());
        (json!({"v": env!("CARGO_PKG_VERSION"), "root": root, "running": running}), self.list.iter().map(|r| (text(r, "id"), r.clone())).collect())
    }

    /// Another computer gets what changed since it last heard: the list, and each conversation it has open.
    pub(super) fn show_pc(&mut self, id: u64, home: &(Value, HashMap<String, Value>)) {
        let Some(Phone { stage: Stage::In(i), .. }) = self.phones.get(&id) else { return };
        let Some((may, term)) = i.pc.as_ref().and_then(|pc| conf_of(&self.conf, pc)).map(|p| (p["may"].clone(), p["term"] == true)) else { return };
        let at: Vec<(String, Option<u64>)> = i.chats.keys().map(|c| (c.clone(), self.core_of(c))).collect();
        let Some(Phone { out, stage: Stage::In(i), .. }) = self.phones.get_mut(&id) else { return };
        if out.busy() {
            self.dirty = true;
            return;
        }
        let mut news = vec![];
        // (the list is read a moment after this one came in: not told that there is nothing until then)
        if self.list_of.is_some() || !self.listing {
            let first = i.home.is_null();
            let mut top = home.0.clone();
            (top["may"], top["term"]) = (may, json!(if term { "yes" } else { "no" }));
            let mut n: Value = top.as_object().into_iter().flatten().filter(|(k, v)| i.home.get(k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>().into();
            let put: Vec<&Value> = home.1.iter().filter(|(id, r)| i.rows.get(*id) != Some(r)).map(|(_, r)| r).collect();
            let drop: Vec<&String> = i.rows.keys().filter(|id| !home.1.contains_key(*id)).collect();
            if first {
                n["whole"] = json!(true);
            }
            if first || !put.is_empty() {
                n["put"] = json!(put);
            }
            if !drop.is_empty() {
                n["drop"] = json!(drop);
            }
            if n.as_object().is_some_and(|o| !o.is_empty()) {
                n["t"] = json!("home");
                (i.home, i.rows) = (top, home.1.clone());
                news.push(n);
            }
        }
        for (c, core) in at {
            let Some(w) = core.and_then(|c| self.cores.get(&c)).map(|c| &c.whole).filter(|w| !w.top.is_empty()) else { continue };
            if let Some(mut n) = i.chats.get_mut(&c).and_then(|a| a.news(w)) {
                (n["t"], n["c"]) = (json!("view"), json!(c));
                news.push(n);
            }
        }
        for n in news {
            out.send(Got::Bytes(i.seal.seal(n.to_string().as_bytes())));
        }
    }

    /// A line of a tazuna here that is for one other computer: what it asked (`said`), or a message that was not taken.
    pub(super) fn line_for_pc(&mut self, core: u64, to: Option<u64>, t: &str, k: &str, v: &Value) {
        let names = self.cores.get(&core).map(|c| names_of(&c.brief)).unwrap_or_default();
        let at: Vec<(u64, String)> = self.phones.iter().filter(|(i, _)| to.is_none_or(|t| t == **i)).filter_map(|(i, p)| match &p.stage {
            Stage::In(me) => me.chats.keys().find(|c| names.contains(*c)).map(|c| (*i, c.clone())),
            _ => None,
        }).collect();
        for (i, c) in at {
            let mut n = json!({"t": t, "c": c});
            n[k] = v.clone();
            self.send(i, &n);
        }
    }

    /// Whether another computer's marker is there: the host stays beside the user's tazunas for it.
    pub(super) fn beside_pcs(&self) -> bool {
        dir(&self.base).join(PCS).exists()
    }

    /// Whether Tailscale is to be open for them: once one is let in, or while somebody looks who may ask or be asked.
    pub(super) fn wants_door(&self) -> bool {
        lets_in(&self.conf) || !self.settings.is_empty() || self.phones.values().any(|p| matches!(p.stage, Stage::Asking(.., Some(_))))
    }
}

#[cfg(test)]
#[path = "pcs_tests.rs"]
mod tests;
