//! Linking this computer (docs/SYNC.md): it shows a code, the website is opened with it, and both show one number. The same
//! exchange as with a phone (phone/seal.rs), the browser in the phone's part; what the browser then hands over is the account's
//! key. The two meet at the server, which passes on what they say.

use super::{ENDED, KEPT, Kept, OTHERS, dir, named, only_one, site, write};
use crate::{mcpc::b64url, oauth::unb64url, phone::{relay::{Wire, dial}, seal, ws::{self, Got}}};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};
use ureq::http::Uri;

/// A code is good for so long, and so many are shown one after another: a wrong word uses one up.
const GOOD: Duration = Duration::from_secs(600);
const CODES: usize = 6;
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

/// One code, from the moment it is shown until it is used: whether this computer is linked now. False: another code.
fn one(base: &Path, site: &str, line: &Line, say: &dyn Fn(Value)) -> Result<bool> {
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
    let shows = json!({"type": "sync", "on": false, "site": here, "code": {"code": code, "link": format!("{site}/you/#link/{code}")}});
    say(shows.clone());
    let (me, mut r) = (seal::Key::from(&key)?, ws::Reader::new(r, LONGEST));
    let (mut meeting, mut met) = (None, None::<(seal::Seal, seal::Open)>);
    loop {
        let got = r.next().context("The connection broke off")?;
        match got {
            Got::Text(t) if t == "pong" => {}
            Got::Ping(p) => line.say(&ws::pong(&p, true))?,
            Got::Pong => {}
            Got::Close => bail!("The connection broke off"),
            Got::Text(t) => {
                let m: Value = serde_json::from_str(&t).unwrap_or_default();
                let left = m["t"] == "left";
                // its number was not the one here, or it went away: that code is used
                if left && met.is_some() {
                    return Ok(false);
                }
                if left {
                    meeting = None;
                } else if m["pair"] == true && meeting.is_none() && met.is_none() {
                    let (answer, next) = seal::meet(&me, &m)?;
                    line.say(&ws::text(&answer.to_string(), true))?;
                    meeting = Some(next);
                } else if let Some(now) = meeting.take() {
                    // one try a code: a short one cannot be guessed
                    let Ok((answer, seal, open, who)) = now.done(&me, code.as_bytes(), &m) else {
                        let _ = line.say(&ws::text(r#"{"t":"wrong"}"#, true));
                        return Ok(false);
                    };
                    line.say(&ws::text(&answer.to_string(), true))?;
                    let mut asks = shows.clone();
                    asks["asks"] = json!({"number": who.number, "name": who.name});
                    say(asks);
                    met = Some((seal, open));
                }
            }
            Got::Bytes(b) => {
                let Some((seal, open)) = met.as_mut() else { bail!("It spoke out of turn") };
                let m: Value = serde_json::from_slice(&open.open(b)?)?;
                let text = |k: &str, n: usize| m[k].as_str().filter(|s| unb64url(s).is_ok_and(|b| b.len() == n)).map(String::from).with_context(|| format!("no {k}"));
                let kept = Kept { server: site.into(), account: text("a", 16)?, computer: text("c", 16)?, k: text("k", 32)?, key: b64url(&key), ..Kept::default() };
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
