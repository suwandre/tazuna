//! What is asked only when a model's sellers are browsed. The gateway's route preview: its own score of a seller on this
//! key, "$/answer". That is a question of 9 tokens with an answer of 400 at list price, plus $0.0002 a second of waiting,
//! over the chance of success (@antseed/node seller-health.js, 2026-12-29): waiting is 78% of it in the middle, nothing is
//! cached, and an agent's call costs something else. Never a billed price. And the public explorer's: `facts`.

use serde_json::{Value, json};
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// The eligible sellers' estimates by the exact id the picker pins, not by display name or rank: `costs`, the score, and
/// `waits`, what it is made of (`price`, `seconds`, `success`; `guess`: nobody reported this seller's speed). Keep full
/// precision for sorting. An absent price is not zero, and an unavailable preview must not prevent picking a seller.
fn estimates(preview: &Value, model: &str) -> Value {
    let (mut costs, mut waits) = (serde_json::Map::new(), serde_json::Map::new());
    if preview["model"] == model {
        for c in preview["candidates"].as_array().into_iter().flatten().filter(|c| c["eligible"] == true) {
            let Some(id) = c["peerId"].as_str().filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())) else { continue };
            if let Some(cost) = c["selection"]["expectedCostUsd"].as_f64().filter(|v| v.is_finite() && *v >= 0.0) {
                costs.insert(format!("{id}@{model}"), Value::from(cost));
            }
            let (of, n) = (&c["selection"], |v: &Value| v.as_f64().filter(|v| v.is_finite() && *v >= 0.0));
            if let Some(seconds) = n(&of["expectedSeconds"]) {
                let known = |own: &str, reported: &str| n(&of[own]).is_some() || n(&of["reported"][reported]).is_some();
                waits.insert(format!("{id}@{model}"), json!({"price": n(&of["expectedPriceUsd"]), "seconds": seconds, "success": n(&of["successRate"]),
                    "guess": !known("firstTokenMs", "firstTokenMsP50") || !known("tokensPerSecond", "tokensPerSecondP50")}));
            }
        }
    }
    json!({"costs": costs, "waits": waits})
}

/// The console accepts a gateway key through its API-key sign-in, NOT as an admin bearer token. A fresh key-only
/// session for this lookup, no redirects and no cookies from the browser. Log it out even on a failed preview. Neither
/// the key, cookies, policy nor the response body goes to the UI, a recording, or the model cache.
fn preview(url: &str, key: &str, model: &str) -> Option<Value> {
    let api = format!("{}/console/api", url.strip_suffix("/v1")?);
    let http: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(Duration::from_secs(5))).build().into();
    let post = |path: &str| http.post(format!("{api}/auth/{path}")).header("x-antseed-console", "1").header("Content-Type", "application/json");
    let login = post("api-key").send(json!({"key": key.trim()}).to_string()).ok()?;
    if !login.status().is_success() { return None; }
    let cookie = login.headers().get_all("set-cookie").iter().filter_map(|h| h.to_str().ok()?.split(';').next())
        .find(|s| s.strip_prefix("antseed_console=").is_some_and(|v| !v.is_empty()))?.to_owned();
    drop(login);
    let result = (|| {
        let mut r = http.get(format!("{api}/route-preview")).query("model", model).header("Cookie", &cookie).call().ok()?;
        if !r.status().is_success() { return None; }
        let body = r.body_mut().with_config().limit(2 << 20).read_to_string().ok()?;
        Some(estimates(&serde_json::from_str(&body).ok()?, model))
    })();
    let _ = post("logout").header("Cookie", &cookie).send("{}");
    result
}

/// Off the screen thread. Reopening the menu should not sign in again each time (the gateway limits sign-ins).
/// Keep only recent scores, scoped to this process, gateway, key and model. No lookup of a URL supplied by the UI.
pub(crate) fn costs(url: &str, model: &str) -> Value {
    use std::hash::{Hash, Hasher};
    use std::sync::Mutex;
    static RECENT: Mutex<Vec<(u64, Instant, Value)>> = Mutex::new(Vec::new());
    if url != super::antseed_url() || model.is_empty() { return Value::Null; }
    let Some(key) = super::key("ANTSEED_API_KEY") else { return Value::Null };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (url, &key, model).hash(&mut h);
    let id = h.finish();
    let Ok(mut recent) = RECENT.lock() else { return Value::Null };
    recent.retain(|(_, at, _)| at.elapsed().as_secs() < 60);
    if let Some((_, _, costs)) = recent.iter().find(|(k, ..)| *k == id) { return costs.clone(); }
    let costs = preview(url, &key, model).unwrap_or_default();
    if recent.len() >= 8 { recent.remove(0); }
    recent.push((id, Instant::now(), costs.clone()));
    costs
}

/// Antseed's public explorer. Two things of a seller are only here: whether auditors found that it serves the model it
/// names, and how much of its buyers' input came from its cache. Asked when a model's sellers are browsed, without a key:
/// it learns which model and which sellers, nothing of the user's.
const SCAN: &str = "https://antscan.co/api";
const FACTS_FILE: &str = "antseed-sellers.json";
/// Verdicts change with an audit, cache rates slowly (seven days of use): a menu opened again asks nothing.
const CHECKS_FOR: u64 = 3600;
const USE_FOR: u64 = 12 * 3600;
const USE_DAYS: u64 = 7;
/// Fewer calls, or short ones, say nothing of an agent's: providers cache no prompt under about 1,000 tokens, and a seller
/// with 4,402 calls of 1K showed 7% (GPT-6.2 Sol, 2026-12-29).
const ENOUGH_CALLS: u64 = 20;
const AGENT_INPUT: u64 = 10_000;
/// How often the cache rates that came in are told.
const EVERY: Duration = Duration::from_millis(400);

/// A page of the explorer; Null where it has none (404: a model nobody audits). None: no answer, what is kept stays.
fn scan(http: &ureq::Agent, url: &str) -> Option<Value> {
    let mut r = http.get(url).header("Accept-Encoding", "gzip").call().ok()?;
    if r.status().as_u16() == 404 { return Some(Value::Null); }
    if !r.status().is_success() { return None; }
    let gz = r.headers().get("content-encoding").is_some_and(|v| v == "gzip");
    let b = r.body_mut().with_config().limit(16 << 20).read_to_vec().ok()?;
    serde_json::from_slice(&if gz { super::gunzip(&b)? } else { b }).ok()
}

/// What a row says: the seller's `state`; whether a "diff" is of the `model` or only of how it counts `tokens` (the
/// questions passed: 4 of 49 on 2026-12-29); how many test answers were `wrong` of those `asked`, how many the real model
/// gets wrong at most (`usual`), and when (`at`). No numbers where the last audit is not the one that counts.
fn verdict(r: &Value) -> Value {
    let (state, last) = (&r["state"], &r["latestAudit"]);
    let said = &last["published"];
    let counts = matches!((state.as_str(), said["verdict"].as_str()), (Some("verified"), Some("SAME")) | (Some("diff"), Some("DIFF")));
    let stats = if said["decision"]["stats"].is_object() { &said["decision"]["stats"] } else { &said["stats"] };
    let n = |v: &Value| v.as_u64().or_else(|| v.as_str()?.parse().ok());
    let tested = counts.then(|| Some((n(&stats["targetTotal"]).filter(|n| *n > 0)?, n(&stats["targetHamming"])?, stats["p0Cp99"].as_f64()?))).flatten();
    json!({"state": state, "of": (state == "diff").then_some(if counts && said["questionsVerdict"] == "SAME" { "tokens" } else { "model" }),
        "asked": tested.map(|t| t.0), "wrong": tested.map(|t| t.1), "usual": tested.map(|t| (t.0 as f64 * t.2).floor() as u64), "at": n(&last["timestamp"])})
}

/// A model's audits as each seller's `verdict`, by peer id. A row names its seller's address, which is the peer id; where
/// that is empty the audited peer stands in, never over a row with the address.
fn states(page: &Value) -> Value {
    let id = |v: &Value| v.as_str().map(|s| s.trim_start_matches("0x").to_lowercase()).filter(|s| s.len() == 40);
    let mut of = serde_json::Map::new();
    let rows = || page["audited"].as_array().into_iter().flatten().filter(|r| r["state"].is_string());
    for r in rows() {
        if let Some(peer) = id(&r["sellerAddress"]) { of.insert(peer, verdict(r)); }
    }
    for r in rows().filter(|r| id(&r["sellerAddress"]).is_none()) {
        if let Some(peer) = id(&r["latestAudit"]["published"]["peerId"]) { of.entry(peer).or_insert_with(|| verdict(r)); }
    }
    Value::Object(of)
}

/// A seller's settled use, by model: calls, input tokens, how many of those were cached (input counts them too).
fn used(page: &Value) -> Value {
    let n = |v: &Value| v.as_u64().or_else(|| v.as_str()?.parse().ok());
    let row = |r: &Value| Some((r["name"].as_str()?.to_lowercase(), json!([n(&r["requestCount"])?, n(&r["inputTokens"])?, n(&r["cachedInputTokens"])?])));
    Value::Object(page["models"].as_array().into_iter().flatten().filter_map(row).collect())
}

/// What is known of a model's sellers, by the id that pins each: `check` ("same", "diff", or "tokens" where only the count
/// of tokens is off; none: no live verdict), the `audit` it is from (`verdict`; none: never asked), `cached`
/// (the share of input its cache served, with the `calls` it is from; none: too little to tell) and `per_m`, what an
/// agent's call costs there per million input tokens (`per_call_at`). A seller without a rate is taken to have the
/// middle one of the others (`guess`), or the picker's own order would favour whoever nobody has used. While they are asked
/// for: `waits`, the sellers still to answer (`pending` where nothing older is kept), and `rates`, how many of `all` have.
fn known(kept: &Value, m: &Value, model: &str, waits: &HashSet<&str>, all: usize) -> Value {
    let names = names(m);
    let rate = |peer: &str| {
        let of = &kept["use"][peer]["models"];
        let [calls, input, cached] = [0, 1, 2].map(|i| names.iter().filter_map(|n| of[n][i].as_u64()).sum::<u64>());
        (calls >= ENOUGH_CALLS && input / calls >= AGENT_INPUT && cached <= input).then(|| (cached as f64 / input as f64, calls))
    };
    let peers = || m["peers"].as_array().into_iter().flatten().filter_map(|p| Some((p["peerId"].as_str()?, p)));
    let mut rates: Vec<f64> = peers().filter_map(|(id, _)| Some(rate(id)?.0)).collect();
    rates.sort_by(f64::total_cmp);
    let usual = if rates.len() >= 3 { rates[rates.len() / 2] } else { super::USUAL_CACHED };
    let checks = &kept["checks"][model];
    let sellers: serde_json::Map<String, Value> = peers().map(|(id, p)| {
        let (r, price) = (rate(id), |k: &str| p[k].as_f64().filter(|x| super::price_ok(*x)));
        let per_m = price("inputUsdPerMillion").zip(price("outputUsdPerMillion"))
            .map(|(i, o)| super::per_call_at(r.map_or(usual, |r| r.0), i, o, super::antseed_cached(p).unwrap_or(i)));
        let audit = &checks["sellers"][id];
        let check = match audit["state"].as_str() { Some("verified") => Some("same"), Some("diff") => Some(if audit["of"] == "tokens" { "tokens" } else { "diff" }), _ => None };
        (format!("{id}@{model}"), json!({"check": check, "audit": audit, "cached": r.map(|r| r.0), "calls": r.map(|r| r.1), "per_m": per_m, "guess": r.is_none(),
            "pending": waits.contains(id) && kept["use"][id].is_null()}))
    }).collect();
    json!({"sellers": sellers, "audited": checks["audited"], "rates": (all > 0).then(|| [all - waits.len(), all])})
}

/// The names a model goes by, its id first.
fn names(m: &Value) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for n in std::iter::once(&m["id"]).chain(m["aliases"].as_array().into_iter().flatten()).filter_map(Value::as_str) {
        let n = n.to_lowercase();
        if !names.contains(&n) { names.push(n); }
    }
    names
}

/// What the explorer says of the sellers of `model`. `say` is told what is kept at once, then the checks and the cache
/// rates as they come (a call a seller, eight at a time, the cheapest first: 7 to 15 s for 49 the first time); true with the
/// last. Off the screen thread.
pub(crate) fn facts(url: &str, model: &str, say: &mut dyn FnMut(Value, bool)) {
    let list = || serde_json::from_str::<Value>(&std::fs::read_to_string(crate::labels::dir().ok()?.join(super::ANTSEED_FILE)).ok()?).ok();
    let (Ok(dir), Some(list), true) = (crate::labels::dir(), list(), url == super::antseed_url()) else { return say(Value::Null, true) };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    facts_from(SCAN, &dir, &list, model, now, say);
}

fn facts_from(at: &str, dir: &std::path::Path, list: &Value, model: &str, now: u64, say: &mut dyn FnMut(Value, bool)) {
    use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}, mpsc};
    // two menus at once: the second finds what the first fetched
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(m) = list["data"].as_array().into_iter().flatten().find(|m| names(m).iter().any(|n| *n == model.to_lowercase())) else { return say(Value::Null, true) };
    let read = || std::fs::read_to_string(dir.join(FACTS_FILE)).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    let mut kept = read();
    let fresh = |v: &Value, secs: u64| v["at"].as_u64().is_some_and(|t| now.saturating_sub(t) < secs);
    let mut old: Vec<&str> = m["peers"].as_array().into_iter().flatten().filter_map(|p| p["peerId"].as_str())
        .filter(|id| id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()) && !fresh(&kept["use"][*id], USE_FOR)).collect();
    let check = !fresh(&kept["checks"][model], CHECKS_FOR);
    let done = |kept: &Value| known(kept, m, model, &HashSet::new(), 0);
    if old.is_empty() && !check { return say(done(&kept), true); }
    // the cheapest first, as far as list prices tell: the top of the list is what one looks at
    let guess = done(&kept);
    let cost = |id: &str| guess["sellers"][format!("{id}@{model}")]["per_m"].as_f64().unwrap_or(f64::INFINITY);
    old.sort_by(|a, b| cost(a).total_cmp(&cost(b)));
    let mut waits: HashSet<&str> = old.iter().copied().collect();
    say(known(&kept, m, model, &waits, old.len()), false);
    let http: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).timeout_global(Some(Duration::from_secs(12))).build().into();
    let (next, until, to) = (AtomicUsize::new(0), Instant::now() + Duration::from_secs(25), now / 3600 * 3600);
    let (mut checked, mut got, all_of) = (None, Vec::new(), old.len());
    std::thread::scope(|s| {
        let (tx, rx) = mpsc::channel();
        for _ in 0..old.len().min(8) {
            let tx = tx.clone();
            let (next, old, http) = (&next, &old, &http);
            s.spawn(move || while let Some(id) = old.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| Instant::now() < until) {
                let v = scan(http, &format!("{at}/sellers/0x{id}/model-usage?from={}&to={to}", to.saturating_sub(USE_DAYS * 86400)));
                let _ = tx.send((Some(*id), v.map(|v| json!({"at": now, "models": used(&v)}))));
            });
        }
        if check {
            let http = &http;
            s.spawn(move || {
                // audited under one of its names, if at all; an answer for each is needed to say it is not
                let mut all = true;
                let page = names(m).iter().filter(|n| n.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))).take(6).find_map(|n| {
                    let v = scan(http, &format!("{at}/verifications/models/{n}"));
                    all &= v.is_some();
                    v.filter(|v| v["audited"].is_array())
                });
                let said = (page.is_some() || all).then(|| json!({"at": now, "audited": page.is_some(), "sellers": page.as_ref().map_or(json!({}), states)}));
                let _ = tx.send((None, said));
            });
        } else { drop(tx); }
        // each seller as it comes, told a few times a second; the checks at once
        let (mut last, mut news) = (Instant::now(), false);
        loop {
            let one = if news { rx.recv_timeout(EVERY.saturating_sub(last.elapsed())) } else { rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected) };
            let mut now = false;
            match one {
                Ok((Some(id), v)) => {
                    waits.remove(id);
                    if let Some(v) = v { kept["use"][id] = v.clone(); got.push((id, v)); }
                    news = true;
                }
                Ok((None, Some(v))) => { kept["checks"][model] = v.clone(); (checked, now) = (Some(v), true); }
                Ok((None, None)) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if now || (news && last.elapsed() >= EVERY) {
                say(known(&kept, m, model, &waits, all_of), false);
                (last, news) = (Instant::now(), false);
            }
        }
    });
    // (another tazuna may have written meanwhile; a month without a look is forgotten)
    let mut all = read();
    if let Some(v) = checked { all["checks"][model] = v; }
    for (id, v) in got { all["use"][id] = v; }
    for part in ["checks", "use"] {
        if let Some(of) = all[part].as_object_mut() { of.retain(|_, v| fresh(v, 30 * 86400)); }
    }
    let tmp = dir.join(format!("{FACTS_FILE}.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, all.to_string()).is_ok() { let _ = std::fs::rename(&tmp, dir.join(FACTS_FILE)); }
    say(done(&all), true);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The explorer as a stand-in: answers by path until it is asked for `/end`, and tells what it was asked.
    fn explorer(answer: impl Fn(&str) -> (u16, String) + Send + 'static) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        (at, std::thread::spawn(move || {
            let mut asked = vec![];
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let lines: Vec<_> = BufReader::new(&stream).lines().map(Result::unwrap).take_while(|s| !s.is_empty()).collect();
                let Some(path) = lines.first().and_then(|l| l.split(' ').nth(1)).map(String::from) else { continue };
                if path == "/end" { break; }
                assert!(!lines.iter().any(|l| l.to_lowercase().starts_with("authorization") || l.to_lowercase().starts_with("cookie")), "no key goes there");
                let (code, text) = answer(&path);
                asked.push(path);
                write!(stream, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
            }
            asked
        }))
    }

    fn end(at: &str) {
        use std::io::Write;
        std::net::TcpStream::connect(at.trim_start_matches("http://")).unwrap().write_all(b"GET /end HTTP/1.1\r\n\r\n").unwrap();
    }

    fn sellers(n: usize) -> Value {
        let peers: Vec<Value> = (0..n).map(|i| json!({"peerId": format!("{i:040x}"), "inputUsdPerMillion": 1.0, "outputUsdPerMillion": 2.0, "cachedInputUsdPerMillion": 0.1})).collect();
        json!({"data": [{"id": "gpt-6.2-sol", "aliases": ["gpt-6-2-sol", "GPT-6.2-Sol"], "peers": peers}]})
    }

    #[test]
    fn a_seller_is_told_by_its_address_then_by_the_audited_peer_and_only_a_live_verdict_counts() {
        let [a, b, c, d, e] = ['a', 'b', 'c', 'd', 'e'].map(|x| x.to_string().repeat(40));
        let row = |addr: Value, peer: &str, state: &str| json!({"sellerAddress": addr, "state": state, "latestAudit": {"published": {"peerId": peer}}});
        // (attacompute.ai's audits name a peer it no longer is: the address wins, and another's row never takes its place)
        let of = states(&json!({"audited": [row(Value::Null, &a, "diff"), row(json!(format!("0x{}", a.to_uppercase())), &b, "verified"), row(Value::Null, &c, "diff"),
            row(Value::Null, &d, "expired"), row(Value::Null, &e, "unconfirmed"), row(Value::Null, "short", "verified")]}));
        assert_eq!([&a, &b, &c, &d, &e].map(|p| of[p]["state"].as_str()), [Some("verified"), None, Some("diff"), Some("expired"), Some("unconfirmed")]);
        let peers = [&a, &b, &c, &d, &e].map(|p| json!({"peerId": p}));
        let m = json!({"id": "m", "peers": peers});
        let got = known(&json!({"checks": {"m": {"audited": true, "sellers": of}}}), &m, "m", &HashSet::new(), 0);
        assert_eq!([&a, &b, &c, &d, &e].map(|p| got["sellers"][format!("{p}@m")]["check"].as_str()), [Some("same"), None, Some("diff"), None, None]);
        assert_eq!((got["audited"].as_bool(), got["sellers"][format!("{a}@m")]["per_m"].is_null()), (Some(true), true), "no price: no estimate");
    }

    #[test]
    fn a_verdict_says_what_was_off_and_by_how_much() {
        let row = |state: &str, verdict: &str, questions: &str, more: Value| {
            let mut said = json!({"verdict": verdict, "questionsVerdict": questions, "stats": {"targetTotal": 100, "targetHamming": 1, "p0Cp99": 0.0645}});
            for (k, v) in more.as_object().unwrap() { said[k] = v.clone(); }
            verdict_of(json!({"state": state, "latestAudit": {"timestamp": "1798413423", "published": said}}))
        };
        fn verdict_of(r: Value) -> Value { verdict(&r) }
        assert_eq!(row("verified", "SAME", "SAME", json!({})), json!({"state": "verified", "of": null, "asked": 100, "wrong": 1, "usual": 6, "at": 1798413423}));
        // a close call is decided on all its questions, not the first hundred
        let more = json!({"decision": {"stats": {"targetTotal": 220, "targetHamming": 36, "p0Cp99": 0.0649}}});
        assert_eq!(row("diff", "DIFF", "DIFF", more), json!({"state": "diff", "of": "model", "asked": 220, "wrong": 36, "usual": 14, "at": 1798413423}));
        // the questions passed, its count of the input did not
        assert_eq!(row("diff", "DIFF", "SAME", json!({}))["of"], "tokens");
        // the last audit is not the one that counts: its numbers would contradict the verdict
        let other = row("verified", "UNDETERMINED", "UNDETERMINED", json!({}));
        assert_eq!((other["state"].as_str(), other["asked"].is_null()), (Some("verified"), true));
        assert_eq!(verdict(&json!({"state": "diff"})), json!({"state": "diff", "of": "model", "asked": null, "wrong": null, "usual": null, "at": null}));
        let m = json!({"id": "m", "peers": [{"peerId": "a".repeat(40)}]});
        let got = known(&json!({"checks": {"m": {"sellers": {"a".repeat(40): row("diff", "DIFF", "SAME", json!({}))}}}}), &m, "m", &HashSet::new(), 0);
        assert_eq!(got["sellers"][format!("{}@m", "a".repeat(40))]["check"], "tokens");
    }

    #[test]
    fn a_cache_rate_needs_calls_of_an_agents_size_and_the_rest_are_taken_at_the_middle_one() {
        let list = sellers(7);
        let use_of = |v: [u64; 3]| json!({"at": 1, "models": {"gpt-6.2-sol": v}});
        let mut uses = serde_json::Map::new();
        for (i, v) in [[100, 10_000_000, 9_500_000], [50, 1_000_000, 500_000], [20, 200_000, 140_000], [19, 1_900_000, 1_900_000], [4402, 4_402_000, 300_000], [30, 600_000, 700_000]].into_iter().enumerate() {
            uses.insert(format!("{i:040x}"), use_of(v));
        }
        // (one model under two of its names is one count)
        uses[&format!("{:040x}", 1)]["models"]["gpt-6-2-sol"] = json!([50, 1_000_000, 700_000]);
        let got = known(&json!({"use": uses}), &list["data"][0], "gpt-6.2-sol", &HashSet::new(), 0);
        let of = |i: usize| &got["sellers"][format!("{i:040x}@gpt-6.2-sol")];
        assert_eq!([0, 1, 2, 3, 4, 5, 6].map(|i| of(i)["cached"].as_f64()), [Some(0.95), Some(0.6), Some(0.7), None, None, None, None], "too few, too short, more cached than sent, none");
        assert_eq!((of(1)["calls"].as_u64(), of(0)["guess"].as_bool(), of(6)["guess"].as_bool()), (Some(100), Some(false), Some(true)));
        let near = |i: usize, want: f64| assert!((of(i)["per_m"].as_f64().unwrap() - want).abs() < 1e-9, "{i}: {}", of(i));
        near(0, 0.05 + 0.095 + 0.007);
        near(6, 0.3 + 0.07 + 0.007);
        // two rates are no middle: the share tazuna's own runs had
        let few = known(&json!({"use": {format!("{:040x}", 0): use_of([100, 10_000_000, 5_000_000])}}), &list["data"][0], "gpt-6.2-sol", &HashSet::new(), 0);
        assert!((few["sellers"][format!("{:040x}@gpt-6.2-sol", 6)]["per_m"].as_f64().unwrap() - (0.02 + 0.098 + 0.007)).abs() < 1e-9);
    }

    #[test]
    fn facts_come_in_steps_are_kept_and_outlive_an_explorer_that_is_gone() {
        let dir = std::env::temp_dir().join(format!("tazuna-antseed-facts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let list = sellers(12);
        let one = format!("{:040x}", 1);
        let page = json!({"audited": [{"sellerAddress": format!("0x{one}"), "state": "verified"}]}).to_string();
        let usage = json!({"models": [{"name": "GPT-6.2-sol", "requestCount": "40", "inputTokens": "4000000", "cachedInputTokens": "3000000"}, {"name": null, "requestCount": "1"}]}).to_string();
        let bad = format!("{:040x}", 2);
        let (at, asked) = explorer(move |p| if p.contains("/verifications/") { if p.ends_with("/gpt-6-2-sol") { (200, page.clone()) } else { (404, "{}".into()) } }
            else if p.contains(&bad) { (503, "down".into()) } else { (200, usage.clone()) });
        let mut told = vec![];
        facts_from(&at, &dir, &list, "gpt-6.2-sol", 1_000_000, &mut |v, last| told.push((v, last)));
        let first = told.len();
        let (start, end_of) = (&told[0], &told[first - 1]);
        assert!(first >= 3 && start.0["audited"].is_null() && told[1..].iter().any(|t| t.0["audited"] == true && !t.1), "{told:?}");
        assert_eq!(told.iter().filter(|t| t.1).count(), 1, "one last");
        let of = |v: &Value, i: usize, k: &str| v["sellers"][format!("{i:040x}@gpt-6.2-sol")][k].clone();
        // on their way: said so, with how far it is; at the end nobody is waited for, not even who never answered
        assert_eq!((of(&start.0, 1, "pending"), &start.0["rates"]), (json!(true), &json!([0, 12])));
        assert_eq!((of(&end_of.0, 1, "pending"), of(&end_of.0, 2, "pending"), &end_of.0["rates"]), (json!(false), json!(false), &Value::Null));
        assert_eq!((of(&end_of.0, 1, "check"), of(&end_of.0, 1, "cached"), of(&end_of.0, 2, "cached")), (json!("same"), json!(0.75), Value::Null));
        // opened again: only what did not answer is asked for
        facts_from(&at, &dir, &list, "gpt-6.2-sol", 1_000_060, &mut |v, last| told.push((v, last)));
        assert!(told.len() >= first + 2 && told[first..].iter().all(|t| of(&t.0, 1, "cached") == json!(0.75) && of(&t.0, 1, "pending") == false));
        assert_eq!((of(&told[first].0, 2, "pending"), &told[first].0["rates"]), (json!(true), &json!([0, 1])));
        end(&at);
        let asked = asked.join().unwrap();
        let of_use = asked.iter().filter(|p| p.contains("model-usage")).count();
        assert_eq!((of_use, asked.len() - of_use), (13, 2), "{asked:?}");
        assert!(asked.iter().filter(|p| p.contains("model-usage")).all(|p| p.ends_with("from=392400&to=997200")), "whole hours: {asked:?}");
        // a day later nothing answers: what was known is still told
        facts_from(&at, &dir, &list, "gpt-6.2-sol", 1_090_000, &mut |v, last| told.push((v, last)));
        let (v, last) = told.last().unwrap();
        assert_eq!((*last, of(v, 1, "check"), of(v, 1, "cached")), (true, json!("same"), json!(0.75)));
        facts_from(&at, &dir, &list, "another", 1_090_000, &mut |v, last| told.push((v, last)));
        assert_eq!(told.last().unwrap(), &(Value::Null, true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rates_are_told_as_they_come_the_cheapest_first() {
        let dir = std::env::temp_dir().join(format!("tazuna-antseed-steps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // twelve sellers, the last the cheapest; each answer takes 100 ms, one at a time
        let mut list = sellers(12);
        for (i, p) in list["data"][0]["peers"].as_array_mut().unwrap().iter_mut().enumerate() { p["cachedInputUsdPerMillion"] = json!(1.0 - i as f64 * 0.05); }
        let usage = json!({"models": [{"name": "gpt-6.2-sol", "requestCount": "40", "inputTokens": "4000000", "cachedInputTokens": "3000000"}]}).to_string();
        let (at, asked) = explorer(move |p| { std::thread::sleep(Duration::from_millis(100)); if p.contains("/verifications/") { (404, "{}".into()) } else { (200, usage.clone()) } });
        let mut told = vec![];
        facts_from(&at, &dir, &list, "gpt-6.2-sol", 1_000_000, &mut |v, last| told.push((v, last)));
        end(&at);
        let have: Vec<u64> = told.iter().filter_map(|t| t.0["rates"][0].as_u64()).collect();
        assert!(have.len() >= 3 && have[0] == 0 && have.is_sorted() && have.iter().any(|n| (1..12).contains(n)), "{have:?}");
        for (v, _) in told.iter().filter(|t| !t.1) {
            let waits = v["sellers"].as_object().unwrap().values().filter(|s| s["pending"] == true).count() as u64;
            assert_eq!(v["rates"][0].as_u64().unwrap() + waits, 12);
        }
        let first: Vec<String> = asked.join().unwrap().into_iter().filter(|p| p.contains("model-usage")).take(8).collect();
        assert!((4..12).all(|i| first.iter().any(|p| p.contains(&format!("{i:040x}")))), "the eight cheapest: {first:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn estimates_only_match_the_requested_model_and_eligible_peer() {
        let peer = |id: &str, cost: Value, eligible| json!({"peerId": id.repeat(40), "displayName": "same", "eligible": eligible,
            "selection": {"expectedCostUsd": cost, "expectedPriceUsd": 0.01, "expectedSeconds": if id == "b" { Value::Null } else { json!(6.2) }, "successRate": 0.95,
                "firstTokenMs": null, "tokensPerSecond": 50, "reported": if id == "a" { json!({"firstTokenMsP50": 125}) } else { Value::Null }}});
        let reply = json!({"model": "m", "candidates": [peer("a", json!(0.000223), true), peer("b", json!(0), true),
            peer("c", Value::Null, true), peer("d", json!(0.1), false), peer("e", json!(-1), true), peer("x", json!(3), true)]});
        let (got, at) = (estimates(&reply, "m"), |id: &str| format!("{}@m", id.repeat(40)));
        assert_eq!(got["costs"], json!({at("a"): 0.000223, at("b"): 0.0}));
        assert_eq!(got["waits"][at("a")], json!({"price": 0.01, "seconds": 6.2, "success": 0.95, "guess": false}));
        assert_eq!((got["waits"][at("b")].is_null(), got["waits"][at("c")]["guess"].as_bool(), got["waits"][at("d")].is_null()), (true, Some(true), true), "no time, a speed nobody reported, not eligible");
        assert_eq!(estimates(&reply, "another"), json!({"costs": {}, "waits": {}}));
    }

    #[test]
    fn a_preview_uses_a_key_session_and_logs_out_even_on_failure() {
        use std::io::{BufRead, BufReader, Read, Write};
        for (status, body) in [(200, r#"{"model":"a&b","candidates":[]}"#), (200, "not json"), (503, "down")] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let url = format!("http://{addr}/gateway/v1");
            let done = std::thread::spawn(move || {
                for (i, path) in ["POST /gateway/console/api/auth/api-key", "GET /gateway/console/api/route-preview?model=a%26b", "POST /gateway/console/api/auth/logout"].iter().enumerate() {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut r = BufReader::new(&stream);
                    let lines: Vec<_> = r.by_ref().lines().map(Result::unwrap).take_while(|s| !s.is_empty()).collect();
                    assert!(lines[0].starts_with(path), "{}", lines[0]);
                    let headers = lines.join("\n").to_lowercase();
                    assert!(!headers.contains("authorization:"));
                    assert_eq!(headers.contains("cookie: antseed_console=standin"), i != 0);
                    assert_eq!(headers.contains("x-antseed-console: 1"), i != 1);
                    let len = headers.lines().find_map(|s| s.strip_prefix("content-length: ")).and_then(|n| n.parse().ok()).unwrap_or(0);
                    let mut data = vec![0; len];
                    r.read_exact(&mut data).unwrap();
                    if i == 0 { assert_eq!(serde_json::from_slice::<Value>(&data).unwrap(), json!({"key":"example"})); }
                    let cookies = if i == 0 { "Set-Cookie: other=no\r\nSet-Cookie: antseed_console=standin; Path=/console; HttpOnly\r\n" } else { "" };
                    let (code, text) = if i == 1 { (status, body) } else { (200, "{}") };
                    write!(stream, "HTTP/1.1 {code} X\r\n{cookies}Content-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
                }
            });
            let result = preview(&url, "example", "a&b");
            // Wake the fixture if the lookup stopped early (e.g. forgot to sign out).
            let _ = std::net::TcpStream::connect(addr);
            done.join().unwrap();
            assert_eq!(result, (status == 200 && body.starts_with('{')).then(|| json!({"costs": {}, "waits": {}})));
        }
    }
}
