//! Your computers together (docs/SYNC.md): what each one used, added up by the hour (sums.rs), sealed here, and kept for the
//! others at the web app's server. A computer is linked once, with a number that both sides show (link.rs).
//!
//! Nothing of it runs before that: `sync/sync.json` says that this computer is linked, and holds its keys.

pub mod link;
pub mod sums;

use crate::{mcpc::b64url, oauth::unb64url, phone::seal, platform};
use anyhow::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Where a computer is linked. (Another one, of your own or while it is worked on: TAZUNA_SYNC. It stays with the one it was
/// linked at.)
const SITE: &str = "https://app.tazuna.fyi";
/// Where it was for a day (accounts/wrangler.jsonc): who linked there goes on at the new one.
const WAS: &str = "https://tazuna.fyi";
/// Runs end often: what they used goes out together, so many seconds after the last time.
const EVERY: u64 = 300;
/// A run's last cost may come a moment after it.
const SETTLES: u64 = 10;
/// Somebody who looks at the numbers gets new ones, but not more often than this.
const FRESH: u64 = 30;
/// Records in one request, and what they come to in letters (it takes two million).
const PUTS: usize = 200;
const LARGE: usize = 1_500_000;
/// The largest record the server takes, in letters (accounts/worker.js `BOX`), and the longest answer read from it: a server
/// that turned bad can say much, and this runs beside the user's work.
const BOX: usize = 32_000;
const ANSWER: u64 = 8 << 20;
/// It says a thousand records at once, and thirty computers: an answer with more parts than that comes to would only fill the
/// memory here.
const PARTS: usize = 10_000;
const COMPUTERS: usize = 40;

const KEPT: &str = "sync.json";
const OTHERS: &str = "others.json";
/// Why this computer is linked no more, until it is again.
const ENDED: &str = "ended";

pub fn site() -> String {
    std::env::var("TAZUNA_SYNC").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| SITE.into()).trim_end_matches('/').to_string()
}

/// A server's address as people say it: "app.tazuna.fyi".
fn named(server: &str) -> &str {
    server.split_once("://").map_or(server, |s| s.1)
}

fn dir(base: &Path) -> PathBuf {
    base.join("sync")
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// What a linked computer keeps.
#[derive(Serialize, Deserialize, Clone, Default)]
struct Kept {
    server: String,
    account: String,
    computer: String,
    /// this computer's signing key
    key: String,
    /// the account's key: opens and seals every record
    k: String,
    /// a hash of each day as it was sent last, and of what it says about this computer
    #[serde(default)]
    sent: BTreeMap<i64, String>,
    #[serde(default)]
    about: String,
    /// the run log's size and time when it was sent
    #[serde(default)]
    log: (u64, u64),
    /// when it was sent (seconds), and what went wrong since
    #[serde(default)]
    at: u64,
    #[serde(default)]
    trouble: Option<String>,
    /// how far this computer's clock is behind the server's, and the time it said last (milliseconds): each is taken once
    #[serde(default)]
    behind: i64,
    #[serde(default)]
    said: i64,
}

/// What the other computers sent, opened.
#[derive(Serialize, Deserialize, Default)]
struct Others {
    since: u64,
    /// all of the account's, this one too: {id, name, system, version, made, seen, gone}
    computers: Vec<Value>,
    /// by a record's name: its computer, and its rows (as they came: a newer tazuna may say more in them)
    records: BTreeMap<String, (String, Value)>,
}

fn read<T: for<'a> Deserialize<'a>>(base: &Path, file: &str) -> Option<T> {
    serde_json::from_slice(&std::fs::read(dir(base).join(file)).ok()?).ok()
}

fn load(base: &Path) -> Option<Kept> {
    let mut k: Kept = read(base, KEPT)?;
    if k.server == WAS { k.server = SITE.into(); }
    Some(k)
}

fn write(base: &Path, file: &str, v: &impl Serialize) -> Result<()> {
    platform::private_dir(&dir(base), true)?;
    let (path, new) = (dir(base).join(file), dir(base).join(format!("{file}.new")));
    let _ = std::fs::remove_file(&new);
    std::io::Write::write_all(&mut platform::private_file(&new, true)?, &serde_json::to_vec(v)?)?;
    Ok(std::fs::rename(&new, &path)?)
}

/// One of tazuna's processes at a time.
fn only_one(base: &Path) -> Result<File> {
    platform::private_dir(&dir(base), true)?;
    let f = File::options().create(true).truncate(false).write(true).open(dir(base).join("sync.lock"))?;
    f.lock()?;
    Ok(f)
}

pub fn linked(base: &Path) -> bool {
    dir(base).join(KEPT).exists()
}

/// The account's key, and what is made of it.
struct Keys {
    records: [u8; 32],
    names: [u8; 32],
}

impl Keys {
    fn of(k: &str) -> Result<Self> {
        let k = unb64url(k)?;
        let made = |what: &[u8]| seal::derive::<32>(b"tazuna account", &k, what);
        Ok(Self { records: made(b"records"), names: made(b"names") })
    }

    /// A record's name: it says nothing to who has no key.
    fn name(&self, computer: &str, day: i64) -> String {
        b64url(&seal::mac(&self.names, &[format!("{computer}\n{day}").as_bytes()])[..16])
    }

    fn lock(&self, computer: &str, day: i64, rows: &[sums::Row]) -> (String, String) {
        let id = self.name(computer, day);
        let text = json!({"v": 1, "day": day, "rows": rows}).to_string();
        let sealed = seal::lock(&self.records, &format!("record\n{computer}\n{id}"), text.as_bytes());
        (id, b64url(&sealed))
    }

    /// The same, in a size that is taken: a day of very many models gives up its hours, not its sums.
    fn fits(&self, computer: &str, day: i64, rows: &[sums::Row]) -> (String, String) {
        let whole = self.lock(computer, day, rows);
        if whole.1.len() <= BOX { whole } else { self.lock(computer, day, &sums::folded(rows)) }
    }

    /// The rows of a record, where it is what its name says.
    fn unlock(&self, computer: &str, id: &str, sealed: &str) -> Result<Value> {
        let mut v: Value = serde_json::from_slice(&seal::unlock(&self.records, &format!("record\n{computer}\n{id}"), &unb64url(sealed)?)?)?;
        if v["day"].as_i64().map(|d| self.name(computer, d)).as_deref() != Some(id) || !v["rows"].is_array() {
            bail!("a record is not what its name says");
        }
        Ok(v["rows"].take())
    }
}

fn hash(text: &str) -> String {
    b64url(&ring::digest::digest(&ring::digest::SHA256, text.as_bytes()).as_ref()[..12])
}

/// What the server said to a request that it did not take.
enum No {
    /// this computer is not linked any more
    Gone,
    Why(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for No {
    fn from(e: E) -> Self {
        No::Why(e.into())
    }
}

fn post(kept: &mut Kept, body: &Value) -> std::result::Result<Value, No> {
    let (text, key) = (body.to_string(), seal::Key::from(&unb64url(&kept.key)?)?);
    let sum = b64url(ring::digest::digest(&ring::digest::SHA256, text.as_bytes()).as_ref());
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(40))).max_redirects(0).http_status_as_error(false).build().into();
    for again in [false, true] {
        let at = (now_ms() + kept.behind).max(kept.said + 1);
        let sig = key.sign(&[format!("sync\n{}\n{}\n{}\n{at}\n{sum}", named(&kept.server), kept.account, kept.computer).as_bytes()])?;
        let mut r = agent.post(format!("{}/api/sync", kept.server)).header("Content-Type", "application/json")
            .header("X-Tazuna", format!("{}.{}.{at}.{}", kept.account, kept.computer, b64url(&sig))).send(text.as_bytes())
            .map_err(|_| anyhow!("{} cannot be reached", named(&kept.server)))?;
        kept.said = at;
        let status = r.status().as_u16();
        let text = r.body_mut().with_config().limit(ANSWER).read_to_string().unwrap_or_default();
        let few = text.bytes().filter(|b| b"[{,".contains(b)).count() < PARTS;
        let v: Value = if few { serde_json::from_str(&text).unwrap_or_default() } else { Value::Null };
        match (status, v["now"].as_i64()) {
            (200, _) if v.is_object() => return Ok(v),
            (200, _) => return Err(No::Why(anyhow!("{} said something that cannot be read", named(&kept.server)))),
            // (this computer's clock is wrong, or was put back)
            // (a time that people could live in: one far away would be signed with for good)
            (401, Some(there)) if !again && (1_600_000_000_000..10_000_000_000_000).contains(&there) => {
                kept.behind = there - now_ms();
                kept.said = kept.said.min(there);
            }
            (410, _) => return Err(No::Gone),
            _ => return Err(No::Why(match v["why"].as_str() {
                Some(why) => anyhow!("{}: {}", named(&kept.server), crate::session::shown(why, 200)),
                None => anyhow!("{} said {status}", named(&kept.server)),
            })),
        }
    }
    Err(No::Why(anyhow!("{} does not take this computer's clock", named(&kept.server))))
}

/// What this computer says of itself; `chats`: how the others reach its phone host, once that has run (phone/host/pcs.rs).
fn about(base: &Path) -> Value {
    let mut v = json!({"name": crate::phone::computer(), "system": system(), "version": env!("CARGO_PKG_VERSION")});
    let kept = crate::phone::load(base);
    if let Some(key) = kept["key"].as_str().and_then(|k| seal::Key::from(&unb64url(k).ok()?).ok()) {
        v["chats"] = json!({"key": b64url(&key.public()), "at": kept["at"].as_str().unwrap_or_default()});
    }
    v
}

/// The first version whose computers show each other their conversations.
const CHATS_SINCE: &str = "0.22.0";

/// The account's computers, for their conversations: this one's name in it, what all of them know (and no server), and all as
/// `take` keeps them. None where nothing is linked.
pub struct Computers {
    pub here: String,
    pub secret: [u8; 32],
    pub all: Vec<Value>,
}

pub fn computers(base: &Path) -> Option<Computers> {
    let kept = load(base)?;
    let secret = seal::derive::<32>(b"tazuna account", &unb64url(&kept.k).ok()?, b"computers");
    Some(Computers { here: kept.computer, secret, all: read::<Others>(base, OTHERS).unwrap_or_default().computers })
}

/// A computer that is linked, for the tests of what goes between two: the account's key, its own name, and all there are.
#[cfg(test)]
pub fn link_for_test(base: &Path, k: &[u8; 32], here: &str, all: Value) {
    let _one = only_one(base).unwrap();
    let kept = Kept { server: "http://127.0.0.1:1".into(), account: "a".into(), computer: here.into(), key: b64url(&seal::Key::make().unwrap()), k: b64url(k), ..Kept::default() };
    write(base, KEPT, &kept).unwrap();
    write(base, OTHERS, &Others { computers: all.as_array().unwrap().clone(), ..Others::default() }).unwrap();
}

/// When what is kept of the others was written: it is read again once that changes.
pub fn stamp(base: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir(base).join(OTHERS)).and_then(|m| m.modified()).ok().filter(|_| linked(base))
}

/// Whether the tazuna on computer `c` can show its conversations to others.
pub fn shows(c: &Value) -> bool {
    c["gone"].is_null() && c["version"].as_str().is_some_and(|v| !v.is_empty() && !crate::phone::link::later(CHATS_SINCE, v))
}

/// Whether another computer is linked, but none that is known to show its conversations, and that was heard `secs` ago: it may
/// have been updated, or have linked itself a moment after this one looked.
pub fn others_unclear(base: &Path, secs: u64) -> bool {
    load(base).is_some_and(|k| k.at + secs < now_ms() as u64 / 1000)
        && computers(base).is_some_and(|c| { let mut o = c.all.iter().filter(|o| o["id"] != c.here.as_str() && o["gone"].is_null()).peekable(); o.peek().is_some() && !o.any(shows) })
}

/// Another computer whose tazuna can show its conversations is linked, or none (any more): the phone host is there for them.
fn tell_host(base: &Path) {
    let any = computers(base).is_some_and(|c| c.all.iter().any(|o| o["id"] != c.here.as_str() && shows(o)));
    crate::phone::beside(base, any);
}

/// "macOS 27.3", "Windows 11", "Ubuntu 26.04".
fn system() -> String {
    let run = |c: &str, a: &[&str]| std::process::Command::new(c).args(a).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|t| !t.is_empty());
    let name = if cfg!(target_os = "macos") {
        run("sw_vers", &["-productVersion"]).map(|v| format!("macOS {v}"))
    } else if cfg!(windows) {
        // "Microsoft Windows [Version 10.0.26100.2314]": 11 calls itself 10 as well, and is told by its build
        let build = run("cmd", &["/c", "ver"]).and_then(|v| v.split('.').nth(2).and_then(|b| b.parse::<u32>().ok()));
        build.map(|b| format!("Windows {}", if b >= 22_000 { 11 } else { 10 }))
    } else {
        let line = |t: String, k: &str| t.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim_matches('"').to_string());
        std::fs::read_to_string("/etc/os-release").ok().and_then(|t| line(t, "PRETTY_NAME="))
    };
    name.unwrap_or_else(|| std::env::consts::OS.into()).chars().take(40).collect()
}

/// Sends what changed since the last time and takes what the others sent. Whoever asks a moment after another finds it done.
pub fn send(base: &Path) -> Result<()> {
    if !linked(base) {
        return Ok(());
    }
    let _one = only_one(base)?;
    let Some(mut kept) = load(base) else { bail!("{} cannot be read", dir(base).join(KEPT).display()) };
    let done = exchange(base, &mut kept);
    match done {
        Err(No::Gone) => {
            forget(base, &format!("This computer was unlinked at {}.", named(&kept.server)))?;
            Ok(())
        }
        Ok(()) => {
            (kept.at, kept.trouble) = (now_ms() as u64 / 1000, None);
            write(base, KEPT, &kept)?;
            tell_host(base);
            Ok(())
        }
        Err(No::Why(e)) => {
            kept.trouble = Some(format!("{e:#}"));
            write(base, KEPT, &kept)?;
            Err(e)
        }
    }
}

fn exchange(base: &Path, kept: &mut Kept) -> std::result::Result<(), No> {
    let keys = Keys::of(&kept.k)?;
    let mut others: Others = read(base, OTHERS).unwrap_or_default();
    let log = base.join("runs.jsonl");
    let stamp = std::fs::metadata(&log).map_or((0, 0), |m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)));
    let mut put: Vec<(i64, String, (String, String))> = vec![];
    if stamp != kept.log {
        let machine = std::fs::read_to_string(base.join("machine")).ok().map(|m| m.trim().to_string());
        let text = String::from_utf8(std::fs::read(&log).unwrap_or_default()).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
        for (day, rows) in sums::days(&text, machine.as_deref(), platform::utc_offset) {
            let h = hash(&serde_json::to_string(&rows)?);
            if kept.sent.get(&day) != Some(&h) {
                put.push((day, h, keys.fits(&kept.computer, day, &rows)));
            }
        }
    }
    let me = about(base);
    let me_hash = hash(&me.to_string());
    let mut first = true;
    loop {
        let mut size = 0;
        let fit = put.iter().take(PUTS).take_while(|p| { size += p.2.1.len(); size <= LARGE }).count();
        let rest = put.split_off(fit);
        let mut ask = json!({"since": others.since, "put": put.iter().map(|p| &p.2).collect::<Vec<_>>()});
        if first && kept.about != me_hash {
            ask["about"] = json!(b64url(&seal::lock(&keys.records, &format!("about\n{}", kept.computer), me.to_string().as_bytes())));
        }
        let (v, before) = (post(kept, &ask)?, others.since);
        kept.about.clone_from(&me_hash);
        kept.sent.extend(put.drain(..).map(|(day, h, _)| (day, h)));
        take(&mut others, &keys, &v);
        write(base, OTHERS, &others)?;
        // (cut off here, the next time goes on where this one was)
        write(base, KEPT, kept)?;
        first = false;
        put = rest;
        // (more, and nothing new with it: it would never end)
        if put.is_empty() && (v["more"] != true || others.since <= before) {
            break;
        }
    }
    kept.log = stamp;
    Ok(())
}

/// The server's answer into what is kept of the others.
fn take(others: &mut Others, keys: &Keys, v: &Value) {
    let said = |v: &Value| v.as_str().unwrap_or_default().to_string();
    for r in v["got"].as_array().into_iter().flatten() {
        let (id, computer) = (said(&r[0]), said(&r[1]));
        // (one that does not open is none of this account's making: left out)
        if let Ok(rows) = keys.unlock(&computer, &id, r[2].as_str().unwrap_or_default()) {
            others.records.insert(id, (computer, rows));
        }
    }
    others.since = v["n"].as_u64().unwrap_or(others.since);
    if let Some(all) = v["computers"].as_array() {
        // (two of one name are told apart, the older one keeps it: as in the web app)
        let mut names: BTreeMap<String, u32> = BTreeMap::new();
        others.computers = all.iter().filter(|c| c["id"].as_str().is_some_and(|id| id.len() == 22)).take(COMPUTERS).map(|c| {
            let id = said(&c["id"]);
            let open = |s: &str| serde_json::from_slice::<Value>(&seal::unlock(&keys.records, &format!("about\n{id}"), &unb64url(s)?)?).map_err(anyhow::Error::from);
            let a = c["about"].as_str().and_then(|s| open(s).ok()).unwrap_or_default();
            let text = |k: &str, or: &str| crate::session::shown(a[k].as_str().unwrap_or(or), 40);
            let mut name = text("name", "Computer");
            let n = names.entry(name.clone()).and_modify(|n| *n += 1).or_insert(1);
            if *n > 1 {
                name = format!("{name} {n}");
            }
            json!({"id": id, "name": name, "system": text("system", ""), "version": text("version", ""), "made": c["made"].as_u64(), "seen": c["seen"].as_u64(), "gone": c["gone"].as_u64(), "chats": way_to(&a["chats"])})
        }).collect();
        // numbers that were deleted there are deleted here
        others.records.retain(|_, r| all.iter().any(|c| c["id"] == r.0.as_str()));
    }
}

/// How another computer's phone host is reached, as that one says it: its key, and an address of the kind a host has.
fn way_to(v: &Value) -> Value {
    let (key, at) = (v["key"].as_str().unwrap_or_default(), v["at"].as_str().unwrap_or_default());
    if unb64url(key).map_or(0, |k| k.len()) != 65 {
        return Value::Null;
    }
    let fits = (at.starts_with("wss://") || at.starts_with("ws://127.0.0.1:")) && at.len() < 300 && at.bytes().all(|b| b.is_ascii_graphic());
    json!({"key": key, "at": if fits { at } else { "" }})
}

/// Everything of the account goes off this computer.
fn forget(base: &Path, why: &str) -> Result<()> {
    for f in [KEPT, OTHERS] {
        match std::fs::remove_file(dir(base).join(f)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    std::fs::write(dir(base).join(ENDED), why)?;
    tell_host(base);
    Ok(())
}

/// This computer sends no more. What it sent stays until it is deleted in the web app.
pub fn unlink(base: &Path) -> Result<()> {
    let _one = only_one(base)?;
    let Some(mut kept) = load(base) else { return Ok(()) };
    match post(&mut kept, &json!({"leave": true})) {
        Ok(_) | Err(No::Gone) => {}
        Err(No::Why(e)) => return Err(e.context("It is still linked")),
    }
    forget(base, "")
}

// ---- when it is sent

/// This process will send in a while.
static WAITS: AtomicBool = AtomicBool::new(false);

/// A run ended, or tazuna started: what is new goes out in a while, together. One look at a file where nothing is linked.
pub fn ran(base: &Path) {
    if !linked(base) || WAITS.swap(true, Ordering::SeqCst) {
        return;
    }
    let base = base.to_path_buf();
    std::thread::spawn(move || {
        let since = || (now_ms() as u64 / 1000).saturating_sub(load(&base).map_or(0, |k| k.at));
        std::thread::sleep(Duration::from_secs(SETTLES.max(EVERY.saturating_sub(since()))));
        // (another process may have sent meanwhile, but not this run)
        WAITS.store(false, Ordering::SeqCst);
        let _ = send(&base);
    });
}

/// tazuna ends: what waits is sent by a process of its own, which nobody waits for.
pub fn leave() {
    if !WAITS.load(Ordering::SeqCst) {
        return;
    }
    let Ok(me) = std::env::current_exe() else { return };
    let mut cmd = std::process::Command::new(me);
    cmd.args(["sync", "send"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    let _ = platform::detach(&mut cmd).spawn();
}

/// `tazuna sync`.
pub fn main(args: &[String]) -> Result<()> {
    let base = crate::labels::dir()?;
    match args.first().map(String::as_str) {
        Some("send") => send(&base),
        _ => bail!("Your usage on all your computers together: open tazuna and send /sync, or Settings > Sync in the desktop app."),
    }
}

// ---- what is shown

/// The other computers' rows, for the usage page: [{id, name, gone, rows}], and this one's name. Null where nothing is linked.
pub fn others(base: &Path) -> Value {
    let (Some(kept), Some(o)) = (load(base), read::<Others>(base, OTHERS)) else { return Value::Null };
    let name = |id: &str| o.computers.iter().find(|c| c["id"] == id).cloned().unwrap_or_default();
    let list: Vec<Value> = o.computers.iter().filter(|c| c["id"] != kept.computer.as_str()).map(|c| {
        let rows: Vec<&Value> = o.records.values().filter(|r| c["id"] == r.0.as_str()).filter_map(|r| r.1.as_array()).flatten().collect();
        json!({"id": c["id"], "name": c["name"], "gone": !c["gone"].is_null(), "seen": c["seen"], "rows": rows})
    }).collect();
    json!({"here": name(&kept.computer)["name"], "others": list})
}

/// Whether what is kept of the others is a while old.
pub fn stale(base: &Path) -> bool {
    load(base).is_some_and(|k| k.at + FRESH < now_ms() as u64 / 1000)
}

/// Where "the last 30 days" begin: at a midnight here, today and the 29 days before it, as on the usage pages.
fn thirty_days() -> i64 {
    let (now, off) = (now_ms() / 1000, platform::utc_offset);
    let day = ((now + off(now)).div_euclid(86_400) - 29) * 86_400;
    day - off(day - off(now))
}

/// How it stands, for Settings and `/sync`, with what each computer used in the last 30 days.
pub fn state(base: &Path) -> Value {
    let Some(kept) = load(base) else {
        let ended = std::fs::read_to_string(dir(base).join(ENDED)).unwrap_or_default();
        return json!({"type": "sync", "on": false, "site": named(&site()), "ended": ended});
    };
    let (o, from) = (read::<Others>(base, OTHERS).unwrap_or_default(), thirty_days());
    let mut sums: BTreeMap<&str, [f64; 3]> = BTreeMap::new();
    let mut add = |id, hour: i64, plan: bool, cost: f64, runs: u64| if hour >= from {
        let s = sums.entry(id).or_default();
        s[if plan { 0 } else { 1 }] += cost;
        s[2] += runs as f64;
    };
    for (id, rows) in o.records.values() {
        for r in rows.as_array().into_iter().flatten() {
            add(id, r[0].as_i64().unwrap_or(0), r[3] == true, r[4].as_f64().unwrap_or(0.0), r[9].as_u64().unwrap_or(0));
        }
    }
    let machine = std::fs::read_to_string(base.join("machine")).ok().map(|m| m.trim().to_string());
    for r in sums::days(&std::fs::read_to_string(base.join("runs.jsonl")).unwrap_or_default(), machine.as_deref(), platform::utc_offset).into_values().flatten() {
        add(&kept.computer, r.0, r.3, r.4, r.9);
    }
    let computers: Vec<Value> = o.computers.iter().map(|c| {
        let (mut c, s) = (c.clone(), c["id"].as_str().and_then(|id| sums.get(id)).copied().unwrap_or_default());
        (c["plan"], c["paid"], c["runs"]) = (json!(s[0]), json!(s[1]), json!(s[2] as u64));
        c["here"] = json!(c["id"] == kept.computer.as_str());
        c
    }).collect();
    json!({"type": "sync", "on": true, "site": named(&kept.server), "page": format!("{}/", kept.server), "computers": computers, "sent": kept.at, "trouble": kept.trouble})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tazuna-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn runs(base: &Path, days: &[(u64, f64)]) {
        let line = |(day, usd): &(u64, f64)| json!({"ts": day * 86_400 + 40_000, "prompt": "secret", "cost_usd": usd, "meta": {"model": "m", "mode": "live", "plan": true, "cwd": "/secret"},
            "tokens": {"input": 1, "cache_write": 0, "cache_read": 0, "output": 1}}).to_string();
        std::fs::write(base.join("runs.jsonl"), days.iter().map(line).collect::<Vec<_>>().join("\n") + "\n").unwrap();
    }

    type Said = Arc<Mutex<Vec<(String, Value)>>>;
    /// A server that answers from a list, and keeps what it was asked: (the proof, the body).
    fn server(answers: Vec<(u16, Value)>) -> (String, Said) {
        let (l, said) = (std::net::TcpListener::bind("127.0.0.1:0").unwrap(), Said::default());
        let (at, keeps) = (format!("http://{}", l.local_addr().unwrap()), said.clone());
        std::thread::spawn(move || {
            for (status, v) in answers {
                let (mut s, _) = l.accept().unwrap();
                let (_, h) = crate::phone::ws::head(&mut s).unwrap();
                let mut body = vec![0; crate::phone::ws::header(&h, "content-length").unwrap().parse().unwrap()];
                s.read_exact(&mut body).unwrap();
                keeps.lock().unwrap().push((crate::phone::ws::header(&h, "x-tazuna").unwrap().into(), serde_json::from_slice(&body).unwrap()));
                let v = v.to_string();
                write!(s, "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{v}", v.len()).unwrap();
            }
        });
        (at, said)
    }

    fn link(base: &Path, server: &str) -> Kept {
        let k = Kept { server: server.into(), account: b64url(&[1; 16]), computer: b64url(&[2; 16]), key: b64url(&seal::Key::make().unwrap()), k: b64url(&[7; 32]), ..Kept::default() };
        write(base, KEPT, &k).unwrap();
        k
    }

    #[test]
    fn it_sends_each_day_once_and_again_when_it_changed() {
        let base = folder("days");
        let fine = |n: u64| (200, json!({"n": n, "got": [], "computers": [{"id": b64url(&[2; 16]), "made": 1, "seen": 1, "gone": null}]}));
        let (at, said) = server(vec![fine(0), fine(0), fine(0)]);
        let kept = link(&base, &at);
        runs(&base, &[(20_000, 1.0), (20_001, 2.0)]);
        send(&base).unwrap();
        runs(&base, &[(20_000, 1.0), (20_001, 2.0), (20_001, 0.5), (20_002, 3.0)]);
        send(&base).unwrap();
        send(&base).unwrap();
        let said = said.lock().unwrap();
        let count = |i: usize| said[i].1["put"].as_array().unwrap().len();
        assert_eq!([count(0), count(1), count(2)], [2, 2, 0]);
        assert!(said[0].1["about"].is_string() && said[1].1["about"].is_null(), "who it is, once");
        // what went out says nothing to who has no key, and opens with it
        assert!(!said[0].1.to_string().contains("secret") && !said[0].1.to_string().contains("20001"));
        let (keys, day) = (Keys::of(&kept.k).unwrap(), &said[1].1["put"][0]);
        assert_eq!(day[0], said[0].1["put"][1][0], "the same day has the same name");
        let rows = keys.unlock(&kept.computer, day[0].as_str().unwrap(), day[1].as_str().unwrap()).unwrap();
        assert_eq!((&rows[0][4], &rows[0][9]), (&json!(2.5), &json!(2)));
        // for another computer, or in another day's place, it does not
        assert!(keys.unlock("other", day[0].as_str().unwrap(), day[1].as_str().unwrap()).is_err());
        assert!(keys.unlock(&kept.computer, said[0].1["put"][0][0].as_str().unwrap(), day[1].as_str().unwrap()).is_err());
        // each request has a time of its own
        let times: Vec<&str> = said.iter().map(|s| s.0.split('.').nth(2).unwrap()).collect();
        assert!(times[0] < times[1] && times[1] < times[2], "{times:?}");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn who_linked_at_the_first_address_goes_on_at_the_new_one() {
        let base = folder("moved");
        link(&base, WAS);
        assert_eq!((load(&base).unwrap().server, state(&base)["page"].as_str()), (SITE.into(), Some("https://app.tazuna.fyi/")));
        link(&base, "https://my.own");
        assert_eq!(load(&base).unwrap().server, "https://my.own");
    }

    /// A server that turned bad: its clock, its words and its numbers are taken for what they can be.
    #[test]
    fn a_server_that_lies_does_no_lasting_harm() {
        let base = folder("lies");
        let far = json!({"why": "\u{1b}[2Jcome ".to_string() + &"x".repeat(9000), "now": 9_223_372_036_854_775_000i64});
        let endless = json!({"n": 7, "more": true, "got": [], "computers": []});
        let (at, said) = server(vec![(401, far), (200, endless.clone()), (200, endless)]);
        link(&base, &at);
        runs(&base, &[(20_000, 1.0)]);
        let why = send(&base).unwrap_err().to_string();
        assert!(why.len() < 400 && !why.contains('\u{1b}'), "{why}");
        send(&base).unwrap();
        let said = said.lock().unwrap();
        assert_eq!(said.len(), 3, "more of nothing is not asked for again and again");
        let at: i64 = said[2].0.split('.').nth(2).unwrap().parse().unwrap();
        assert!((at - now_ms()).abs() < 60_000, "its clock was not taken");
        drop(said);
        let one = |i: usize| json!({"id": b64url(&[i as u8; 16]), "made": "x", "seen": [1], "gone": {}});
        let bad = [json!({"computers": vec![one(1); PARTS / 4]}), json!({"got": vec![[""; 3]; PARTS]}), json!([1]), json!("x")];
        let (at, _) = server(bad.iter().map(|v| (200, v.clone())).chain([(200, json!({"n": -1, "got": [[[[]]], 5], "computers": std::iter::once(json!({"id": "x"})).chain((0..90).map(one)).collect::<Vec<_>>()}))]).collect());
        let mut kept: Kept = read(&base, KEPT).unwrap();
        kept.server = at;
        write(&base, KEPT, &kept).unwrap();
        for v in bad {
            assert!(send(&base).unwrap_err().to_string().contains("cannot be read"), "{}", v.to_string().chars().take(80).collect::<String>());
        }
        send(&base).unwrap();
        let o: Others = read(&base, OTHERS).unwrap();
        assert_eq!((o.since, o.computers.len(), &o.computers[0]["name"], &o.computers[0]["made"]), (7, COMPUTERS, &json!("Computer"), &Value::Null));
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_day_too_large_to_be_taken_gives_up_its_hours_and_not_its_sums() {
        let keys = Keys::of(&b64url(&[7; 32])).unwrap();
        let day = |models: usize| -> Vec<sums::Row> { (0..24).flat_map(|h| (0..models).map(move |m| {
            let odd = seal::mac(b"x", &[&[h as u8], &m.to_le_bytes()]);
            sums::Row(20_000 * 86_400 + h * 3600, format!("model-{m}"), Some("somebody".into()), m % 2 == 0, f64::from(odd[0]) / 7.0, odd[1].into(), odd[2].into(), u64::from(odd[3]) << 9, odd[4].into(), 1)
        })).collect() };
        for (models, rows) in [(6, 144), (400, 400)] {
            let all = day(models);
            let (id, sealed) = keys.fits("pc", 20_000, &all);
            assert!(sealed.len() <= BOX, "{models} models: {}", sealed.len());
            let got: Vec<sums::Row> = serde_json::from_value(keys.unlock("pc", &id, &sealed).unwrap()).unwrap();
            let sum = |r: &[sums::Row]| (r.iter().map(|r| r.4).sum::<f64>(), r.iter().map(|r| r.5 + r.6 + r.7 + r.8).sum::<u64>(), r.iter().map(|r| r.9).sum::<u64>());
            let (a, b) = (sum(&all), sum(&got));
            assert!((a.0 - b.0).abs() < 1e-6 && (a.1, a.2) == (b.1, b.2), "{a:?} {b:?}");
            assert_eq!(got.len(), rows);
        }
    }

    #[test]
    fn it_takes_what_the_others_sent_and_drops_what_was_deleted() {
        let (base, pc) = (folder("others"), b64url(&[3; 16]));
        let keys = Keys::of(&b64url(&[7; 32])).unwrap();
        let (id, sealed) = keys.lock(&pc, 20_000, &[sums::Row(20_000 * 86_400, "m".into(), None, true, 4.0, 1, 2, 3, 4, 5)]);
        let about = b64url(&seal::lock(&keys.records, &format!("about\n{pc}"), br#"{"name":"Workshop\u001b[2J PC","system":"Windows 11","version":"0.17.0"}"#));
        let all = json!([{"id": b64url(&[2; 16]), "made": 1, "seen": 1, "gone": null}, {"id": pc, "about": about, "made": 1, "seen": 5, "gone": null}]);
        let (at, _) = server(vec![
            (200, json!({"n": 4, "got": [[id, pc, sealed], ["AAAAAAAAAAAAAAAAAAAAAA", pc, sealed], [id, "somebody", sealed]], "computers": all})),
            (200, json!({"n": 4, "got": [], "computers": [all[0]]}))]);
        link(&base, &at);
        send(&base).unwrap();
        let o = others(&base);
        assert_eq!((o["others"].as_array().unwrap().len(), &o["others"][0]["rows"]), (1, &json!([[20_000 * 86_400, "m", null, true, 4.0, 1, 2, 3, 4, 5]])));
        assert!(o["others"][0]["name"].as_str().is_some_and(|n| n.starts_with("Workshop") && !n.contains('\u{1b}')));
        assert_eq!(read::<Others>(&base, OTHERS).unwrap().since, 4);
        send(&base).unwrap();
        assert_eq!(others(&base)["others"], json!([]));
        assert!(read::<Others>(&base, OTHERS).unwrap().records.is_empty());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_wrong_clock_is_set_right_and_a_server_that_fails_is_tried_again() {
        let base = folder("clock");
        let there = now_ms() + 3_600_000;
        let (at, said) = server(vec![(401, json!({"why": "The clock is wrong.", "now": there})), (200, json!({"n": 0, "got": [], "computers": []})), (500, json!({"why": "no"})), (200, json!({"n": 0, "got": [], "computers": []}))]);
        link(&base, &at);
        runs(&base, &[(20_000, 1.0)]);
        send(&base).unwrap();
        let second: i64 = said.lock().unwrap()[1].0.split('.').nth(2).unwrap().parse().unwrap();
        assert!((second - there).abs() < 5000);
        runs(&base, &[(20_000, 1.5)]);
        assert!(send(&base).is_err());
        assert!(state(&base)["trouble"].as_str().is_some_and(|t| t.contains("no")));
        send(&base).unwrap();
        assert_eq!(said.lock().unwrap()[3].1["put"].as_array().unwrap().len(), 1, "what did not get through goes again");
        assert!(state(&base)["trouble"].is_null());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn unlinked_it_keeps_no_key_and_no_number_of_the_others() {
        for by_the_web_app in [true, false] {
            let base = folder(if by_the_web_app { "gone" } else { "leave" });
            let (at, said) = server(vec![if by_the_web_app { (410, json!({"why": "gone"})) } else { (200, json!({})) }]);
            link(&base, &at);
            write(&base, OTHERS, &Others::default()).unwrap();
            if by_the_web_app { send(&base).unwrap() } else { unlink(&base).unwrap() }
            assert_eq!(said.lock().unwrap()[0].1["leave"] == true, !by_the_web_app);
            assert!(!linked(&base) && !dir(&base).join(OTHERS).exists() && !dir(&base).join(KEPT).exists());
            assert_eq!(state(&base)["ended"].as_str().unwrap().contains("unlinked at 127.0.0.1"), by_the_web_app);
            std::fs::remove_dir_all(&base).unwrap();
        }
        // one that cannot be reached: still linked, and it says so
        let base = folder("away");
        link(&base, "http://127.0.0.1:1");
        assert!(unlink(&base).unwrap_err().to_string().contains("still linked") && linked(&base));
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn nothing_runs_where_nothing_is_linked() {
        let base = folder("off");
        ran(&base);
        assert!(!WAITS.load(Ordering::SeqCst) && !dir(&base).exists() && send(&base).is_ok() && others(&base).is_null());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
