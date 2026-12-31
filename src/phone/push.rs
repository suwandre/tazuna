//! What a phone is told while nobody looks at it: straight from this computer to the push service of its browser (Apple's,
//! Google's, Mozilla's, Microsoft's), sealed for that browser (RFC 8291), so the service sees that something came and not
//! what. The phone makes the key that signs for it (RFC 8292) and gives it to each computer it is paired with: no server of
//! ours holds one, and none takes part. When a phone is told is decided in `News` (host.rs asks it); the words are put
//! together on the phone (desktop/phone/sw.ts).

use super::{load, now, relay_of, seal, update};
use crate::{mcpc::b64url, oauth::unb64url};
use anyhow::{Context, Result, ensure};
use ring::{aead, digest, rand::SystemRandom, signature};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The push services of the browsers there are. Nothing is sent anywhere else, whatever a phone names.
const KNOWN: [&str; 4] = ["push.apple.com", "fcm.googleapis.com", "push.services.mozilla.com", "notify.windows.com"];
/// Sizes are rounded up to this.
const STEP: usize = 512;
/// The most a push service has to take (4096), without what is around the words.
const MOST: usize = 3993;
/// Tried again after so long where the service, or the network, was not there.
const AGAIN: [u64; 4] = [0, 10, 60, 600];
/// Who sends it, for the push service (it wants to be able to say when something is wrong).
const HOME: &str = "https://github.com/suwandre/tazuna";

/// Where a message to `endpoint` is posted, as "https://host".
fn origin(endpoint: &str) -> Result<&str> {
    let (scheme, rest) = endpoint.split_once("://").context("not an address")?;
    let host = rest.split('/').next().unwrap_or_default();
    // (letters, digits, dots and dashes: "10.0.0.5:8443?.push.apple.com" ends as a known one, and goes to another)
    let known = scheme == "https" && host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b)) && KNOWN.iter().any(|k| host == *k || host.strip_suffix(k).is_some_and(|h| h.ends_with('.')))
        || cfg!(debug_assertions) && scheme == "http" && host.starts_with("127.0.0.1:"); // (the check's stand-in)
    ensure!(known, "tazuna does not know this browser's notifications.");
    Ok(&endpoint[..scheme.len() + 3 + host.len()])
}

/// What a phone gave to be told by, as it is kept: `endpoint`, the browser's key `p256dh` and secret `auth`, and the pair
/// `pub` and `d` that signs.
pub fn taken(v: &Value) -> Result<Value> {
    let get = |k: &str, len: usize| -> Result<Value> {
        let b = unb64url(v[k].as_str().unwrap_or_default())?;
        ensure!(b.len() == len, "{k} is not a key");
        Ok(json!(b64url(&b)))
    };
    let endpoint = v["endpoint"].as_str().unwrap_or_default();
    ensure!(endpoint.len() < 2000, "not an address");
    origin(endpoint)?;
    Ok(json!({"endpoint": endpoint, "p256dh": get("p256dh", 65)?, "auth": get("auth", 16)?, "pub": get("pub", 65)?, "d": get("d", 32)?}))
}

/// `note` for that browser alone (RFC 8291, one record of RFC 8188).
fn sealed(to: &Value, note: &[u8]) -> Result<Vec<u8>> {
    let (theirs, auth) = (unb64url(to["p256dh"].as_str().unwrap_or_default())?, unb64url(to["auth"].as_str().unwrap_or_default())?);
    let (mine, salt) = (seal::Fresh::new()?, seal::random::<16>());
    let public = *mine.public();
    let key: [u8; 32] = mine.with(&theirs, |z| seal::derive(&auth, z, &[b"WebPush: info\0", &theirs[..], &public].concat()))?;
    let cek: [u8; 16] = seal::derive(&salt, &key, b"Content-Encoding: aes128gcm\0");
    let nonce: [u8; 12] = seal::derive(&salt, &key, b"Content-Encoding: nonce\0");
    let mut b = note.to_vec();
    // (its end, and zeros that hide how long it is)
    b.push(2);
    ensure!(b.len() <= MOST, "too long to tell");
    b.resize(b.len().next_multiple_of(STEP).min(MOST), 0);
    let k = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &cek).ok().context("no key")?);
    k.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(nonce), aead::Aad::empty(), &mut b).ok().context("not sealed")?;
    Ok([&salt[..], &4096u32.to_be_bytes(), &[65], &public, &b].concat())
}

/// The word that this computer may tell this browser something, good for 12 to 18 hours. The same one for 6 hours: the
/// services want no new one with each message.
fn token(to: &Value, aud: &str, by: &str) -> Result<String> {
    static KEPT: Mutex<Option<HashMap<String, (u64, String)>>> = Mutex::new(None);
    let public = to["pub"].as_str().unwrap_or_default();
    let (until, name) = ((now() / 21_600 + 3) * 21_600, format!("{aud} {public}"));
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = kept.get_or_insert_default();
    if let Some((_, t)) = kept.get(&name).filter(|(u, _)| *u == until) {
        return Ok(t.clone());
    }
    let key = signature::EcdsaKeyPair::from_private_key_and_public_key(&signature::ECDSA_P256_SHA256_FIXED_SIGNING, &unb64url(to["d"].as_str().unwrap_or_default())?, &unb64url(public)?, &SystemRandom::new());
    let words = format!("{}.{}", b64url(br#"{"typ":"JWT","alg":"ES256"}"#), b64url(json!({"aud": aud, "exp": until, "sub": by}).to_string().as_bytes()));
    let sig = key.ok().and_then(|k| k.sign(&SystemRandom::new(), words.as_bytes()).ok()).context("the phone's key does not sign")?;
    let t = format!("{words}.{}", b64url(sig.as_ref()));
    kept.insert(name, (until, t.clone()));
    Ok(t)
}

/// One message on its way: `about` is what it takes the place of where the phone has not got that yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub v: Value,
    pub about: String,
    pub secs: u32,
    pub soon: bool,
}

fn post(agent: &ureq::Agent, to: &Value, n: &Note, by: &str) -> Result<u16> {
    let endpoint = to["endpoint"].as_str().unwrap_or_default();
    let auth = format!("vapid t={}, k={}", token(to, origin(endpoint)?, by)?, to["pub"].as_str().unwrap_or_default());
    let about = digest::digest(&digest::SHA256, n.about.as_bytes());
    let r = agent.post(endpoint).header("Authorization", auth).header("Content-Encoding", "aes128gcm").header("Content-Type", "application/octet-stream")
        .header("TTL", n.secs.to_string()).header("Urgency", if n.soon { "high" } else { "normal" }).header("Topic", b64url(&about.as_ref()[..16]))
        .send(&sealed(to, n.v.to_string().as_bytes())?[..])?;
    Ok(r.status().as_u16())
}

/// Tells phone `dev`, and stays at it for some minutes where the network is away. One whose browser takes nothing more (the
/// user switched it off there, or took tazuna off the phone) is told nothing from then on.
fn send(base: &Path, dev: &str, to: &Value, n: &Note) {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).max_redirects(0).http_status_as_error(false).build().into();
    let by = relay_of(&load(base)).filter(|r| r.starts_with("https://")).unwrap_or_else(|| HOME.into());
    for wait in AGAIN {
        std::thread::sleep(Duration::from_secs(wait));
        match post(&agent, to, n, &by) {
            Ok(200..=299) => return,
            Ok(404 | 410) => {
                let _ = update(base, |c| {
                    if let Some(d) = c["phones"].as_array_mut().and_then(|l| l.iter_mut().find(|d| d["id"] == dev && d["push"] == *to)) {
                        d["push"] = Value::Null;
                    }
                    Ok(())
                });
                return;
            }
            // (it was asked wrongly: again would be no better)
            Ok(400..=428) => return,
            _ => {}
        }
    }
}

/// `n` to each of `devs`, beside this thread.
fn tell(base: &Path, conf: &Value, devs: &[String], n: &Note) -> Vec<std::thread::JoinHandle<()>> {
    phones(conf).filter(|(dev, ..)| devs.iter().any(|d| d == dev)).map(|(dev, push, _)| {
        let (base, dev, push, mut n) = (PathBuf::from(base), dev.to_string(), push.clone(), n.clone());
        // (the name the phone knows this computer by)
        n.v["p"] = json!(dev);
        std::thread::spawn(move || send(&base, &dev, &push, &n))
    }).collect()
}

/// The phones that want to be told: their name, how, and what.
fn phones(conf: &Value) -> impl Iterator<Item = (&str, &Value, &Value)> {
    conf["phones"].as_array().into_iter().flatten().filter(|d| d["push"].is_object()).filter_map(|d| Some((d["id"].as_str()?, &d["push"], &d["want"])))
}

/// An automation's run ended, told by the run itself (no host may be there): waits until it is sent.
pub fn automation(base: &Path, name: &str, line: &str, ok: bool, session: Option<&str>, dir: Option<&str>) {
    let conf = load(base);
    let devs: Vec<String> = phones(&conf).filter(|p| p.2["done"] == true).map(|p| p.0.to_string()).collect();
    let n = done(name, line, ok, session.unwrap_or_default(), dir.unwrap_or_default(), None, &super::computer());
    tell(base, &conf, &devs, &n).into_iter().for_each(|t| drop(t.join()));
}

fn done(title: &str, said: &str, ok: bool, c: &str, dir: &str, open: Option<usize>, pc: &str) -> Note {
    Note { v: json!({"k": "done", "t": short(title, 120), "b": short(said, 400), "ok": ok, "c": c, "d": dir, "n": open, "pc": pc}), about: format!("talk {c}{title}"), secs: 86_400, soon: true }
}

fn short(t: &str, n: usize) -> String {
    crate::session::shown(t, n)
}

/// How a phone stands to something that came at `since`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Looks {
    /// the page is on its screen, and it said something since: it is seen there
    Seen,
    /// on its screen as far as one knows, and nothing said yet
    Maybe,
    No,
}

/// Nobody answered for so long: the phone is told. Longer where someone is at this computer, who sees it here.
const AWAY: u64 = 12;
const UNKNOWN: u64 = 25;
const HERE: u64 = 60;
/// A reply that took so long is told to every phone when nobody is at the computer any more, wherever it was asked for.
const LONG: f64 = 120.0;

/// What happened that a phone may want to know, until it is told or seen.
#[derive(Default)]
pub struct News {
    /// open questions: since when, and which phones know
    asked: HashMap<String, (Instant, HashSet<String>)>,
    /// conversations a phone wrote in: which phone, and when (epoch ms)
    wrote: HashMap<String, (String, u64)>,
    /// replies that ended: when, how the conversation stands since, and who may be told
    ended: Vec<(Instant, Value, Vec<String>)>,
    idle: Option<(Instant, Option<u64>)>,
}

impl News {
    /// Something waits here: looked at each second.
    pub fn any(&self) -> bool {
        !self.asked.is_empty() || !self.ended.is_empty()
    }

    /// `came`: when its message reached this computer.
    pub fn wrote(&mut self, c: &str, dev: &str, came: u64) {
        self.wrote.insert(c.into(), (dev.into(), came));
    }

    /// A conversation's brief is `new` now, and was `old`; `names`: what a phone may call it.
    pub fn changed(&mut self, old: &Value, new: &Value, names: &HashSet<String>, conf: &Value) {
        let Some(end) = new["ended_at"].as_u64().filter(|_| new["busy"] != true && new["ended_at"] != old["ended_at"]) else { return };
        // (a short reply can be over before a brief said that it runs: what a phone wrote before its end is answered by it)
        if old["busy"] != true && !names.iter().any(|n| self.wrote.get(n).is_some_and(|w| w.1 <= end)) {
            return;
        }
        let by: Vec<String> = names.iter().filter_map(|n| self.wrote.remove(n)).map(|w| w.0).collect();
        let who = phones(conf).filter(|p| p.2["done"] == true).map(|p| p.0.to_string());
        let who: Vec<String> = if by.is_empty() {
            if new["secs"].as_f64().unwrap_or(0.0) < LONG || self.at(Duration::ZERO) < Some(120) { return }
            who.collect()
        } else {
            who.filter(|d| by.contains(d)).collect()
        };
        self.ended.push((Instant::now(), new.clone(), who));
    }

    /// Seconds since someone used this computer; None: not known.
    fn at(&mut self, old: Duration) -> Option<u64> {
        if self.idle.is_none_or(|(t, _)| t.elapsed() > old) {
            self.idle = Some((Instant::now(), idle()));
        }
        self.idle.and_then(|(_, s)| s)
    }

    /// Tells what is due. `briefs`: each running conversation with its name; `looks`: how a phone stands to something that
    /// came then.
    pub fn tell(&mut self, base: &Path, conf: &Value, pc: &str, briefs: &[(Value, String)], looks: impl Fn(&str, Instant) -> Looks) {
        let due = self.due(conf, pc, briefs, looks);
        due.iter().for_each(|(devs, n)| drop(tell(base, conf, devs, n)));
    }

    fn due(&mut self, conf: &Value, pc: &str, briefs: &[(Value, String)], looks: impl Fn(&str, Instant) -> Looks) -> Vec<(Vec<String>, Note)> {
        let mut out = vec![];
        let asks: Vec<&(Value, String)> = briefs.iter().filter(|(b, _)| b["asking"]["id"].is_string()).collect();
        self.asked.retain(|id, _| asks.iter().any(|(b, _)| b["asking"]["id"] == id.as_str()));
        for (b, title) in &asks {
            let id = b["asking"]["id"].as_str().unwrap_or_default();
            let since = self.asked.entry(id.into()).or_insert_with(|| (Instant::now(), HashSet::new())).0;
            let secs = since.elapsed().as_secs() * if cfg!(debug_assertions) && std::env::var_os("TAZUNA_PHONE_IDLE").is_some() { 15 } else { 1 }; // (the check waits less)
            let left: Vec<String> = phones(conf).filter(|p| p.2["asks"] == true && !self.asked[id].1.contains(p.0)).map(|p| p.0.to_string()).collect();
            if secs < AWAY || left.is_empty() || secs < match self.at(Duration::from_secs(5)) { Some(s) if s < 60 => HERE, None => UNKNOWN, _ => AWAY } {
                continue;
            }
            let how: Vec<(String, Looks)> = left.into_iter().map(|d| (d.clone(), looks(&d, since))).filter(|(_, l)| *l != Looks::Maybe).collect();
            let who: Vec<String> = how.iter().filter(|(_, l)| *l == Looks::No).map(|(d, _)| d.clone()).collect();
            if let Some(a) = self.asked.get_mut(id) {
                a.1.extend(how.into_iter().map(|(d, _)| d));
            }
            if !who.is_empty() {
                let a = &b["asking"];
                let v = json!({"k": "ask", "tool": a["tool"], "q": a["questions"][0]["question"].as_str().or(a["notice"]["title"].as_str()).map(|q| short(q, 300)), "plan": a["plan"].is_string(), "page": a["page"]["kind"].as_str().map(|k| json!({"kind": k, "host": a["page"]["host"], "hosts": a["page"]["hosts"].as_array().map(|h| h.iter().take(12).collect::<Vec<_>>()), "why": a["page"]["why"]})), "what": short(a["what"].as_str().unwrap_or_default(), 300),
                    "t": short(title, 120), "c": name_of(b), "d": b["dir"], "n": asks.len(), "pc": pc});
                out.push((who, Note { v, about: format!("talk {}", name_of(b)), secs: 43_200, soon: true }));
            }
        }
        let open = asks.len();
        self.ended.retain_mut(|(at, b, who)| {
            // (its last words and its name come a moment after its end)
            if at.elapsed() < Duration::from_secs(1) {
                return true;
            }
            let how: Vec<(String, Looks)> = who.iter().map(|d| (d.clone(), looks(d, *at))).collect();
            *who = how.iter().filter(|(_, l)| *l == Looks::Maybe).map(|(d, _)| d.clone()).collect();
            let now: Vec<String> = how.into_iter().filter(|(_, l)| *l == Looks::No).map(|(d, _)| d).collect();
            if !now.is_empty() {
                let c = name_of(b);
                let title = briefs.iter().find(|(x, _)| name_of(x) == c).map_or("", |(_, t)| t);
                out.push((now, done(title, b["said"].as_str().unwrap_or_default(), b["ok"] == true, &c, b["dir"].as_str().unwrap_or_default(), Some(open), pc)));
            }
            !who.is_empty()
        });
        out
    }
}

fn name_of(b: &Value) -> String {
    b["id"].as_str().or(b["of"].as_str()).unwrap_or_default().to_string()
}

/// What runs out, as it stands: its name, how far (percent of a window, or the dollars left), when it starts again.
pub fn low(limits: Option<&Value>, accounts: &Value) -> Vec<(String, Value)> {
    let mut l = vec![];
    if let Some(b) = limits {
        l.push(("5 hours".to_string(), json!({"pct": b["limits"][0], "reset": b["limits_reset"]})));
        l.push(("This week".to_string(), json!({"pct": b["limits"][1]})));
    }
    let off = |p: &Value| accounts["untracked"].as_array().into_iter().flatten().any(|u| u == p);
    for c in accounts["credits"].as_array().into_iter().flatten().filter(|c| !off(&c["provider"])) {
        let name = c["provider"].as_str().unwrap_or_default().to_string();
        if c["max_used_pct"].is_number() {
            l.push((name, json!({"pct": c["max_used_pct"]})));
        } else if c["usd_left"].is_number() {
            l.push((name, json!({"left": c["usd_left"]})));
        }
    }
    l
}

/// How low: 0 not yet; 80, 95 of a window; 1 for a balance under $2.
fn level(v: &Value) -> u64 {
    match (v["pct"].as_f64(), v["left"].as_f64()) {
        (Some(p), _) => if p >= 95.0 { 95 } else if p >= 80.0 { 80 } else { 0 },
        (_, Some(d)) => (d < 2.0) as u64,
        _ => 0,
    }
}

/// Tells of what fell to a next level since it was told last; `kept` in phone.json. True: `kept` changed.
pub fn tell_low(base: &Path, conf: &Value, pc: &str, now: &[(String, Value)], kept: &mut Value, looks: impl Fn(&str) -> bool) -> bool {
    let (due, changed) = fell(pc, now, kept);
    let devs: Vec<String> = phones(conf).filter(|p| p.2["low"] == true && !looks(p.0)).map(|p| p.0.to_string()).collect();
    due.iter().for_each(|n| drop(tell(base, conf, &devs, n)));
    changed
}

fn fell(pc: &str, now: &[(String, Value)], kept: &mut Value) -> (Vec<Note>, bool) {
    let (mut due, was) = (vec![], kept.clone());
    for (name, v) in now {
        let (l, old) = (level(v), was[name].as_u64().unwrap_or(0));
        if l > old {
            due.push(Note { v: json!({"k": "low", "t": name, "pct": v["pct"], "left": v["left"], "reset": v["reset"], "pc": pc}), about: format!("low {name}"), secs: 3600, soon: false });
        }
        if l != old {
            kept[name] = json!(l);
        }
    }
    (due, *kept != was)
}

/// Seconds since a key was pressed or the mouse moved here.
fn idle() -> Option<u64> {
    if let Some(s) = std::env::var("TAZUNA_PHONE_IDLE").ok().filter(|_| cfg!(debug_assertions)) {
        return s.parse().ok();
    }
    #[cfg(target_os = "macos")]
    {
        let o = std::process::Command::new("ioreg").args(["-n", "IOHIDSystem", "-r", "-d", "1", "-k", "HIDIdleTime"]).stderr(std::process::Stdio::null()).output().ok()?;
        let t = String::from_utf8_lossy(&o.stdout);
        let n: u64 = t.split("\"HIDIdleTime\" = ").nth(1)?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
        Some(n / 1_000_000_000)
    }
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetLastInputInfo(info: *mut [u32; 2]) -> i32;
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetTickCount() -> u32;
        }
        let mut info = [8u32, 0];
        // SAFETY: fills those 8 bytes, whose first 4 say how many they are
        unsafe { (GetLastInputInfo(&mut info) != 0).then(|| (GetTickCount().wrapping_sub(info[1]) / 1000) as u64) }
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conf() -> Value {
        json!({"phones": [
            {"id": "a", "push": {"endpoint": "x"}, "want": {"asks": true, "done": true, "low": true}},
            {"id": "b", "push": {"endpoint": "x"}, "want": {"asks": false, "done": true, "low": false}},
            {"id": "c", "push": null, "want": {"asks": true, "done": true, "low": true}}]})
    }

    #[test]
    fn only_a_browsers_own_push_service_is_written_to() {
        for good in ["https://web.push.apple.com/QGuQyavXutnMH", "https://fcm.googleapis.com/fcm/send/x:y", "https://updates.push.services.mozilla.com/wpush/v2/x", "https://db5p.notify.windows.com/w/?token=x"] {
            assert!(good.starts_with(origin(good).unwrap()) && !origin(good).unwrap().ends_with('/'));
        }
        for bad in ["https://evil.com/push.apple.com", "https://push.apple.com.evil.com/", "https://evilpush.apple.com/", "http://web.push.apple.com/x", "https://x@push.apple.com:1/", "https://10.0.0.5:8443?.push.apple.com/x", "https://10.0.0.5#.push.apple.com/x", "https://10.0.0.5\\.push.apple.com/x", "https://a@evil.com/.push.apple.com", "file:///etc", "", "https://169.254.169.254/x"] {
            assert!(origin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn what_runs_out_is_told_once_a_level() {
        let mut kept = json!({});
        let mut at = |p: f64, usd: f64| {
            let now = low(Some(&json!({"limits": [p, 10.0], "limits_reset": 5})), &json!({"credits": [{"provider": "OpenRouter", "usd_left": usd}, {"provider": "Off", "usd_left": 0.1}, {"provider": "None"}], "untracked": ["Off"]}));
            fell("PC", &now, &mut kept).0.into_iter().map(|n| (n.v["t"].as_str().unwrap().to_string(), n.v["pct"].as_f64().or(n.v["left"].as_f64()).unwrap())).collect::<Vec<_>>()
        };
        assert_eq!(at(70.0, 9.0), []);
        assert_eq!(at(81.0, 9.0), [("5 hours".to_string(), 81.0)]);
        assert_eq!(at(90.0, 1.5), [("OpenRouter".to_string(), 1.5)]);
        assert_eq!(at(97.0, 1.2), [("5 hours".to_string(), 97.0)]);
        // it began again, and a balance was filled up
        assert_eq!(at(3.0, 20.0), []);
        assert_eq!(at(80.0, 0.0), [("5 hours".to_string(), 80.0), ("OpenRouter".to_string(), 0.0)]);
    }

    #[test]
    fn a_question_is_told_to_who_does_not_look_and_once() {
        let mut n = News { idle: Some((Instant::now(), Some(600))), ..News::default() };
        let b = |ask: Value| vec![(json!({"id": "s1", "ids": ["s1"], "dir": "/x", "asking": ask}), "The name".to_string())];
        let ask = json!({"id": "r1", "tool": "bash", "what": "ls"});
        assert!(n.due(&conf(), "PC", &b(ask.clone()), |_, _| Looks::No).is_empty() && n.any(), "not at once: it may be answered at the computer");
        n.asked.get_mut("r1").unwrap().0 = Instant::now().checked_sub(Duration::from_secs(13)).unwrap();
        assert!(n.due(&conf(), "PC", &b(ask.clone()), |_, _| Looks::Maybe).is_empty());
        let d = n.due(&conf(), "PC", &b(ask.clone()), |_, _| Looks::No);
        assert!(d.len() == 1 && d[0].0 == ["a"] && d[0].1.v["t"] == "The name" && d[0].1.v["c"] == "s1", "{d:?}");
        assert!(n.due(&conf(), "PC", &b(ask.clone()), |_, _| Looks::No).is_empty());
        // seen there: not told later either
        let next = json!({"id": "r2", "tool": "bash", "what": "ls"});
        n.due(&conf(), "PC", &b(next.clone()), |_, _| Looks::No);
        n.asked.get_mut("r2").unwrap().0 = Instant::now().checked_sub(Duration::from_secs(13)).unwrap();
        assert!(n.due(&conf(), "PC", &b(next.clone()), |_, _| Looks::Seen).is_empty() && n.due(&conf(), "PC", &b(next), |_, _| Looks::No).is_empty());
        // someone is at the computer: later
        n.idle = Some((Instant::now(), Some(3)));
        let third = json!({"id": "r3", "tool": "bash", "what": "ls"});
        n.due(&conf(), "PC", &b(third.clone()), |_, _| Looks::No);
        n.asked.get_mut("r3").unwrap().0 = Instant::now().checked_sub(Duration::from_secs(40)).unwrap();
        assert!(n.due(&conf(), "PC", &b(third), |_, _| Looks::No).is_empty());
        assert!(n.due(&conf(), "PC", &b(Value::Null), |_, _| Looks::No).is_empty() && !n.any());
    }

    #[test]
    fn a_reply_is_told_to_the_phone_that_asked() {
        let mut n = News::default();
        let names = HashSet::from(["s1".to_string()]);
        let (busy, done) = (json!({"id": "s1", "busy": true, "ended_at": 1}), json!({"id": "s1", "busy": false, "ended_at": 2, "ok": true, "said": "Fine.", "secs": 4, "dir": "/x"}));
        n.changed(&busy, &json!({"id": "s1", "busy": true, "ended_at": 2}), &names, &conf());
        n.changed(&json!({"id": "s1", "busy": false, "ended_at": 1}), &done, &names, &conf());
        n.changed(&busy, &done, &names, &conf());
        assert!(!n.any(), "short, and nobody asked for it from a phone");
        // over before a brief said that it runs: told too, and only what ended after it was written
        n.wrote("s1", "b", 3);
        n.changed(&json!({"id": "s1", "busy": false, "ended_at": 1}), &done, &names, &conf());
        assert!(!n.any(), "that one was over before");
        n.wrote("s1", "b", 2);
        n.changed(&json!({"id": "s1", "busy": false, "ended_at": 1}), &done, &names, &conf());
        assert!(n.ended.len() == 1 && n.wrote.is_empty());
        n.ended.clear();
        n.wrote("s1", "b", 1);
        n.changed(&busy, &done, &names, &conf());
        n.ended[0].0 = Instant::now().checked_sub(Duration::from_secs(2)).unwrap();
        let d = n.due(&conf(), "PC", &[(done.clone(), "The name".into())], |_, _| Looks::No);
        assert!(d.len() == 1 && d[0].0 == ["b"] && d[0].1.v["b"] == "Fine." && d[0].1.v["t"] == "The name" && !n.any(), "{d:?}");
    }
}
