//! What is asked only when a model's sellers are browsed. The gateway's route preview: its own score of a seller on this
//! key, "$/answer". That is a question of 9 tokens with an answer of 400 at list price, plus $0.0002 a second of waiting,
//! over the chance of success (@antseed/node seller-health.js, 2026-12-29): waiting is 78% of it in the middle, nothing is
//! cached, and an agent's call costs something else. Never a billed price. And the public explorer's: `facts`.

use serde_json::{Value, json};
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// The eligible sellers' estimates by the exact id the picker pins, not by display name or rank: `costs`, the score, and
/// `waits`, what it is made of (`price`, `seconds`, `success`; `first_ms`, as this gateway measured it; `own`: when its own
/// calls there last worked and failed). Keep full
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
                let own = ["lastSuccessAt", "lastFailureAt"].map(|k| n(&of[k]));
                waits.insert(format!("{id}@{model}"), json!({"price": n(&of["expectedPriceUsd"]), "seconds": seconds, "success": n(&of["successRate"]),
                    "first_ms": n(&of["firstTokenMs"]),
                    "own": own.iter().any(Option::is_some).then(|| json!({"worked": own[0], "failed": own[1]}))}));
            }
        }
    }
    json!({"costs": costs, "waits": waits})
}

/// How fast the user's own calls there were, by seller: `tps`, their tokens over their whole time, from the gateway's log of
/// each call's start and end; with how many `calls` (fewer than five tell little, and so do short ones, nearly all wait: 8
/// calls of 27 tokens made 3 a second of a seller whose answers have 175 and come at about 47). Antseed's own tokens a second divide by
/// the time after the first token alone, so an answer that a seller holds back and sends in one go shows thousands: 36% of
/// 2,026 real calls over 300, up to 147,250, where the fastest was 402 (2026-12-31).
fn own_speeds(log: &Value, model: &str) -> serde_json::Map<String, Value> {
    let mut of = std::collections::BTreeMap::<&str, [u64; 3]>::new();
    for r in log["requests"].as_array().into_iter().flatten() {
        let asked = r["model"].as_str().unwrap_or("").rsplit(['@', '/']).next().unwrap_or("");
        let (Some(peer), Some(from), Some(to), Some(out)) = (r["sellerPeerId"].as_str(), r["startedAt"].as_u64(), r["finishedAt"].as_u64(), r["outputTokens"].as_u64()) else { continue };
        if !asked.eq_ignore_ascii_case(model) || to <= from || out < OWN_LONG { continue; }
        let s = of.entry(peer).or_default();
        *s = [s[0] + 1, s[1] + out, s[2] + to - from];
    }
    of.into_iter().filter(|(_, s)| s[0] >= OWN_CALLS).map(|(id, [calls, out, ms])| (id.to_string(), json!({"tps": out as f64 * 1000.0 / ms as f64, "calls": calls}))).collect()
}
/// Answers shorter than this say little of a speed (Antseed's own limit too), and so do fewer calls.
const SPOKEN: u64 = 20;
const OWN_CALLS: u64 = 5;
const OWN_LONG: u64 = 150;

/// The console accepts a gateway key through its API-key sign-in, NOT as an admin bearer token. A fresh key-only
/// session for this lookup, no redirects and no cookies from the browser. Log it out even on a failed preview. Neither
/// the key, cookies, policy nor the response body goes to the UI, a recording, or the model cache. A gateway elsewhere took
/// 4.6 s for the sign-in and up to 8.5 s for a preview (2026-12-30; at 5 s a call the menu often had nothing).
fn preview(url: &str, key: &str, model: &str) -> Option<Value> {
    let api = format!("{}/console/api", url.strip_suffix("/v1")?);
    let http: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(Duration::from_secs(20))).build().into();
    let post = |path: &str| http.post(format!("{api}/auth/{path}")).header("x-antseed-console", "1").header("Content-Type", "application/json");
    let login = post("api-key").send(json!({"key": key.trim()}).to_string()).ok()?;
    if !login.status().is_success() { return None; }
    let cookie = login.headers().get_all("set-cookie").iter().filter_map(|h| h.to_str().ok()?.split(';').next())
        .find(|s| s.strip_prefix("antseed_console=").is_some_and(|v| !v.is_empty()))?.to_owned();
    drop(login);
    let get = |path: &str, more: &[(&str, &str)]| -> Option<Value> {
        let mut r = more.iter().fold(http.get(format!("{api}/{path}")), |r, (k, v)| r.query(k, v)).header("Cookie", &cookie).call().ok()?;
        if !r.status().is_success() { return None; }
        serde_json::from_str(&r.body_mut().with_config().limit(2 << 20).read_to_string().ok()?).ok()
    };
    // (the log's page is 200 calls, newest first: times and counts, no word of what was said. A busy week has more: three
    // pages, while they come sooner than the preview)
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()).saturating_sub(7 * 86_400_000).to_string();
    let result = std::thread::scope(|s| {
        let log = s.spawn(|| {
            let (began, mut all, mut before) = (Instant::now(), vec![], String::new());
            for _ in 0..3 {
                let mut ask = vec![("q", model), ("status", "ok"), ("limit", "200"), ("from", &since)];
                if !before.is_empty() { ask.push(("before", &before)); }
                let Some(mut page) = get("requests", &ask) else { break };
                all.append(page["requests"].as_array_mut().unwrap_or(&mut vec![]));
                match page["nextBefore"].as_str() { Some(b) if began.elapsed() < Duration::from_secs(6) => before = b.to_string(), _ => break }
            }
            json!({"requests": all})
        });
        let mut told = get("route-preview", &[("model", model)]).map(|v| estimates(&v, model))?;
        for (id, speed) in own_speeds(&log.join().unwrap_or_default(), model) {
            if let Some(w) = told["waits"].get_mut(format!("{id}@{model}")) { w["whole"] = speed; }
        }
        Some(told)
    });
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

/// Antseed's public explorer (its endpoints: /api-docs there). Only here: whether auditors found that a seller serves the
/// model it names, how much of its buyers' input came from its cache, how much it was used lately, and what its trust score
/// is made of. Asked when a model's sellers are browsed, without a key: it learns which model and which sellers, nothing of
/// the user's.
const SCAN: &str = "https://antscan.co/api";
const FACTS_FILE: &str = "antseed-sellers.json";
/// Verdicts change with an audit, cache rates slowly (seven days of use): a menu opened again asks nothing.
const CHECKS_FOR: u64 = 3600;
const USE_FOR: u64 = 12 * 3600;
const USE_DAYS: u64 = 7;
const LIVE_FOR: u64 = 300;
/// Fewer calls, or short ones, say nothing of an agent's: providers cache no prompt under about 1,000 tokens, and a seller
/// with 4,402 calls of 1K showed 7% (GPT-6.2 Sol, 2026-12-29).
const ENOUGH_CALLS: u64 = 20;
const AGENT_INPUT: u64 = 10_000;
/// How often the cache rates that came in are told.
const EVERY: Duration = Duration::from_millis(400);

/// A page of the explorer; Null where it has none (404: a model nobody audits). None: no answer, what is kept stays.
fn scan(http: &ureq::Agent, url: &str) -> Option<Value> {
    page(http.get(url).header("Accept-Encoding", "gzip").call().ok()?)
}

fn page(mut r: ureq::http::Response<ureq::Body>) -> Option<Value> {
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

/// Keccak-256, by which the chain names a model: a service id is the hash of the name a seller gave it.
fn keccak(data: &[u8]) -> String {
    const ROUND: [u64; 24] = [0x1, 0x8082, 0x800000000000808a, 0x8000000080008000, 0x808b, 0x80000001, 0x8000000080008081, 0x8000000000008009,
        0x8a, 0x88, 0x80008009, 0x8000000a, 0x8000808b, 0x800000000000008b, 0x8000000000008089, 0x8000000000008003,
        0x8000000000008002, 0x8000000000000080, 0x800a, 0x800000008000000a, 0x8000000080008081, 0x8000000000008080, 0x80000001, 0x8000000080008008];
    let mut a = [[0u64; 5]; 5]; // [y][x]
    let mut b = data.to_vec();
    b.push(1);
    b.resize(b.len().next_multiple_of(136), 0);
    *b.last_mut().unwrap() |= 0x80;
    for block in b.chunks(136) {
        for (i, w) in block.chunks(8).enumerate() { a[i / 5][i % 5] ^= u64::from_le_bytes(w.try_into().unwrap()); }
        for rc in ROUND {
            let c: [u64; 5] = std::array::from_fn(|x| (0..5).fold(0, |n, y| n ^ a[y][x]));
            for (x, col) in (0..5).map(|x| (x, c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1))) { a.iter_mut().for_each(|row| row[x] ^= col); }
            let (mut x, mut y, mut cur) = (1, 0, a[0][1]);
            for t in 0..24u32 {
                (x, y) = (y, (2 * x + 3 * y) % 5);
                cur = std::mem::replace(&mut a[y][x], cur.rotate_left((t + 1) * (t + 2) / 2 % 64));
            }
            for row in &mut a { let was = *row; for x in 0..5 { row[x] = was[x] ^ (!was[(x + 1) % 5] & was[(x + 2) % 5]); } }
            a[0][0] ^= rc;
        }
    }
    a[0][..4].iter().flat_map(|w| w.to_le_bytes()).map(|b| format!("{b:02x}")).collect()
}

/// The hours of the last day, cut so that no part comes near the 1,000 rows a list may have (GPT-6.3 Astra, 2026-12-30:
/// 2,580 payments a day, 85 to 540 a part).
const PARTS: [u64; 8] = [0, 1, 4, 8, 12, 16, 20, 24];

/// One question for a model's use at all its sellers in the last 24 hours: each payment and each record of free calls, by
/// the names its sellers sell it under; and how many buyers each seller has had, since when. 3 s and 36 KB for 55 sellers,
/// the same counts as asking for each seller (2026-12-30).
fn question(m: &Value, now: u64) -> String {
    let mut names: Vec<&str> = std::iter::once(&m["id"]).chain(["aliases", "services"].iter().flat_map(|k| m[*k].as_array().into_iter().flatten())).filter_map(Value::as_str).collect();
    names.sort_unstable();
    names.dedup();
    let list = |of: Vec<String>| json!(of).to_string();
    let ids = list(names.iter().map(|n| format!("0x{}", keccak(n.as_bytes()))).collect());
    let peers = list(peers(m).map(|(id, _)| format!("0x{id}")).collect());
    let mut q = String::from("{");
    for (i, w) in PARTS.windows(2).enumerate() {
        for (k, table) in [("p", "settlementServices"), ("f", "freeUsageServices")] {
            q += &format!("{k}{i}:{table}(limit:1000,where:{{serviceId_in:{ids},timestamp_gte:{},timestamp_lt:{}}}){{pageInfo{{hasNextPage}}items{{seller timestamp deltaRequestCount deltaInputTokens deltaCachedInputTokens deltaOutputTokens}}}}",
                now.saturating_sub(w[1] * 3600), now.saturating_sub(w[0] * 3600) + u64::from(i == 0) * 600);
        }
    }
    q + &format!("sellers(limit:1000,where:{{address_in:{peers}}}){{items{{address uniqueBuyers firstSeenAt}}}}}}")
}

/// The answer to it, by peer id: calls in the last hour (`h1`) and the last 24 (`h24`, `free` of them), `last`, when the
/// latest of them was settled, their `input` and how much of it was `cached` (the paid ones'), `output` (of all), `buyers`
/// and `since`. `more`:
/// a part was longer than a list may be, the counts are the least it was.
fn lately(page: &Value, now: u64) -> Option<Value> {
    let n = |v: &Value| v.as_u64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0);
    let id = |v: &Value| v.as_str().map(|s| s.trim_start_matches("0x").to_lowercase());
    let d = page["data"].as_object()?;
    let (mut of, mut more) = (std::collections::BTreeMap::<String, [u64; 9]>::new(), false);
    for (k, part) in d.iter().filter(|(k, _)| *k != "sellers") {
        more |= part["pageInfo"]["hasNextPage"] == true;
        for r in part["items"].as_array().into_iter().flatten() {
            let (Some(peer), at, calls) = (id(&r["seller"]), n(&r["timestamp"]), n(&r["deltaRequestCount"])) else { continue };
            let s = of.entry(peer).or_default();
            if at + 3600 >= now { s[0] += calls; }
            s[1] += calls;
            s[8] += n(&r["deltaOutputTokens"]);
            s[3] = s[3].max(at);
            if k.starts_with('f') { s[2] += calls; } else { s[4] += n(&r["deltaInputTokens"]); s[5] += n(&r["deltaCachedInputTokens"]); }
        }
    }
    for r in page["data"]["sellers"]["items"].as_array().into_iter().flatten() {
        if let Some(peer) = id(&r["address"]) { let s = of.entry(peer).or_default(); (s[6], s[7]) = (n(&r["uniqueBuyers"]), n(&r["firstSeenAt"])); }
    }
    let some = |x: u64| (x > 0).then_some(x);
    Some(json!({"at": now, "more": more, "sellers": of.into_iter().map(|(k, s)| (k, json!({"h1": s[0], "h24": s[1], "free": s[2], "last": some(s[3]), "input": s[4], "cached": s[5], "output": s[8],
        "buyers": some(s[6]), "since": some(s[7])}))).collect::<serde_json::Map<_, _>>()}))
}

/// What each seller's trust score is made of, in points: `stake` (its share of all staked ANTS, up to 70), `use` (of last
/// week's paid use, up to 30), whether it proved who it is (up to 20) and serves a model for free (5), `checks`: more or less
/// for how many of its models auditors found to be the `right` one or a `wrong` one; and `wash`: caught buying from itself,
/// which scores 0. The gateway's own score leaves out what it could not look up (a proven GitHub account, 2026-12-30).
fn trusts(page: &Value, now: u64) -> Option<Value> {
    let rows = page["sellers"].as_array()?.iter().filter(|r| r["trust"].is_object()).filter_map(|r| {
        let t = &r["trust"];
        let points = |k: &str| t[k]["score"].as_f64().map(f64::round);
        Some((r["peerId"].as_str()?.to_lowercase(), json!({"score": t["score"].as_f64().map(f64::round), "stake": points("power"), "use": points("usage"), "identity": points("identity"),
            "kind": t["identity"]["kind"], "free": points("freeModels"),
            "checks": t["verification"]["change"].as_f64().map(f64::round), "right": t["verification"]["sameCount"], "wrong": t["verification"]["diffCount"], "wash": t["washFlagged"] == true})))
    });
    Some(json!({"at": now, "sellers": rows.collect::<serde_json::Map<_, _>>()}))
}

/// A seller's free calls of a model, as it announces them: `calls` a window (`ms`) for whoever comes, the lower of what one
/// buyer (`each`) and one address on the net (`ip`) get; None where only `stakers` are served. `tiers`: the ANTS that,
/// staked on this seller and locked for a year, give so many calls instead (None: no limit). Its own measure is ANTS times
/// the weeks the lock still runs, so a tier is lost as the lock runs down.
fn free(p: &Value) -> Option<Value> {
    let (of, n) = (&p["freeTier"], |v: &Value| v.as_u64().filter(|n| *n > 0));
    let (each, ip) = (n(&of["base"]["maxRequestsPerAddress"]), n(&of["base"]["maxRequestsPerIp"]));
    let unit = each.or(ip)?;
    let tiers: Vec<Value> = of["stakeTiers"].as_array().into_iter().flatten().filter_map(|t| {
        let calls = t["multiplier"].as_f64().map(|x| (unit as f64 * x).round() as u64);
        (calls.is_some() || t["multiplier"] == "unlimited").then_some(json!([(t["minPower"].as_f64()? / 52.0).ceil(), calls]))
    }).collect();
    let stakers = of["base"]["stakersOnly"] == true;
    Some(json!({"calls": each.into_iter().chain(ip).min().filter(|_| !stakers), "each": each, "ip": ip, "ms": n(&of["base"]["windowMs"]).unwrap_or(86_400_000), "stakers": stakers, "tiers": tiers}))
}

/// The sellers whose reports nobody measured, each with for how many models it says the very same: calls, success, times to
/// the first token and speed, to the digit. One had 800 calls, 0.99, 125 ms and 380 tokens a second at 45 models, picture and
/// film ones among them, and its first token took 7.2 s in 63 calls of ours (2026-12-31). Two or three can be one model
/// under more names.
pub(super) fn copied(list: &Value) -> std::collections::HashMap<&str, usize> {
    let mut same = std::collections::HashMap::<(&str, String), usize>::new();
    for p in list["data"].as_array().into_iter().flatten().flat_map(|m| m["peers"].as_array().into_iter().flatten()) {
        let f = &p["performance"];
        if let Some(id) = p["peerId"].as_str().filter(|_| f["requests"].as_u64() > Some(0) && f["firstTokenMsP50"].is_number() && f["tokensPerSecondP50"].is_number()) {
            *same.entry((id, f.to_string())).or_default() += 1;
        }
    }
    let mut of = std::collections::HashMap::new();
    for ((id, _), n) in same.into_iter().filter(|(_, n)| *n >= 5) { let most = of.entry(id).or_insert(n); *most = n.max(*most); }
    of
}

/// A seller's tokens a second over the whole call, from its report: how long its answers take is the wait for the first
/// token and then their tokens at the speed it claims, whether it held them back or not. `tokens`: how long an answer there
/// is. The mean of the wait's middle and its slowest tenth stands for the mean wait: within 4% in the middle and 38% at
/// worst of what 11 pairs of seller and model did in our calls, where the claim was 1.5 times it in the middle, and up to 240.
fn whole(perf: &Value, tokens: f64) -> Option<f64> {
    let n = |k: &str| perf[k].as_f64().filter(|x| x.is_finite() && *x >= 0.0);
    let (first, claimed) = (n("firstTokenMsP50")?, n("tokensPerSecondP50").filter(|x| *x > 0.0)?);
    let secs = (first + n("firstTokenMsP90").unwrap_or(first)) / 2000.0 + tokens / claimed;
    (perf["requests"].as_u64()? >= OWN_CALLS && tokens >= SPOKEN as f64).then(|| tokens / secs)
}

fn peers(m: &Value) -> impl Iterator<Item = (&str, &Value)> {
    m["peers"].as_array().into_iter().flatten().filter_map(|p| Some((p["peerId"].as_str()?, p))).filter(|(id, _)| id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What is known of a model's sellers, by the id that pins each: `check` ("same", "diff", or "tokens" where only the count
/// of tokens is off; none: no live verdict), the `audit` it is from (`verdict`; none: never asked), `cached`
/// (the share of input its cache served, with the `calls` it is from; none: too little to tell) and `per_m`, what an
/// agent's call costs there per million input tokens (`per_call_at`). A seller without a rate is taken to have the
/// middle one of the others (`guess`), or the picker's own order would favour whoever nobody has used. While they are asked
/// for: `waits`, the sellers still to answer (`pending` where nothing older is kept), and `rates`, how many of `all` have.
/// A seller's rate is the week's, until that is there the last day's (`days`). Also `free`, `live` (`lately`; no entry:
/// not used in that time), `trust`, and `speed`, its tokens a second over the whole call (`whole`; its answers' length from
/// the last day there, else at all sellers) with what it `claims`; `copied`: its report is none (`copied`). At the top `live`
/// and `more`, whether the use is known, and in full.
fn known(kept: &Value, m: &Value, model: &str, waits: &HashSet<&str>, all: usize) -> Value {
    let (names, live) = (names(m), &kept["live"][model]);
    let share = |[calls, input, cached]: [u64; 3], days: u64| (calls >= ENOUGH_CALLS && input / calls >= AGENT_INPUT && cached <= input).then(|| (cached as f64 / input as f64, calls, days));
    let rate = |peer: &str| {
        let (of, day) = (&kept["use"][peer]["models"], &live["sellers"][peer]);
        share([0, 1, 2].map(|i| names.iter().filter_map(|n| of[n][i].as_u64()).sum::<u64>()), USE_DAYS)
            .or_else(|| kept["use"][peer].is_null().then(|| share([day["h24"].as_u64()?.checked_sub(day["free"].as_u64()?)?, day["input"].as_u64()?, day["cached"].as_u64()?], 1))?)
    };
    let mut rates: Vec<f64> = peers(m).filter_map(|(id, _)| Some(rate(id)?.0)).collect();
    rates.sort_by(f64::total_cmp);
    let usual = if rates.len() >= 3 { rates[rates.len() / 2] } else { super::USUAL_CACHED };
    let checks = &kept["checks"][model];
    let said = |of: &Value| Some([of["h24"].as_u64()?, of["output"].as_u64()?]);
    let long = |[calls, out]: [u64; 2]| (calls >= 10).then(|| out as f64 / calls as f64);
    let every = long(live["sellers"].as_object().into_iter().flatten().filter_map(|(_, v)| said(v)).fold([0, 0], |a, b| [a[0] + b[0], a[1] + b[1]]));
    let sellers: serde_json::Map<String, Value> = peers(m).map(|(id, p)| {
        let (r, price) = (rate(id), |k: &str| p[k].as_f64().filter(|x| super::price_ok(*x)));
        let per_m = price("inputUsdPerMillion").zip(price("outputUsdPerMillion"))
            .map(|(i, o)| super::per_call_at(r.map_or(usual, |r| r.0), i, o, super::antseed_cached(p).unwrap_or(i)));
        let audit = &checks["sellers"][id];
        let check = match audit["state"].as_str() { Some("verified") => Some("same"), Some("diff") => Some(if audit["of"] == "tokens" { "tokens" } else { "diff" }), _ => None };
        (format!("{id}@{model}"), json!({"check": check, "audit": audit, "cached": r.map(|r| r.0), "calls": r.map(|r| r.1), "days": r.map(|r| r.2), "per_m": per_m, "guess": r.is_none(),
            "pending": waits.contains(id) && kept["use"][id].is_null() && r.is_none(), "free": free(p), "live": live["sellers"][id], "trust": kept["trust"]["sellers"][id],
            "reported": p["performance"]["requests"], "copied": p["performance"]["copied"],
            "speed": said(&live["sellers"][id]).and_then(long).or(every).and_then(|n| whole(&p["performance"], n)).map(|x| json!({"tps": x, "claims": p["performance"]["tokensPerSecondP50"]}))}))
    }).collect();
    json!({"sellers": sellers, "audited": checks["audited"], "rates": (all > 0).then(|| [all - waits.len(), all]),
        "live": live["at"], "more": live["more"]})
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
/// last, and there `gone` where nothing answered. Off the screen thread.
pub(crate) fn facts(url: &str, model: &str, say: &mut dyn FnMut(Value, bool)) {
    let list = || serde_json::from_str::<Value>(&std::fs::read_to_string(crate::labels::dir().ok()?.join(super::ANTSEED_FILE)).ok()?).ok();
    let (Ok(dir), Some(list), true) = (crate::labels::dir(), list(), url == super::antseed_url()) else { return say(Value::Null, true) };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    facts_from(SCAN, &dir, &list, model, now, say);
}

fn facts_from(at: &str, dir: &std::path::Path, list: &Value, model: &str, now: u64, say: &mut dyn FnMut(Value, bool)) {
    use std::sync::{Mutex, atomic::{AtomicBool, AtomicUsize, Ordering}, mpsc};
    static ONE: Mutex<()> = Mutex::new(());
    enum Got<'a> { Use(&'a str, Option<Value>), Part(&'static str, Option<Value>) }
    let Some(m) = list["data"].as_array().into_iter().flatten().find(|m| names(m).iter().any(|n| *n == model.to_lowercase())) else { return say(Value::Null, true) };
    let read = || std::fs::read_to_string(dir.join(FACTS_FILE)).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    let fresh = |v: &Value, secs: u64| v["at"].as_u64().is_some_and(|t| now.saturating_sub(t) < secs);
    let stale = |kept: &Value| peers(m).map(|p| p.0).filter(|id| !fresh(&kept["use"][*id], USE_FOR)).collect::<Vec<&str>>();
    let done = |kept: &Value| known(kept, m, model, &HashSet::new(), 0);
    // two menus at once: the second finds what the first fetched, and shows what is kept until then
    let _one = ONE.try_lock().or_else(|_| {
        let (kept, old) = { let kept = read(); let old = stale(&kept); (kept, old) };
        say(known(&kept, m, model, &old.iter().copied().collect(), old.len()), false);
        ONE.lock()
    }).unwrap_or_else(|e| e.into_inner());
    let mut kept = read();
    let mut old = stale(&kept);
    let (check, live, trust) = (!fresh(&kept["checks"][model], CHECKS_FOR), !fresh(&kept["live"][model], LIVE_FOR), !fresh(&kept["trust"], CHECKS_FOR));
    if old.is_empty() && !check && !live && !trust { return say(done(&kept), true); }
    // the cheapest first, as far as list prices tell: the top of the list is what one looks at
    let guess = done(&kept);
    let cost = |id: &str| guess["sellers"][format!("{id}@{model}")]["per_m"].as_f64().unwrap_or(f64::INFINITY);
    old.sort_by(|a, b| cost(a).total_cmp(&cost(b)));
    let mut waits: HashSet<&str> = old.iter().copied().collect();
    say(known(&kept, m, model, &waits, old.len()), false);
    let http: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).timeout_global(Some(Duration::from_secs(12))).build().into();
    let (next, until, to) = (AtomicUsize::new(0), Instant::now() + Duration::from_secs(25), now / 3600 * 3600);
    let (mut parts, mut got, all_of) = (Vec::new(), Vec::new(), old.len());
    let (led, began) = (AtomicBool::new(!live), Instant::now());
    std::thread::scope(|s| {
        let (tx, rx) = mpsc::channel();
        for _ in 0..old.len().min(8) {
            let tx = tx.clone();
            let (next, old, http) = (&next, &old, &http);
            let led = &led;
            s.spawn(move || {
                // the one question for all goes first: beside these it took 10 s, alone 3 (2026-12-30)
                while !led.load(Ordering::Relaxed) && began.elapsed() < Duration::from_secs(4) { std::thread::sleep(Duration::from_millis(20)); }
                while let Some(id) = old.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| Instant::now() < until) {
                    let v = scan(http, &format!("{at}/sellers/0x{id}/model-usage?from={}&to={to}", to.saturating_sub(USE_DAYS * 86400)));
                    let _ = tx.send(Got::Use(id, v.map(|v| json!({"at": now, "models": used(&v)}))));
                }
            });
        }
        let http = &http;
        if check {
            let tx = tx.clone();
            s.spawn(move || {
                // audited under one of its names, if at all; an answer for each is needed to say it is not
                let mut all = true;
                let page = names(m).iter().filter(|n| n.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))).take(6).find_map(|n| {
                    let v = scan(http, &format!("{at}/verifications/models/{n}"));
                    all &= v.is_some();
                    v.filter(|v| v["audited"].is_array())
                });
                let said = (page.is_some() || all).then(|| json!({"at": now, "audited": page.is_some(), "sellers": page.as_ref().map_or(json!({}), states)}));
                let _ = tx.send(Got::Part("checks", said));
            });
        }
        if live {
            let tx = tx.clone();
            let led = &led;
            s.spawn(move || {
                let r = http.post(format!("{}/graphql", at.trim_end_matches("/api"))).header("Accept-Encoding", "gzip").header("Content-Type", "application/json").send(json!({"query": question(m, now)}).to_string());
                led.store(true, Ordering::Relaxed);
                let _ = tx.send(Got::Part("live", r.ok().and_then(page).and_then(|v| lately(&v, now))));
            });
        }
        if trust {
            let tx = tx.clone();
            s.spawn(move || drop(tx.send(Got::Part("trust", scan(http, &format!("{at}/trust?limit=1000")).and_then(|v| trusts(&v, now))))));
        }
        drop(tx);
        // each seller as it comes, told a few times a second; what is of all of them at once
        let (mut last, mut news) = (Instant::now(), false);
        loop {
            let one = if news { rx.recv_timeout(EVERY.saturating_sub(last.elapsed())) } else { rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected) };
            let mut at_once = false;
            match one {
                Ok(Got::Use(id, v)) => {
                    waits.remove(id);
                    if let Some(v) = v { kept["use"][id] = v.clone(); got.push((id, v)); }
                    news = true;
                }
                Ok(Got::Part(part, Some(v))) => {
                    if part == "trust" { kept[part] = v.clone(); } else { kept[part][model] = v.clone(); }
                    parts.push((part, v));
                    at_once = true;
                }
                Ok(Got::Part(_, None)) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if at_once || (news && last.elapsed() >= EVERY) {
                say(known(&kept, m, model, &waits, all_of), false);
                (last, news) = (Instant::now(), false);
            }
        }
    });
    // (another tazuna may have written meanwhile; a month without a look is forgotten)
    let (mut all, gone) = (read(), parts.is_empty() && got.is_empty());
    for (part, v) in parts { if part == "trust" { all[part] = v; } else { all[part][model] = v; } }
    for (id, v) in got { all["use"][id] = v; }
    for part in ["checks", "use", "live"] {
        if let Some(of) = all[part].as_object_mut() { of.retain(|_, v| fresh(v, 30 * 86400)); }
    }
    let tmp = dir.join(format!("{FACTS_FILE}.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, all.to_string()).is_ok() { let _ = std::fs::rename(&tmp, dir.join(FACTS_FILE)); }
    let mut v = done(&all);
    v["gone"] = gone.into();
    say(v, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The explorer as a stand-in: answers by path until it is asked for `/end`, and tells what it was asked.
    fn explorer(answer: impl Fn(&str) -> (u16, String) + Send + 'static) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        (at, std::thread::spawn(move || {
            let mut asked = vec![];
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut r = BufReader::new(&stream);
                let lines: Vec<_> = r.by_ref().lines().map(Result::unwrap).take_while(|s| !s.is_empty()).collect();
                let mut body = vec![0; lines.iter().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse().ok()).unwrap_or(0)];
                r.read_exact(&mut body).unwrap();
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
        let day = json!({"data": {"p0": {"pageInfo": {"hasNextPage": false}, "items": [{"seller": format!("0x{one}"), "timestamp": 999_000, "deltaRequestCount": "3", "deltaInputTokens": "30", "deltaCachedInputTokens": "10"}]}}}).to_string();
        let trust = json!({"sellers": [{"peerId": one.to_uppercase(), "trust": {"score": 41.2, "power": {"score": 35.6}, "usage": {"score": 0.4}, "identity": {"score": 5, "kind": "domain"}, "freeModels": null, "washFlagged": false, "verification": {"sameCount": 12, "diffCount": 1, "change": 6.9}}}]}).to_string();
        let (at, asked) = explorer(move |p| if p == "/graphql" { (200, day.clone()) } else if p.starts_with("/trust") { (200, trust.clone()) } else if p.contains("/verifications/") { if p.ends_with("/gpt-6-2-sol") { (200, page.clone()) } else { (404, "{}".into()) } }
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
        assert_eq!((of(&end_of.0, 1, "live")["h24"].as_u64(), of(&end_of.0, 3, "live").is_null(), &end_of.0["live"], &end_of.0["gone"]), (Some(3), true, &json!(1_000_000), &json!(false)));
        assert_eq!(of(&end_of.0, 1, "trust"), json!({"score": 41.0, "stake": 36.0, "use": 0.0, "identity": 5.0, "kind": "domain", "free": null, "checks": 7.0, "right": 12, "wrong": 1, "wash": false}));
        // opened again: only what did not answer is asked for
        facts_from(&at, &dir, &list, "gpt-6.2-sol", 1_000_060, &mut |v, last| told.push((v, last)));
        assert!(told.len() >= first + 2 && told[first..].iter().all(|t| of(&t.0, 1, "cached") == json!(0.75) && of(&t.0, 1, "pending") == false));
        assert_eq!((of(&told[first].0, 2, "pending"), &told[first].0["rates"]), (json!(true), &json!([0, 1])));
        end(&at);
        let asked = asked.join().unwrap();
        let of_use = asked.iter().filter(|p| p.contains("model-usage")).count();
        assert_eq!((of_use, asked.len() - of_use), (13, 4), "{asked:?}");
        assert!(asked.iter().filter(|p| p.contains("model-usage")).all(|p| p.ends_with("from=392400&to=997200")), "whole hours: {asked:?}");
        // a day later nothing answers: what was known is still told
        facts_from(&at, &dir, &list, "gpt-6.2-sol", 1_090_000, &mut |v, last| told.push((v, last)));
        let (v, last) = told.last().unwrap();
        assert_eq!((*last, of(v, 1, "check"), of(v, 1, "cached"), &v["gone"]), (true, json!("same"), json!(0.75), &json!(true)));
        facts_from(&at, &dir, &list, "another", 1_090_000, &mut |v, last| told.push((v, last)));
        assert_eq!(told.last().unwrap(), &(Value::Null, true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_menu_shows_what_is_kept_while_the_first_still_asks() {
        let dir = std::env::temp_dir().join(format!("tazuna-antseed-two-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (at, asked) = explorer(|_| { std::thread::sleep(Duration::from_millis(400)); (503, "down".into()) });
        let list = sellers(2);
        std::thread::scope(|s| {
            let (began, wait) = std::sync::mpsc::channel();
            let (at, dir, list) = (&at, &dir, &list);
            s.spawn(move || facts_from(at, dir, list, "gpt-6.2-sol", 1_000_000, &mut |_, _| { let _ = began.send(()); }));
            wait.recv().unwrap();
            let (t, mut first) = (Instant::now(), None);
            facts_from(at, dir, list, "gpt-6.2-sol", 1_000_000, &mut |v, last| { first.get_or_insert((t.elapsed(), v, last)); });
            let (after, v, last) = first.unwrap();
            assert!(after < Duration::from_millis(300) && !last, "{after:?}");
            assert_eq!((v["rates"].clone(), v["sellers"][format!("{:040x}@gpt-6.2-sol", 1)]["per_m"].is_f64()), (json!([0, 2]), true));
        });
        end(&at);
        asked.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_model_is_asked_for_by_the_hashes_of_its_names() {
        // the chain's own ids: of nothing, of a model on the explorer, and of a name longer than a block
        assert_eq!(keccak(b""), "c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470");
        assert_eq!(keccak(b"deepseek-v4.1-flash-abliterated"), "bc84f25e4d0fd334da928329df54bcf9f467ed7938ebe517bcb560d2d741193c");
        assert_eq!([135, 200].map(|n| keccak(&vec![b'a'; n])), ["34367dc248bbd832f4e3e69dfaac2f92638bd0bbd18f2912ba4ef454919cf446", "96ea54061def936c4be90b518992fdc6f12f535068a256229aca54267b4d084d"]);
        let q = question(&json!({"id": "a", "aliases": ["b", "a"], "services": ["Org/A"], "peers": [{"peerId": "c".repeat(40)}, {"peerId": "x\"]}"}]}), 1_000_000);
        for n in ["a", "b", "Org/A"] { assert_eq!(q.matches(&keccak(n.as_bytes())).count(), 14, "{n}"); }
        assert!(q.contains("timestamp_gte:996400,timestamp_lt:1000600") && q.contains("timestamp_gte:913600,timestamp_lt:928000") && q.contains(&"c".repeat(40)) && !q.contains("x\\\"]"), "{q}");
        assert_eq!((q.matches('{').count(), q.matches('(').count()), (q.matches('}').count(), q.matches(')').count()));
    }

    #[test]
    fn the_last_day_of_use_counts_paid_and_free_calls_and_stands_in_for_the_weeks_cache_rate() {
        let id = |i: u64| format!("{i:040x}");
        let row = |i: u64, ago: u64, calls: &str, input: &str, cached: &str| json!({"seller": format!("0x{}", id(i).to_uppercase()), "timestamp": 1_000_000 - ago, "deltaRequestCount": calls, "deltaInputTokens": input, "deltaCachedInputTokens": cached, "deltaOutputTokens": "100"});
        let part = |more: bool, rows: Vec<Value>| json!({"pageInfo": {"hasNextPage": more}, "items": rows});
        let mut page = json!({"data": {"p0": part(false, vec![row(1, 60, "10", "1000000", "900000"), row(1, 3000, "5", "500000", "450000")]), "p6": part(false, vec![row(1, 80_000, "15", "1500000", "1350000"), row(2, 7200, "4", "10", "0")]),
            "f0": part(false, vec![row(2, 30, "7", "9", "9")]), "sellers": {"items": [{"address": format!("0x{}", id(1)), "uniqueBuyers": 113, "firstSeenAt": 900}, {"address": format!("0x{}", id(3)), "uniqueBuyers": 0, "firstSeenAt": 5}]}}});
        let got = lately(&page, 1_000_000).unwrap();
        assert_eq!(got["sellers"][id(1)], json!({"h1": 15, "h24": 30, "free": 0, "last": 999_940, "input": 3_000_000, "cached": 2_700_000, "output": 300, "buyers": 113, "since": 900}));
        assert_eq!((&got["sellers"][id(2)]["h1"], &got["sellers"][id(2)]["h24"], &got["sellers"][id(2)]["free"], &got["sellers"][id(2)]["input"], &got["more"]), (&json!(7), &json!(11), &json!(7), &json!(10), &json!(false)));
        assert_eq!((&got["sellers"][id(3)]["h24"], got["sellers"][id(3)]["buyers"].is_null()), (&json!(0), true));
        page["data"]["p6"]["pageInfo"]["hasNextPage"] = json!(true);
        assert_eq!((lately(&page, 1_000_000).unwrap()["more"].as_bool(), lately(&json!({"errors": []}), 1)), (Some(true), None), "an error is no answer");
        // no week yet: the day's rate, and nobody waits for it; with the week's there, that one
        let (list, mut kept) = (sellers(4), json!({"live": {"gpt-6.2-sol": got}}));
        let (all, of) = ((0..4).map(id).collect::<Vec<_>>(), |v: &Value, i: u64, k: &str| v["sellers"][format!("{}@gpt-6.2-sol", id(i))][k].clone());
        let waits = all.iter().map(String::as_str).collect();
        let v = known(&kept, &list["data"][0], "gpt-6.2-sol", &waits, 4);
        assert_eq!([of(&v, 1, "cached"), of(&v, 1, "days"), of(&v, 1, "pending"), of(&v, 2, "cached"), of(&v, 2, "pending")], [json!(0.9), json!(1), json!(false), Value::Null, json!(true)]);
        kept["use"][id(1)] = json!({"at": 1, "models": {"gpt-6.2-sol": [40, 4_000_000, 3_000_000]}});
        let v = known(&kept, &list["data"][0], "gpt-6.2-sol", &waits, 4);
        assert_eq!([of(&v, 1, "cached"), of(&v, 1, "days"), of(&v, 1, "calls")], [json!(0.75), json!(7), json!(40)]);
    }

    #[test]
    fn a_speed_counts_the_whole_call_and_a_copied_report_counts_for_nothing() {
        let perf = |calls: u64, first: u64, slow: u64, tps: u64| json!({"requests": calls, "successRate": 1, "firstTokenMsP50": first, "firstTokenMsP90": slow, "tokensPerSecondP50": tps});
        // held back for 9.7 s and sent in 0.3: 1,000 tokens in 10 s are 100 a second, not 3,333
        let near = |got: Option<f64>, want: f64| assert!((got.unwrap() - want).abs() < 0.5, "{got:?} for {want}");
        near(whole(&perf(9, 9700, 9700, 3333), 1000.0), 100.0);
        near(whole(&perf(9, 1000, 3000, 100), 300.0), 60.0);
        assert_eq!([whole(&perf(4, 9700, 9700, 3333), 1000.0), whole(&perf(9, 100, 100, 50), 10.0), whole(&json!({"requests": 9, "firstTokenMsP50": 5}), 100.0), whole(&Value::Null, 100.0)], [None; 4], "few calls, short answers, no speed, no report");
        let (id, name) = (|i: u64| format!("{i:040x}"), |i: usize| format!("m{i}"));
        let model = |i: usize| json!({"id": name(i), "peers": [{"peerId": id(1), "performance": perf(800, 125, 200, 380)}, {"peerId": id(2), "performance": perf(10 + i as u64, 125, 200, 380)}, {"peerId": id(3), "performance": perf(0, 1, 1, 1)}]});
        assert_eq!(copied(&json!({"data": (0..6).map(model).collect::<Vec<_>>()})), [(id(1).as_str(), 6)].into());
        assert!(copied(&json!({"data": (0..4).map(model).collect::<Vec<_>>()})).is_empty(), "one model under four names");
        // its answers' length from its own last day, else from all sellers'; nothing known of either, no speed
        let list = json!({"id": "m", "peers": [{"peerId": id(1), "performance": perf(9, 9700, 9700, 3333)}, {"peerId": id(2), "performance": perf(9, 1000, 3000, 100)}, {"peerId": id(3), "performance": {"copied": 45}}]});
        let day = json!({"live": {"m": {"sellers": {id(1): {"h24": 20, "output": 20_000}, id(2): {"h24": 2, "output": 9}, id(4): {"h24": 80, "output": 10_000}}}}});
        let got = known(&day, &list, "m", &HashSet::new(), 0);
        let of = |i: u64, k: &str| got["sellers"][format!("{}@m", id(i))][k].clone();
        near(of(1, "speed")["tps"].as_f64(), 100.0);
        near(of(2, "speed")["tps"].as_f64(), 30_009.0 / 102.0 / (2.0 + 300.09 / 102.0));
        assert_eq!((of(1, "speed")["claims"].as_u64(), of(3, "speed"), of(3, "copied"), of(3, "reported")), (Some(3333), Value::Null, json!(45), Value::Null));
        assert!(known(&json!({}), &list, "m", &HashSet::new(), 0)["sellers"][format!("{}@m", id(1))]["speed"].is_null());
    }

    #[test]
    fn free_calls_are_the_lower_limit_and_a_stake_multiplies_the_buyers_own() {
        let tier = |power: u64, x: Value| json!({"minPower": power, "multiplier": x});
        let of = |base: Value, tiers: Vec<Value>| free(&json!({"freeTier": {"base": base, "stakeTiers": tiers}}));
        // (150 for the address on the net, 50 for the buyer: its refusal named "250 ANTS locked for a year gives 500")
        assert_eq!(of(json!({"maxRequestsPerAddress": 50, "maxRequestsPerIp": 150, "windowMs": 86_400_000}), vec![tier(13_000, json!(10)), tier(100_000, json!(20)), tier(5_200_000, json!("unlimited"))]),
            Some(json!({"calls": 50, "each": 50, "ip": 150, "ms": 86_400_000, "stakers": false, "tiers": [[250.0, 500], [1924.0, 1000], [100_000.0, null]]})));
        assert_eq!(of(json!({"maxRequestsPerAddress": 200, "maxRequestsPerIp": 100, "windowMs": 3_600_000}), vec![]).unwrap()["calls"], 100);
        let only = of(json!({"maxRequestsPerAddress": null, "maxRequestsPerIp": 20, "windowMs": 86_400_000, "stakersOnly": true}), vec![tier(26_000, json!(125))]).unwrap();
        assert_eq!((only["calls"].is_null(), &only["tiers"]), (true, &json!([[500.0, 2500]])));
        assert_eq!((free(&json!({})), of(json!({"windowMs": 1}), vec![])), (None, None));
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
        assert_eq!(got["waits"][at("a")], json!({"price": 0.01, "seconds": 6.2, "success": 0.95, "first_ms": null, "own": null}), "what it reports of itself is in the list, checked there");
        assert_eq!((got["waits"][at("b")].is_null(), got["waits"][at("c")].is_null(), got["waits"][at("d")].is_null()), (true, false, true), "no time, no cost, not eligible");
        assert_eq!(estimates(&reply, "another"), json!({"costs": {}, "waits": {}}));
    }

    #[test]
    fn a_preview_uses_a_key_session_and_logs_out_even_on_failure() {
        use std::io::{BufRead, BufReader, Read, Write};
        let seller = "a".repeat(40);
        let fine = json!({"model": "a&b", "candidates": [{"peerId": seller, "eligible": true, "selection": {"expectedSeconds": 1, "firstTokenMs": 900}}]}).to_string();
        // five calls of 200 tokens in 2 s each, whatever the gateway made of them; short ones and another model's do not count
        let call = |model: &str, ms: u64| json!({"model": model, "sellerPeerId": seller, "startedAt": 1000, "finishedAt": 1000 + ms, "outputTokens": if ms == 9500 { 30 } else { 200 }, "firstTokenMs": 1990, "tokensPerSecond": 10_000});
        let log = json!({"nextBefore": "p2", "requests": [call("a&b", 2000), call("x/a&b", 2000), call(&format!("{seller}@A&B"), 2000), call("a&b", 1000), call("a&b-mini", 9000), call("a&b", 9500)]}).to_string();
        let rest = json!({"nextBefore": null, "requests": [call("a&b", 3000)]}).to_string();
        for (status, body, log) in [(200, fine.as_str(), log.as_str()), (200, &fine, "gone"), (200, "not json", &log), (503, "down", &log)] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let url = format!("http://{addr}/gateway/v1");
            let (body, log, rest) = (body.to_string(), log.to_string(), rest.clone());
            let wanted = body.clone();
            let kept = log.starts_with('{');
            let done = std::thread::spawn(move || {
                let mut asked = vec![];
                for i in 0..if kept { 5 } else { 4 } {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut r = BufReader::new(&stream);
                    let lines: Vec<_> = r.by_ref().lines().map(Result::unwrap).take_while(|s| !s.is_empty()).collect();
                    asked.push(lines[0].split(['?', ' ']).take(2).collect::<Vec<_>>().join(" "));
                    assert!(!lines[0].starts_with("GET") || lines[0].contains("route-preview?model=a%26b ") || lines[0].contains("requests?q=a%26b&status=ok&limit=200&from=1"), "{}", lines[0]);
                    let headers = lines.join("\n").to_lowercase();
                    assert!(!headers.contains("authorization:"));
                    assert_eq!(headers.contains("cookie: antseed_console=standin"), i != 0);
                    assert_eq!(headers.contains("x-antseed-console: 1"), lines[0].starts_with("POST"));
                    let len = headers.lines().find_map(|s| s.strip_prefix("content-length: ")).and_then(|n| n.parse().ok()).unwrap_or(0);
                    let mut data = vec![0; len];
                    r.read_exact(&mut data).unwrap();
                    if i == 0 { assert_eq!(serde_json::from_slice::<Value>(&data).unwrap(), json!({"key":"example"})); }
                    let cookies = if i == 0 { "Set-Cookie: other=no\r\nSet-Cookie: antseed_console=standin; Path=/console; HttpOnly\r\n" } else { "" };
                    let (code, text) = if lines[0].contains("route-preview") { (status, body.as_str()) } else if lines[0].contains("&before=p2") { (200, rest.as_str()) } else if lines[0].contains("/requests?") { (200, log.as_str()) } else { (200, "{}") };
                    write!(stream, "HTTP/1.1 {code} X\r\n{cookies}Content-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
                }
                let end = asked.len() - 1;
                asked[1..end].sort();
                asked.dedup();
                assert_eq!(asked, ["POST /gateway/console/api/auth/api-key", "GET /gateway/console/api/requests", "GET /gateway/console/api/route-preview", "POST /gateway/console/api/auth/logout"]);
            });
            let result = preview(&url, "example", "a&b");
            // Wake the fixture if the lookup stopped early (e.g. forgot to sign out).
            let _ = std::net::TcpStream::connect(addr);
            done.join().unwrap();
            assert_eq!(result.is_some(), status == 200 && wanted.starts_with('{'));
            if let Some(v) = result {
                let w = &v["waits"][format!("{seller}@a&b")];
                assert_eq!((w["first_ms"].as_f64(), &w["whole"]), (Some(900.0), &if kept { json!({"tps": 100.0, "calls": 5}) } else { Value::Null }));
            }
        }
    }
}
