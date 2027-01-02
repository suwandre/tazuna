//! Many streams of bytes over the one sealed line between two computers: a page's requests, a server's connections, a
//! terminal (pages.rs, shells.rs). The computer that shows the other one opens them, the other one takes them.
//!
//! The line is the one the conversations come over, and they go first: only so much of all this is on the way at once that
//! what is sent next waits a moment at most, however slow the network is (`Pace`). Every stream has its turn in each packet,
//! so a key typed in a terminal does not wait for a film, and one that nobody reads holds up no other.

use super::seal;
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, VecDeque};
use std::io::{Error, ErrorKind, Read, Write};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A stream's turn, and the longest packet.
const TURN: usize = 16 << 10;
const PACKET: usize = 192 << 10;
/// What a stream sent and the other side has not read, and what of it waits here to be sent.
const UNREAD: usize = 1 << 20;
const WAITS: usize = 256 << 10;
const STREAMS: usize = 128;

/// A packet is frames: [stream, u32][kind, u8][length, u32][bytes]. (A kind this side does not know is left out.)
const OPEN: u8 = 0;
const DATA: u8 = 1;
/// No more comes from the side that says it; it neither reads nor sends any more.
const END: u8 = 2;
const GONE: u8 = 3;
/// So many bytes of a stream were read; so many of all of them came in.
const READ: u8 = 4;
const GOT: u8 = 5;

fn frame(b: &mut Vec<u8>, id: u32, kind: u8, data: &[u8]) {
    b.extend(id.to_be_bytes());
    b.push(kind);
    b.extend((data.len() as u32).to_be_bytes());
    b.extend(data);
}

/// How much is on the way at once: more as long as it arrives as fast as it ever did, less as soon as it has to queue
/// somewhere.
struct Pace {
    most: usize,
    flying: usize,
    sent: u64,
    got: u64,
    /// when the bytes up to there went
    marks: VecDeque<(u64, Instant)>,
    best: Duration,
    /// more would have gone
    full: bool,
    less_at: Option<Instant>,
}

const FIRST: usize = 64 << 10;
const LEAST: usize = 16 << 10;
const MOST: usize = 4 << 20;
/// So much longer than the fastest answer: it queues.
const LATE: Duration = Duration::from_millis(150);

impl Pace {
    fn new() -> Self {
        Self { most: FIRST, flying: 0, sent: 0, got: 0, marks: VecDeque::new(), best: Duration::MAX, full: false, less_at: None }
    }

    fn room(&self) -> usize {
        self.most.saturating_sub(self.flying)
    }

    fn went(&mut self, n: usize) {
        (self.flying, self.sent) = (self.flying + n, self.sent + n as u64);
        self.marks.push_back((self.sent, Instant::now()));
    }

    fn came(&mut self, n: usize) {
        (self.flying, self.got) = (self.flying.saturating_sub(n), self.got + n as u64);
        let mut took = None;
        while self.marks.front().is_some_and(|m| m.0 <= self.got) {
            took = self.marks.pop_front().map(|m| m.1.elapsed());
        }
        let Some(took) = took else { return };
        // (a little longer each time: the way may be another one by now)
        self.best = self.best.saturating_add(self.best / 128).min(took);
        if took > self.best + LATE {
            // (once for all that was on the way already)
            if self.less_at.is_none_or(|t| t.elapsed() > took) {
                (self.most, self.less_at) = ((self.most / 4 * 3).max(LEAST), Some(Instant::now()));
            }
        } else if self.full {
            (self.most, self.full) = ((self.most + n).min(MOST), false);
        }
    }
}

/// The relay lets 600 messages of one connection through in ten seconds, whatever they hold, and the conversations need
/// some: 25 packets a second of all lines that go through it, and a few at once after a rest (keys as they are typed).
struct Often(Option<(f64, Instant)>);
static OFTEN: Mutex<Often> = Mutex::new(Often(None));

impl Often {
    /// Takes one, or says how long until there is one.
    fn take(&mut self) -> Option<Duration> {
        let (left, at) = self.0.unwrap_or((40.0, Instant::now()));
        let left = (left + at.elapsed().as_secs_f64() * 25.0).min(40.0);
        self.0 = Some((if left >= 1.0 { left - 1.0 } else { left }, Instant::now()));
        (left < 1.0).then(|| Duration::from_secs_f64((1.0 - left) / 25.0))
    }
}

#[derive(Default)]
struct One {
    /// what came and is not read yet, and what was read since the other side was told
    came: VecDeque<u8>,
    read: usize,
    /// the other side sends no more; it does not read any more either
    ended: bool,
    deaf: bool,
    /// what it is, until that went; what is to be sent, and how much the other side takes
    first: Option<String>,
    out: VecDeque<u8>,
    room: usize,
    /// nothing comes behind that, and the other side knows
    last: bool,
    told: bool,
    /// nobody holds it here any more
    dropped: bool,
}

struct State {
    streams: BTreeMap<u32, One>,
    next: u32,
    turn: u32,
    pace: Pace,
    /// came in, and the other side has not heard so, and since when
    owed: usize,
    since: Option<Instant>,
    refused: Vec<u32>,
    over: bool,
}

struct Shared {
    st: Mutex<State>,
    cv: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, st: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.cv.wait(st).unwrap_or_else(PoisonError::into_inner)
    }

    fn end(&self) {
        self.lock().over = true;
        self.cv.notify_all();
    }
}

impl One {
    /// Whether it has something to say, with `room` for bytes on the way.
    fn says(&self, room: usize) -> bool {
        self.first.is_some() || self.read >= UNREAD / 4 || if self.out.is_empty() { self.dropped || self.last && !self.told } else { room > 0 && self.room > 0 }
    }
}

/// That a little came in is said with what goes next, or by itself after so long: a key's echo is its answer.
const LITTLE: usize = 8 << 10;
const SOON: Duration = Duration::from_millis(40);

impl State {
    /// How long what came in may wait still to be said.
    fn may_wait(&self) -> Option<Duration> {
        (self.owed > 0 && self.owed < LITTLE).then(|| SOON.saturating_sub(self.since.map_or(SOON, |t| t.elapsed())))
    }

    fn says(&self) -> bool {
        self.owed > 0 && self.may_wait().is_none_or(|t| t.is_zero()) || !self.refused.is_empty() || self.streams.values().any(|s| s.says(self.pace.room()))
    }

    /// What goes now: each stream's turn, from the one after the last, as often as there is room.
    fn packet(&mut self) -> Vec<u8> {
        let mut b = vec![];
        if self.owed > 0 {
            frame(&mut b, 0, GOT, &(std::mem::take(&mut self.owed) as u32).to_be_bytes());
            self.since = None;
        }
        self.refused.drain(..).for_each(|id| frame(&mut b, id, GONE, b""));
        let ids: Vec<u32> = self.streams.range(self.turn..).chain(self.streams.range(..self.turn)).map(|(id, _)| *id).collect();
        let mut sent = 0;
        loop {
            let before = b.len();
            for id in &ids {
                let Some(s) = self.streams.get_mut(id) else { continue };
                if s.read >= UNREAD / 4 {
                    frame(&mut b, *id, READ, &(std::mem::take(&mut s.read) as u32).to_be_bytes());
                }
                if let Some(f) = s.first.take() {
                    frame(&mut b, *id, OPEN, f.as_bytes());
                }
                let room = self.pace.room().saturating_sub(sent);
                let n = s.out.len().min(TURN).min(s.room).min(room).min(PACKET.saturating_sub(b.len()));
                if n > 0 {
                    let part: Vec<u8> = s.out.drain(..n).collect();
                    frame(&mut b, *id, DATA, &part);
                    (s.room, sent, self.turn) = (s.room - n, sent + n, id.wrapping_add(1));
                }
                self.pace.full |= n == room && !s.out.is_empty();
                if !s.out.is_empty() {
                    continue;
                }
                if s.dropped {
                    frame(&mut b, *id, GONE, b"");
                    self.streams.remove(id);
                } else if s.last && !std::mem::replace(&mut s.told, true) {
                    frame(&mut b, *id, END, b"");
                }
            }
            if b.len() == before || b.len() >= PACKET {
                break;
            }
        }
        if sent > 0 {
            self.pace.went(sent);
        }
        b
    }
}

/// One side of it, for as long as the connection holds.
pub struct Mux(Arc<Shared>);

impl Mux {
    /// `send` carries a packet to the other side; false: it cannot any more. `relay`: the line goes through that.
    pub fn new(relay: bool, send: impl Fn(Vec<u8>) -> bool + Send + 'static) -> Self {
        // (from anywhere: a packet of the connection before that comes late means none of these)
        let next = u32::from_be_bytes(seal::random()) | 1;
        let all = Arc::new(Shared { st: Mutex::new(State { streams: BTreeMap::new(), next, turn: 0, pace: Pace::new(), owed: 0, since: None, refused: vec![], over: false }), cv: Condvar::new() });
        let me = all.clone();
        std::thread::spawn(move || {
            loop {
                let mut st = me.lock();
                while !st.over && !st.says() {
                    st = match st.may_wait() {
                        Some(t) => me.cv.wait_timeout(st, t).unwrap_or_else(PoisonError::into_inner).0,
                        None => me.wait(st),
                    };
                }
                if st.over {
                    return;
                }
                drop(st);
                // (what comes meanwhile goes with it)
                while relay && let Some(wait) = { OFTEN.lock().unwrap_or_else(PoisonError::into_inner).take() } {
                    std::thread::sleep(wait);
                }
                let b = me.lock().packet();
                me.cv.notify_all();
                if !b.is_empty() && !send(b) {
                    return me.end();
                }
            }
        });
        Self(all)
    }

    /// A new stream; `first` says what it is.
    pub fn open(&self, first: String) -> Result<Stream> {
        let mut st = self.0.lock();
        ensure!(!st.over, "the connection broke off");
        ensure!(st.streams.len() < STREAMS, "too much at once");
        let id = st.next;
        st.next = st.next.wrapping_add(2);
        st.streams.insert(id, One { first: Some(first), room: UNREAD, ..One::default() });
        self.0.cv.notify_all();
        Ok(Stream { id, all: self.0.clone() })
    }

    /// A packet of the other side's: the streams it opened, each with what it is.
    pub fn took(&self, mut b: &[u8]) -> Result<Vec<(String, Stream)>> {
        let mut new = vec![];
        let mut st = self.0.lock();
        while !b.is_empty() {
            let (h, rest) = b.split_first_chunk::<9>().context("a packet that breaks off")?;
            let (id, kind, len) = (u32::from_be_bytes([h[0], h[1], h[2], h[3]]), h[4], u32::from_be_bytes([h[5], h[6], h[7], h[8]]) as usize);
            ensure!(len <= rest.len(), "a packet that breaks off");
            let (data, rest) = rest.split_at(len);
            b = rest;
            let number = || data.first_chunk().map_or(0, |n| u32::from_be_bytes(*n) as usize);
            match kind {
                GOT => st.pace.came(number()),
                OPEN if st.streams.len() >= STREAMS || st.streams.contains_key(&id) => st.refused.push(id),
                OPEN => {
                    st.streams.insert(id, One { room: UNREAD, ..One::default() });
                    new.push((String::from_utf8_lossy(data).into_owned(), Stream { id, all: self.0.clone() }));
                }
                DATA => {
                    st.owed += len;
                    st.since = st.since.or_else(|| Some(Instant::now()));
                    let State { streams, refused, .. } = &mut *st;
                    match streams.get_mut(&id) {
                        Some(s) if s.dropped => {}
                        Some(s) => {
                            ensure!(s.came.len() + len <= UNREAD, "more than was asked for");
                            s.came.extend(data);
                        }
                        // (it does not know that this one is gone)
                        None if !refused.contains(&id) => refused.push(id),
                        None => {}
                    }
                }
                _ => {
                    let Some(s) = st.streams.get_mut(&id) else { continue };
                    match kind {
                        READ => s.room = (s.room + number()).min(UNREAD),
                        END => s.ended = true,
                        GONE => {
                            (s.ended, s.deaf) = (true, true);
                            s.out.clear();
                            if s.dropped {
                                st.streams.remove(&id);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        drop(st);
        self.0.cv.notify_all();
        Ok(new)
    }

    /// Whether something is open.
    pub fn used(&self) -> bool {
        !self.0.lock().streams.is_empty()
    }

    pub fn end(&self) {
        self.0.end();
    }

    /// All of them break off, on both sides; new ones may come.
    pub fn cut(&self) {
        for s in self.0.lock().streams.values_mut() {
            (s.dropped, s.last) = (true, false);
            s.came.clear();
            s.out.clear();
        }
        self.0.cv.notify_all();
    }
}

impl Drop for Mux {
    fn drop(&mut self) {
        self.end();
    }
}

/// One of them. It is read on one thread and written on another; dropped, it breaks off (what was said before `done` still
/// goes).
pub struct Stream {
    id: u32,
    all: Arc<Shared>,
}

impl Stream {
    /// Nothing more comes from this side.
    pub fn done(&self) {
        if let Some(s) = self.all.lock().streams.get_mut(&self.id) {
            s.last = true;
        }
        self.all.cv.notify_all();
    }

    /// Whatever still comes is for nobody: who reads it now stops.
    pub fn quiet(&self) {
        if let Some(s) = self.all.lock().streams.get_mut(&self.id) {
            s.ended = true;
            s.came.clear();
        }
        self.all.cv.notify_all();
    }

    /// Broken off from here, for whoever reads or writes it now too.
    pub fn cut(&self) {
        if let Some(s) = self.all.lock().streams.get_mut(&self.id) {
            (s.dropped, s.last) = (true, false);
            s.came.clear();
            s.out.clear();
        }
        self.all.cv.notify_all();
    }

    /// Whether the other side is gone, or the whole line.
    pub fn broken(&self) -> bool {
        let st = self.all.lock();
        st.over || st.streams.get(&self.id).is_none_or(|s| s.deaf)
    }
}

impl Read for &Stream {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let mut st = self.all.lock();
        loop {
            let over = st.over;
            let Some(s) = st.streams.get_mut(&self.id).filter(|s| !s.dropped) else { return Err(ErrorKind::ConnectionReset.into()) };
            if !s.came.is_empty() {
                let n = s.came.read(b)?;
                s.read += n;
                if s.read >= UNREAD / 4 {
                    self.all.cv.notify_all();
                }
                return Ok(n);
            }
            if s.ended {
                return Ok(0);
            }
            if over {
                return Err(Error::new(ErrorKind::ConnectionReset, "the connection broke off"));
            }
            st = self.all.wait(st);
        }
    }
}

impl Write for &Stream {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let mut st = self.all.lock();
        loop {
            let over = st.over;
            let Some(s) = st.streams.get_mut(&self.id).filter(|s| !over && !s.deaf && !s.last && !s.dropped) else { return Err(ErrorKind::BrokenPipe.into()) };
            let n = b.len().min(WAITS.saturating_sub(s.out.len()));
            if n > 0 || b.is_empty() {
                s.out.extend(&b[..n]);
                self.all.cv.notify_all();
                return Ok(n);
            }
            st = self.all.wait(st);
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Some(s) = self.all.lock().streams.get_mut(&self.id) {
            s.dropped = true;
            s.came.clear();
            if !s.last {
                s.out.clear();
            }
        }
        self.all.cv.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A line that lets `rate` bytes through in a second, each packet `lag` later; what waits in it.
    fn line(to: Arc<Mux>, rate: usize, lag: Duration, new: impl Fn(String, Stream) + Send + 'static) -> (impl Fn(Vec<u8>) -> bool + Send, Arc<AtomicUsize>) {
        let ((tx, rx), queued) = (channel::<Vec<u8>>(), Arc::new(AtomicUsize::new(0)));
        let ((late, arrives), q) = (channel::<(Instant, Vec<u8>)>(), queued.clone());
        std::thread::spawn(move || {
            for b in rx {
                std::thread::sleep(Duration::from_secs_f64(b.len() as f64 / rate as f64));
                q.fetch_sub(b.len(), Ordering::Relaxed);
                let _ = late.send((Instant::now() + lag, b));
            }
        });
        std::thread::spawn(move || {
            for (at, b) in arrives {
                std::thread::sleep(at.saturating_duration_since(Instant::now()));
                to.took(&b).unwrap().into_iter().for_each(|(f, s)| new(f, s));
            }
        });
        let q = queued.clone();
        (move |b: Vec<u8>| {
            q.fetch_add(b.len(), Ordering::Relaxed);
            tx.send(b).is_ok()
        }, queued)
    }

    /// Two sides, and what the second one was asked to open; the bytes that wait on the way back.
    fn two(rate: usize, lag: u64) -> (Arc<Mux>, Arc<Mux>, Receiver<(String, Stream)>, Arc<AtomicUsize>) {
        type Way = Box<dyn Fn(Vec<u8>) -> bool + Send>;
        let ways: [Arc<Mutex<Option<Way>>>; 2] = Default::default();
        let side = |w: &Arc<Mutex<Option<Way>>>| {
            let w = w.clone();
            Arc::new(Mux::new(false, move |b| w.lock().unwrap().as_ref().is_some_and(|f| f(b))))
        };
        let (a, b, (tx, rx)) = (side(&ways[0]), side(&ways[1]), channel());
        let lag = Duration::from_millis(lag);
        let (there, _) = line(b.clone(), rate, lag, move |f, s| drop(tx.send((f, s))));
        let (back, queued) = line(a.clone(), rate, lag, |_, _| ());
        *ways[0].lock().unwrap() = Some(Box::new(there));
        *ways[1].lock().unwrap() = Some(Box::new(back));
        (a, b, rx, queued)
    }

    fn all(s: &Stream) -> Vec<u8> {
        let (mut r, mut b) = (s, vec![]);
        r.read_to_end(&mut b).unwrap();
        b
    }

    #[test]
    fn streams_carry_both_ways_and_end_each_for_itself() {
        let (a, b, new, _) = two(50 << 20, 1);
        let much: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let s = a.open("films".into()).unwrap();
        let t = a.open("shell".into()).unwrap();
        (&t).write_all(b"ls\n").unwrap();
        let (f, there) = new.recv().unwrap();
        let (g, shell) = new.recv().unwrap();
        assert_eq!((f.as_str(), g.as_str()), ("films", "shell"));
        // nobody reads the first one: the second goes on
        let sent = much.clone();
        let up = std::thread::spawn(move || {
            (&there).write_all(&sent).unwrap();
            there.done();
        });
        let mut l = [0; 3];
        (&shell).read_exact(&mut l).unwrap();
        (&shell).write_all(b"a.txt").unwrap();
        shell.done();
        assert_eq!((&l, all(&t)), (b"ls\n", b"a.txt".to_vec()));
        t.done();
        assert_eq!(all(&shell), b"", "it ended here too");
        assert!(all(&s) == much);
        up.join().unwrap();
        // one that is let go of is told to the other side: it writes no more
        let x = a.open("x".into()).unwrap();
        let (_, y) = new.recv().unwrap();
        drop(x);
        while !y.broken() {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!((&y).write(b"z").unwrap_err().kind(), ErrorKind::BrokenPipe);
        drop((s, t, shell, y));
        let since = Instant::now();
        while a.used() || b.used() {
            assert!(since.elapsed() < Duration::from_secs(3), "something is left");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn what_was_said_before_the_end_still_arrives_and_a_broken_line_says_so() {
        let (a, b, new, _) = two(50 << 20, 5);
        let s = a.open("one".into()).unwrap();
        (&s).write_all(&[7; 100_000]).unwrap();
        s.done();
        drop(s);
        let (_, there) = new.recv().unwrap();
        assert_eq!(all(&there).len(), 100_000);
        let s = a.open("two".into()).unwrap();
        (&s).write_all(b"x").unwrap();
        let (_, there) = new.recv().unwrap();
        a.end();
        b.end();
        assert_eq!(((&s).read(&mut [0; 9]).unwrap_err().kind(), (&s).write(b"x").unwrap_err().kind()), (ErrorKind::ConnectionReset, ErrorKind::BrokenPipe));
        assert!(a.open("three".into()).is_err() && there.broken());
        // cut on one thread while another one waits for it
        let (a, _b, new, _) = two(50 << 20, 1);
        let s = Arc::new(a.open("four".into()).unwrap());
        let (t, (_, there)) = (s.clone(), new.recv().unwrap());
        let waits = std::thread::spawn(move || (&*t).read(&mut [0; 9]).unwrap_err().kind());
        s.cut();
        assert_eq!((waits.join().unwrap(), (&there).read(&mut [0; 9]).unwrap()), (ErrorKind::ConnectionReset, 0));
    }

    #[test]
    fn one_side_forgets_them_and_the_other_hears_it() {
        // all cut there: whoever waits here is told, and a new one comes through the same line
        let (a, b, new, _) = two(50 << 20, 1);
        let s = a.open("one".into()).unwrap();
        let (_, _there) = new.recv().unwrap();
        b.cut();
        assert_eq!((&s).read(&mut [0; 9]).unwrap(), 0);
        assert!(s.broken());
        let s = a.open("two".into()).unwrap();
        let (_, there) = new.recv().unwrap();
        (&there).write_all(b"x").unwrap();
        (&s).read_exact(&mut [0; 1]).unwrap();
        // the other side began anew without a word: it says so of what it does not know
        b.0.lock().streams.clear();
        (&s).write_all(b"x").unwrap();
        assert_eq!((&s).read(&mut [0; 9]).unwrap(), 0);
        assert!(s.broken());
    }

    #[test]
    fn a_slow_line_is_not_filled() {
        // 200 KB a second: a page of 600 KB takes three seconds, and what is sent beside it does not wait for them
        let (a, _b, new, queued) = two(200_000, 20);
        let s = a.open("page".into()).unwrap();
        let (_, there) = new.recv().unwrap();
        std::thread::spawn(move || {
            (&there).write_all(&vec![1; 600_000]).unwrap();
            there.done();
        });
        let (since, mut got, mut most) = (Instant::now(), 0, 0);
        let mut b = vec![0; 8192];
        while let Ok(n @ 1..) = (&s).read(&mut b) {
            got += n;
            // (it finds its measure in the first second)
            if since.elapsed() > Duration::from_millis(1500) {
                most = most.max(queued.load(Ordering::Relaxed));
            }
        }
        let took = since.elapsed().as_secs_f64();
        assert_eq!(got, 600_000);
        assert!(took < 9.0, "the line stood still: {took} s");
        assert!(most < 120_000, "{most} bytes waited before it");
    }

    #[test]
    fn a_packet_that_is_none_is_refused_and_too_many_streams_too() {
        let m = Mux::new(true, |_| true);
        for b in [&[0u8; 5][..], &[0, 0, 0, 1, DATA, 0, 0, 0, 9, 1]] {
            assert!(m.took(b).is_err());
        }
        assert!(m.took(&[0, 0, 0, 1, 99, 0, 0, 0, 1, 5]).unwrap().is_empty(), "a later version's");
        let open = |id: u32| {
            let mut b = vec![];
            frame(&mut b, id, OPEN, b"x");
            b
        };
        let held: Vec<_> = (0..200).flat_map(|i| m.took(&open(i)).unwrap()).collect();
        assert_eq!(held.len(), STREAMS);
        // more than it may send
        let mut b = vec![];
        frame(&mut b, 0, DATA, &vec![0; UNREAD + 1]);
        assert!(m.took(&b).is_err());
    }

    #[test]
    fn few_packets_go_however_much_is_said() {
        let n = Arc::new(AtomicUsize::new(0));
        let m = n.clone();
        let a = Mux::new(true, move |_| m.fetch_add(1, Ordering::Relaxed) < usize::MAX);
        let s = a.open("keys".into()).unwrap();
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(2) {
            (&s).write_all(b"k").unwrap();
            std::thread::sleep(Duration::from_millis(2));
        }
        // (the other tests of this file take from the same)
        assert!(n.load(Ordering::Relaxed) <= 40 + 55, "{}", n.load(Ordering::Relaxed));
    }
}
