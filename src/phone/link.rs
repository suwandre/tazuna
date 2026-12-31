//! The way between a running tazuna and the phone host (host.rs) on the same computer: a connection on 127.0.0.1 that this
//! side opens, a JSON line each way. A tazuna says in one short line how its conversation stands (`brief`), and only while
//! a phone looks at it the whole view as its own window gets it; back come the few things a phone may do (`may`).
//!
//! While no phone is set up there is nothing: no connection, no thread, one look a second whether a file is there. Both
//! sides prove that they can read the user's private folder before anything is said: another user of this computer can
//! open the port, or take it once the host is gone.

use super::{ON, PCS, dir, seal, start_host};
use crate::{live::Live, mcpc::b64url, oauth::unb64url, platform, session::{Block, Session}};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::{AtomicBool, AtomicUsize, Ordering}, mpsc::{Receiver, Sender, SyncSender, sync_channel}};
use std::time::{Duration, Instant};

/// Where the host listens and the secret both sides know, in the user's private folder.
const PLACE: &str = "host.json";
/// Lines that wait for the other side; one that reads no more is let go.
const WAITING: usize = 512;

/// Whether a phone may do `v` in a conversation. (`full` runs everything unasked: that is chosen at the computer. An answer
/// names its question: the one a phone shows may have been answered at the computer a moment ago, and another be open.)
pub fn may(v: &Value) -> bool {
    match v["op"].as_str() {
        // (what has a type is the host's own word)
        _ if !v["type"].is_null() => false,
        Some("send" | "interrupt" | "go_on" | "retry" | "model" | "effort") => true,
        Some("mode") => v["mode"].as_str().is_some_and(|m| m != "full"),
        Some("answer") => v["id"].is_string(),
        _ => false,
    }
}

/// What the window on another of the user's computers asks to show a conversation of this one, beside what a phone may.
const SHOWS: [&str; 9] = ["models", "seller_costs", "seller_facts", "complete", "agent", "sub", "review", "diff", "context_info"];

/// Whether another computer may do `v` in a conversation; `writes`: it may more than read.
pub fn may_pc(v: &Value, writes: bool) -> bool {
    match v["op"].as_str() {
        _ if !v["type"].is_null() => false,
        Some(o) if SHOWS.contains(&o) => true,
        Some("undo" | "redo" | "rewind" | "task_stop") => writes,
        // (a card's own buttons: stopped, put in the project, changed; the box there asks for no pictures of its own)
        Some("make") => writes && v["id"].is_string() && matches!(v["do"].as_str(), Some("stop" | "use" | "back" | "change" | "more")),
        _ => writes && may(v),
    }
}

/// Whether what `v` asks is answered with lines of its own, for who asked alone.
pub fn answered(v: &Value) -> bool {
    v["pc"].is_u64() && v["op"].as_str().is_some_and(|o| SHOWS.contains(&o))
}

fn proof(token: &[u8], who: &[u8], nonce: &Value) -> Result<String> {
    let n = nonce.as_str().context("no nonce")?;
    Ok(b64url(ring::hmac::sign(&ring::hmac::Key::new(ring::hmac::HMAC_SHA256, token), &[who, n.as_bytes()].concat()).as_ref()))
}

fn proves(token: &[u8], who: &[u8], nonce: &str, m: &Value) -> Result<()> {
    ensure!(seal::mac_fits(token, &[who, nonce.as_bytes()], &unb64url(m.as_str().unwrap_or_default())?), "the other side is not this user's tazuna");
    Ok(())
}

fn line(r: &mut impl BufRead) -> Result<Value> {
    let mut l = String::new();
    // (what one says before it proved who it is: short)
    r.by_ref().take(4096).read_line(&mut l)?;
    serde_json::from_str(&l).context("not a line of tazuna's")
}

/// Connections that have not proved themselves yet, at once, and how long one has for it, however it says it: anybody on this
/// computer can open them.
const UNPROVEN: usize = 32;
const PROVES: Duration = Duration::from_millis(if cfg!(test) { 600 } else { 5000 });

/// The first line of one that has yet to prove itself, whole within `PROVES`: a byte now and then keeps no thread.
fn first_line(s: &mut TcpStream) -> Result<Value> {
    let (until, mut l, mut b) = (Instant::now() + PROVES, vec![], [0u8; 512]);
    loop {
        s.set_read_timeout(Some(until.saturating_duration_since(Instant::now()).max(Duration::from_millis(1))))?;
        let n = s.peek(&mut b)?;
        let end = b[..n].iter().position(|c| *c == b'\n');
        // (what comes behind the line stays for who reads on)
        let n = std::io::Read::read(s, &mut b[..end.map_or(n, |i| i + 1)])?;
        l.extend_from_slice(&b[..n]);
        ensure!(n > 0 && l.len() <= 4096 && Instant::now() < until, "it did not prove itself");
        if end.is_some() {
            return serde_json::from_slice(&l).context("not a line of tazuna's");
        }
    }
}

/// Lines out on a thread of their own, so that a side that reads slowly holds up nothing here.
fn writer(mut s: TcpStream) -> SyncSender<String> {
    let (tx, rx) = sync_channel::<String>(WAITING);
    std::thread::spawn(move || {
        while let Ok(mut l) = rx.recv() {
            // (in one piece: Linux holds a second one back until the first is confirmed, 40 ms later)
            l.push('\n');
            if s.write_all(l.as_bytes()).is_err() {
                break;
            }
        }
        let _ = s.shutdown(std::net::Shutdown::Both);
    });
    tx
}

/// Whether version `a` is a later one than `b`.
pub fn later(a: &str, b: &str) -> bool {
    let n = |v: &str| v.split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    n(a) > n(b)
}

/// A host that ended for a later tazuna says so here, so that no earlier one that is still open starts it again.
const LATER: &str = "host.later";

pub fn make_way(base: &Path, v: &str) {
    let _ = std::fs::write(dir(base).join(LATER), v);
}

fn leaves_it(base: &Path) -> bool {
    let p = dir(base).join(LATER);
    let new = std::fs::metadata(&p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d < Duration::from_secs(20)));
    new && std::fs::read_to_string(p).is_ok_and(|v| later(&v, env!("CARGO_PKG_VERSION")))
}

/// The host's side: it listens, and each tazuna that proves itself comes to `f`, with a sign of a later version if it is
/// one; what that gives back hears its lines, and None at its end. One that only is a terminal on another computer
/// (`tazuna shell`) comes to `shell`, with what it wants, and says frames from then on (shells.rs).
pub fn listen<S: FnMut(Option<Value>)>(base: &Path, f: impl Fn(SyncSender<String>, Option<String>) -> S + Send + Sync + 'static, shell: impl Fn(&Value, BufReader<TcpStream>, TcpStream) + Send + Sync + 'static) -> Result<()> {
    let l = TcpListener::bind("127.0.0.1:0")?;
    let token = seal::random::<32>();
    let path = dir(base).join(PLACE);
    let new = dir(base).join("host.json.new");
    let _ = std::fs::remove_file(&new);
    platform::private_file(&new, true)?.write_all(json!({"port": l.local_addr()?.port(), "token": b64url(&token), "pid": std::process::id()}).to_string().as_bytes())?;
    std::fs::rename(&new, &path)?;
    let (f, shell, unproven) = (Arc::new(f), Arc::new(shell), Arc::new(AtomicUsize::new(0)));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            if unproven.fetch_add(1, Ordering::Relaxed) >= UNPROVEN {
                unproven.fetch_sub(1, Ordering::Relaxed);
                continue;
            }
            let (f, shell, unproven) = (f.clone(), shell.clone(), unproven.clone());
            std::thread::spawn(move || -> Result<()> {
                let mut s = s;
                let mut greet = || -> Result<(TcpStream, Value)> {
                    s.set_write_timeout(Some(PROVES))?;
                    s.set_nodelay(true)?;
                    let nonce = b64url(&seal::random::<16>());
                    writeln!(s, "{}", json!({"n": nonce}))?;
                    let m = first_line(&mut s)?;
                    proves(&token, b"core", &nonce, &m["m"])?;
                    s.set_write_timeout(None)?;
                    Ok((s.try_clone()?, m))
                };
                let greeted = greet();
                unproven.fetch_sub(1, Ordering::Relaxed);
                let ((mut w, m), r) = (greeted?, BufReader::new(s));
                let mut proven = json!({"m": proof(&token, b"host", &m["n"])?});
                if m["shell"].is_object() {
                    proven["shell"] = json!(true);
                }
                writeln!(w, "{proven}")?;
                r.get_ref().set_read_timeout(None)?;
                if m["shell"].is_object() {
                    shell(&m["shell"], r, w);
                    return Ok(());
                }
                let mut hear = f(writer(w), m["v"].as_str().filter(|v| later(v, env!("CARGO_PKG_VERSION"))).map(String::from));
                for l in r.lines().map_while(Result::ok) {
                    if let Ok(v) = serde_json::from_str(&l) {
                        hear(Some(v));
                    }
                }
                hear(None);
                Ok(())
            });
        }
    });
    Ok(())
}

/// Connects to the host at `base`, both proven. `shell`: for a terminal on another computer (`listen`).
pub fn connect(base: &Path, shell: Option<&Value>) -> Result<(TcpStream, BufReader<TcpStream>)> {
    let v: Value = serde_json::from_slice(&std::fs::read(dir(base).join(PLACE))?)?;
    let token = unb64url(v["token"].as_str().context("no token")?)?;
    let port = v["port"].as_u64().and_then(|p| u16::try_from(p).ok()).context("no port")?;
    // (on this computer it takes no time; where nobody listens any more, Windows would go on trying for two seconds)
    let mut w = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(500))?;
    w.set_nodelay(true)?;
    w.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut r = BufReader::new(w.try_clone()?);
    let theirs = line(&mut r)?;
    let nonce = b64url(&seal::random::<16>());
    let mut word = json!({"n": nonce, "m": proof(&token, b"core", &theirs["n"])?, "v": env!("CARGO_PKG_VERSION")});
    if let Some(v) = shell {
        word["shell"] = v.clone();
    }
    writeln!(w, "{word}")?;
    let said = line(&mut r)?;
    proves(&token, b"host", &nonce, &said["m"])?;
    // (an earlier version's, which makes way for this one now)
    ensure!(shell.is_none() || said["shell"] == true, "tazuna was updated a moment ago");
    // (on the side that reads: on Windows a copy of a connection has limits of its own, and a quiet host would end this one)
    r.get_ref().set_read_timeout(None)?;
    Ok((w, r))
}

#[derive(Default)]
struct Flags {
    /// a phone looks at this conversation
    watched: AtomicBool,
    /// it began to: the next view is whole
    fresh: AtomicBool,
    gone: AtomicBool,
    /// both sides are proven
    met: AtomicBool,
}

/// A running tazuna's side.
pub struct Link {
    base: PathBuf,
    looked: Option<Instant>,
    /// a phone was set up when it looked last (another computer may keep the connection up without one)
    on: bool,
    /// another computer was linked then
    pcs: bool,
    up: Option<(SyncSender<String>, Arc<Flags>)>,
    /// the brief as last sent
    said: Value,
    /// when the account was asked last whether another computer can be shown by now, and after how many seconds it is again
    unclear: (Instant, u64),
    /// what the window asked the host while no connection was up, and until when it is worth sending
    asked: Vec<(Instant, Value)>,
}

impl Link {
    pub fn new(base: &Path) -> Self {
        Self { base: base.to_path_buf(), looked: None, on: false, pcs: false, up: None, said: Value::Null, unclear: (Instant::now(), 8), asked: vec![] }
    }

    /// Once a second: connected while a phone is set up. What the host sends comes in at `tx` as the window's own commands
    /// do, marked `door`; its answers to the window as `tazuna_phone`.
    pub fn look(&mut self, tx: &Sender<Value>) {
        if self.up.as_ref().is_some_and(|(_, f)| f.gone.load(Ordering::Relaxed)) {
            (self.up, self.said) = (None, Value::Null);
        }
        if self.looked.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.looked = Some(Instant::now());
        let late = |t: &Instant| t.elapsed() > Duration::from_secs(8);
        for (_, v) in self.asked.extract_if(.., |(t, _)| late(t)).filter(|(_, v)| v["op"] == "phone") {
            let _ = tx.send(json!({"type": "tazuna_phone", "v": {"type": "phone", "req": v["req"], "error": "tazuna's phone host did not start"}}));
        }
        let (on, pcs) = (dir(&self.base).join(ON).exists(), dir(&self.base).join(PCS).exists());
        // the last phone was taken away: the host ends with it, and its word that none is left may not come any more
        if std::mem::replace(&mut self.on, on) && !on {
            let _ = tx.send(json!({"type": "tazuna_phone", "v": super::none(&self.base, &Value::Null)}));
        }
        if !pcs && self.unclear.0.elapsed() > Duration::from_secs(self.unclear.1) {
            let (base, secs) = (self.base.clone(), self.unclear.1);
            self.unclear = (Instant::now(), (secs * 2).min(128));
            std::thread::spawn(move || crate::sync::others_unclear(&base, secs) && crate::sync::send(&base).is_ok());
        }
        // the last other computer was taken off the account
        if std::mem::replace(&mut self.pcs, pcs) && !pcs {
            let _ = tx.send(json!({"type": "tazuna_phone", "v": no_computers()}));
        }
        match &self.up {
            // (not before the host is there: what waits for a connection that then fails would be lost with it)
            Some((_, f)) if (on || pcs) && !f.met.load(Ordering::Relaxed) => {}
            Some((out, _)) if on || pcs => {
                for (_, v) in self.asked.drain(..) {
                    let _ = out.try_send(v.to_string());
                }
            }
            Some(_) => self.up = None,
            None if on || pcs => {
                let (flags, base, tx) = (Arc::new(Flags::default()), self.base.clone(), tx.clone());
                let (out, rx) = sync_channel::<String>(WAITING);
                self.up = Some((out, flags.clone()));
                std::thread::spawn(move || {
                    if carry(&base, rx, &flags, &tx).is_err() && !leaves_it(&base) {
                        start_host(&base);
                    }
                    flags.gone.store(true, Ordering::Relaxed);
                });
            }
            None => {}
        }
    }

    /// Something for the host from Settings > Phone, or `/phone`: now, or as soon as it is up. Its answer comes in at `tx`
    /// as `tazuna_phone`; with no phone set up it is said here.
    pub fn ask(&mut self, v: Value, tx: &Sender<Value>) {
        // the user's other computers: the host has them, or there are none
        if v["op"] != "phone" {
            if dir(&self.base).join(PCS).exists() {
                self.asked.push((Instant::now(), v));
                self.looked = None;
            } else {
                let _ = tx.send(json!({"type": "tazuna_phone", "v": no_computers()}));
            }
            return;
        }
        match super::wanted(&self.base, &v) {
            Ok(None) => {
                self.asked.push((Instant::now(), v));
                self.looked = None;
            }
            said => {
                let v = said.map(Option::unwrap_or_default).unwrap_or_else(|e| json!({"type": "phone", "req": v["req"], "error": format!("{e:#}")}));
                let _ = tx.send(json!({"type": "tazuna_phone", "v": v}));
            }
        }
    }

    pub fn watched(&self) -> bool {
        self.up.as_ref().is_some_and(|(_, f)| f.watched.load(Ordering::Relaxed))
    }

    /// Whether a phone just began to look: the next view has to be whole.
    pub fn fresh(&self) -> bool {
        self.up.as_ref().is_some_and(|(_, f)| f.fresh.swap(false, Ordering::Relaxed))
    }

    pub fn is_up(&self) -> bool {
        self.up.is_some()
    }

    /// Whether the host is there, proven, and hears this one.
    pub fn is_met(&self) -> bool {
        self.up.as_ref().is_some_and(|(_, f)| f.met.load(Ordering::Relaxed) && !f.gone.load(Ordering::Relaxed))
    }

    /// Whether the host has not heard how this conversation stands: the connection is new.
    pub fn unsaid(&self) -> bool {
        self.said.is_null()
    }

    pub fn tell(&self, v: &Value) {
        if let Some((out, f)) = &self.up && out.try_send(v.to_string()).is_err() {
            // it reads no more: a new connection starts whole
            f.gone.store(true, Ordering::Relaxed);
        }
    }

    /// A line for another computer that asked: number `to` of the host's, and what a handler here said to it, as it stands.
    pub fn answer(&self, to: &Value, line: &str) {
        if let Some((out, f)) = &self.up && out.try_send(format!(r#"{{"type":"said","to":{to},"line":{line}}}"#)).is_err() {
            f.gone.store(true, Ordering::Relaxed);
        }
    }

    /// How the conversation stands, where that changed.
    pub fn brief(&mut self, b: Value) {
        if self.is_up() && self.said != b {
            self.tell(&b);
            self.said = b;
        }
    }
}

/// What a window hears of the user's other computers where none is linked.
fn no_computers() -> Value {
    json!({"type": "computers", "list": [], "live": [], "asks": null})
}

/// One connection to the host, until it ends.
fn carry(base: &Path, rx: Receiver<String>, flags: &Flags, tx: &Sender<Value>) -> Result<()> {
    let (w, r) = connect(base, None)?;
    flags.met.store(true, Ordering::Relaxed);
    let end = w.try_clone()?;
    let out = writer(w);
    // what the tazuna says, until it lets the link go
    std::thread::spawn(move || {
        while let Ok(l) = rx.recv() {
            if out.send(l).is_err() {
                break;
            }
        }
        let _ = end.shutdown(std::net::Shutdown::Both);
    });
    for l in r.lines().map_while(Result::ok) {
        let Ok(mut v) = serde_json::from_str::<Value>(&l) else { continue };
        if v["op"] == "watch" {
            flags.watched.store(v["on"] == true, Ordering::Relaxed);
            flags.fresh.store(v["on"] == true, Ordering::Relaxed);
        } else if matches!(v["type"].as_str(), Some("phone" | "computers" | "far_page" | "far_servers" | "far_changed")) {
            let _ = tx.send(json!({"type": "tazuna_phone", "v": v}));
        // (a conversation of another computer's that is shown here: far.rs)
        } else if v["type"] == "far" {
            let _ = tx.send(json!({"type": "tazuna_far", "v": v["v"]}));
        // (the host itself, to a tazuna it started: which conversation that goes on with)
        } else if may(&v) || v["pc"].is_u64() && may_pc(&v, true) || v["op"] == "resume" && v["type"].is_null() && std::env::var_os("TAZUNA_PHONE").is_some() {
            // (a message the core refuses goes back where it came from: main.rs `send_back`)
            if v["op"] == "send" {
                v["draft"] = json!({"text": v["text"], "earlier": v["draft"]["earlier"], "door": true});
            }
            if tx.send(v).is_err() {
                break;
            }
        }
    }
    Ok(())
}

/// How a conversation stands, for the phone's list and its notifications: which it is, whether it works or asks, and its
/// last words. `view`: what the window gets.
pub fn brief(s: &Session, live: &Live, view: &Value) -> Value {
    let short = |t: &str, n: usize| crate::session::shown(t, n);
    let ids: Vec<&str> = live.earlier_sessions().iter().map(|i| &**i).chain(live.conversation_id()).collect();
    let since = s.blocks.iter().rposition(|b| matches!(b, Block::Prompt(_))).unwrap_or(0);
    let turn = &s.blocks[since..];
    let doing = turn.iter().rev().find_map(|b| match b {
        Block::Tool(t) if t.done_ms.is_none() => Some(json!({"name": t.name, "input": slim_input(&t.input)})),
        _ => None,
    });
    let said = turn.iter().rev().find_map(|b| match b {
        // (its beginning, on one line)
        Block::Text { text, .. } if !text.trim().is_empty() => Some(short(&text.split_whitespace().take(60).collect::<Vec<_>>().join(" ").chars().take(240).collect::<String>(), 240)),
        _ => None,
    });
    let done = s.blocks.iter().rev().find_map(|b| if let Block::Done(d) = b { Some(d) } else { None });
    let files: Vec<_> = s.changes.iter().filter(|c| !c.undone).flat_map(|c| &c.files).collect();
    let paths: std::collections::HashSet<_> = files.iter().map(|f| &f.path).collect();
    json!({"type": "brief", "id": live.conversation_id(), "ids": ids, "dir": platform::plain(Path::new(&s.cwd)), "model": s.model, "effort": s.effort, "mode": s.mode,
        "busy": !live.idle(), "stopping": view["stopping"], "paused": view["paused"], "asking": view["asking"], "last": short(&s.last_prompt, 200), "said": said, "doing": doing,
        "ended_at": done.and_then(|d| d.ended_at).map(|t| t.round() as u64), "ok": done.map(|d| d.ok), "secs": done.map(|d| d.secs.round()),
        "files": view["files"].as_array().map_or(paths.len(), |f| paths.len().max(f.len())), "limits": s.limits, "limits_at": s.limits_at, "limits_reset": s.limits_reset, "of": std::env::var("TAZUNA_PHONE").ok()})
}

/// A tool call's input for a phone: what its line shows. The whole comes when the phone asks for that step (host.rs `step`).
pub fn slim_input(v: &Value) -> Value {
    match v {
        Value::String(t) if t.len() > 300 => json!(format!("{}…", t.chars().take(300).collect::<String>())),
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), slim_input(v))).collect(),
        Value::Array(a) => a.iter().take(20).map(slim_input).collect(),
        v => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn base(name: &str) -> PathBuf {
        let b = std::env::temp_dir().join(format!("tz-link-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&b);
        std::fs::create_dir_all(dir(&b)).unwrap();
        b
    }

    fn tazunas<S: FnMut(Option<Value>)>(b: &Path, f: impl Fn(SyncSender<String>, Option<String>) -> S + Send + Sync + 'static) -> Result<()> {
        listen(b, f, |_, _, _| ())
    }

    #[test]
    fn a_terminal_of_another_computer_comes_in_beside_the_tazunas() {
        let b = base("shell");
        listen(&b, |_, _| |_| panic!("it is no tazuna"), |m, mut r, mut w| {
            let mut l = String::new();
            r.read_line(&mut l).unwrap();
            write!(w, "{} {l}", m["pc"].as_str().unwrap()).unwrap();
        }).unwrap();
        let (mut w, mut r) = connect(&b, Some(&json!({"pc": "x"}))).unwrap();
        w.write_all(b"raw\n").unwrap();
        let mut l = String::new();
        r.read_to_string(&mut l).unwrap();
        assert_eq!(l, "x raw\n");
        std::fs::remove_dir_all(&b).unwrap();
    }

    #[test]
    fn a_phone_may_only_do_a_few_things() {
        let yes = [json!({"op": "send", "text": "x"}), json!({"op": "mode", "mode": "ask"}), json!({"op": "answer", "id": "r1", "allow": true}), json!({"op": "interrupt"}), json!({"op": "go_on"})];
        assert!(yes.iter().all(may));
        let no = [json!({"op": "mode", "mode": "full"}), json!({"op": "answer", "allow": true}), json!({"op": "trust"}), json!({"op": "allow_checks"}), json!({"op": "login"}), json!({"op": "settings"}), json!({"op": "pause_at_limit", "on": false}),
            json!({"op": "allow_root", "path": "/"}), json!({"op": "mcp_add"}), json!({"op": "add_dir"}), json!({"op": "hook"}), json!({"type": "tazuna_phone"}), json!({"op": 1})];
        for v in no {
            assert!(!may(&v), "{v}");
        }
        // another computer: a card's buttons too, where it may write; no pictures asked for from there
        let card = |what: &str| json!({"op": "make", "do": what, "id": "made-1"});
        assert!(["stop", "use", "back", "change", "more"].iter().all(|d| may_pc(&card(d), true) && !may_pc(&card(d), false) && !may(&card(d))));
        assert!(!may_pc(&card("new"), true) && !may_pc(&json!({"op": "make", "do": "use"}), true) && !may_pc(&json!({"op": "jobs", "clear": true}), true));
    }

    #[test]
    fn an_earlier_tazuna_leaves_the_host_to_a_later_one() {
        assert!(later("0.15.0", "0.14.9") && later("0.14.10", "0.14.9") && later("1.0.0", "0.99.1") && !later("0.14.1", "0.14.1") && !later("0.9.0", "0.14.1"));
        let b = base("later");
        assert!(!leaves_it(&b));
        make_way(&b, "99.0.0");
        assert!(leaves_it(&b));
        make_way(&b, env!("CARGO_PKG_VERSION"));
        assert!(!leaves_it(&b), "that later one is this");
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn a_tazuna_finds_the_host_and_each_hears_the_other() {
        let b = base("both");
        let (tx, rx) = channel();
        let mut link = Link::new(&b);
        link.look(&tx);
        assert!(!link.is_up(), "no phone set up: nothing");
        let (met, cores) = channel();
        tazunas(&b, move |out, later| {
            assert_eq!(later, None);
            let (tx, rx) = channel();
            met.send((out, rx)).unwrap();
            move |v: Option<Value>| if let Some(v) = v { let _ = tx.send(v); }
        }).unwrap();
        std::fs::write(dir(&b).join(ON), "").unwrap();
        link.looked = None;
        link.look(&tx);
        let (out, lines) = cores.recv_timeout(Duration::from_secs(5)).unwrap();
        link.brief(json!({"type": "brief", "busy": true}));
        link.brief(json!({"type": "brief", "busy": true}));
        link.brief(json!({"type": "brief", "busy": false}));
        let got: Vec<Value> = (0..2).map(|_| lines.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
        assert_eq!([&got[0]["busy"], &got[1]["busy"]], [true, false], "once each");
        out.send(json!({"op": "trust"}).to_string()).unwrap();
        out.send(json!({"op": "watch", "on": true}).to_string()).unwrap();
        out.send(json!({"op": "send", "text": "hi"}).to_string()).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), json!({"op": "send", "text": "hi", "draft": {"text": "hi", "earlier": null, "door": true}}), "and not the trust before it");
        assert!(link.watched() && link.fresh() && !link.fresh());
        // the host goes: the link sees it, and the phone taken away ends it for good
        drop((out, lines));
        std::fs::remove_file(dir(&b).join(ON)).unwrap();
        link.brief(json!({"type": "brief", "busy": true}));
        for _ in 0..2 {
            link.looked = None;
            link.look(&tx);
        }
        assert!(!link.is_up());
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [json!({"type": "tazuna_phone", "v": {"type": "phone", "req": null, "on": false, "phones": [], "relay": false}})], "said once, also where the host is gone already");
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn what_is_asked_while_the_host_comes_back_is_not_lost() {
        let b = base("back");
        std::fs::write(dir(&b).join(ON), "").unwrap();
        make_way(&b, "99.0.0"); // (so that no host is started here)
        // one that takes the call and is gone before it says who it is
        let dead = TcpListener::bind("127.0.0.1:0").unwrap();
        std::fs::write(dir(&b).join(PLACE), json!({"port": dead.local_addr().unwrap().port(), "token": b64url(&[1; 32])}).to_string()).unwrap();
        let (tx, _rx) = channel();
        let mut link = Link::new(&b);
        let look = |link: &mut Link| { link.looked = None; link.look(&tx); };
        look(&mut link);
        let (call, _) = dead.accept().unwrap();
        link.asked.push((Instant::now(), json!({"op": "phone", "do": "remove", "phone": "p"})));
        look(&mut link);
        drop(call);
        let (met, cores) = channel();
        tazunas(&b, move |out, _| {
            let met = met.clone();
            move |v: Option<Value>| if let Some(v) = v { let _ = met.send((out.clone(), v)); }
        }).unwrap();
        let heard = (0..100).find_map(|_| { look(&mut link); cores.recv_timeout(Duration::from_millis(50)).ok() });
        assert_eq!(heard.expect("the new host hears it").1["do"], "remove");
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn a_quiet_host_is_waited_for() {
        let b = base("quiet");
        tazunas(&b, |_, _| |_| ()).unwrap();
        let (w, r) = connect(&b, None).unwrap();
        assert_eq!(r.get_ref().read_timeout().unwrap(), None);
        // what makes it matter which of the two it is said to
        w.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        assert_eq!(r.get_ref().read_timeout().unwrap().is_none(), cfg!(windows));
        let _ = std::fs::remove_dir_all(&b);
    }

    /// Anybody on this computer can open the port: who does not prove itself holds a place for a moment, dripping bytes too.
    #[test]
    fn strangers_do_not_take_every_place() {
        let b = base("strangers");
        // (a side that lets go of the way back ends the connection)
        tazunas(&b, |out, _| move |_| drop(out.clone())).unwrap();
        let port = serde_json::from_slice::<Value>(&std::fs::read(dir(&b).join(PLACE)).unwrap()).unwrap()["port"].as_u64().unwrap() as u16;
        let mut held: Vec<TcpStream> = (0..UNPROVEN + 8).map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap()).collect();
        let t0 = Instant::now();
        while t0.elapsed() < PROVES * 2 {
            held.iter_mut().for_each(|s| drop(s.write_all(b" ")));
            std::thread::sleep(PROVES / 10);
        }
        let (w, r) = connect(&b, None).expect("a tazuna comes in while they drip on");
        // (proven, it stays as long as it likes)
        std::thread::sleep(PROVES + PROVES / 2);
        r.get_ref().set_nonblocking(true).unwrap();
        assert_eq!(r.get_ref().peek(&mut [0u8; 1]).unwrap_err().kind(), std::io::ErrorKind::WouldBlock, "still open");
        drop((w, held));
        std::fs::remove_dir_all(&b).unwrap();
    }

    /// A line is there when it is sent: written in two pieces, Linux held the second back for 40 ms, each time.
    #[test]
    fn a_line_does_not_wait_for_the_one_before() {
        let b = base("quick");
        tazunas(&b, |out, _| move |v: Option<Value>| if let Some(v) = v { let _ = out.send(v.to_string()); }).unwrap();
        let (mut w, mut r) = connect(&b, None).unwrap();
        let mut took: Vec<Duration> = (0..40).map(|i| {
            let t0 = Instant::now();
            writeln!(w, "{}", json!({"n": i})).unwrap();
            assert_eq!(line(&mut r).unwrap()["n"], i);
            t0.elapsed()
        }).collect();
        took.sort();
        assert!(took[20] < Duration::from_millis(20), "there and back: {took:?}");
        drop((w, r));
        std::fs::remove_dir_all(&b).unwrap();
    }

    #[test]
    fn who_cannot_read_the_folder_hears_nothing() {
        let b = base("stranger");
        let (met, cores) = channel::<()>();
        tazunas(&b, move |_, _| { met.send(()).unwrap(); |_| () }).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(dir(&b).join(PLACE)).unwrap()).unwrap();
        let port = v["port"].as_u64().unwrap() as u16;
        for word in ["GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", "{\"n\":\"x\",\"m\":\"AAAA\"}\n", "{}\n"] {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(word.as_bytes()).unwrap();
            let mut all = String::new();
            let _ = s.read_to_string(&mut all);
            assert!(all.lines().count() <= 1 && !all.contains("\"m\""), "{all}");
        }
        assert!(cores.try_recv().is_err());
        // and a stranger on the host's port learns nothing from a tazuna: it cannot prove itself
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        std::fs::write(dir(&b).join(PLACE), json!({"port": l.local_addr().unwrap().port(), "token": v["token"]}).to_string()).unwrap();
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let _ = s.write_all(b"{\"n\":\"abc\"}\n{\"m\":\"AAAA\"}\n");
        });
        assert!(connect(&b, None).is_err());
        t.join().unwrap();
        let _ = std::fs::remove_dir_all(&b);
    }
}
