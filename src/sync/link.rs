//! Linking this computer (docs/SYNC.md): it shows a code, the web app is opened with it, and both show one number. The same
//! exchange as with a phone (phone/seal.rs), the browser in the phone's part; what the browser then hands over is the account's
//! key. The two meet at the server, which passes on what they say and may be the one that lies: it can work a code out, so what
//! counts is that somebody compared the number, here as well as there. Nothing is taken or sent before that.

use super::{ENDED, KEPT, Kept, OTHERS, dir, named, only_one, site, write};
use crate::{mcpc::b64url, oauth::unb64url, phone::{relay::{Wire, dial}, seal, ws::{self, Got}}};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, atomic::{AtomicBool, Ordering}, mpsc::{Sender, channel}};
use std::time::{Duration, Instant};
use ureq::http::Uri;

/// A code is good for so long, and so many are shown one after another: a wrong word uses one up.
const GOOD: Duration = Duration::from_secs(600);
const CODES: usize = 6;
/// First words that one code answers. Whoever sits in between knows the number this computer would show from its answer to the
/// first word: free tries would let it go on until that is the number the browser shows already.
const ASKED: usize = 6;
/// A connection that says nothing for longer is cut on the way.
const EACH: Duration = Duration::from_secs(25);
const LONGEST: usize = 8192;

/// Linking, for as long as this lives.
pub struct Linking(Arc<Line>);

#[derive(Default)]
struct Line {
    over: AtomicBool,
    /// what is written on; None between two codes
    to: Mutex<Option<Wire>>,
    /// where the user's word on the number goes; None while there is none to compare
    word: Mutex<Option<Sender<Ev>>>,
}

/// What a code waits for: something from the server, the end of the connection, whether the number is the same.
enum Ev {
    Got(Got),
    Broken,
    Same(bool),
}

impl Linking {
    /// The user compared the number: it is the one the browser shows, or not.
    pub fn answer(&self, same: bool) {
        if let Some(to) = self.0.word.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            let _ = to.send(Ev::Same(same));
        }
    }
}

impl Line {
    fn say(&self, frame: &[u8]) -> Result<()> {
        use std::io::Write;
        let mut to = self.to.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(to.as_mut().context("the connection is gone")?.write_all(frame)?)
    }

    fn end(&self) {
        if let Some(w) = self.to.lock().unwrap_or_else(PoisonError::into_inner).take() {
            w.end();
        }
    }
}

impl Drop for Linking {
    fn drop(&mut self) {
        self.0.over.store(true, Ordering::SeqCst);
        self.0.end();
    }
}

/// Shows a code and waits for a browser. `say` hears each step: {code, link}, then {number, name}, and at the end how things
/// stand (`super::state`), or an {error}.
pub fn start(base: PathBuf, say: impl Fn(Value) + Send + 'static) -> Linking {
    let line = Arc::new(Line::default());
    let linking = Linking(line.clone());
    std::thread::spawn(move || {
        let done = run(&base, &site(), &line, &say);
        line.end();
        if line.over.load(Ordering::SeqCst) {
            return;
        }
        match done {
            Ok(()) => {
                say(super::state(&base));
                // (all there is so far: the browser waits for it)
                let _ = super::send(&base);
                say(super::state(&base));
            }
            Err(e) => say(json!({"type": "sync", "on": false, "site": named(&site()), "error": format!("{e:#}")})),
        }
    });
    linking
}

fn run(base: &Path, site: &str, line: &Arc<Line>, say: &dyn Fn(Value)) -> Result<()> {
    let until = Instant::now() + GOOD;
    {
        let line = Arc::downgrade(line);
        std::thread::spawn(move || {
            while let Some(l) = line.upgrade().filter(|l| !l.over.load(Ordering::SeqCst)) {
                if Instant::now() > until {
                    return l.end();
                }
                let _ = l.say(&ws::text("ping", true));
                drop(l);
                std::thread::sleep(EACH.min(until.saturating_duration_since(Instant::now()) + Duration::from_millis(10)));
            }
        });
    }
    for _ in 0..CODES {
        match one(base, site, line, say) {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(_) if Instant::now() > until => bail!("The code is ten minutes old, and no longer good."),
            Err(e) => return Err(e),
        }
        if line.over.load(Ordering::SeqCst) {
            bail!("closed");
        }
    }
    bail!("That did not work several times in a row. Start again.")
}

/// What was said while one code is shown, apart from the wire.
struct Talk<'a> {
    me: &'a seal::Key,
    code: &'a str,
    site: &'a str,
    asked: usize,
    meeting: Option<seal::Meeting>,
    met: Option<(seal::Seal, seal::Open)>,
    /// what the browser handed over, its number compared there
    given: Option<Kept>,
    /// compared here
    same: bool,
}

#[derive(Debug, PartialEq)]
enum Do {
    Nothing,
    Answer(Value),
    /// that, and the number is shown with who asks
    Asks(Value, String, String),
    /// that code is used
    Another(Option<Value>),
    /// both said that the number is the same
    Link,
}

impl Talk<'_> {
    fn hear(&mut self, m: &Value) -> Result<Do> {
        if m["t"] == "left" {
            self.meeting = None;
            // its number was not the one here, or it went away
            return Ok(if self.met.is_some() { Do::Another(None) } else { Do::Nothing });
        }
        if m["pair"] == true && self.meeting.is_none() && self.met.is_none() {
            self.asked += 1;
            if self.asked > ASKED {
                return Ok(Do::Another(None));
            }
            let (answer, next) = seal::meet(self.me, m)?;
            self.meeting = Some(next);
            return Ok(Do::Answer(answer));
        }
        let Some(now) = self.meeting.take() else { return Ok(Do::Nothing) };
        // one try a code: a short one cannot be guessed by somebody who asks here
        let Ok((answer, seal, open, who)) = now.done(self.me, self.code.as_bytes(), m) else { return Ok(Do::Another(Some(json!({"t": "wrong"})))) };
        self.met = Some((seal, open));
        Ok(Do::Asks(answer, who.number, who.name))
    }

    fn take(&mut self, b: Vec<u8>, key: &[u8]) -> Result<Do> {
        let Some((_, open)) = self.met.as_mut().filter(|_| self.given.is_none()) else { bail!("It spoke out of turn") };
        let m: Value = serde_json::from_slice(&open.open(b)?)?;
        let text = |k: &str, n: usize| m[k].as_str().filter(|s| unb64url(s).is_ok_and(|b| b.len() == n)).map(String::from).with_context(|| format!("no {k}"));
        self.given = Some(Kept { server: self.site.into(), account: text("a", 16)?, computer: text("c", 16)?, k: text("k", 32)?, key: b64url(key), ..Kept::default() });
        Ok(self.both())
    }

    fn compared(&mut self, same: bool) -> Do {
        // (before there is a number, nobody can have compared it)
        self.same = same && self.met.is_some();
        if same { self.both() } else { Do::Another(None) }
    }

    fn both(&self) -> Do {
        if self.same && self.given.is_some() { Do::Link } else { Do::Nothing }
    }
}

/// One code, from the moment it is shown until it is used: whether this computer is linked now. False: another code.
fn one(base: &Path, site: &str, line: &Line, say: &dyn Fn(Value)) -> Result<bool> {
    let done = with(base, site, line, say);
    *line.word.lock().unwrap_or_else(PoisonError::into_inner) = None;
    line.end();
    done
}

fn with(base: &Path, site: &str, line: &Line, say: &dyn Fn(Value)) -> Result<bool> {
    let (code, key) = (seal::code(), seal::Key::make()?);
    let uri: Uri = site.parse().ok().with_context(|| format!("{site:?} is no address"))?;
    let here = uri.authority().with_context(|| format!("{site:?} is no address"))?.to_string();
    let (mut w, r) = dial(&uri)?;
    match ws::open(&mut w, &here, &format!("/api/link?p={}&as=computer", &code[..4]), "")?.0 {
        101 => {}
        // (another computer shows a code that begins so)
        409 => return Ok(false),
        429 => bail!("Too many codes were shown here. Wait a minute."),
        s => bail!("{here} said {s}"),
    }
    r.patient()?;
    *line.to.lock().unwrap_or_else(PoisonError::into_inner) = Some(w);
    let mut shows = json!({"type": "sync", "on": false, "site": here, "code": {"code": code, "link": format!("{site}/#link/{code}")}});
    say(shows.clone());
    let (tx, rx) = channel();
    let mut r = ws::Reader::new(r, LONGEST);
    let reads = tx.clone();
    std::thread::spawn(move || {
        while let Ok(got) = r.next() {
            if matches!(got, Got::Close) || reads.send(Ev::Got(got)).is_err() {
                break;
            }
        }
        let _ = reads.send(Ev::Broken);
    });
    let me = seal::Key::from(&key)?;
    let mut talk = Talk { me: &me, code: &code, site, asked: 0, meeting: None, met: None, given: None, same: false };
    let tell = |v: &Value| line.say(&ws::text(&v.to_string(), true));
    loop {
        let next = match rx.recv().unwrap_or(Ev::Broken) {
            Ev::Broken => bail!("The connection broke off"),
            Ev::Same(same) => {
                let next = talk.compared(same);
                if next == Do::Nothing {
                    shows["asks"]["same"] = json!(true);
                    say(shows.clone());
                }
                next
            }
            Ev::Got(Got::Ping(p)) => {
                line.say(&ws::pong(&p, true))?;
                Do::Nothing
            }
            // (an answer to our own "ping" is no JSON, and nothing to hear)
            Ev::Got(Got::Text(t)) => {
                let m: Value = serde_json::from_str(&t).unwrap_or_default();
                // (the server takes no new accounts yet)
                if m["t"] == "closed" {
                    shows["closed"] = json!(true);
                    say(shows.clone());
                }
                talk.hear(&m)?
            }
            Ev::Got(Got::Bytes(b)) => talk.take(b, &key)?,
            Ev::Got(_) => Do::Nothing,
        };
        match next {
            Do::Nothing => {}
            Do::Answer(v) => tell(&v)?,
            Do::Asks(v, number, name) => {
                tell(&v)?;
                *line.word.lock().unwrap_or_else(PoisonError::into_inner) = Some(tx.clone());
                shows["asks"] = json!({"number": number, "name": name});
                say(shows.clone());
            }
            Do::Another(v) => {
                if let Some(v) = v {
                    let _ = tell(&v);
                }
                return Ok(false);
            }
            Do::Link => {
                let (Some(kept), Some((seal, _))) = (talk.given.take(), talk.met.as_mut()) else { return Ok(false) };
                keep(base, &kept)?;
                line.say(&ws::bytes(&seal.seal(br#"{"ok":true}"#), true))?;
                return Ok(true);
            }
        }
    }
}

fn keep(base: &Path, kept: &Kept) -> Result<()> {
    let _one = only_one(base)?;
    ensure!(!super::linked(base), "This computer is linked already.");
    let _ = std::fs::remove_file(dir(base).join(ENDED));
    let _ = std::fs::remove_file(dir(base).join(OTHERS));
    write(base, KEPT, kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use seal::phone;

    const CODE: &str = "K7QF2M9X";
    const KEY: &[u8] = b"kept";

    fn key() -> seal::Key {
        seal::Key::from(&seal::Key::make().unwrap()).unwrap()
    }

    fn talk(me: &seal::Key) -> Talk<'_> {
        Talk { me, code: CODE, site: "https://tazuna.example", asked: 0, meeting: None, met: None, given: None, same: false }
    }

    /// Whoever knows the code meets the computer, as a browser does or a server that worked it out: what it shows and how it seals.
    fn meets(t: &mut Talk, code: &str) -> (Do, Option<(seal::Seal, seal::Open)>) {
        let me = key();
        let asking = phone::ask(&me).unwrap();
        let Do::Answer(answer) = t.hear(&asking.0).unwrap() else { panic!("no answer") };
        let (word, asked) = asking.tell(&me, code.as_bytes(), "Safari on macOS", &answer).unwrap();
        let next = t.hear(&word).unwrap();
        let Do::Asks(answer, number, name) = &next else { return (next, None) };
        assert_eq!((number, name.as_str()), (&asked.number, "Safari on macOS"));
        let (_, seal, open) = asked.done(code.as_bytes(), answer).unwrap();
        (next, Some((seal, open)))
    }

    fn handed(seal: &mut seal::Seal) -> Vec<u8> {
        let of = |n: usize| b64url(&vec![7; n]);
        seal.seal(json!({"k": of(32), "a": of(16), "c": of(16)}).to_string().as_bytes())
    }

    /// The whole point of the number: a key is taken from nobody before somebody here said that it is the same.
    #[test]
    fn nothing_is_taken_before_the_number_was_compared_here() {
        let me = key();
        let mut t = talk(&me);
        // a yes that comes before there is a number counts for none that comes later
        assert_eq!(t.compared(true), Do::Nothing);
        let (_, sealed) = meets(&mut t, CODE);
        let (mut seal, _) = sealed.unwrap();
        assert_eq!(t.take(handed(&mut seal), KEY).unwrap(), Do::Nothing);
        assert_eq!(t.compared(true), Do::Link);
        assert!(t.take(handed(&mut seal), KEY).is_err(), "once");
        // the other way round
        let mut t = talk(&me);
        let (mut seal, _) = meets(&mut t, CODE).1.unwrap();
        assert_eq!(t.compared(true), Do::Nothing);
        assert_eq!(t.take(handed(&mut seal), KEY).unwrap(), Do::Link);
        assert_eq!(t.given.unwrap().computer, b64url(&[7; 16]));
        // it is another number, or the browser left
        let mut t = talk(&me);
        let (mut seal, _) = meets(&mut t, CODE).1.unwrap();
        assert_eq!(t.take(handed(&mut seal), KEY).unwrap(), Do::Nothing);
        assert_eq!(t.compared(false), Do::Another(None));
        assert_eq!(t.hear(&json!({"t": "left"})).unwrap(), Do::Another(None));
    }

    /// A server that asks again and again until the number here is the one the browser shows gets a few tries, not a million.
    #[test]
    fn a_code_answers_a_few_first_words_and_one_guess() {
        let me = key();
        let mut t = talk(&me);
        for _ in 0..ASKED {
            assert!(matches!(t.hear(&phone::ask(&key()).unwrap().0).unwrap(), Do::Answer(_)));
            assert_eq!(t.hear(&json!({"t": "left"})).unwrap(), Do::Nothing);
        }
        assert_eq!(t.hear(&phone::ask(&key()).unwrap().0).unwrap(), Do::Another(None));
        assert_eq!(meets(&mut talk(&me), "K7QF2M9Y").0, Do::Another(Some(json!({"t": "wrong"}))));
        assert!(talk(&me).take(vec![0; 64], KEY).is_err(), "a key before anybody was met");
    }
}
