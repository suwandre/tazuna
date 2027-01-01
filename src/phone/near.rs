//! A page of another of the user's computers, by an address of this one (pages.rs is that one's side): a listener on this
//! computer alone, whose requests go there over the line the conversations use (tunnel.rs), each as a stream of its own.
//!
//! Who else is on this computer, and every site in a browser, can try such an address. So the first look comes with a key
//! that is good once and leaves a cookie no page can read, and a request without that gets nothing. (A page of a server
//! there may ask another one there, as it does at home: that comes from an address that is open here itself.)
//!
//! What runs there on `localhost:5173` is `localhost:5173` here too where that is free, so that addresses a page has written
//! in it lead where they do there; where it is taken, it is told apart on the way, in both directions.

use super::{pages::{dial, page_of}, seal, tunnel::{Mux, Stream}, ws};
use crate::mcpc::b64url;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, atomic::{AtomicBool, AtomicUsize, Ordering}};
use std::time::{Duration, Instant};

/// (and the port: a browser has one jar for all ports of a computer, and each conversation is a tazuna of its own)
const COOKIE: &str = "tazuna_page_";
/// Where the first look goes (a page has no such name).
const ENTER: &str = "/__tazuna?";
/// The browser is known for so long, in seconds: longer than a page is there without being used.
const KEPT: u32 = 7 * 86_400;
/// A key that was used is good for so long still: a browser may ask twice.
const TWICE: Duration = Duration::from_secs(20);
/// The other computer is waited for so long, a page nobody asked anything of is let go of after so long, and so many are
/// there at once.
const COMES: Duration = Duration::from_secs(10);
const UNUSED: Duration = Duration::from_secs(12 * 3600);
const PAGES: usize = 64;
const OPEN: usize = 256;

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The ways to the other computers that are open now, by a computer's name in the account.
#[derive(Default)]
pub struct Ways {
    st: Mutex<(HashMap<String, Arc<Mux>>, Option<Instant>)>,
    cv: Condvar,
}

impl Ways {
    /// The line to `pc` stands, or does not.
    pub fn set(&self, pc: &str, mux: Option<Arc<Mux>>) {
        let old = {
            let mut st = held(&self.st);
            match mux {
                Some(m) => st.0.insert(pc.into(), m),
                None => st.0.remove(pc),
            }
        };
        old.inspect(|m| m.end());
        self.cv.notify_all();
    }

    pub fn has(&self, pc: &str) -> Option<Arc<Mux>> {
        held(&self.st).0.get(pc).cloned()
    }

    /// The way to `pc`, once there is one: waited for while `on`, at most `patient`.
    pub fn to(&self, pc: &str, patient: Duration, on: impl Fn() -> bool) -> Option<Arc<Mux>> {
        let until = Instant::now() + patient;
        let mut st = held(&self.st);
        loop {
            // (that somebody waits keeps the line, or opens it)
            st.1 = Some(Instant::now());
            if let Some(m) = st.0.get(pc) {
                return Some(m.clone());
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || !on() {
                return None;
            }
            st = self.cv.wait_timeout(st, left.min(Duration::from_millis(500))).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// Whether something wants a line now.
    pub fn wanted(&self) -> bool {
        let st = held(&self.st);
        st.1.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) || st.0.values().any(|m| m.used())
    }
}

/// What a page is there: a folder's files (with what the other computer sealed for them), or a port.
#[derive(Clone, PartialEq)]
enum There {
    Files(Value),
    Port(u16),
}

/// A server's port here and there, for one of the other computers.
type Ports = Arc<Mutex<Vec<(String, u16, u16)>>>;

struct Page {
    pc: String,
    name: Mutex<String>,
    there: There,
    here: u16,
    /// keys that let in once, and since when they are used
    keys: Mutex<Vec<(String, Option<Instant>)>>,
    /// what was loaded of a folder, and in which version ("": there was none)
    seen: Mutex<BTreeMap<String, String>>,
    used: Mutex<Instant>,
    open: AtomicUsize,
    over: AtomicBool,
    all: Arc<All>,
}

struct All {
    ways: Arc<Ways>,
    cookie: String,
    ports: Ports,
}

/// The pages of other computers that are open here.
pub struct Near {
    all: Arc<All>,
    pages: Vec<Arc<Page>>,
}

impl Near {
    pub fn new(ways: Arc<Ways>) -> Self {
        Self { all: Arc::new(All { ways, cookie: b64url(&seal::random::<24>()), ports: Ports::default() }), pages: vec![] }
    }

    /// The files of a folder there, as that computer answered (`pages::page`): what the window has to know of it, and the
    /// address that opens the page.
    pub fn files(&mut self, pc: &str, name: &str, v: &Value) -> Result<(Value, String)> {
        let there = json!({"root": v["root"], "seal": v["seal"]});
        let root = v["root"]["dir"].as_str().context("no folder")?.to_string();
        // (the same address each time, where it is free: what the page keeps in the browser is there again)
        let h = ring::digest::digest(&ring::digest::SHA256, format!("{pc} {}", v["root"]).as_bytes());
        let like = 20_000 + u16::from_be_bytes([h.as_ref()[0], h.as_ref()[1]]) % 20_000;
        let p = self.page(pc, name, There::Files(there), like)?;
        Ok((json!({"pc": pc, "origin": p.origin(), "root": root}), p.enter(v["path"].as_str().unwrap_or("/"))))
    }

    /// What runs on `port` there.
    pub fn port(&mut self, pc: &str, name: &str, port: u16, path: &str) -> Result<(Value, String)> {
        let p = self.page(pc, name, There::Port(port), port)?;
        Ok((json!({"pc": pc, "origin": p.origin(), "server": format!("localhost:{port}")}), p.enter(path)))
    }

    /// The other servers there: a page of one asks another by its address, which is good here too then. (Not where something
    /// of this computer's own has that port.)
    pub fn beside(&mut self, pc: &str, name: &str, ports: impl Iterator<Item = u16>) {
        for port in ports {
            if !self.pages.iter().any(|p| p.pc == pc && p.there == There::Port(port)) && let Ok(ls) = listen(port) {
                self.add(pc, name, There::Port(port), port, ls);
            }
        }
    }

    /// What a folder's page at `origin` was made of, for the question whether that changed.
    pub fn loaded(&self, pc: &str, origin: &str) -> Option<Value> {
        let p = self.pages.iter().find(|p| p.pc == pc && p.origin() == origin)?;
        let There::Files(v) = &p.there else { return None };
        let mut v = v.clone();
        v["were"] = json!(held(&p.seen).iter().map(|(k, w)| json!([k, w])).collect::<Vec<_>>());
        Some(v)
    }

    fn page(&mut self, pc: &str, name: &str, there: There, like: u16) -> Result<Arc<Page>> {
        if let Some(p) = self.pages.iter().find(|p| p.pc == pc && p.there == there) {
            *held(&p.name) = name.into();
            *held(&p.used) = Instant::now();
            return Ok(p.clone());
        }
        let ls = listen(like).or_else(|_| listen(0))?;
        let here = ls[0].local_addr()?.port();
        Ok(self.add(pc, name, there, here, ls))
    }

    fn add(&mut self, pc: &str, name: &str, there: There, here: u16, ls: Vec<TcpListener>) -> Arc<Page> {
        if self.pages.len() >= PAGES && let Some(i) = (0..self.pages.len()).min_by_key(|i| *held(&self.pages[*i].used)) {
            self.pages.remove(i).end();
        }
        if let There::Port(port) = there {
            held(&self.all.ports).push((pc.into(), here, port));
        }
        let p = Arc::new(Page { pc: pc.into(), name: Mutex::new(name.into()), there, here, keys: Mutex::default(), seen: Mutex::default(), used: Mutex::new(Instant::now()), open: AtomicUsize::new(0), over: AtomicBool::new(false), all: self.all.clone() });
        for l in ls {
            let p = p.clone();
            std::thread::spawn(move || {
                for c in l.incoming() {
                    if p.over.load(Ordering::Relaxed) {
                        return;
                    }
                    let Ok(c) = c else { continue };
                    if p.open.fetch_add(1, Ordering::Relaxed) >= OPEN {
                        p.open.fetch_sub(1, Ordering::Relaxed);
                        continue;
                    }
                    let p = p.clone();
                    std::thread::spawn(move || {
                        let _ = p.one(&c);
                        let _ = c.shutdown(Shutdown::Both);
                        *held(&p.used) = Instant::now();
                        p.open.fetch_sub(1, Ordering::Relaxed);
                    });
                }
            });
        }
        self.pages.push(p.clone());
        p
    }

    /// The ones nobody uses any more, and those of `pc`, go.
    pub fn tidy(&mut self, pc: Option<&str>) {
        self.pages.retain(|p| {
            let keep = pc != Some(&p.pc) && (p.open.load(Ordering::Relaxed) > 0 || held(&p.used).elapsed() < UNUSED);
            if !keep {
                p.end();
            }
            keep
        });
    }
}

impl Drop for Near {
    fn drop(&mut self) {
        self.pages.iter().for_each(|p| p.end());
    }
}

/// On both of this computer's own addresses, or not at all: a browser takes either for `localhost`, and one of them may be
/// another program's.
fn listen(like: u16) -> Result<Vec<TcpListener>> {
    // (Windows lets a second one listen where the first allowed it: asked by calling)
    ensure!(like == 0 || !cfg!(windows) || dial(like).is_err(), "taken");
    let v4 = TcpListener::bind(("127.0.0.1", like))?;
    let port = v4.local_addr()?.port();
    match TcpListener::bind(("::1", port)) {
        Ok(v6) => Ok(vec![v4, v6]),
        // (any free one was asked for: another then)
        Err(e) if like == 0 && e.kind() == std::io::ErrorKind::AddrInUse => listen(0),
        // (no such address here)
        Err(e) if e.kind() != std::io::ErrorKind::AddrInUse => Ok(vec![v4]),
        Err(e) => Err(e.into()),
    }
}

impl Page {
    fn origin(&self) -> String {
        match self.there {
            There::Files(_) => format!("http://127.0.0.1:{}", self.here),
            There::Port(_) => format!("http://localhost:{}", self.here),
        }
    }

    fn enter(&self, path: &str) -> String {
        let key = b64url(&seal::random::<18>());
        let mut keys = held(&self.keys);
        keys.retain(|k| k.1.is_none_or(|t| t.elapsed() < TWICE));
        let from = keys.len().saturating_sub(20);
        keys.drain(..from);
        keys.push((key.clone(), None));
        let to: String = path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        format!("{}{ENTER}k={key}&to={to}", self.origin())
    }

    fn end(&self) {
        self.over.store(true, Ordering::Relaxed);
        held(&self.all.ports).retain(|p| p.1 != self.here || p.0 != self.pc);
        // (who waits for the next one to come sees it)
        for at in [([127, 0, 0, 1], self.here).into(), ([0, 0, 0, 0, 0, 0, 0, 1u16], self.here).into()] {
            let _ = TcpStream::connect_timeout(&at, Duration::from_millis(200));
        }
    }

    /// One request, or a connection that stays open (a websocket). The browser is asked to come anew for the next: that
    /// costs nothing on one computer, and each has its own turn on the way there.
    fn one(self: &Arc<Self>, c: &TcpStream) -> Result<()> {
        c.set_nodelay(true)?;
        // (a browser opens some before it needs them)
        c.set_read_timeout(Some(Duration::from_secs(120)))?;
        c.set_write_timeout(Some(Duration::from_secs(600)))?;
        let mut r = BufReader::new(c.try_clone()?);
        let (first, h) = ws::head(&mut r)?;
        let w: Vec<&str> = first.split(' ').collect();
        let [method, path, _] = w[..] else { return say(c, "400 Bad Request", "No request", "", "") };
        *held(&self.used) = Instant::now();
        // (a name that leads here from outside is none of ours)
        let host = ws::header(&h, "host").unwrap_or_default();
        let ours = ["localhost", "127.0.0.1", "[::1]"].iter().any(|n| host.eq_ignore_ascii_case(&format!("{n}:{}", self.here)));
        if ours && let Some(q) = path.strip_prefix(ENTER) {
            return self.lets_in(c, q);
        }
        if !ours || !self.may(&h) {
            return say(c, "403 Forbidden", "Open this page in tazuna", "It belongs to another of your computers, and is shown to the browser tazuna opened it in.", "");
        }
        let name = held(&self.name).clone();
        let mux = self.all.ways.to(&self.pc, COMES, || !self.over.load(Ordering::Relaxed));
        let what = match &self.there {
            There::Files(v) => v.clone(),
            There::Port(p) => json!({"port": p}),
        };
        let Some(s) = mux.and_then(|m| m.open(what.to_string()).ok()) else {
            return say(c, "502 Bad Gateway", &format!("{name} cannot be reached"), "It is asleep, offline, or tazuna is closed there. Reload the page once it is back.", "");
        };
        let s = Arc::new(s);
        let upgrade = ws::header(&h, "upgrade").is_some();
        let mut head = format!("{method} {path} HTTP/1.1\r\n");
        for (k, v) in &h {
            let v = match k.as_str() {
                "connection" | "keep-alive" | "proxy-connection" => continue,
                "cookie" => {
                    let rest: Vec<&str> = v.split(';').map(str::trim).filter(|c| !c.starts_with(COOKIE)).collect();
                    if rest.is_empty() {
                        continue;
                    }
                    rest.join("; ")
                }
                "host" => self.host_there(v),
                "origin" | "referer" => self.told_apart(v, false),
                _ => v.clone(),
            };
            head += &format!("{k}: {v}\r\n");
        }
        head += if upgrade { "connection: Upgrade\r\n\r\n" } else { "connection: close\r\n\r\n" };
        // (refused there at once, this does not go out any more: `back` says so then. It ended here, and the page stayed empty)
        let _ = (&*s).write_all(head.as_bytes());
        // (what else the browser says: the rest of the request, a websocket; when it goes away, so does this)
        // (`r` reads by a handle of its own, and that has its own patience on Windows)
        r.get_ref().set_read_timeout(None)?;
        let up = s.clone();
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut r, &mut &*up);
            up.cut();
        });
        let done = self.back(c, &s, path, &name);
        s.cut();
        done
    }

    /// The answer, to the browser.
    fn back(&self, c: &TcpStream, s: &Stream, path: &str, name: &str) -> Result<()> {
        let mut r = BufReader::with_capacity(32 << 10, s);
        let mut w = c;
        loop {
            let head = ws::head(&mut r);
            let Some((first, h)) = head.as_ref().ok().filter(|h| h.0.starts_with("HTTP/")) else {
                let why = if head.is_ok() || !s.broken() { "What runs there is no web server, or one that speaks https alone." } else { "The connection broke off. Reload the page." };
                return say(c, "502 Bad Gateway", &format!("No page came from {name}"), why, "");
            };
            let code = first.split(' ').nth(1).unwrap_or_default();
            if matches!(self.there, There::Files(_)) {
                let v = if code == "404" { Some("") } else { ws::header(h, "etag") };
                if let Some(v) = v {
                    held(&self.seen).insert(path.split(['?', '#']).next().unwrap_or_default().into(), v.into());
                }
            }
            let mut out = format!("{first}\r\n");
            for (k, v) in h {
                let v = if matches!(k.as_str(), "location" | "access-control-allow-origin" | "content-location" | "refresh") { self.told_apart(v, true) } else { v.clone() };
                out += &format!("{k}: {v}\r\n");
            }
            out += "\r\n";
            w.write_all(out.as_bytes())?;
            // (100 and 103 come before the answer itself; 101 is one)
            if !code.starts_with('1') || code == "101" {
                break;
            }
        }
        let mut b = vec![0; 32 << 10];
        loop {
            let n = r.read(&mut b)?;
            if n == 0 {
                return Ok(());
            }
            w.write_all(&b[..n])?;
        }
    }

    /// The first look: a key is good once, and the browser that brought it is known from then on. (Lax: strict, and WebKit
    /// kept it back where one of these pages leads to the other kind, 127.0.0.1 to localhost, or a sign-in elsewhere leads back.)
    fn lets_in(&self, c: &TcpStream, q: &str) -> Result<()> {
        let of = |k: &str| q.split('&').find_map(|p| p.strip_prefix(k)).unwrap_or_default();
        let good = held(&self.keys).iter_mut().find(|k| k.0 == of("k=") && k.1.is_none_or(|t| t.elapsed() < TWICE)).map(|k| k.1 = k.1.or(Some(Instant::now()))).is_some();
        let to = super::files::unescaped(of("to="));
        let inside = to.starts_with('/') && !to[1..].starts_with(['/', '\\']) && !to.contains(['\r', '\n']);
        if !good || !inside {
            return say(c, "403 Forbidden", "This address was used already", "Open the page in tazuna again.", "");
        }
        say(c, "303 See Other", "", "", &format!("Location: {to}\r\nSet-Cookie: {COOKIE}{}={}; Path=/; Max-Age={KEPT}; HttpOnly; SameSite=Lax\r\nReferrer-Policy: no-referrer\r\n", self.here, self.all.cookie))
    }

    /// Whether the browser was let in, or a page of the same computer's asks that was.
    fn may(&self, h: &[(String, String)]) -> bool {
        let cookie = h.iter().filter(|(k, _)| k == "cookie").flat_map(|(_, v)| v.split(';')).any(|c| c.trim().strip_prefix(COOKIE).and_then(|c| c.split_once('=')).is_some_and(|c| c.1 == self.all.cookie));
        let from = ws::header(h, "origin").and_then(|o| o.strip_prefix("http://localhost:")).and_then(|p| p.parse::<u16>().ok());
        cookie || matches!(self.there, There::Port(_)) && from.is_some_and(|f| f != self.here && held(&self.all.ports).iter().any(|p| p.0 == self.pc && p.1 == f))
    }

    fn host_there(&self, host: &str) -> String {
        match self.there {
            There::Port(p) if p != self.here => format!("localhost:{p}"),
            _ => host.into(),
        }
    }

    /// An address of a server there as it is called here (`here`), or the other way round.
    fn told_apart(&self, v: &str, here: bool) -> String {
        if matches!(self.there, There::Files(_)) {
            return v.into();
        }
        let Some(i) = v.find("http://") else { return v.into() };
        let rest = &v[i + 7..];
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (name, port) = rest[..end].rsplit_once(':').unwrap_or((&rest[..end], "80"));
        let (true, Ok(port)) = (["localhost", "127.0.0.1", "[::1]", "0.0.0.0"].contains(&name), port.parse::<u16>()) else { return v.into() };
        let ports = held(&self.all.ports);
        let Some(p) = ports.iter().find(|p| p.0 == self.pc && if here { p.2 == port } else { p.1 == port }) else { return v.into() };
        format!("{}http://localhost:{}{}", &v[..i], if here { p.1 } else { p.2 }, &rest[end..])
    }
}

/// A few words of this side's own.
fn say(mut c: &TcpStream, code: &str, title: &str, text: &str, more: &str) -> Result<()> {
    let t = if title.is_empty() { String::new() } else { page_of(title, text) };
    Ok(write!(c, "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{more}Connection: close\r\n\r\n{t}", t.len())?)
}

#[cfg(test)]
#[path = "near_tests.rs"]
mod tests;
