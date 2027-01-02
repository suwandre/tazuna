//! The phone host (`tazuna phone host`): one process on this computer, there while a phone is set up. It knows each running
//! tazuna (link.rs), starts one for a conversation that is not open, and shows the phones how things stand. A phone gets
//! the list and the one conversation it looks at, each only as it changes (view.rs); what it asks for is on `ask`'s list and
//! nothing else is done. One thread holds all of it; slow readings happen beside it and come back as an event.

pub mod pcs;

use super::{ON, computer, dir, files, line, link::{self, may}, load, near::{Near, Ways}, now, only_one, pages, push::{self, Looks}, relay::{self, Relay}, relay_of, seal, serve, shells::{self, Shells}, tail::{self, Tail}, tunnel::{Mux, Stream}, update, view::{All, Sent, Whole}, ws::Got};
use crate::{accounts, automations, mcpc::b64url, wake};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}, mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel}};
use std::time::{Duration, Instant, SystemTime};

/// How often a phone hears of a change at most.
const OFTEN: Duration = Duration::from_millis(90);
/// Packets on their way to a phone at most: over it, it gets the newest state once it has caught up.
const AHEAD: usize = 3;
/// A code is good for this long.
const CODE: Duration = Duration::from_secs(600);
/// A tazuna started for a phone ends after so long with nobody looking and nothing at work.
const UNUSED: Duration = Duration::from_secs(600);
/// A phone with the page on its screen that says nothing for so long is out of reach.
const SILENT: Duration = Duration::from_secs(100);
/// It says something every 20 seconds: after this one is not sure any more that anybody looks at it.
const QUIET: Duration = Duration::from_secs(28);
/// Without any other tazuna open and no phone here, the host ends.
const ALONE: Duration = Duration::from_secs(60);
/// A connection is read for so long after the last word to it, and this process stays (serve.rs).
pub const LAST_WORD: Duration = Duration::from_secs(2);
/// The conversations in a phone's list.
const LISTED: usize = 60;
/// The ones another computer gets (host/pcs.rs), and that are read.
const ALL: usize = 400;
/// Built without the phone's page, and with no relay whose site has it.
const NO_PAGE: &str = "This build of tazuna has no page for your phone. Build it with the page (docs/PHONE.md), or set a relay.";
/// What a way is, as the window and the terminal say it: who is in between, and whose page the phone runs. `site`: the
/// relay's, where one is set.
fn about(direct: bool, page: bool, site: Option<&str>) -> String {
    let at = site.map(|s| s.split("//").nth(1).unwrap_or(s));
    match (direct, at) {
        (true, Some(at)) if page => format!("Your own Tailscale network, with nobody in between. A phone connected while this is on gets its page from this computer, not from {at}. It needs Tailscale too, switched on."),
        (true, Some(at)) => format!("Your own Tailscale network. Only the page your phone opens comes from {at}. Your phone needs Tailscale too, switched on."),
        (true, None) => "Your own Tailscale network, from anywhere and with nobody in between. Your phone's page comes from this computer. It needs Tailscale too, switched on.".into(),
        (false, at) => format!("{}, from any network. What passes is sealed here and opened on your phone, so the relay cannot read it. Your phone's page comes from its site.{}", at.unwrap_or("The relay"), if page { " With Tailscale that comes from this computer." } else { "" }),
    }
}

/// `way`: phones come through the user's Tailscale network alone. Unset: through the relay, where one is set.
const TAILSCALE: &str = "tailscale";
/// Where that did not work, it is tried again after so long; sooner while a code is waited for: what was missing may be there.
const TAIL_AGAIN: Duration = Duration::from_secs(60);
const TAIL_SOON: Duration = Duration::from_secs(4);
/// A phone that may look and not write.
const READ: &str = "read";

pub enum Ev {
    /// a tazuna is linked; its version, where that is later than this one
    Core(u64, SyncSender<String>, Option<String>),
    Said(u64, Value),
    Left(u64),
    Phone(u64, Out),
    Got(u64, Got),
    Gone(u64),
    /// what a reading beside this thread came to, for phone `.0`
    Read(u64, Value),
    Accounts(Value),
    List(Vec<Value>, Option<(SystemTime, u64)>),
    /// the connection to the relay stands (None), or why it does not
    Relay(Option<String>),
    /// Tailscale hands on to this process, or why it does not
    Tail(Result<Tail>),
    /// it has its certificate: a phone that comes now is not kept waiting
    TailReady,
    /// the relay took the beginning of the code shown here, or another computer shows one that begins so
    Code(bool),
    /// the line to another of the user's computers (line.rs), by its number
    Far(String, u64, line::Said),
    /// what goes beside the conversations to the computer that is connected as `.0` (tunnel.rs)
    Net(u64, Vec<u8>),
}

/// The way to one phone: messages go to a thread that writes them, through the relay the same one for all (`which`).
#[derive(Clone)]
pub struct Out {
    to: Sender<Post>,
    which: u32,
    waiting: Arc<AtomicUsize>,
    /// bytes of what goes beside the conversations
    beside: Arc<AtomicUsize>,
}

/// So much of that waits at most: more than is ever on the way at once (tunnel.rs), so the other side said it had what it had not.
const BESIDE: usize = 16 << 20;

/// What is to be written: for which phone, what, and that it waits until this is dropped.
pub struct Post {
    pub which: u32,
    pub what: Got,
    waits: Option<(Arc<AtomicUsize>, usize)>,
}

impl Post {
    /// One that nothing waits for (relay.rs says so what is not for a phone).
    pub fn plain(which: u32, what: Got) -> Self {
        Self { which, what, waits: None }
    }
}

impl Drop for Post {
    fn drop(&mut self) {
        if let Some((w, n)) = &self.waits {
            w.fetch_sub(*n, Ordering::Relaxed);
        }
    }
}

impl Out {
    pub fn new(to: Sender<Post>, which: u32) -> Self {
        Self { to, which, waiting: Arc::default(), beside: Arc::default() }
    }

    pub fn send(&self, what: Got) {
        self.waiting.fetch_add(1, Ordering::Relaxed);
        let _ = self.to.send(Post { which: self.which, what, waits: Some((self.waiting.clone(), 1)) });
    }

    /// The same for what has a measure of its own (tunnel.rs): the conversations do not wait for it. False: too much does.
    fn pass(&self, b: Vec<u8>) -> bool {
        let n = b.len();
        if self.beside.fetch_add(n, Ordering::Relaxed) + n > BESIDE {
            self.beside.fetch_sub(n, Ordering::Relaxed);
            return false;
        }
        let _ = self.to.send(Post { which: self.which, what: Got::Bytes(b), waits: Some((self.beside.clone(), n)) });
        true
    }

    /// Whether it goes through the relay (which numbers them from 1; serve.rs has 0 for its own).
    fn relayed(&self) -> bool {
        self.which > 0
    }

    fn busy(&self) -> bool {
        self.waiting.load(Ordering::Relaxed) >= AHEAD
    }
}

/// A running tazuna.
struct Core {
    out: SyncSender<String>,
    brief: Value,
    whole: Whole,
    watched: bool,
}

enum Stage {
    New,
    Greeted(Box<seal::Greeted>, String),
    /// `Some`: another computer of the user's, by its name in the account
    Meeting(Box<seal::Meeting>, Option<String>),
    /// paired once the user says so at the computer
    Asking(seal::Seal, seal::Open, seal::Met, Option<String>),
    In(Box<In>),
}

/// A phone that is connected.
struct In {
    seal: seal::Seal,
    open: seal::Open,
    dev: String,
    /// the conversation it looks at, by the name the phone knows it by, and what it has of it
    at: Option<(String, Sent)>,
    /// the list as it has it, and since when
    home: Value,
    home_at: Instant,
    /// the page is on its screen
    seen: bool,
    /// it is another computer of the user's: that one's name in the account, each conversation it has open and what it has
    /// of it, and the list as it has it
    pc: Option<String>,
    chats: HashMap<String, All>,
    rows: HashMap<String, Value>,
    /// its pages and terminals of this one
    net: Option<Mux>,
}

struct Phone {
    out: Out,
    stage: Stage,
    since: Instant,
    /// it said something: one on whose screen the page is does so every 45 seconds
    heard: Instant,
}

struct Pairing {
    secret: Vec<u8>,
    code: String,
    until: Instant,
    /// first words answered while it is shown (`ASKED`)
    asked: usize,
}

/// First words of a pairing that one code answers. Whoever sits in between knows the number this computer would show from
/// its answer to the first word: free tries would let it go on until that is the number the phone shows already.
const ASKED: usize = 6;

const REMOVED: &str = "This phone is not connected to this computer any more.";

/// A tazuna started here for a phone.
struct Mine {
    child: Child,
    stdin: ChildStdin,
    /// the conversation it goes on with, until it is asked to
    resume: Option<String>,
    /// the first message of a new one, until it is up
    first: Vec<Value>,
    folder: PathBuf,
    /// whether it was linked once
    up: bool,
    used: Instant,
}

pub struct Host {
    base: PathBuf,
    key: seal::Key,
    name: String,
    conf: Value,
    tx: Sender<Ev>,
    cores: BTreeMap<u64, Core>,
    phones: BTreeMap<u64, Phone>,
    mine: HashMap<String, Mine>,
    started: u64,
    pairing: Option<Pairing>,
    /// the windows that show Settings > Phone hear of changes there
    settings: HashSet<u64>,
    list: Vec<Value>,
    list_of: Option<(SystemTime, u64)>,
    listing: bool,
    accounts: Value,
    accounts_at: Option<Instant>,
    reading: bool,
    /// messages that came, by the name the phone gave each, and what was answered: one sent again (its answer was lost on
    /// the way) is not done twice
    once: Vec<(String, Value)>,
    dirty: bool,
    sent_at: Instant,
    alone_since: Instant,
    /// when a phone was last let go: its last word is on the way for a moment yet
    let_go: Option<Instant>,
    /// the relay's address, the way to it, and why that does not stand
    relay: Option<(String, Relay)>,
    relay_off: Option<String>,
    /// all phones were told of the other way: the old one ends then
    old_until: Option<Instant>,
    /// Tailscale instead: the port here it hands on to, whether it does, and when it was tried last
    door: Option<u16>,
    tail: Option<Tail>,
    tail_off: Option<String>,
    tail_at: Option<Instant>,
    /// it is being tried now
    tailing: bool,
    /// a phone was just allowed, and "Reachable while tazuna is closed" is off: asked once
    offer: bool,
    next: Arc<AtomicUsize>,
    ticked: SystemTime,
    awake: Option<Awake>,
    awake_at: Instant,
    /// what a phone that nobody looks at may want to know, and when it was last looked at what runs out
    news: push::News,
    low_at: Instant,
    /// a later tazuna takes over
    over: bool,
    /// the user's other computers
    pcs: pcs::Pcs,
    /// the ways to them that are open, their pages here, and their terminals that were closed here without them
    ways: Arc<Ways>,
    near: Near,
    closed: shells::Closed,
    /// the terminals they have here, and the word that seals what they may read
    shells: Arc<Shells>,
    secret: [u8; 32],
    tidied: Instant,
}

/// `tazuna phone host`. `stay`: the system started it at login, and starts it again when it does not end well.
pub fn run(base: &Path, stay: bool) -> Result<()> {
    if stay {
        crate::platform::login_path();
    }
    let Some(_only) = only_one(base, "host.lock", stay)? else { return Ok(()) };
    let (tx, rx) = channel();
    let next = Arc::new(AtomicUsize::new(1));
    let mut h = Host::new(base, tx.clone(), next.clone())?;
    listen_cores(base, &tx, &next, &h)?;
    if let Some(port) = std::env::var("TAZUNA_PHONE_PORT").ok().and_then(|p| p.parse().ok()) {
        serve::serve(port, &tx, &next)?;
    }
    h.ways();
    h.stay_awake();
    if !stay && unwakeable(&h.conf) && (h.conf["phones"].as_array().is_some_and(|p| !p.is_empty()) || pcs::lets_in(&h.conf)) {
        rewake(base);
    }
    files::clean(base);
    h.go(&rx)?;
    let over = h.over;
    // (its phones and its connections first: the one that takes over finds nothing in its way)
    drop(h);
    ensure!(!(over && stay), "a later tazuna takes over");
    Ok(())
}

/// The computer kept from falling asleep by itself, while it has power: Windows is asked again every half a minute.
struct Awake(Option<Child>);

impl Awake {
    fn new() -> Self {
        let mut c = if cfg!(target_os = "macos") {
            // -s: only on power
            let mut c = Command::new("caffeinate");
            c.args(["-s", "-w", &std::process::id().to_string()]);
            c
        } else if cfg!(unix) {
            let mut c = Command::new("systemd-inhibit");
            c.args(["--what=idle", "--who=tazuna", "--why=Your phone can reach this computer", "sleep", "infinity"]);
            c
        } else {
            return Self(None);
        };
        Self(c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok())
    }

    #[cfg(windows)]
    fn again(&self) {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetThreadExecutionState(flags: u32) -> u32;
            fn GetSystemPowerStatus(status: *mut [u8; 12]) -> i32;
        }
        let mut power = [0u8; 12];
        // SAFETY: fills those 12 bytes (the first: 1 on power), and starts the clock of the system's sleep anew
        unsafe {
            if GetSystemPowerStatus(&mut power) != 0 && power[0] == 1 {
                SetThreadExecutionState(1);
            }
        }
    }
    #[cfg(not(windows))]
    fn again(&self) {}
}

impl Drop for Awake {
    fn drop(&mut self) {
        if let Some(c) = &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Whether the computer has power, or no battery at all (Linux; the others know by themselves).
fn plugged() -> bool {
    if cfg!(not(all(unix, not(target_os = "macos")))) {
        return true;
    }
    let of = |p: &Path, f: &str| std::fs::read_to_string(p.join(f)).unwrap_or_default().trim().to_string();
    let all: Vec<PathBuf> = std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().map(|e| e.path()).collect();
    !all.iter().any(|p| of(p, "type") == "Battery" && of(p, "scope") != "Device") || all.iter().any(|p| of(p, "type") != "Battery" && of(p, "online") == "1")
}

fn listen_cores(base: &Path, tx: &Sender<Ev>, next: &Arc<AtomicUsize>, h: &Host) -> Result<()> {
    let (tx, next, ways, closed) = (tx.clone(), next.clone(), h.ways.clone(), h.closed.clone());
    link::listen(base, move |out, later| {
        let (id, tx) = (next.fetch_add(1, Ordering::Relaxed) as u64, tx.clone());
        let _ = tx.send(Ev::Core(id, out, later));
        move |v: Option<Value>| drop(tx.send(v.map_or(Ev::Left(id), |v| Ev::Said(id, v))))
    }, move |m, r, w| shells::carry(&ways, &closed, m, r, w))
}

/// Why a phone is turned away for good: it does not try again.
#[derive(Debug)]
struct End(&'static str);

impl std::fmt::Display for End {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for End {}

/// Why another computer is turned away for a moment only: it tries again by itself.
#[derive(Debug)]
struct Soon(String);

impl std::fmt::Display for Soon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Soon {}

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_string()
}

impl Host {
    fn new(base: &Path, tx: Sender<Ev>, next: Arc<AtomicUsize>) -> Result<Self> {
        let key = super::key(base)?;
        let conf = load(base);
        let ways = Arc::new(Ways::default());
        let secret = seal::derive(b"tazuna pages", conf["key"].as_str().unwrap_or_default().as_bytes(), b"pages");
        Ok(Self { near: Near::new(ways.clone()), ways, closed: Default::default(), shells: Arc::default(), secret, tidied: Instant::now(), base: base.into(), key, name: computer(), conf, tx, cores: BTreeMap::new(), phones: BTreeMap::new(), mine: HashMap::new(), started: 0, pairing: None, settings: HashSet::new(),
            list: vec![], list_of: None, listing: false, accounts: Value::Null, accounts_at: None, reading: false, once: vec![], dirty: false, sent_at: Instant::now(), alone_since: Instant::now(), let_go: None,
            relay: None, relay_off: Some(String::new()), old_until: None, door: None, tail: None, tail_off: None, tail_at: None, tailing: false, offer: false, next, ticked: SystemTime::now(), awake: None, awake_at: Instant::now(), news: push::News::default(), low_at: Instant::now(), over: false, pcs: pcs::Pcs::default() })
    }

    fn go(&mut self, rx: &Receiver<Ev>) -> Result<()> {
        loop {
            let wait = if self.dirty { OFTEN.saturating_sub(self.sent_at.elapsed()).max(Duration::from_millis(5)) } else if self.phones.is_empty() && !self.news.any() && !self.beside_pcs() { Duration::from_secs(5) } else { Duration::from_secs(1) };
            match rx.recv_timeout(wait) {
                Ok(ev) => {
                    self.on(ev);
                    while let Ok(ev) = rx.try_recv() {
                        self.on(ev);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
            if !self.tick() {
                return Ok(());
            }
        }
    }

    fn on(&mut self, ev: Ev) {
        match ev {
            Ev::Core(id, out, later) => {
                if let Some(v) = later {
                    link::make_way(&self.base, &v);
                    self.over = true;
                }
                self.cores.insert(id, Core { out, brief: Value::Null, whole: Whole::default(), watched: false });
            }
            Ev::Said(id, v) => self.said(id, v),
            Ev::Left(id) => {
                self.cores.remove(&id);
                self.settings.remove(&id);
                self.core_left(id);
                // the code was on its screen
                if self.settings.is_empty() {
                    drop(self.end_code());
                }
                self.dirty = true;
            }
            Ev::Phone(id, out) => {
                self.phones.insert(id, Phone { out, stage: Stage::New, since: Instant::now(), heard: Instant::now() });
            }
            Ev::Got(id, m) => {
                if let Err(e) = self.got(id, m) {
                    self.refuse(id, &e);
                }
            }
            Ev::Gone(id) => {
                // (a new conversation it had open, and wrote nothing in)
                if let Some(Phone { stage: Stage::In(i), .. }) = self.phones.remove(&id) {
                    i.chats.keys().for_each(|c| self.end_new(c));
                }
                self.look();
                self.tell_settings();
                self.pcs.dirty = true;
            }
            Ev::Far(id, turn, s) => self.heard(&id, turn, s),
            Ev::Net(id, b) => {
                let Some(Phone { out, stage: Stage::In(i), .. }) = self.phones.get_mut(&id) else { return };
                // (sealed is counted: one that is left out ends the connection)
                if !out.pass(i.seal.seal(&[&br#"{"t":"net"}"#[..], b"\n", &b].concat())) {
                    self.refuse(id, &anyhow::anyhow!("too much at once"));
                }
            }
            Ev::Read(id, v) => self.send(id, &v),
            Ev::Accounts(v) => {
                (self.accounts, self.reading, self.accounts_at) = (v, false, Some(Instant::now()));
                self.dirty = true;
            }
            Ev::List(l, of) => {
                (self.list, self.list_of, self.listing) = (l, of, false);
                self.dirty = true;
            }
            Ev::Relay(off) if self.relay.is_none() && self.tried(off.as_deref()) => {}
            Ev::Relay(off) => {
                if off.is_none() && self.pairing.is_some() {
                    self.tell_code();
                }
                if self.relay_off != off {
                    self.relay_off = off;
                    self.tell_settings();
                }
            }
            Ev::Tail(r) => {
                let was = self.tail_off.take();
                self.tailing = false;
                (self.tail, self.tail_off) = match r {
                    // (switched back meanwhile)
                    Ok(_) if !self.direct() && !self.old_way(true) => (None, None),
                    Ok(t) => {
                        let (at, tx) = (t.at.clone(), self.tx.clone());
                        std::thread::spawn(move || {
                            tail::first_look(&at);
                            tx.send(Ev::TailReady)
                        });
                        (Some(t), Some(String::new()))
                    }
                    Err(e) => (None, Some(format!("{e:#}"))),
                };
                if self.tail_off != was {
                    self.tell_settings();
                }
            }
            Ev::TailReady if self.tail.is_some() => {
                self.tail_off = None;
                self.tell_way();
                self.tell_settings();
            }
            Ev::TailReady => {}
            // (the code that is shown keeps its long secret: whoever scanned it is not turned away)
            Ev::Code(false) if self.pairing.is_some() => {
                if let Some(p) = &mut self.pairing {
                    p.code = seal::code();
                }
                self.tell_code();
                self.tell_settings();
            }
            Ev::Code(_) => {}
        }
    }

    /// Through Tailscale: chosen, or because no relay is set.
    fn direct(&self) -> bool {
        self.conf["way"] == TAILSCALE || (relay_of(&self.conf).is_none() && std::env::var_os("TAZUNA_PHONE_PORT").is_none())
    }

    /// Whether a phone still comes the old way: it was not here since the other one was chosen, and has to hear of it first.
    fn old_way(&self, tail: bool) -> bool {
        self.conf["phones"].as_array().into_iter().flatten().any(|d| comes(d, tail))
    }

    /// How phones come here, as it is chosen: through the relay, or Tailscale alone. The way they came until now stays open
    /// until each of them heard of the new one.
    fn ways(&mut self) {
        // (for other computers alone Tailscale opens once one of them is wanted: they are linked for more than this)
        let used = self.conf["phones"].as_array().is_some_and(|p| !p.is_empty()) || self.pairing.is_some() || self.conf["way"] == TAILSCALE || self.wants_door();
        let (relay, tail) = (!self.direct() || self.old_way(false), self.direct() && used || self.old_way(true));
        let open = if self.direct() { self.relay.is_some() && !relay } else { self.tail.is_some() && !tail };
        // (a phone that is here just heard it: its connection ends a little later)
        self.old_until = if open { self.old_until.or_else(|| Some(Instant::now() + Duration::from_secs(3))) } else { None };
        if self.old_until.is_some_and(|t| t < Instant::now()) {
            self.old_until = None;
            if self.direct() {
                self.relay.take().inspect(|(_, r)| r.end());
            } else {
                // (the door stays: nobody but this computer finds it)
                (self.tail, self.tail_off, self.tail_at) = (None, None, None);
            }
        }
        // (another relay was set, or none)
        if self.relay.as_ref().is_some_and(|(url, _)| relay_of(&self.conf).as_ref() != Some(url)) {
            self.relay.take().inspect(|(_, r)| r.end());
        }
        if let (true, None, Some(url)) = (relay, &self.relay, relay_of(&self.conf)) && let Ok(key) = super::key(&self.base) {
            self.relay_off = Some(String::new());
            self.relay = Some((url.clone(), relay::keep(url, key, &self.tx, &self.next)));
        }
        // (Tailscale was switched off, or is not there yet)
        if self.tail.as_mut().is_some_and(Tail::ended) {
            (self.tail, self.tail_off) = (None, Some(tail::CONNECT.into()));
            self.tell_settings();
        }
        self.borrow_relay();
        let again = if self.pairing.is_some() { TAIL_SOON } else { TAIL_AGAIN };
        if tail && self.tail.is_none() && !self.tailing && self.tail_at.is_none_or(|t| t.elapsed() >= again) {
            self.tail_at = Some(Instant::now());
            if self.door.is_none() {
                self.door = serve::serve(0, &self.tx, &self.next).ok();
            }
            let (Some(port), tx, at) = (self.door, self.tx.clone(), dir(&self.base)) else { return };
            self.tailing = true;
            std::thread::spawn(move || tx.send(Ev::Tail(tail::up(&at, port))));
        }
    }

    /// Tailscale, once a phone can come through it.
    fn reached(&self) -> Option<&Tail> {
        self.tail.as_ref().filter(|_| self.tail_off.is_none())
    }

    /// Where a phone finds this computer from now on.
    fn way(&self) -> Option<String> {
        if self.direct() {
            return self.reached().map(|t| format!("wss://{}/ws", t.at));
        }
        self.relay.as_ref().map(|(url, _)| format!("ws{}/ws?r={}", url.trim_start_matches("http"), relay::room(&self.key)))
    }

    /// Each phone that is here hears it, the others when they come: kept, so that the old way ends once all of them know.
    fn tell_way(&mut self) {
        let Some(url) = self.way() else { return };
        let here: Vec<(u64, String)> = self.phones.iter().filter_map(|(i, p)| if let Stage::In(me) = &p.stage { Some((*i, me.dev.clone())) } else { None }).collect();
        for (i, _) in &here {
            self.send(*i, &json!({"t": "way", "url": url}));
        }
        self.keep(|v| v["phones"].as_array_mut().into_iter().flatten().filter(|d| here.iter().any(|(_, dev)| d["id"] == dev.as_str())).for_each(|d| d["way"] = json!(url)));
    }

    /// Changes what is kept.
    fn keep(&mut self, f: impl FnOnce(&mut Value)) {
        let _ = update(&self.base, |v| {
            f(v);
            Ok(())
        });
        self.conf = load(&self.base);
    }

    fn stay_awake(&mut self) {
        let on = self.conf["awake"] == true && plugged();
        if on != self.awake.is_some() {
            self.awake = on.then(Awake::new);
        }
        if let Some(a) = &self.awake {
            a.again();
        }
    }

    /// The relay hears how the code begins that is shown here, if any.
    fn tell_code(&self) {
        if let Some((_, r)) = &self.relay {
            r.code(self.pairing.as_ref().map_or("", |p| &p.code[..4]));
        }
    }

    /// The code shown here, gone: used, old or not wanted any more.
    fn end_code(&mut self) -> Option<Pairing> {
        let p = self.pairing.take()?;
        self.tell_code();
        Some(p)
    }

    /// False: nothing is left to do here.
    fn tick(&mut self) -> bool {
        // (every few seconds, unless the computer slept)
        if std::mem::replace(&mut self.ticked, SystemTime::now()).elapsed().is_ok_and(|d| d > Duration::from_secs(20)) {
            self.relay.iter().for_each(|(_, r)| r.awake());
            self.woke();
        }
        let pcs = self.beside_pcs();
        if !pcs {
            // (the last of the user's other computers was unlinked: nothing of it is let in, or left here)
            self.know();
        }
        if !pcs && !dir(&self.base).join(ON).exists() {
            // (the last phone, removed just now, still has to hear it: this process gone, its connection broke off before)
            return self.let_go.is_some_and(|t| t.elapsed() < LAST_WORD);
        }
        if self.over {
            return false;
        }
        self.ways();
        self.others();
        if self.awake_at.elapsed() > Duration::from_secs(30) {
            self.awake_at = Instant::now();
            self.stay_awake();
        }
        if self.pairing.as_ref().is_some_and(|p| p.until < Instant::now()) {
            self.end_code();
            self.tell_settings();
        }
        // none connected, none on its way, and no window that shows Settings > Phone: nothing of it runs any more
        if self.conf["phones"].as_array().is_none_or(Vec::is_empty) && self.pairing.is_none() && self.settings.is_empty() && self.phones.is_empty() && self.alone_since.elapsed() > ALONE {
            let _ = std::fs::remove_file(dir(&self.base).join(ON));
            if !pcs {
                return false;
            }
        }
        // one that said nothing it should in 20 seconds, or that nobody allowed
        let late: Vec<u64> = self.phones.iter().filter(|(_, p)| !matches!(p.stage, Stage::In(_)) && p.since.elapsed() > if matches!(p.stage, Stage::Asking(..)) { CODE } else { Duration::from_secs(20) }).map(|(i, _)| *i).collect();
        late.into_iter().for_each(|i| self.refuse(i, &anyhow::anyhow!("too slow")));
        // one out of reach, whose end nobody told
        let gone: Vec<u64> = self.phones.iter().filter(|(_, p)| matches!(&p.stage, Stage::In(i) if p.heard.elapsed() > if i.seen { SILENT } else { UNUSED })).map(|(i, _)| *i).collect();
        for i in gone {
            if let Some(p) = self.phones.remove(&i) {
                p.out.send(Got::Close);
            }
            self.look();
            self.tell_settings();
        }
        self.end_unused();
        if self.tidied.elapsed() > Duration::from_secs(60) {
            self.tidied = Instant::now();
            self.near.tidy(None);
            self.shells.tidy();
        }
        if self.tells() {
            self.tell();
        }
        if self.dirty && self.sent_at.elapsed() >= OFTEN {
            (self.dirty, self.sent_at) = (false, Instant::now());
            self.show();
        }
        if self.at_home() {
            self.read_list();
        }
        // (another computer that only has the list keeps nothing running here)
        let visited = self.shells.any() || self.ways.wanted() || self.phones.values().any(|p| !matches!(&p.stage, Stage::In(i) if i.pc.is_some() && i.chats.is_empty()));
        let alone = !visited && self.cores.len() <= self.mine.len() && self.mine.is_empty() && self.pairing.is_none();
        let unused = self.conf["phones"].as_array().is_none_or(Vec::is_empty) && self.pairing.is_none() && self.settings.is_empty() && self.phones.is_empty() && !pcs;
        if !unused && (!alone || self.conf["closed"] == true) {
            self.alone_since = Instant::now();
        }
        self.alone_since.elapsed() < ALONE
    }

    /// Whether a phone wants to be told something while nobody looks at it.
    fn tells(&self) -> bool {
        self.conf["phones"].as_array().into_iter().flatten().any(|d| d["push"].is_object())
    }

    /// Tells them what is due (push.rs).
    fn tell(&mut self) {
        let briefs: Vec<(Value, String)> = self.briefs().map(|b| (b.clone(), self.titled(b))).collect();
        let looks = |dev: &str, since: Instant| {
            let on = self.phones.values().filter(|p| matches!(&p.stage, Stage::In(i) if i.seen && i.dev == dev)).map(|p| p.heard);
            on.map(|h| if h > since { Looks::Seen } else if h.elapsed() < QUIET { Looks::Maybe } else { Looks::No }).max_by_key(|l| match l { Looks::Seen => 2, Looks::Maybe => 1, Looks::No => 0 }).unwrap_or(Looks::No)
        };
        self.news.tell(&self.base, &self.conf, &self.name, &briefs, looks);
        if self.low_at.elapsed() < Duration::from_secs(20) {
            return;
        }
        self.low_at = Instant::now();
        let mut kept = if self.conf["low"].is_object() { self.conf["low"].clone() } else { json!({}) };
        let now = push::low(self.limits(), &self.accounts);
        if push::tell_low(&self.base, &self.conf, &self.name, &now, &mut kept, |dev| looks(dev, self.low_at) != Looks::No) {
            self.keep(|v| v["low"] = kept);
        }
    }

    /// The running conversations that have begun.
    fn briefs(&self) -> impl Iterator<Item = &Value> {
        self.cores.values().map(|c| &c.brief).filter(|b| b["id"].is_string() || b["of"].is_string())
    }

    /// A running conversation's name.
    fn titled(&self, b: &Value) -> String {
        let ids = names_of(b);
        let row = self.list.iter().find(|r| r["ids"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|i| ids.contains(i)));
        row.map_or_else(|| title(&text(b, "last")), |r| text(r, "title"))
    }

    /// The plan's windows as the newest reply told them.
    fn limits(&self) -> Option<&Value> {
        self.cores.values().map(|c| &c.brief).filter(|b| b["limits"].is_array()).max_by_key(|b| b["limits_at"].as_u64().unwrap_or(0))
    }

    fn at_home(&self) -> bool {
        self.phones.values().any(|p| matches!(&p.stage, Stage::In(i) if i.seen))
    }

    // The running conversations

    fn said(&mut self, id: u64, v: Value) {
        let Some(c) = self.cores.get_mut(&id) else { return };
        match v["type"].as_str() {
            Some("brief") => {
                let old = std::mem::replace(&mut c.brief, v);
                if old.is_null() {
                    self.up(id);
                } else if self.tells() {
                    self.news.changed(&old, &self.cores[&id].brief, &names_of(&self.cores[&id].brief), &self.conf);
                }
                self.dirty = true;
            }
            Some("view") => {
                if !c.whole.take(v) {
                    let _ = c.out.try_send(json!({"op": "watch", "on": true}).to_string());
                }
                self.dirty = true;
            }
            // a message its core did not take: back in the phone's box
            Some("send_rejected") => {
                let names = names_of(&c.brief);
                self.line_for_pc(id, None, "back", "text", &v["text"]);
                let at: Vec<_> = self.phones.iter().filter_map(|(id, p)| match &p.stage {
                    Stage::In(i) if i.pc.is_none() => i.at.as_ref().filter(|a| names.contains(&a.0)).map(|a| (*id, a.0.clone())),
                    _ => None,
                }).collect();
                at.into_iter().for_each(|(i, c)| self.send(i, &json!({"t": "back", "c": c, "text": v["text"]})));
            }
            // what another computer asked of a conversation here
            Some("said") => self.line_for_pc(id, v["to"].as_u64(), "said", "line", &v["line"]),
            _ if v["op"] == "computers" => self.computers(id, &v),
            _ if v["op"] == "far" => self.far(id, &v),
            _ if v["op"] == "phone" => {
                let answer = self.setting(id, &v).unwrap_or_else(|e| json!({"error": format!("{e:#}")}));
                self.answer_window(id, &v["req"], answer);
            }
            _ => {}
        }
    }

    /// A tazuna is linked: one started here for a phone gets what it was started for.
    fn up(&mut self, id: u64) {
        let Some(c) = self.cores.get_mut(&id) else { return };
        if let Some(m) = c.brief["of"].as_str().and_then(|k| self.mine.get_mut(k)) {
            m.up = true;
            if let Some(r) = m.resume.take() {
                // (in the mode it was left in, as the window opens it: without `mode` a conversation left in plan or ask went on in auto)
                let _ = c.out.try_send(json!({"op": "resume", "id": r, "mode": ""}).to_string());
            }
            for v in m.first.drain(..) {
                let _ = c.out.try_send(v.to_string());
            }
        }
        self.look();
    }

    /// The running tazuna that has conversation `key`: one at work before one that only has it open, and one the user has
    /// open before one started here, whose words would reach theirs only once a reply is done.
    fn core_of(&self, key: &str) -> Option<u64> {
        self.cores.iter().filter(|(_, c)| names_of(&c.brief).contains(key)).min_by_key(|(id, c)| (c.brief["busy"] != true, c.brief["of"].is_string(), **id)).map(|(id, _)| *id)
    }

    /// Each tazuna says its whole view while a phone looks at it, and only then.
    fn look(&mut self) {
        let at: HashSet<u64> = self.phones.values().flat_map(|p| match &p.stage {
            Stage::In(i) if i.seen => i.at.iter().map(|a| &a.0).chain(i.chats.keys()).filter_map(|k| self.core_of(k)).collect(),
            _ => vec![],
        }).collect();
        for (id, c) in &mut self.cores {
            let on = at.contains(id);
            if c.watched != on {
                c.watched = on;
                let _ = c.out.try_send(json!({"op": "watch", "on": on}).to_string());
                if !on {
                    c.whole = Whole::default();
                }
            }
        }
        self.dirty = true;
    }

    /// A tazuna for a phone, in `folder`.
    fn start(&mut self, key: &str, folder: &Path, resume: Option<String>, first: Vec<Value>) -> Result<()> {
        ensure!(folder.is_dir(), "that folder is gone: {}", folder.display());
        let mut child = core(key, folder)?.spawn().context("tazuna did not start")?;
        let stdin = child.stdin.take().context("no stdin")?;
        self.mine.insert(key.into(), Mine { child, stdin, resume, first, folder: folder.into(), up: false, used: Instant::now() });
        Ok(())
    }

    fn end_unused(&mut self) {
        // One that ended just as a message came for its conversation: still counted as running, so none was started for the
        // message, which was taken and never answered. Started anew, once: not one that never came up.
        let again: Vec<_> = self.mine.iter_mut().filter_map(|(k, m)| {
            let ended = m.up && !m.first.is_empty() && !k.starts_with("new-") && !matches!(m.child.try_wait(), Ok(None));
            ended.then(|| (k.clone(), m.folder.clone(), std::mem::take(&mut m.first)))
        }).collect();
        for (k, folder, first) in again {
            let _ = self.start(&k, &folder, Some(k.clone()), first);
        }
        let looked: HashSet<String> = self.phones.values().filter_map(|p| if let Stage::In(i) = &p.stage { Some(i.at.iter().map(|a| a.0.clone()).chain(i.chats.keys().cloned()).collect::<Vec<_>>()) } else { None }).flatten().collect();
        let busy: HashSet<String> = self.cores.values().filter(|c| c.brief["busy"] == true || !c.brief["asking"].is_null()).filter_map(|c| c.brief["of"].as_str().map(String::from)).collect();
        self.mine.retain(|k, m| {
            if !matches!(m.child.try_wait(), Ok(None)) {
                return false;
            }
            if looked.contains(k) || busy.contains(k) {
                m.used = Instant::now();
            }
            if m.used.elapsed() < UNUSED {
                return true;
            }
            use std::io::Write;
            let _ = writeln!(m.stdin, "{}", json!({"op": "quit"}));
            false
        });
    }

    // The phones

    fn got(&mut self, id: u64, m: Got) -> Result<()> {
        let Some(p) = self.phones.get_mut(&id) else { return Ok(()) };
        p.heard = Instant::now();
        let m = match (m, &mut p.stage) {
            (Got::Bytes(b), Stage::In(i)) => {
                // (after a line of what it is, a part of a file as it is)
                let b = i.open.open(b)?;
                let (line, more) = b.split_at(b.iter().position(|c| *c == b'\n').unwrap_or(b.len()));
                let v: Value = serde_json::from_slice(line).context("not a message of tazuna's")?;
                return self.ask(id, &v, more.get(1..).unwrap_or_default());
            }
            (Got::Text(t), Stage::New | Stage::Greeted(..) | Stage::Meeting(..)) => serde_json::from_str::<Value>(&t).context("not a message of tazuna's")?,
            _ => bail!("out of order"),
        };
        ensure!(m["v"].is_null() || m["v"] == 1, End("This phone's tazuna is newer than the one on the computer. Update tazuna there."));
        // (a first word starts it over: the relay told the phone that this computer is back while its hello was on the way)
        let answer = match std::mem::replace(&mut p.stage, Stage::New) {
            Stage::Greeted(..) | Stage::Meeting(..) if m["v"] == 1 => {
                p.since = Instant::now();
                return self.got(id, Got::Text(m.to_string()));
            }
            Stage::New if m["pc"].is_string() => {
                let (a, meeting) = self.asks_pc(&m)?;
                let Some(p) = self.phones.get_mut(&id) else { return Ok(()) };
                p.stage = Stage::Meeting(Box::new(meeting), Some(text(&m, "pc")));
                return Ok(p.out.send(Got::Text(a.to_string())));
            }
            Stage::New if m["pair"] == true => {
                let Some(code) = &mut self.pairing else { bail!("No code is shown on your computer. Open Settings, Phone there.") };
                code.asked += 1;
                if code.asked > ASKED {
                    drop(self.end_code());
                    self.tell_settings();
                    bail!("Too many tries with this code. Show a new one on your computer.");
                }
                let (a, meeting) = seal::meet(&self.key, &m)?;
                p.stage = Stage::Meeting(Box::new(meeting), None);
                a
            }
            Stage::New => {
                let dev = text(&m, "dev");
                if let Some(pc) = dev.strip_prefix("pc:") {
                    let device = self.key_of_pc(pc)?;
                    let (a, g) = seal::greet(&self.key, &device, &m)?;
                    let Some(p) = self.phones.get_mut(&id) else { return Ok(()) };
                    p.stage = Stage::Greeted(Box::new(g), dev);
                    return Ok(p.out.send(Got::Text(a.to_string())));
                }
                let device = self.conf["phones"].as_array().into_iter().flatten().find(|d| d["id"] == dev.as_str()).and_then(|d| crate::oauth::unb64url(d["key"].as_str()?).ok());
                let device = device.context(End(REMOVED))?;
                let (a, g) = seal::greet(&self.key, &device, &m)?;
                p.stage = Stage::Greeted(Box::new(g), dev);
                a
            }
            Stage::Greeted(g, dev) => {
                let (seal, open) = g.done(&m)?;
                return self.enter(id, seal, open, dev);
            }
            Stage::Meeting(meeting, Some(pc)) => return self.met_pc(id, *meeting, pc, &m),
            Stage::Meeting(meeting, None) => {
                // one try a code: a wrong one ends it, so a short code cannot be guessed
                let Some(code) = self.end_code() else { bail!("The code is no longer good. Your computer shows a new one.") };
                // scanned, it carries the long secret; typed, it is the code itself
                let Some(p) = self.phones.get_mut(&id) else { return Ok(()) };
                let done = meeting.done(&self.key, if m["typed"] == true { code.code.as_bytes() } else { &code.secret }, &m);
                let done = done.map(|(a, seal, open, met)| {
                    p.stage = Stage::Asking(seal, open, met, None);
                    p.out.send(Got::Text(a.to_string()));
                });
                self.tell_settings();
                return done;
            }
            Stage::Asking(..) | Stage::In(_) => bail!("out of order"),
        };
        p.out.send(Got::Text(answer.to_string()));
        Ok(())
    }

    /// A phone is connected and known.
    fn enter(&mut self, id: u64, seal: seal::Seal, open: seal::Open, dev: String) -> Result<()> {
        // (it may have been removed since its first word)
        let pc = dev.strip_prefix("pc:").map(String::from);
        ensure!(pc.as_ref().map_or_else(|| self.paired(&dev), |pc| self.lets_pc(pc)), End(REMOVED));
        if let Some(p) = self.phones.get_mut(&id) {
            p.stage = Stage::In(Box::new(In { seal, open, dev: dev.clone(), at: None, home: Value::Null, home_at: Instant::now(), seen: true, pc: pc.clone(), chats: HashMap::new(), rows: HashMap::new(), net: None }));
        }
        let url = self.way();
        if let Some(url) = &url {
            self.send(id, &json!({"t": "way", "url": url}));
        }
        let (list, name) = pc.as_ref().map_or(("phones", dev.as_str()), |pc| ("pcs", pc.as_str()));
        self.keep(|v| {
            if let Some(d) = v[list].as_array_mut().and_then(|l| l.iter_mut().find(|d| d["id"] == name)) {
                d["seen"] = json!(now());
                if let (Some(url), "phones") = (url, list) {
                    d["way"] = json!(url);
                }
            }
        });
        if pc.is_none() {
            self.read_accounts(false);
        }
        self.read_list();
        self.dirty = true;
        self.tell_settings();
        Ok(())
    }

    fn paired(&self, dev: &str) -> bool {
        self.conf["phones"].as_array().into_iter().flatten().any(|d| d["id"] == dev)
    }

    fn send(&mut self, id: u64, v: &Value) {
        if let Some(Phone { out, stage: Stage::In(i), .. }) = self.phones.get_mut(&id) {
            out.send(Got::Bytes(i.seal.seal(v.to_string().as_bytes())));
        }
    }

    /// Ends a connection, with why.
    fn refuse(&mut self, id: u64, why: &anyhow::Error) {
        if let Some(mut p) = self.phones.remove(&id) {
            // (`gone`: another computer forgets what it had of this one)
            let v = json!({"t": "bye", "why": format!("{why:#}"), "end": why.is::<End>(), "soon": why.is::<Soon>(), "gone": why.downcast_ref::<End>().is_some_and(|e| e.0 == pcs::PARTED)});
            match &mut p.stage {
                Stage::In(i) => p.out.send(Got::Bytes(i.seal.seal(v.to_string().as_bytes()))),
                Stage::Asking(s, ..) => p.out.send(Got::Bytes(s.seal(v.to_string().as_bytes()))),
                _ => p.out.send(Got::Text(v.to_string())),
            }
            p.out.send(Got::Close);
            self.let_go = Some(Instant::now());
        }
        self.look();
    }

    /// What a phone asks: this list, and nothing else.
    fn ask(&mut self, id: u64, v: &Value, more: &[u8]) -> Result<()> {
        let Some(Phone { stage: Stage::In(me), .. }) = self.phones.get_mut(&id) else { return Ok(()) };
        if let Some(pc) = me.pc.clone() {
            return self.ask_pc(id, &pc, v, more);
        }
        let (key, rid, dev) = (text(v, "c"), v["rid"].clone(), me.dev.clone());
        ensure!(self.conf["phones"].as_array().into_iter().flatten().any(|d| d["id"] == dev.as_str()), End(REMOVED));
        let writes = self.conf["phones"].as_array().into_iter().flatten().any(|d| d["id"] == me.dev.as_str() && d["may"] != READ);
        let answer = |r: Result<Value>| match r {
            Ok(x) => json!({"t": "re", "rid": rid, "v": x}),
            Err(e) => json!({"t": "re", "rid": rid, "error": format!("{e:#}")}),
        };
        let done = match v["op"].as_str() {
            Some("seen") => {
                me.seen = v["on"] == true;
                // (it may have lost what came while it was away: whole again)
                if let (true, Some((_, sent))) = (me.seen, &mut me.at) {
                    *sent = Sent::from(usize::MAX);
                }
                me.home = Value::Null;
                self.look();
                return Ok(());
            }
            // (whether this computer is still there: the relay alone would not know)
            Some("ping") => answer(Ok(json!(true))),
            Some("home") => {
                me.at = None;
                self.look();
                return Ok(());
            }
            Some("open") => {
                me.at = Some((key.clone(), Sent::from(usize::MAX)));
                if let Err(e) = self.bring(&key, &text(v, "dir")) {
                    self.send(id, &json!({"t": "lost", "c": key, "why": format!("{e:#}")}));
                }
                self.look();
                return Ok(());
            }
            Some("more") => {
                if let (Some(c), Some((_, sent))) = (self.cores.values().find(|c| names_of(&c.brief).contains(&key)), &mut me.at) {
                    *sent = Sent::from(c.whole.start(sent.base));
                    self.dirty = true;
                }
                return Ok(());
            }
            Some("step") => {
                let b = self.core_of(&key).and_then(|c| self.cores[&c].whole.blocks.get(v["i"].as_u64()? as usize)).cloned();
                answer(b.context("that step is gone"))
            }
            Some("talk" | "start") if v["once"].is_string() && self.once.iter().any(|(o, _)| v["once"] == o.as_str()) => {
                answer(Ok(self.once.iter().find(|(o, _)| v["once"] == o.as_str()).map(|(_, a)| a.clone()).unwrap_or_default()))
            }
            Some("talk" | "start" | "file") if !writes => answer(Err(anyhow::anyhow!("This phone may only read. You can change that on your computer."))),
            Some("talk") if !may(&v["do"]) => answer(Err(anyhow::anyhow!("Your computer's tazuna does not let a phone do this."))),
            Some("talk") => {
                // (a message may be for a conversation closed meanwhile, or not up yet: it is opened, and it goes then)
                let came = crate::session::wall_ms() as u64;
                let r = if v["do"]["op"] == "send" { self.bring(&key, &text(v, "dir")) } else { Ok(()) }.and_then(|()| match self.core_of(&key) {
                    Some(c) => self.cores[&c].out.try_send(v["do"].to_string()).ok().context("tazuna does not answer on your computer"),
                    None => self.mine.get_mut(&key).map(|m| m.first.push(v["do"].clone())).context("Your computer is still opening this conversation."),
                });
                if r.is_ok() && v["do"]["op"] == "send" {
                    self.news.wrote(&key, &dev, came);
                }
                answer(self.did(v, r.map(|()| json!(true))))
            }
            Some("start") => {
                let came = crate::session::wall_ms() as u64;
                self.started += 1;
                let key = format!("new-{}-{}", now(), self.started);
                let mut first = vec![];
                if v["model"].is_object() {
                    let m = &v["model"];
                    first.push(json!({"op": "model", "model": m["model"], "url": m["url"], "key_env": m["key_env"], "effort": m["effort"]}));
                }
                first.push(json!({"op": "send", "text": v["text"]}));
                let folder = if v["dir"].is_string() { PathBuf::from(text(v, "dir")) } else { crate::platform::home().context("no home folder")? };
                let known = !v["dir"].is_string() || self.folders().contains(&folder);
                let r = if known { self.start(&key, &folder, None, first) } else { Err(anyhow::anyhow!("tazuna has not worked in that folder yet. Start there on your computer once.")) };
                if r.is_ok() {
                    self.news.wrote(&key, &dev, came);
                }
                answer(self.did(v, r.map(|()| json!({"c": key}))))
            }
            Some("file") => answer(files::take(&self.base, v, more)),
            // a picture of an answer (a phone that may only read sees it too)
            Some("pic") => {
                let (path, v) = (text(v, "path"), v.clone());
                match self.core_of(&key).map(|c| &self.cores[&c]).filter(|c| files::shows(&c.whole.blocks, &path)).map(|c| PathBuf::from(text(&c.brief, "dir"))) {
                    Some(cwd) => return self.beside(id, rid, move |_| files::picture(&cwd, &path, &v)),
                    None => answer(Err(anyhow::anyhow!("This conversation does not show that picture."))),
                }
            }
            // how it is told what it does not look at (push.rs), and of what; nothing: not any more
            Some("push") => answer((|| {
                let push = if v["push"].is_object() { push::taken(&v["push"])? } else { Value::Null };
                self.keep(|c| {
                    if let Some(d) = c["phones"].as_array_mut().and_then(|l| l.iter_mut().find(|d| d["id"] == dev.as_str())) {
                        d["want"] = json!({"asks": v["want"]["asks"] == true, "done": v["want"]["done"] == true, "low": v["want"]["low"] == true});
                        d["push"] = push;
                    }
                });
                Ok(json!(true))
            })()),
            // it was taken off there
            Some("gone") => {
                self.keep(|c| {
                    if let Some(l) = c["phones"].as_array_mut() {
                        l.retain(|d| d["id"] != dev.as_str());
                    }
                });
                bail!(End(REMOVED));
            }
            Some("usage") => return self.beside(id, rid, |b| Ok(spent(&b, now()))),
            Some("accounts") => {
                self.read_accounts(v["again"] == true);
                return Ok(());
            }
            Some("models") => return self.beside(id, rid, |_| models()),
            Some("search") => {
                let (q, dirs) = (text(v, "q"), self.folders().iter().map(|f| f.to_string_lossy().into_owned()).collect::<Vec<_>>());
                return self.beside(id, rid, move |b| Ok(json!(crate::search_conversations(&b, &dirs, q.trim()).unwrap_or_default())));
            }
            // the chats a message names by their IDs, for those that are not in its list (chats.rs)
            Some("chats") => {
                let ids: Vec<String> = v["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_str().map(str::to_ascii_lowercase)).take(200).collect();
                return self.beside(id, rid, move |b| Ok(json!(crate::chats::reply(&b, &ids, &crate::platform::home().unwrap_or_default()))));
            }
            Some("changes") => {
                let folder = self.core_of(&key).and_then(|c| self.cores[&c].brief["dir"].as_str().map(PathBuf::from)).context("Your computer is still opening this conversation.");
                match folder {
                    Ok(f) => return self.beside(id, rid, move |_| Ok(crate::changes::review(&f, &json!({"scope": "uncommitted"}), None))),
                    Err(e) => answer(Err(e)),
                }
            }
            _ => answer(Err(anyhow::anyhow!("Your computer's tazuna does not know this. Update it there."))),
        };
        self.send(id, &done);
        Ok(())
    }

    /// What a message came to, kept under its name (`once`).
    fn did(&mut self, v: &Value, r: Result<Value>) -> Result<Value> {
        if let (Some(o), Ok(a)) = (v["once"].as_str(), &r) {
            self.once.push((o.into(), a.clone()));
            self.once.drain(..self.once.len().saturating_sub(500));
        }
        r
    }

    /// Conversation `key` open somewhere: started here where it is not, and only one of `folder`'s, by its id.
    fn bring(&mut self, key: &str, folder: &str) -> Result<()> {
        if self.core_of(key).is_some() || self.mine.contains_key(key) {
            return Ok(());
        }
        // (a folder on another computer only where tazuna worked in it: Windows signs in there as soon as it is looked at)
        ensure!(!files::elsewhere(folder) || self.folders().iter().any(|f| f.as_os_str() == folder), "tazuna has not worked in that folder.");
        let folder = session_folder(Path::new(folder));
        ensure!(crate::sessions_of(&self.base, &folder).iter().any(|e| e.ids.iter().any(|i| i == key)), "This conversation is no longer on your computer.");
        self.start(key, &folder, Some(key.into()), vec![])
    }

    /// A reading that takes a while, on a thread of its own.
    fn beside(&self, id: u64, rid: Value, f: impl FnOnce(PathBuf) -> Result<Value> + Send + 'static) -> Result<()> {
        let (tx, base) = (self.tx.clone(), self.base.clone());
        std::thread::spawn(move || {
            let v = match f(base) {
                Ok(v) => json!({"t": "re", "rid": rid, "v": v}),
                Err(e) => json!({"t": "re", "rid": rid, "error": format!("{e:#}")}),
            };
            let _ = tx.send(Ev::Read(id, v));
        });
        Ok(())
    }

    /// The folders tazuna worked in, the last one first.
    fn folders(&self) -> Vec<PathBuf> {
        let mut seen = HashSet::new();
        self.list.iter().filter_map(|r| r["dir"].as_str()).filter(|d| seen.insert(d.to_string())).map(PathBuf::from).collect()
    }

    /// Each phone gets what changed since it last heard.
    fn show(&mut self) {
        let of = |pc: bool| self.phones.iter().filter(|(_, p)| matches!(&p.stage, Stage::In(i) if i.pc.is_some() == pc)).map(|(i, _)| *i).collect::<Vec<u64>>();
        let (phones, computers) = (of(false), of(true));
        if !computers.is_empty() {
            let home = self.home_pc();
            computers.into_iter().for_each(|id| self.show_pc(id, &home));
        }
        if phones.is_empty() {
            return;
        }
        let mut home = self.home();
        let permissions = self.conf["phones"].as_array().into_iter().flatten().filter_map(|d| d["id"].as_str().map(|id| (id, d["may"] == READ))).collect::<HashMap<_, _>>();
        for id in phones {
            let core = match self.phones.get(&id).map(|p| &p.stage) {
                Some(Stage::In(i)) if i.seen => i.at.as_ref().and_then(|a| self.core_of(&a.0)),
                _ => continue,
            };
            let Some(Phone { out, stage: Stage::In(i), .. }) = self.phones.get_mut(&id) else { continue };
            if out.busy() {
                self.dirty = true;
                continue;
            }
            let mut news = vec![];
            home["may"] = json!(if permissions.get(i.dev.as_str()) == Some(&true) { READ } else { "write" });
            if i.home != home {
                // Permission changes and what works or asks are told at once; the words of a running reply once a second.
                if i.home.is_null() || i.home["may"] != home["may"] || stands(&i.home) != stands(&home) || i.home_at.elapsed() >= Duration::from_secs(1) {
                    let old = std::mem::replace(&mut i.home, home.clone());
                    let mut n: Value = home.as_object().into_iter().flatten().filter(|(k, v)| old.get(k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>().into();
                    (n["t"], i.home_at) = (json!("home"), Instant::now());
                    news.push(n);
                } else {
                    self.dirty = true;
                }
            }
            if let (Some((key, sent)), Some(c)) = (&mut i.at, core.and_then(|c| self.cores.get(&c)))
                && !c.whole.top.is_empty()
            {
                if sent.base == usize::MAX {
                    *sent = Sent::from(c.whole.start(usize::MAX));
                }
                if let Some(mut n) = sent.news(&c.whole) {
                    (n["t"], n["c"], n["base"]) = (json!("view"), json!(key), json!(sent.base));
                    news.push(n);
                }
            }
            for n in news {
                out.send(Got::Bytes(i.seal.seal(n.to_string().as_bytes())));
            }
        }
    }

    /// The list: what runs, what was, and how much is left.
    fn home(&self) -> Value {
        let running: Vec<Value> = self.briefs().map(|b| {
            let mut b = b.clone();
            b["title"] = json!(self.titled(&b));
            b.as_object_mut().map(|o| ["type", "limits", "limits_at", "limits_reset"].iter().for_each(|k| drop(o.remove(*k))));
            b
        }).collect();
        // (`stays`: a phone that finds nobody here may guess why)
        json!({"t": "home", "pc": self.name, "v": env!("CARGO_PKG_VERSION"), "stays": self.conf["closed"] == true, "running": running, "list": self.list.iter().take(LISTED).collect::<Vec<_>>(),
            "limits": self.limits().map(|b| json!({"used": b["limits"], "at": b["limits_at"], "reset": b["limits_reset"]})),
            "start": self.conf["start"], "accounts": self.accounts, "read": self.accounts_at.map(|t| now() - t.elapsed().as_secs()), "reading": self.reading})
    }

    fn read_accounts(&mut self, again: bool) {
        let old = self.accounts_at.is_none_or(|t| t.elapsed() > Duration::from_secs(if again { 5 } else { 900 }));
        if self.reading || !old {
            return;
        }
        self.reading = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || tx.send(Ev::Accounts(accounts::all())));
        self.dirty = true;
    }

    /// The conversations, read again when the run log or their names changed.
    fn read_list(&mut self) {
        let of = std::fs::metadata(self.base.join("runs.jsonl")).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if self.listing || of.is_some() && of == self.list_of {
            return;
        }
        self.listing = true;
        let (tx, base) = (self.tx.clone(), self.base.clone());
        std::thread::spawn(move || tx.send(Ev::List(listed(&base), of)));
    }

    // Settings > Phone, in a window

    fn answer_window(&self, id: u64, req: &Value, mut v: Value) {
        (v["type"], v["req"]) = (json!("phone"), req.clone());
        if let Some(c) = self.cores.get(&id) {
            let _ = c.out.try_send(v.to_string());
        }
    }

    fn tell_settings(&self) {
        let v = self.settings_view();
        self.settings.iter().for_each(|id| self.answer_window(*id, &Value::Null, v.clone()));
    }

    fn settings_view(&self) -> Value {
        let here: HashSet<&str> = self.phones.values().filter_map(|p| if let Stage::In(i) = &p.stage { Some(i.dev.as_str()) } else { None }).collect();
        let phones: Vec<Value> = self.conf["phones"].as_array().into_iter().flatten().map(|d| json!({"id": d["id"], "name": d["name"], "seen": d["seen"], "may": d["may"], "here": here.contains(d["id"].as_str().unwrap_or_default())})).collect();
        let asks = self.phones.iter().find_map(|(id, p)| if let Stage::Asking(_, _, m, None) = &p.stage { Some(json!({"id": id, "name": m.name, "number": m.number})) } else { None });
        // `off`: null while phones can come, else why not ("" for now: it is just being opened)
        let site = relay_of(&self.conf);
        let off = match (self.direct(), &self.relay) {
            (true, _) if site.is_none() && !serve::has_page() => Some(NO_PAGE.into()),
            (true, _) => if self.reached().is_some() { None } else { Some(self.tail_off.clone().unwrap_or_default()) },
            (false, Some(_)) => self.relay_off.clone(),
            (false, None) => None,
        };
        json!({"on": true, "phones": phones, "asks": asks, "closed": self.conf["closed"] == true, "awake": self.conf["awake"] == true, "way": if self.direct() { TAILSCALE } else { "relay" }, "about": about(self.direct(), serve::has_page(), site.as_deref()),
            // whether there is another way to choose; what Tailscale still needs (tail.rs `step`)
            "relay": site.is_some(), "step": off.as_deref().filter(|_| self.direct()).and_then(tail::step), "off": off, "offer": self.offer,
            // the phones that still come the way that was chosen before
            "still": self.conf["phones"].as_array().into_iter().flatten().filter(|d| comes(d, !self.direct())).map(|d| &d["name"]).collect::<Vec<_>>(),
            "code": self.pairing.as_ref().map(|p| self.shown(p))})
    }

    /// A code as the window shows it: to type, and as a link in a picture to scan. What comes after its `#` no server sees.
    fn shown(&self, p: &Pairing) -> Value {
        let (c, own) = (b64url(&p.secret), serve::has_page());
        let link = match (self.direct(), self.reached(), relay_of(&self.conf), std::env::var("TAZUNA_PHONE_PORT")) {
            // (the page from this computer itself, where it has one)
            (true, Some(t), _, _) if own => Some(format!("https://{}/#c={c}", t.at)),
            (true, Some(t), Some(site), _) => Some(format!("{site}/#c={c}&w={}", t.at)),
            (true, ..) => None,
            (false, _, Some(site), _) => Some(format!("{site}/#c={c}&r={}", relay::room(&self.key))),
            (false, _, None, Ok(port)) => Some(format!("http://127.0.0.1:{port}/#c={c}")),
            _ => None,
        };
        let qr = link.as_deref().and_then(|l| qrcodegen::QrCode::encode_text(l, qrcodegen::QrCodeEcc::Medium).ok());
        let qr = qr.map(|q| (0..q.size()).map(|y| (0..q.size()).map(|x| if q.get_module(x, y) { '1' } else { '0' }).collect::<String>()).collect::<Vec<_>>());
        let wait = (link.is_none() && self.direct()).then_some("Tailscale gets a certificate for this computer. The first time that can take half a minute.");
        json!({"code": p.code, "link": link, "wait": wait, "qr": qr, "secs": p.until.saturating_duration_since(Instant::now()).as_secs()})
    }

    /// No start at login any more. Where the system started this very process it ends it too, so the window hears first; the
    /// tazuna that is open starts another.
    fn unwoken(&mut self, id: u64, v: &Value) {
        self.conf = load(&self.base);
        self.answer_window(id, &v["req"], self.settings_view());
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            let _ = wake::at_login(false);
        });
    }

    fn setting(&mut self, id: u64, v: &Value) -> Result<Value> {
        if v["do"] != "start" {
            self.settings.insert(id);
        }
        match v["do"].as_str() {
            Some("look") => {}
            Some("leave") => {
                self.settings.remove(&id);
                self.offer = false;
            }
            Some("offer_no") => self.offer = false,
            // the model and effort new conversations start on in the window: a phone's do too, until one is picked there
            Some("start") => {
                // (`first`: the terminal's, where nothing was picked in a window)
                update(&self.base, |c| {
                    if v["first"] != true || c["start"].is_null() {
                        c["start"] = v["pick"].clone();
                    }
                    Ok(())
                })?;
                self.dirty = true;
            }
            Some("pair") => {
                self.offer = false;
                self.pairing = Some(Pairing { secret: seal::random::<16>().to_vec(), code: seal::code(), until: Instant::now() + CODE, asked: 0 });
                self.tell_code();
            }
            Some("pair_stop") => drop(self.end_code()),
            Some("allow") => {
                let phone = v["phone"].as_u64().unwrap_or(0);
                let Some(p) = self.phones.get_mut(&phone).filter(|p| matches!(p.stage, Stage::Asking(.., None))) else { bail!("That phone is gone. Show a new code.") };
                if v["yes"] != true {
                    self.refuse(phone, &End("Your computer said no.").into());
                } else if let Stage::Asking(mut seal, open, met, _) = std::mem::replace(&mut p.stage, Stage::New) {
                    let dev = b64url(&seal::random::<12>());
                    update(&self.base, |c| {
                        let l = c["phones"].as_array_mut().context("no list of phones")?;
                        l.push(json!({"id": dev, "name": met.name, "key": b64url(&met.device), "added": now(), "seen": now(), "may": "write"}));
                        Ok(())
                    })?;
                    p.out.send(Got::Bytes(seal.seal(json!({"t": "paired", "id": dev, "pc": self.name}).to_string().as_bytes())));
                    self.conf = load(&self.base);
                    self.enter(phone, seal, open, dev)?;
                    self.offer = self.conf["closed"] != true;
                    // (chosen before, and out of the system since the last phone was removed)
                    if unwakeable(&self.conf) {
                        rewake(&self.base);
                    }
                }
            }
            Some("remove") => {
                update(&self.base, |c| {
                    c["phones"].as_array_mut().context("no list of phones")?.retain(|d| d["id"] != v["phone"]);
                    Ok(())
                })?;
                self.conf = load(&self.base);
                let gone: Vec<u64> = self.phones.iter().filter(|(_, p)| match &p.stage {
                    Stage::In(i) => v["phone"] == i.dev.as_str(),
                    Stage::Greeted(_, dev) => v["phone"] == dev.as_str(),
                    _ => false,
                }).map(|(i, _)| *i).collect();
                gone.into_iter().for_each(|i| self.refuse(i, &End("This phone was removed on your computer.").into()));
            }
            Some("way") => {
                update(&self.base, |c| {
                    c["way"] = if v["way"] == TAILSCALE { json!(TAILSCALE) } else { Value::Null };
                    Ok(())
                })?;
                (self.conf, self.tail_at) = (load(&self.base), None);
                self.ways();
                self.tell_way();
            }
            Some("awake") => {
                update(&self.base, |c| {
                    c["awake"] = json!(v["on"] == true);
                    Ok(())
                })?;
                self.conf = load(&self.base);
                self.stay_awake();
            }
            Some("closed") => {
                let on = v["on"] == true;
                self.offer = false;
                let by = if on { wake::at_login(true)? } else { String::new() };
                update(&self.base, |c| {
                    c["closed"] = json!(on);
                    c["closed_by"] = json!(by);
                    Ok(())
                })?;
                if !on {
                    self.unwoken(id, v);
                }
            }
            Some("may") => update(&self.base, |c| {
                let d = c["phones"].as_array_mut().and_then(|l| l.iter_mut().find(|d| d["id"] == v["phone"])).context("no such phone")?;
                d["may"] = json!(if v["may"] == READ { READ } else { "write" });
                Ok(())
            })?,
            _ => bail!("unknown: {}", v["do"]),
        }
        self.conf = load(&self.base);
        // none left and none on its way: nothing of it runs any more
        if v["do"] != "look" && self.conf["phones"].as_array().is_none_or(Vec::is_empty) && self.pairing.is_none() && !self.phones.values().any(|p| matches!(p.stage, Stage::Asking(.., None) | Stage::Meeting(_, None))) {
            let _ = std::fs::remove_file(dir(&self.base).join(ON));
            self.offer = false;
            // (the choice stays, for the next phone; another computer that is let in still needs it)
            if !pcs::lets_in(&self.conf) && self.conf["closed_by"].as_str().is_some_and(|b| !b.is_empty()) {
                update(&self.base, |c| {
                    c["closed_by"] = json!("");
                    Ok(())
                })?;
                self.unwoken(id, v);
            }
        }
        if v["do"] == "may" {
            self.dirty = true;
        }
        self.tell_settings();
        Ok(self.settings_view())
    }
}

/// Whether what the system starts at login ("Reachable while tazuna is closed") is gone: tazuna was moved, or installed another
/// way. Until somebody opened tazuna there, a computer that was started again would be out of reach.
fn unwakeable(conf: &Value) -> bool {
    conf["closed"] == true && conf["closed_by"].as_str().is_none_or(|p| !Path::new(p).is_file())
}

/// It starts this one from now on.
fn rewake(base: &Path) {
    let base = base.to_path_buf();
    std::thread::spawn(move || {
        let by = wake::at_login(true)?;
        update(&base, |c| {
            c["closed_by"] = json!(by);
            Ok(())
        })
    });
}

/// Whether phone `d`, as it heard last, comes through Tailscale, or through the relay.
fn comes(d: &Value, tail: bool) -> bool {
    d["way"].as_str().is_some_and(|w| w.contains("/ws?r=") != tail)
}

/// Which conversations run, and whether each works or asks.
fn stands(home: &Value) -> Vec<[&Value; 4]> {
    home["running"].as_array().into_iter().flatten().map(|b| [&b["ids"], &b["busy"], &b["asking"], &b["stopping"]]).collect()
}

/// What a phone may call the conversation of a brief: each of its sessions, and the name it was started under.
fn names_of(b: &Value) -> HashSet<String> {
    b["ids"].as_array().into_iter().flatten().chain([&b["of"]]).filter_map(|i| i.as_str().map(String::from)).collect()
}

fn session_folder(p: &Path) -> PathBuf {
    crate::session_folder(p)
}

/// A conversation's name where it has none: its first words, without the files that came along; those alone name it by the
/// first one.
fn title(first: &str) -> String {
    crate::short_resume_title(without_files(first), false)
}

/// A first message without the files that came along at its end; with nothing else in it, the first file's name.
pub fn without_files(first: &str) -> &str {
    let (mut t, mut file) = (first.trim_end(), None);
    // (what is kept of a long message may end in the middle of a path)
    if t.ends_with(" chars)") {
        t = t.rsplit_once("… (+").map_or(t, |(cut, _)| cut.trim_end());
    }
    if t.matches('"').count() % 2 == 1 && let Some((rest, p)) = t.rsplit_once('"').filter(|(_, p)| is_path(p)) {
        (t, file) = (rest.trim_end(), Some(p));
    }
    while let Some((rest, p)) = last_file(t) {
        (t, file) = (rest.trim_end(), Some(p));
    }
    if t.is_empty() { file.map_or(first, |p| p.rsplit(['/', '\\']).next().unwrap_or(p)) } else { t }
}

fn is_path(p: &str) -> bool {
    p.starts_with('/') || p.starts_with("~/") || p.as_bytes().get(1..3) == Some(b":\\")
}

/// A file named at the end of `t`, a path in quotes or an image's, and what stands before it.
pub fn last_file(t: &str) -> Option<(&str, &str)> {
    if let Some(q) = t.strip_suffix('"') {
        let (rest, p) = q.rsplit_once('"')?;
        return (is_path(p) && !p.contains('\n')).then_some((rest, p));
    }
    let at = t.rfind(char::is_whitespace).map_or(0, |i| i + t[i..].chars().next().map_or(1, char::len_utf8));
    let p = t[at..].trim_start_matches('@');
    let ext = p.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    (is_path(p) && matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "avif")).then_some((&t[..at], p))
}

/// The conversations of every folder tazuna worked in, latest first.
fn listed(base: &Path) -> Vec<Value> {
    let mut last: HashMap<String, u64> = HashMap::new();
    for r in crate::runlog::rows::<crate::runlog::Row>(&base.join("runs.jsonl")) {
        if let (Some(d), Some(t)) = (r.meta.cwd, r.ts) {
            let at = last.entry(d).or_default();
            *at = t.max(*at);
        }
    }
    let mut dirs: Vec<(u64, PathBuf)> = last.into_iter().map(|(d, t)| (t, PathBuf::from(d))).filter(|(_, d)| d.is_dir()).collect();
    dirs.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    let mut folders: Vec<PathBuf> = vec![];
    for (_, d) in dirs.iter().take(40) {
        let f = session_folder(d);
        if !folders.contains(&f) {
            folders.push(f);
        }
    }
    let runs = automations::sessions(base);
    let mut rows: Vec<(u64, Value)> = crate::sessions_by_folder(base, &folders, false).into_iter().flat_map(|(f, l)| l.into_iter().map(move |e| (f, e)))
        .filter(|(_, e)| !automations::only_run(&runs, e))
        .map(|(f, e)| (e.last_at, json!({"id": e.id, "ids": e.ids, "dir": crate::platform::plain(f), "title": if e.named { crate::short_resume_title(&e.first, true) } else { title(&e.first) }, "named": e.named, "at": e.last_at, "n": e.messages, "model": e.model, "handle": crate::recall::handle(crate::recall::first_id(&e))}))).collect();
    rows.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    rows.truncate(ALL);
    rows.into_iter().map(|(_, r)| r).collect()
}

/// The tokens and the money of today, 7 and 30 days, as the window's usage page counts them.
fn spent(base: &Path, now: u64) -> Value {
    let (day, _) = automations::here(now as i64);
    let since = |days: i64| automations::at(day - (days - 1), 0, 0).max(0) as u64;
    let rows = crate::usage_rows(crate::runlog::rows(&base.join("runs.jsonl")), since(30));
    let n = |r: &Value, i: usize| r[i].as_f64().unwrap_or(0.0);
    let sum = |from: u64| {
        let (mut fresh, mut cached, mut out, mut paid, mut plan) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for r in rows.iter().filter(|r| r[0].as_u64().is_some_and(|t| t >= from)) {
            fresh += n(r, 5) + n(r, 6);
            cached += n(r, 7);
            out += n(r, 8);
            *(if r[3] == true { &mut plan } else { &mut paid }) += n(r, 4);
        }
        json!({"in": fresh, "cached": cached, "out": out, "paid": paid, "plan": plan})
    };
    json!({"day": sum(since(1)), "week": sum(since(7)), "month": sum(since(30))})
}

/// The process of a conversation a phone or another computer started in `folder`. No window reads its stdout, so it has no
/// browser (browse.rs), also where a window's core started this host.
fn core(key: &str, folder: &Path) -> Result<Command> {
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(["app-server", "--allow-non-git"]).current_dir(folder).env("TAZUNA_PHONE", key).env_remove("TAZUNA_BROWSER").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    Ok(cmd)
}

/// The models one can pick here, a short row each.
fn models() -> Result<Value> {
    let cs = crate::app_catalog()?;
    let rows = crate::models::reading_once(|| cs.iter().filter(|c| crate::models::why_not(c).is_none()).map(|c| json!({"model": c.model, "label": c.label, "provider": crate::models::provider_of(c),
        "url": c.route.as_ref().map(|r| &r.0), "key_env": c.route.as_ref().map(|r| &r.1), "efforts": c.efforts, "price": c.price})).collect::<Vec<_>>());
    Ok(json!(rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_is_not_named_by_the_files_that_came_along() {
        for (first, name) in [("Why is this red? \"/x/tazuna-images-a/Bild 1.png\" \"/x/notes.txt\"", "Why is this red?"), ("look @/tmp/a.png", "Look"), ("\"/x/shot.png\"", "Shot.png"), ("Why? \"/x/a.png\" \"/x/tazuna-ima… (+120 chars)", "Why?"), ("Why? \"/x/a.png\" \"/x/taz", "Why?"), ("look at /etc/hosts", "Look at /etc/hosts"),
            ("he said \"hello\"", "He said \"hello\""), (r#"see "C:\Users\M\a b.pdf""#, "See")] {
            assert_eq!(title(first), name);
        }
    }

    use crate::phone::seal::phone as other;

    #[test]
    fn a_start_at_login_that_leads_nowhere_is_seen() {
        let me = std::env::current_exe().unwrap();
        assert!(!unwakeable(&json!({"closed": true, "closed_by": me})) && !unwakeable(&json!({"closed": false, "closed_by": "/gone/tazuna"})) && !unwakeable(&json!({})));
        assert!(unwakeable(&json!({"closed": true, "closed_by": "/gone/tazuna"})) && unwakeable(&json!({"closed": true})));
    }

    #[test]
    fn a_way_that_is_not_there_says_so() {
        let mut h = host("way", json!([]));
        h.pairing = Some(Pairing { secret: vec![1; 16], code: "ABCDEF23".into(), until: Instant::now() + CODE, asked: 0 });
        // as it comes: no relay is set, so there is Tailscale and nothing to choose
        let v = h.settings_view();
        assert_eq!((v["way"].as_str(), v["relay"].as_bool(), v["code"]["link"].as_str()), (Some(TAILSCALE), Some(false), None));
        assert!(v["code"]["wait"].as_str().is_some_and(|w| w.contains("certificate")));
        assert_eq!(v["off"].as_str(), Some(if serve::has_page() { "" } else { NO_PAGE }));
        h.conf["relay"] = json!("https://relay.example.com/");
        let v = h.settings_view();
        assert_eq!((v["way"].as_str(), v["relay"].as_bool()), (Some("relay"), Some(true)));
        assert!(v["code"]["link"].as_str().is_some_and(|l| l.starts_with("https://relay.example.com/#c=")) && v["about"].as_str().is_some_and(|a| a.starts_with("relay.example.com, from any network.")), "{v}");
        h.conf["way"] = json!(TAILSCALE);
        let v = h.settings_view();
        assert_eq!((v["off"].as_str(), v["code"]["link"].as_str(), v["step"].as_u64()), (Some(""), None, None));
        // what is missing is a step, whatever else Tailscale says is said as it is
        for (why, step) in [(tail::CONNECT, Some(2)), ("Tailscale said: no", None)] {
            h.tail_off = Some(why.into());
            assert_eq!((h.settings_view()["off"].as_str(), h.settings_view()["step"].as_u64()), (Some(why), step));
        }
    }

    #[test]
    fn the_choice_to_stay_reachable_outlives_the_last_phone() {
        let mut h = host("stays", json!([{"id": "a", "name": "iPhone"}]));
        update(&h.base, |c| { (c["closed"], c["closed_by"]) = (json!(true), json!("")); Ok(()) }).unwrap();
        h.conf = load(&h.base);
        assert_eq!(h.home()["stays"], true);
        h.offer = true;
        assert_eq!(h.setting(1, &json!({"do": "offer_no"})).unwrap()["offer"], false);
        h.offer = true;
        let v = h.setting(1, &json!({"do": "remove", "phone": "a"})).unwrap();
        assert_eq!((v["closed"].as_bool(), v["offer"].as_bool(), v["phones"].as_array().map(Vec::len)), (Some(true), Some(false), Some(0)));
        std::fs::remove_dir_all(&h.base).unwrap();
    }

    fn host(name: &str, phones: Value) -> Host {
        let b = std::env::temp_dir().join(format!("tz-host-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&b);
        std::fs::create_dir_all(dir(&b)).unwrap();
        update(&b, |v| { v["phones"] = phones; Ok(()) }).unwrap();
        let (tx, rx) = channel();
        std::mem::forget(rx);
        Host::new(&b, tx, Arc::new(AtomicUsize::new(1))).unwrap()
    }

    fn key() -> seal::Key {
        seal::Key::from(&seal::Key::make().unwrap()).unwrap()
    }

    /// What phone 5 is sent next, as text.
    fn told(rx: &std::sync::mpsc::Receiver<Post>) -> Option<Value> {
        match &rx.try_recv().ok()?.what {
            Got::Text(t) => serde_json::from_str(t).ok(),
            _ => None,
        }
    }

    /// Whoever sits in between learns the number from the first answer already, before the code is used: it gets few tries.
    #[test]
    fn a_code_answers_few_first_words() {
        let mut h = host("few", json!([]));
        h.pairing = Some(Pairing { secret: vec![7; 16], code: "K7QF2M9X".into(), until: Instant::now() + CODE, asked: 0 });
        let first = other::ask(&key()).unwrap().0.to_string();
        let (to, rx) = channel::<Post>();
        h.on(Ev::Phone(5, Out::new(to, 5)));
        for n in 1..=ASKED {
            h.on(Ev::Got(5, Got::Text(first.clone())));
            assert!(told(&rx).unwrap()["e"].is_string() && h.pairing.is_some(), "{n}");
        }
        h.on(Ev::Got(5, Got::Text(first.clone())));
        assert!(told(&rx).unwrap()["why"].as_str().unwrap().starts_with("Too many tries") && h.pairing.is_none());
        std::fs::remove_dir_all(&h.base).unwrap();
    }

    /// The host is started by a window's core and had that one's TAZUNA_BROWSER: the agent was given the browser, no window
    /// read what it asked for, and its reply stood still for 40 minutes (the user, 2027-01-01).
    #[test]
    fn a_conversation_without_a_window_has_no_browser() {
        let cmd = core("s1", Path::new(".")).unwrap();
        assert!(cmd.get_envs().any(|(k, v)| k == "TAZUNA_BROWSER" && v.is_none()), "taken out of what it is started with");
    }

    /// Its process ended, and the host had not noticed when the next message came: it took it and nobody answered (CI, 2026-12-29).
    #[test]
    fn a_message_for_one_that_just_ended_is_not_lost() {
        let mut h = host("ended", json!([]));
        let here = h.base.clone();
        let ended = |h: &mut Host, key: &str, up: bool, first: Vec<Value>| {
            h.start(key, &here, None, first).unwrap();
            let m = h.mine.get_mut(key).unwrap();
            (m.up, m.child) = (up, Command::new(std::env::current_exe().unwrap()).arg("--list").stdout(Stdio::null()).spawn().unwrap());
            m.child.wait().unwrap();
        };
        let say = json!({"op": "send", "text": "late"});
        ended(&mut h, "s1", true, vec![say.clone()]);
        ended(&mut h, "s2", true, vec![]);
        ended(&mut h, "s3", false, vec![say.clone()]);
        h.end_unused();
        let m = &h.mine["s1"];
        assert!(m.first == [say] && m.resume.as_deref() == Some("s1") && !m.up, "started anew, with the message");
        assert!(!h.mine.contains_key("s2") && !h.mine.contains_key("s3"), "nothing to say, or it never came up");
        for m in h.mine.values_mut() {
            let _ = m.child.kill();
            let _ = m.child.wait();
        }
        std::fs::remove_dir_all(&h.base).unwrap();
    }

    #[test]
    fn the_last_phone_removed_hears_it_before_this_ends() {
        let its = key();
        let mut h = host("last", json!([{"id": "a", "name": "iPhone", "key": b64url(&its.public()), "may": "write"}]));
        std::fs::write(dir(&h.base).join(ON), "").unwrap();
        let (to, rx) = channel::<Post>();
        h.on(Ev::Phone(5, Out::new(to, 5)));
        h.on(Ev::Got(5, Got::Text(other::hello("a").unwrap().0.to_string())));
        assert!(told(&rx).unwrap()["e"].is_string());
        h.setting(1, &json!({"do": "remove", "phone": "a"})).unwrap();
        assert!(told(&rx).unwrap()["why"].as_str().is_some_and(|w| w.contains("was removed")) && !dir(&h.base).join(ON).exists());
        assert!(h.tick(), "its word is on the way");
        h.let_go = Instant::now().checked_sub(LAST_WORD);
        assert!(!h.tick(), "and then nothing is left to do here");
        std::fs::remove_dir_all(&h.base).unwrap();
    }

    #[test]
    fn a_phone_taken_off_while_it_says_hello_does_not_come_in() {
        let (lost, stays) = (key(), key());
        let mut h = host("off", json!([{"id": "lost", "name": "Lost", "key": b64url(&lost.public()), "may": "write"}, {"id": "new", "name": "New", "key": b64url(&stays.public()), "may": "write"}]));
        std::fs::write(dir(&h.base).join(ON), "").unwrap();
        let (to, rx) = channel::<Post>();
        h.on(Ev::Phone(5, Out::new(to.clone(), 5)));
        h.on(Ev::Got(5, Got::Text(other::hello("lost").unwrap().0.to_string())));
        assert!(told(&rx).unwrap()["e"].is_string());
        h.setting(1, &json!({"do": "remove", "phone": "lost"})).unwrap();
        assert!(!h.phones.contains_key(&5) && told(&rx).unwrap()["end"] == true, "its half of a hello goes too");
        // (and whatever way it had come: what is not on the list gets no answer)
        let hello = other::hello("new").unwrap();
        h.on(Ev::Phone(6, Out::new(to, 6)));
        while rx.try_recv().is_ok() {}
        h.on(Ev::Got(6, Got::Text(hello.0.to_string())));
        let (last, mut to_host, _) = hello.done(&stays, &h.key.public(), &told(&rx).unwrap()).unwrap();
        h.on(Ev::Got(6, Got::Text(last.to_string())));
        assert!(h.phones.contains_key(&6));
        h.conf["phones"] = json!([]);
        h.on(Ev::Got(6, Got::Bytes(to_host.seal(json!({"op": "search", "rid": 1, "q": "x"}).to_string().as_bytes()))));
        assert!(!h.phones.contains_key(&6));
        std::fs::remove_dir_all(&h.base).unwrap();
    }

    #[test]
    fn a_phone_does_only_what_it_may_in_a_conversation() {
        let me = key();
        let mut h = host("may", json!([{"id": "d", "name": "P", "key": b64url(&me.public()), "may": "write"}]));
        let (out, core) = std::sync::mpsc::sync_channel(9);
        h.on(Ev::Core(1, out, None));
        h.on(Ev::Said(1, json!({"type": "brief", "id": "s1", "ids": ["s1"], "dir": "/x"})));
        let (to, rx) = channel::<Post>();
        h.on(Ev::Phone(5, Out::new(to, 5)));
        let hello = other::hello("d").unwrap();
        h.on(Ev::Got(5, Got::Text(hello.0.to_string())));
        let (last, mut to_host, _) = hello.done(&me, &h.key.public(), &told(&rx).unwrap()).unwrap();
        h.on(Ev::Got(5, Got::Text(last.to_string())));
        while core.try_recv().is_ok() {}
        let mut say = |h: &mut Host, d: Value| {
            h.on(Ev::Got(5, Got::Bytes(to_host.seal(json!({"op": "talk", "rid": 2, "c": "s1", "do": d}).to_string().as_bytes()))));
            core.try_iter().filter(|l| !l.contains("watch")).collect::<Vec<_>>()
        };
        for no in [json!({"type": "phone", "on": true, "phones": []}), json!({"type": "phone", "op": "send", "text": "x"}), json!({"op": "quit"}), json!({"op": "resume", "id": "s2"}), json!({"op": "mode", "mode": "full"}), json!({"op": "answer", "allow": true}), json!("send")] {
            assert_eq!(say(&mut h, no.clone()), Vec::<String>::new(), "{no}");
        }
        assert_eq!(say(&mut h, json!({"op": "interrupt"})).len(), 1);
        std::fs::remove_dir_all(&h.base).unwrap();
    }
}
