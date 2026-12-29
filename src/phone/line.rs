//! The way from this computer to another of the user's (host/pcs.rs): opened, greeted or asked (seal.rs), and opened again
//! by itself after a sleep or in another network. The host over there takes it as it takes a phone's, with a computer's
//! name. One for each computer, however many windows show its conversations.

use super::{relay::{Wire, dial}, seal, ws::{self, Got}};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, PoisonError, mpsc::{Receiver, RecvTimeoutError, Sender, channel}};
use std::time::{Duration, Instant};
use ureq::http::Uri;

/// Whether the other end is still there is asked so often, and an answer that takes longer does not come.
const EACH: Duration = Duration::from_secs(40);
const ANSWER: Duration = Duration::from_secs(10);
/// The relay's own two words (relay/worker.js): the computer is not there, and it is back.
const AWAY: &str = r#"{"t":"away"}"#;
const HERE: &str = r#"{"t":"here"}"#;

const BROKE: &str = "The connection broke off. Ask again.";

/// Whom to call, and as whom.
pub struct Call {
    /// this computer, as the other one knows it
    pub me: String,
    pub name: String,
    pub key: seal::Key,
    /// the other one's key
    pub there: Vec<u8>,
    /// where it is reached; it may move
    pub at: Arc<Mutex<String>>,
    /// it is asked first, with what both know from the account: both screens show a number then
    pub ask: Option<[u8; 32]>,
}

#[derive(Debug, PartialEq)]
pub enum Said {
    /// both know each other
    On,
    /// it cannot be reached now, and why
    Off(String),
    /// it said no: trying again changes nothing. `true`: what it allowed is over
    No(String, bool),
    /// the number both screens show while it is asked
    Number(String),
    Got(Value),
    /// what goes beside the conversations (tunnel.rs)
    Net(Vec<u8>),
}

enum In {
    Say(Vec<u8>),
    Got(u64, Got),
    Broke(u64),
    /// this computer slept, or the other one moved: a new connection now
    Again,
    End,
}

/// The connection, for as long as this lives.
pub struct Line {
    to: Sender<In>,
    pub at: Arc<Mutex<String>>,
}

impl Line {
    /// `v` to the other computer, and behind it `more` (a part of a file) as it is.
    pub fn send(&self, v: &Value, more: &[u8]) {
        let mut b = v.to_string().into_bytes();
        if !more.is_empty() {
            b.push(b'\n');
            b.extend(more);
        }
        let _ = self.to.send(In::Say(b));
    }

    /// What carries packets of tunnel.rs there.
    pub fn net(&self) -> impl Fn(Vec<u8>) -> bool + Send + 'static {
        let to = self.to.clone();
        move |b| {
            let mut m = br#"{"op":"net"}"#.to_vec();
            m.push(b'\n');
            m.extend(b);
            to.send(In::Say(m)).is_ok()
        }
    }

    pub fn again(&self) {
        let _ = self.to.send(In::Again);
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        let _ = self.to.send(In::End);
    }
}

/// How often in a row it did not work, for the wait before the next try: from the start again where the connection held for a
/// while, and soon where there was one at all (a relay that starts anew may let go of everybody once more).
pub(super) fn tries(before: u32, held: Duration, was_on: bool) -> u32 {
    if held > EACH { 0 } else { (before + 1).min(if was_on { 2 } else { 6 }) }
}

/// Calls, and goes on until the line is dropped or the other computer says no. `say` hears what becomes of it (false: nobody
/// listens any more).
pub fn open(mut call: Call, say: impl Fn(Said) -> bool + Send + 'static) -> Line {
    let (to, rx) = channel();
    let line = Line { to: to.clone(), at: call.at.clone() };
    std::thread::spawn(move || {
        let (mut failed, mut turn) = (0u32, 0);
        loop {
            turn += 1;
            let (began, on) = (Instant::now(), std::cell::Cell::new(false));
            let end = Connection::run(&mut call, turn, &rx, &to, &|s| {
                on.set(on.get() || matches!(s, Said::On));
                say(s)
            });
            let (wait, off) = match end {
                Ok(End::Over) => return,
                Ok(End::Again) => (Duration::ZERO, None),
                Ok(End::No(why, gone)) => {
                    say(Said::No(why, gone));
                    return;
                }
                Err(e) => {
                    failed = tries(failed, began.elapsed(), on.get());
                    // (1, 2, 4 … 60 seconds, and not all computers at once)
                    (Duration::from_millis((500u64 << failed).min(60_000) * (80 + u64::from(seal::random::<1>()[0]) % 40) / 100), Some(format!("{e:#}")))
                }
            };
            if off.is_some_and(|why| !say(Said::Off(why))) {
                return;
            }
            let until = Instant::now() + wait;
            loop {
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(In::End) | Err(RecvTimeoutError::Disconnected) => return,
                    Ok(In::Again) => {
                        failed = 0;
                        break;
                    }
                    Ok(_) => {}
                    Err(RecvTimeoutError::Timeout) => break,
                }
            }
        }
    });
    line
}

/// What became of one connection, where nothing broke.
enum End {
    Over,
    Again,
    No(String, bool),
}

/// How far the two are.
enum At {
    Away,
    Hello(seal::phone::Hello),
    Asking(seal::phone::Asking),
    Told(Box<seal::phone::Asked>),
    /// the number is shown, and the user over there has not said yet
    Waits(seal::Seal, seal::Open),
    On(seal::Seal, seal::Open),
}

struct Connection<'a> {
    call: &'a mut Call,
    w: Wire,
    at: At,
    say: &'a dyn Fn(Said) -> bool,
}

impl Connection<'_> {
    fn run(call: &mut Call, turn: u64, rx: &Receiver<In>, back: &Sender<In>, say: &dyn Fn(Said) -> bool) -> Result<End> {
        let url = call.at.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let uri: Uri = url.replacen("ws", "http", 1).parse().ok().with_context(|| format!("{url:?} is no address"))?;
        let host = uri.authority().with_context(|| format!("{url:?} is no address"))?.to_string();
        let (mut w, r) = dial(&uri)?;
        let (status, _) = ws::open(&mut w, &host, uri.path_and_query().map_or("/ws", |p| p.as_str()), "")?;
        ensure!(status == 101, "{host} said {status}");
        r.patient()?;
        let back = back.clone();
        std::thread::spawn(move || {
            let mut r = ws::Reader::new(r, seal::MOST);
            while let Ok(got) = r.next() {
                if back.send(In::Got(turn, got)).is_err() {
                    return;
                }
            }
            let _ = back.send(In::Broke(turn));
        });
        let mut c = Connection { call, w, at: At::Away, say };
        let end = c.talk(turn, rx);
        // (the thread that reads ends with it)
        c.w.end();
        // a question that is open is over with its connection: the number is good for that one alone
        if end.is_err() && matches!(c.at, At::Told(_) | At::Waits(..)) {
            return Ok(End::No(BROKE.into(), false));
        }
        end
    }

    fn talk(&mut self, turn: u64, rx: &Receiver<In>) -> Result<End> {
        self.greet()?;
        let (mut asked, mut heard) = (Instant::now(), true);
        loop {
            let waits = matches!(self.at, At::Hello(_) | At::Asking(_) | At::Told(_));
            let patient = if waits || !heard { ANSWER } else { EACH };
            let got = match rx.recv_timeout(patient.saturating_sub(asked.elapsed())) {
                Err(RecvTimeoutError::Timeout) if waits || !heard => bail!("it does not answer"),
                Err(RecvTimeoutError::Timeout) => {
                    (asked, heard) = (Instant::now(), false);
                    // (only the computer itself can answer the first; the relay answers the second for it)
                    let ping = if let At::On(s, _) = &mut self.at { ws::bytes(&s.seal(br#"{"op":"ping","rid":0}"#), true) } else { ws::ping(true) };
                    self.write(&ping)?;
                    continue;
                }
                Ok(In::End) | Err(RecvTimeoutError::Disconnected) => return Ok(End::Over),
                Ok(In::Again) => return Ok(End::Again),
                Ok(In::Broke(t)) if t == turn => bail!("the connection broke off"),
                Ok(In::Say(b)) => {
                    if let At::On(s, _) = &mut self.at {
                        let b = ws::bytes(&s.seal(&b), true);
                        self.write(&b)?;
                    }
                    continue;
                }
                Ok(In::Got(t, got)) if t == turn => got,
                Ok(_) => continue,
            };
            heard = true;
            let was = std::mem::discriminant(&self.at);
            if let Some(end) = self.hear(got)? {
                return Ok(end);
            }
            // (each step of the greeting has its own time to answer in)
            if was != std::mem::discriminant(&self.at) {
                asked = Instant::now();
            }
        }
    }

    fn write(&mut self, b: &[u8]) -> Result<()> {
        std::io::Write::write_all(&mut self.w, b).context("the connection broke off")
    }

    fn tell(&mut self, v: &Value) -> Result<()> {
        self.write(&ws::text(&v.to_string(), true))
    }

    /// The first word, to a computer that is there.
    fn greet(&mut self) -> Result<()> {
        let word = if self.call.ask.is_some() {
            let mut a = seal::phone::ask(&self.call.key)?;
            a.0["pc"] = json!(self.call.me);
            let word = a.0.clone();
            self.at = At::Asking(a);
            word
        } else {
            let h = seal::phone::hello(&format!("pc:{}", self.call.me))?;
            let word = h.0.clone();
            self.at = At::Hello(h);
            word
        };
        self.tell(&word)
    }

    fn hear(&mut self, got: Got) -> Result<Option<End>> {
        let v: Value = match got {
            Got::Ping(p) => {
                self.write(&ws::pong(&p, true))?;
                return Ok(None);
            }
            Got::Pong => return Ok(None),
            Got::Close => bail!("the connection broke off"),
            Got::Text(t) if t == "pong" => return Ok(None),
            Got::Text(t) if t == AWAY => {
                ensure!(!matches!(self.at, At::Told(_) | At::Waits(..)), "it went away");
                self.at = At::Away;
                (self.say)(Said::Off(String::new()));
                return Ok(None);
            }
            Got::Text(t) if t == HERE => {
                self.greet()?;
                return Ok(None);
            }
            Got::Text(t) => serde_json::from_str(&t).context("not a message of tazuna's")?,
            Got::Bytes(b) => match &mut self.at {
                At::Waits(_, o) | At::On(_, o) => {
                    // (a line of what it is, and behind it bytes as they are)
                    let b = o.open(b)?;
                    let (line, more) = b.split_at(b.iter().position(|c| *c == b'\n').unwrap_or(b.len()));
                    let v: Value = serde_json::from_slice(line)?;
                    if v["t"] == "net" {
                        let more = more.get(1..).unwrap_or_default().to_vec();
                        return Ok((matches!(self.at, At::On(..)) && !(self.say)(Said::Net(more))).then_some(End::Over));
                    }
                    v
                }
                _ => bail!("it spoke out of turn"),
            },
        };
        if v["t"] == "bye" {
            let why = crate::session::shown(v["why"].as_str().unwrap_or("it ended the connection"), 200);
            // (a question it did not take is not asked again and again, unless it says that it only has to look)
            ensure!(v["end"] == true || self.call.ask.is_some() && v["soon"] != true, "{why}");
            return Ok(Some(End::No(why, v["gone"] == true)));
        }
        self.at = match std::mem::replace(&mut self.at, At::Away) {
            At::Hello(h) => {
                let (last, s, o) = h.done(&self.call.key, &self.call.there, &v)?;
                self.tell(&last)?;
                (self.say)(Said::On);
                At::On(s, o)
            }
            At::Asking(a) => {
                let secret = self.call.ask.unwrap_or_default();
                let (word, asked) = a.tell(&self.call.key, &secret, &self.call.name, &v)?;
                self.tell(&word)?;
                At::Told(Box::new(asked))
            }
            At::Told(a) => {
                let number = a.number.clone();
                let (host, s, o) = a.done(&self.call.ask.unwrap_or_default(), &v)?;
                ensure!(host == self.call.there, "another computer answered in its place");
                (self.say)(Said::Number(number));
                At::Waits(s, o)
            }
            At::Waits(s, o) => {
                ensure!(v["t"] == "paired", "it spoke out of turn");
                // (from now on they know each other)
                self.call.ask = None;
                (self.say)(Said::Got(v));
                (self.say)(Said::On);
                At::On(s, o)
            }
            At::On(s, o) => {
                if v["rid"] != 0 && !(self.say)(Said::Got(v)) {
                    return Ok(Some(End::Over));
                }
                At::On(s, o)
            }
            At::Away => At::Away,
        };
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_a_connection_the_next_try_comes_soon_and_a_computer_that_is_off_is_asked_less_and_less() {
        let short = Duration::from_secs(1);
        let off = (0..9).scan(0, |n, _| { *n = tries(*n, short, false); Some(*n) }).collect::<Vec<_>>();
        assert_eq!(off, [1, 2, 3, 4, 5, 6, 6, 6, 6]);
        assert_eq!((tries(6, short, true), tries(0, short, true), tries(2, short, true)), (2, 1, 2), "seconds, however often it was tried before");
        assert_eq!((tries(6, EACH * 2, true), tries(6, EACH * 2, false)), (0, 0));
    }
}
