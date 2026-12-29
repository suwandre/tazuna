//! Terminals on this computer for another of the user's, and the way of one here to its shell there. Each is a shell of the
//! host's own (pty.rs), so what runs in it goes on while the line is broken: the other computer comes back to it with how
//! much it has seen, and hears the rest. What it was let in for is asked in pcs.rs, before anything here.
//!
//! Between them go frames (pty.rs `put`), over a stream of the line (tunnel.rs), and on the other computer from its host to
//! `tazuna shell` (shell.rs) or the window as they are.

use super::{near::Ways, tunnel::Stream};
use crate::pty::{self, News, Ptys, put, take};
use anyhow::{Context, Result, ensure};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

/// Of each shell so much of what it wrote is kept, for one that comes back.
const KEPT: usize = 1536 << 10;
/// A computer has so many at once, and one it does not come back to is over after so long.
const MOST: usize = 12;
const LEFT: Duration = Duration::from_secs(24 * 3600);
const PIECE: usize = 32 << 10;

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

// There

/// The shells other computers have here, each begun `with` the user's own.
pub struct Shells {
    ptys: Arc<Ptys>,
    all: Mutex<Vec<Arc<Shell>>>,
    /// how often each computer's were taken from it (`leave`)
    taken: Mutex<HashMap<String, u64>>,
    with: fn(&Path) -> CommandBuilder,
}

impl Default for Shells {
    fn default() -> Self {
        Self::with(pty::shell)
    }
}

struct Shell {
    id: String,
    pc: String,
    log: Mutex<Log>,
    cv: Condvar,
}

#[derive(Default)]
struct Log {
    /// the session (0: it has just begun)
    pty: u64,
    /// the last of what it wrote, and how much that is by now
    kept: VecDeque<u8>,
    end: u64,
    /// written, and the session was not told that it may go on
    owed: usize,
    busy: String,
    dropped: bool,
    over: Option<Value>,
    /// who has it now (a number that grows; 0: nobody), and since when nobody does
    who: u64,
    turns: u64,
    left: Option<Instant>,
}

impl Shells {
    pub fn with(with: fn(&Path) -> CommandBuilder) -> Self {
        Self { ptys: Arc::default(), all: Mutex::default(), taken: Mutex::default(), with }
    }

    /// That `pc` may have one, as it is now: good until `end_of`. (Asked where that is known, and one begins on a thread of its
    /// own, maybe after it was taken back.)
    pub fn leave(&self, pc: &str) -> u64 {
        held(&self.taken).get(pc).copied().unwrap_or(0)
    }

    /// One stream of computer `pc`'s: `what` is {shell, dir, cols, rows, at, new}. Until it ends, or that computer lets go.
    pub fn serve(self: &Arc<Self>, pc: &str, leave: u64, what: &Value, s: Stream) {
        if let Err(e) = self.one(pc, leave, what, &s) {
            let _ = put(&mut &s, pty::NONE, format!("{e:#}").as_bytes());
        }
        s.done();
    }

    fn one(self: &Arc<Self>, pc: &str, leave: u64, what: &Value, s: &Stream) -> Result<()> {
        let id = what["shell"].as_str().filter(|i| (8..=60).contains(&i.len())).context("no name")?;
        let size = |k: &str, or: u16| what[k].as_u64().and_then(|n| u16::try_from(n).ok()).unwrap_or(or);
        let (cols, rows, at) = (size("cols", 80), size("rows", 24), what["at"].as_u64().unwrap_or(0));
        let there = held(&self.all).iter().find(|s| s.id == id && s.pc == pc).cloned();
        let shell = match there {
            Some(s) => s,
            None if what["new"] == true => self.start(pc, leave, id, what["dir"].as_str().unwrap_or("~"), cols, rows)?,
            None => anyhow::bail!("This terminal has ended there."),
        };
        let (who, n, missed) = {
            let mut l = held(&shell.log);
            l.turns += 1;
            (l.who, l.left) = (l.turns, None);
            (l.who, l.pty, at > 0 && at < l.end - l.kept.len() as u64)
        };
        shell.cv.notify_all();
        // (a program that fills the screen draws it anew for another size)
        if missed {
            let _ = self.ptys.resize(n, cols, rows.saturating_sub(1));
        }
        let _ = self.ptys.resize(n, cols, rows);
        let (mut closed, mut told) = (false, false);
        std::thread::scope(|scope| {
            let hears = scope.spawn(|| {
                let mut r = s;
                let mut closed = false;
                while let Ok((kind, b)) = take(&mut r) {
                    match (kind, &b[..]) {
                        (pty::INPUT, _) => if self.ptys.write(n, b).is_err() {
                            held(&shell.log).dropped = true;
                            shell.cv.notify_all();
                        },
                        (pty::RESIZE, [a, b, c, d]) => drop(self.ptys.resize(n, u16::from_be_bytes([*a, *b]), u16::from_be_bytes([*c, *d]))),
                        (pty::STOP, how) => drop(self.ptys.interrupt(n, how == [1])),
                        (pty::CLOSE, _) => {
                            closed = true;
                            break;
                        }
                        _ => {}
                    }
                }
                self.lets_go(&shell, who);
                closed
            });
            told = self.says(&shell, who, at, s).is_ok();
            s.quiet();
            closed = hears.join().unwrap_or(false);
        });
        if closed || told && held(&shell.log).over.is_some() {
            self.end(|s| Arc::ptr_eq(s, &shell));
        }
        Ok(())
    }

    fn start(self: &Arc<Self>, pc: &str, leave: u64, id: &str, dir: &str, cols: u16, rows: u16) -> Result<Arc<Shell>> {
        let full = |n: usize| held(&self.all).iter().filter(|s| s.pc == pc).count() >= n;
        if full(MOST) {
            // (one nobody came back to makes room)
            let old = held(&self.all).iter().filter(|s| s.pc == pc).filter_map(|s| Some((held(&s.log).left?, s.id.clone()))).min();
            old.inspect(|(_, id)| self.close(pc, id));
        }
        ensure!(!full(MOST), "{MOST} terminals are open there already. Close one first.");
        let dir = pty::start_dir(Some(dir).filter(|d| *d != "~").map(String::from)).map_err(anyhow::Error::msg)?;
        let shell = Arc::new(Shell { id: id.into(), pc: pc.into(), log: Mutex::default(), cv: Condvar::new() });
        let mut cmd = (self.with)(&dir);
        // (what this host was started with is not the user's own)
        std::env::vars_os().filter(|(k, _)| k.to_string_lossy().starts_with("TAZUNA_")).for_each(|(k, _)| cmd.env_remove(k));
        let (wrote, told, ptys) = (shell.clone(), shell.clone(), self.ptys.clone());
        let n = self.ptys.spawn(cmd, cols, rows, move |b| {
            let mut l = held(&wrote.log);
            (l.end, l.owed) = (l.end + b.len() as u64, l.owed + b.len());
            l.kept.extend(b);
            let over = l.kept.len().saturating_sub(KEPT);
            l.kept.drain(..over);
            // (nobody looks: it goes on all the same)
            if l.who == 0 && l.pty != 0 {
                let (pty, n) = (l.pty, std::mem::take(&mut l.owed));
                drop(l);
                let _ = ptys.ack(pty, n);
            }
            wrote.cv.notify_all();
            true
        }, move |_, news| {
            let mut l = held(&told.log);
            match news {
                News::Busy(name) => l.busy = name,
                News::Exit { code, signal } => l.over = Some(json!({"code": code, "signal": signal})),
            }
            drop(l);
            told.cv.notify_all();
        }).map_err(anyhow::Error::msg)?;
        held(&shell.log).pty = n;
        let mut all = held(&self.all);
        // (several begin at once, and meanwhile it may have been taken back: `end_of` finds it from here on)
        let why = if self.leave(pc) != leave { "It may have no terminal there any more." } else if all.iter().filter(|s| s.pc == pc).count() >= MOST || all.iter().any(|s| s.pc == pc && s.id == id) { "Too many at once." } else { "" };
        if !why.is_empty() {
            drop(all);
            let _ = self.ptys.kill(n, Duration::from_secs(2));
            anyhow::bail!(why);
        }
        all.push(shell.clone());
        Ok(shell)
    }

    /// What it writes, from byte `at` on, to who has it now; until it is over or somebody else has it.
    fn says(&self, shell: &Shell, who: u64, mut at: u64, s: &Stream) -> Result<()> {
        let mut w = s;
        let (mut first, mut busy) = (true, String::new());
        loop {
            let mut l = held(&shell.log);
            while l.who == who && l.end <= at && l.busy == busy && !l.dropped && l.over.is_none() && !first {
                l = shell.cv.wait(l).unwrap_or_else(PoisonError::into_inner);
            }
            if l.who != who {
                return Ok(());
            }
            let from = l.end - l.kept.len() as u64;
            if std::mem::take(&mut first) || at < from {
                at = at.clamp(from, l.end);
                drop(l);
                put(&mut w, pty::FROM, &at.to_be_bytes())?;
                continue;
            }
            if std::mem::take(&mut l.dropped) {
                drop(l);
                put(&mut w, pty::DROPPED, b"")?;
                continue;
            }
            if l.busy != busy {
                busy = l.busy.clone();
                drop(l);
                put(&mut w, pty::BUSY, busy.as_bytes())?;
                continue;
            }
            if l.end > at {
                let skip = (at - from) as usize;
                let part: Vec<u8> = l.kept.range(skip..).take(PIECE).copied().collect();
                drop(l);
                // (waits where the other side does not keep up, and so does the program then)
                put(&mut w, pty::OUTPUT, &part)?;
                at += part.len() as u64;
                let mut l = held(&shell.log);
                let (n, pty) = (l.owed.min(part.len()), l.pty);
                l.owed -= n;
                drop(l);
                let _ = self.ptys.ack(pty, n);
                continue;
            }
            if let Some(v) = &l.over {
                let v = v.to_string();
                drop(l);
                put(&mut w, pty::ENDED, v.as_bytes())?;
                return Ok(());
            }
        }
    }

    fn lets_go(&self, shell: &Shell, who: u64) {
        let mut l = held(&shell.log);
        if l.who == who {
            (l.who, l.left) = (0, Some(Instant::now()));
            let (pty, n) = (l.pty, std::mem::take(&mut l.owed));
            drop(l);
            let _ = self.ptys.ack(pty, n);
        }
        shell.cv.notify_all();
    }

    fn end(&self, which: impl Fn(&Arc<Shell>) -> bool) {
        let gone: Vec<Arc<Shell>> = held(&self.all).extract_if(.., |s| which(s)).collect();
        for s in gone {
            let mut l = held(&s.log);
            (l.who, l.over) = (0, l.over.take().or_else(|| Some(json!({"code": 0, "signal": null}))));
            let pty = l.pty;
            drop(l);
            s.cv.notify_all();
            let _ = self.ptys.kill(pty, Duration::from_secs(2));
        }
    }

    /// The other computer closed it while it could not say so.
    pub fn close(&self, pc: &str, id: &str) {
        self.end(|s| s.pc == pc && s.id == id);
    }

    /// `pc` has no terminal here any more.
    pub fn end_of(&self, pc: &str) {
        *held(&self.taken).entry(pc.into()).or_default() += 1;
        self.end(|s| s.pc == pc);
    }

    /// The ones nobody came back to go.
    pub fn tidy(&self) {
        self.end(|s| held(&s.log).left.is_some_and(|t| t.elapsed() > LEFT));
    }

    /// Whether something runs in one of them: the host stays for it.
    pub fn any(&self) -> bool {
        held(&self.all).iter().any(|s| held(&s.log).over.is_none())
    }
}

impl Drop for Shells {
    fn drop(&mut self) {
        self.ptys.kill_all();
    }
}

// Here

/// The shells of other computers that were closed here while theirs could not be reached.
pub type Closed = Arc<Mutex<Vec<(String, String)>>>;

/// A terminal here (`m`: {pc, dir, cols, rows}), which says and hears frames on `r` and `w`: its shell on computer `pc`, again
/// after every break of the line. Until one of them ends.
pub fn carry(ways: &Ways, closed: &Closed, m: &Value, mut r: impl Read + Send, mut w: impl Write) {
    let (pc, id) = (m["pc"].as_str().unwrap_or_default(), crate::mcpc::b64url(&super::seal::random::<12>()));
    let now: Mutex<Option<Arc<Stream>>> = Mutex::new(None);
    // typed before its shell was there, or while the line is broken and nobody was told so yet: that waits for it
    let early: Mutex<Option<Vec<u8>>> = Mutex::new(Some(vec![]));
    let size = Mutex::new((m["cols"].clone(), m["rows"].clone()));
    // it was closed here; the shell is over, or there never was one
    let (gone, over) = (AtomicBool::new(false), AtomicBool::new(false));
    let (mut at, mut begun, mut tries) = (0, false, 0);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            loop {
                let (kind, b) = take(&mut r).unwrap_or((pty::CLOSE, vec![]));
                if let (pty::RESIZE, [a, b, c, d]) = (kind, &b[..]) {
                    *held(&size) = (json!(u16::from_be_bytes([*a, *b])), json!(u16::from_be_bytes([*c, *d])));
                }
                // (what is typed once it is said to be out of reach is not done later)
                let to = held(&now);
                if to.is_none() && kind == pty::INPUT && let Some(e) = held(&early).as_mut().filter(|e| e.len() < PIECE) {
                    e.extend(&b);
                    continue;
                }
                let to = to.clone();
                let told = to.as_ref().is_some_and(|s| put(&mut &**s, kind, &b).is_ok());
                if kind == pty::CLOSE {
                    gone.store(true, Ordering::Relaxed);
                    match to {
                        Some(s) if told => {
                            s.done();
                            // (its last words are for nobody)
                            s.quiet();
                        }
                        _ if !over.load(Ordering::Relaxed) => held(closed).push((pc.into(), id.clone())),
                        _ => {}
                    }
                    return;
                }
            }
        });
        let mut on = true;
        while !gone.load(Ordering::Relaxed) {
            let waits = Duration::from_secs(if on { 6 } else { 3600 });
            let Some(mux) = ways.to(pc, waits, || !gone.load(Ordering::Relaxed)) else {
                if std::mem::take(&mut on) {
                    if begun {
                        *held(&early) = None;
                    }
                    if put(&mut w, pty::LINE, &[0]).is_err() {
                        break;
                    }
                }
                continue;
            };
            let (cols, rows) = held(&size).clone();
            let what = json!({"shell": id, "dir": m["dir"], "cols": cols, "rows": rows, "at": at, "new": !begun});
            let Ok(s) = mux.open(what.to_string()).map(Arc::new) else {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            };
            {
                let mut now = held(&now);
                if let Some(e) = held(&early).take().filter(|e| !e.is_empty()) {
                    let _ = put(&mut &*s, pty::INPUT, &e);
                }
                *now = Some(s.clone());
            }
            if !std::mem::replace(&mut on, true) && put(&mut w, pty::LINE, &[1]).is_err() {
                break;
            }
            let mut heard = &*s;
            while let Ok((kind, b)) = take(&mut heard) {
                match kind {
                    pty::FROM => {
                        let from = b.first_chunk().map_or(at, |b| u64::from_be_bytes(*b));
                        // (something was missed: colours and the like start from nothing)
                        if begun && from > at {
                            let _ = put(&mut w, pty::OUTPUT, b"\x1b[0m\r\n");
                        }
                        // (said on, too: it is there now)
                        (at, begun) = (from, true);
                    }
                    pty::OUTPUT => at += b.len() as u64,
                    pty::ENDED | pty::NONE => over.store(true, Ordering::Relaxed),
                    _ => {}
                }
                if put(&mut w, kind, &b).is_err() {
                    break;
                }
                if over.load(Ordering::Relaxed) {
                    return;
                }
            }
            *held(&early) = Some(vec![]);
            *held(&now) = None;
            // (an end without a word: the line broke)
            tries = if begun { 0 } else { tries + 1 };
            if tries > 20 {
                let _ = put(&mut w, pty::NONE, b"That computer gives no terminal.");
                return;
            }
            if !gone.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    });
}

#[cfg(test)]
#[path = "shells_tests.rs"]
pub mod tests;
