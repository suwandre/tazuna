//! Earlier conversations of the project, found by the agent itself: "do you remember yesterday, when we…". Until now only
//! a conversation the user had picked could be read (recap.rs), so the agent searched claude's own transcripts instead,
//! which hold the claude path alone and go after 30 days.
//!
//! Nothing of an earlier conversation is in a prompt until the agent asks for it (ROADMAP: always-on memory layers cost 1.2
//! judge points): the `earlier` tool searches, lists and reads them, on this machine, in this project only. The recordings
//! stay the one full copy. What is searched is a digest of them: what was asked and said, the commands and the changed files
//! (about 2 MB for a project with 850 MB of recordings), read through as it is, with no index to keep and no database.
//! Command output is not in the digest: a search that finds nothing there goes through the recordings themselves.
//!
//! The digest is a cache (~/.cache/tazuna/recall, one file per project, readable by the user alone): a conversation is read
//! again when its recordings changed, and the file can be deleted at any time.

use crate::session::{Block, Session};
use crate::{Earlier, recap, recap::Words};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    io::{BufRead, Write},
    path::{Path, PathBuf},
};

/// How the agent has the tool (LEAN_RECALL): not at all, in a session, or in a turn a chat handed over, where `fetch` runs
/// without a question and so stops once earlier conversations were read (mcp.rs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Offer {
    Off,
    On,
    HandOff,
}

pub fn offered() -> Offer {
    match std::env::var("LEAN_RECALL").as_deref() {
        Ok("1") => Offer::On,
        Ok("handoff") => Offer::HandOff,
        _ => Offer::Off,
    }
}

/// Where the setting is kept (Settings: "Look up earlier conversations"): "off", missing for on.
pub fn setting_file() -> Option<PathBuf> {
    crate::platform::home().map(|h| h.join(".config/tazuna/recall"))
}

/// Whether live sessions get the tool: the setting, TAZUNA_RECALL (0 or 1) before it.
pub fn enabled() -> bool {
    enabled_in(std::env::var("TAZUNA_RECALL").ok().as_deref(), setting_file().and_then(|f| std::fs::read_to_string(f).ok()).as_deref())
}

fn enabled_in(env: Option<&str>, file: Option<&str>) -> bool {
    !matches!(env.or(file).map(str::trim), Some("0" | "off"))
}

/// The `earlier` tool where the agent can look conversations up by itself. Recap's own (`recap::tool`) reads a picked one only.
pub fn tool() -> Value {
    json!({"name": "earlier", "description": "Earlier conversations of this project, as tazuna recorded them. Use it when the user refers to earlier work (\"yesterday we…\", \"do you remember\", \"as before\") that is not in this conversation; not otherwise. query: words to find, or a date (YYYY-MM-DD); without one, the latest conversations. conversation and message, as a search names them: that message in full, with each step and its output. Files may have changed since.",
           "inputSchema": {"type": "object", "properties": {"query": {"type": "string"}, "conversation": {"type": "string"}, "message": {"type": "integer"}}}})
}

// ---------------------------------------------------------------- the digest

/// Raised when what a digest holds changes: older files are built again.
const VERSION: u64 = 2;

/// One message of a conversation, sent at `at` (seconds since 1970).
#[derive(Clone, Debug, Default, PartialEq)]
struct Said {
    at: u64,
    w: Words,
}

impl std::ops::Deref for Said {
    type Target = Words;
    fn deref(&self) -> &Words {
        &self.w
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Talk {
    /// its first session's id: the same while the conversation goes on
    id: String,
    key: String,
    said: Vec<Said>,
}

impl Talk {
    fn line(&self) -> Value {
        json!({"v": VERSION, "id": self.id, "key": self.key, "x": self.said.iter().map(|s| json!([s.at, s.asked, s.said, s.answer, s.did])).collect::<Vec<_>>()})
    }

    fn read(line: &str) -> Option<Talk> {
        let v: Value = serde_json::from_str(line).ok()?;
        let s = |v: &Value| v.as_str().map(String::from);
        (v["v"] == VERSION).then_some(())?;
        Some(Talk { id: s(&v["id"])?, key: s(&v["key"])?, said: v["x"].as_array()?.iter().map(|x| Some(Said { at: x[0].as_u64()?, w: Words { asked: s(&x[1])?, said: s(&x[2])?, answer: x[3].as_u64()? as usize, did: s(&x[4])? } })).collect::<Option<_>>()? })
    }
}

/// What a conversation's digest was made from: its recordings and their sizes (a recording only grows).
fn key(e: &Earlier) -> String {
    e.recordings.iter().map(|p| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        format!("{name}:{}", crate::rec::size(p))
    }).collect::<Vec<_>>().join(" ")
}

/// Events that say nothing and are many or long.
const UNSAID: [&[u8]; 5] = [b"\"type\":\"control_response\"", b"\"type\":\"tool_progress\"", b"\"type\":\"rate_limit_event\"", b"\"type\":\"command_lifecycle\"", b"\"type\":\"reasoning\""];

/// A recording's events for a digest, at their wall clock (ms since 1970). Left out unread: the streamed pieces of a tool
/// call's input and of thinking, and tool results, which together are nearly all of a recording and nothing of what was said.
fn said_events(path: &Path) -> Vec<(f64, Value)> {
    let Ok(mut input) = crate::rec::open(path) else { return vec![] };
    // the file's name starts with the second it was begun; a call's start and a reply's end carry the wall clock (`w`): `t`
    // stands still while the machine sleeps
    let began = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.split('-').next()?.parse::<f64>().ok()).unwrap_or(0.0) * 1000.0;
    let (mut ahead, mut last, mut out) = (began, 0.0, vec![]);
    // where the events since the last such line, or since the last reply's end, begin: they go by the next line's, a message
    // by its call's just after it (by the one before, a message sent after a night's sleep was the evening's)
    let mut since = 0;
    let mut line = Vec::new();
    while { line.clear(); input.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) } {
        let head = &line[..line.len().min(200)];
        let is = |what: &[u8]| has(head, what);
        if let Some((t, w)) = clocks(head) {
            let slept = w - t - ahead;
            out[since..].iter_mut().for_each(|e: &mut (f64, Value)| e.0 += slept);
            (ahead, since) = (w - t, out.len());
        }
        if is(b"\"type\":\"stream_event\"") {
            if !(is(b"text_delta") || is(b"content_block_start") || is(b"content_block_stop") || is(b"message_start") || is(b"message_stop") || is(b"message_delta")) {
                continue;
            }
        } else if UNSAID.iter().any(|k| is(k)) || (is(b"\"e\":{\"type\":\"system\"") && !has(&line, b"\"subtype\":\"init\"")) || (is(b"\"e\":{\"type\":\"user\"") && has(&line, b"\"tool_result\"")) {
            continue;
        }
        let Ok(mut v) = serde_json::from_slice::<Value>(&line) else { continue };
        let t = v["t"].as_f64().unwrap_or(last);
        last = t;
        let mut e = v["e"].take();
        if e["type"] == "assistant" {
            // a file written, a script: its start names what was done
            for b in e["message"]["content"].as_array_mut().into_iter().flatten() {
                for (_, i) in b["input"].as_object_mut().into_iter().flatten() {
                    match i {
                        Value::String(s) if s.len() > 2_000 => s.truncate(s.floor_char_boundary(2_000)),
                        Value::Array(_) | Value::Object(_) => *i = Value::Null,
                        _ => {}
                    }
                }
            }
        }
        // a text's streamed pieces as one: a few words each, they were most of what this held (and dropping them where the
        // whole message follows lost words that only they had)
        let piece = |e: &Value| (e["type"] == "stream_event" && e["event"]["delta"]["type"] == "text_delta").then(|| (e["event"]["index"].clone(), e["parent_tool_use_id"].clone()));
        if let (Some((_, was)), Some(now)) = (out.last_mut(), piece(&e)) && piece(was) == Some(now)
            && let (Value::String(all), Some(more)) = (&mut was["event"]["delta"]["text"], e["event"]["delta"]["text"].as_str())
        {
            all.push_str(more);
        } else if !e.is_null() {
            let ended = e["type"] == "result";
            out.push((ahead + t, e));
            if ended {
                since = out.len();
            }
        }
    }
    out
}

fn has(text: &[u8], what: &[u8]) -> bool {
    text.windows(what.len()).any(|w| w == what)
}

/// `t` and `w` of a line that starts with both: {"t":12,"w":1766500000000,…
fn clocks(head: &[u8]) -> Option<(f64, f64)> {
    let head = head.strip_prefix(b"{\"t\":")?;
    let head = String::from_utf8_lossy(&head[..60.min(head.len())]);
    let (t, rest) = head.split_once(',')?;
    Some((t.parse().ok()?, rest.strip_prefix("\"w\":")?.split([',', '}']).next()?.parse().ok()?))
}

fn digest(e: &Earlier) -> Talk {
    let mut s = Session::new("", "");
    s.replaying = true;
    let mut times: Vec<u64> = vec![];
    for p in &e.recordings {
        let events = said_events(p);
        for part in crate::conversation(&events, &e.ids) {
            for (t, ev) in &part {
                s.apply(ev, *t);
                // a message is one from here on: typed, or held and sent now
                if ev["type"].as_str().is_some_and(|k| k.starts_with("harness_")) {
                    let n = s.blocks.iter().filter(|b| matches!(b, Block::Prompt(_))).count();
                    times.resize(n, (*t / 1000.0) as u64);
                }
            }
            s.apply(&json!({"type": "harness_process_end"}), part.last().map_or(0.0, |e| e.0));
        }
    }
    let xs = recap::said(&s);
    times.resize(xs.len(), e.last_at);
    let said = xs.into_iter().zip(times).map(|(w, at)| Said { at, w }).collect();
    Talk { id: first_id(e).to_string(), key: key(e), said }
}

pub fn first_id(e: &Earlier) -> &str {
    e.ids.first().map_or(e.id.as_str(), String::as_str)
}

pub fn hash(text: &str) -> u64 {
    // FNV-1a: the same on every machine and in every version (std's hasher promises neither)
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// What a handle is made of: no l, o, 0 or 1.
pub const ABC: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

/// A conversation's name in the tool, and the ID the user copies (chats.rs): five characters instead of an id of 36, which would
/// be some 25 tokens each time.
pub fn handle(id: &str) -> String {
    let h = hash(id);
    (0..5).map(|i| ABC[(h >> (i * 5) & 31) as usize] as char).collect()
}

/// `f` of each, at most four at a time; one that panics is left out. In no order.
fn four<'a, A: Sync, B: Send>(all: &'a [A], f: impl Fn(&'a A) -> B + Sync) -> Vec<B> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(4).min(all.len());
    std::thread::scope(|sc| {
        let work = || {
            let mut mine = vec![];
            while let Some(a) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                mine.push(f(a));
            }
            mine
        };
        let hands: Vec<_> = (0..threads).map(|_| sc.spawn(work)).collect();
        hands.into_iter().filter_map(|h| h.join().ok()).flatten().collect()
    })
}

/// Every conversation in `list` with its digest, from the project's file and, where that is missing or older, from the
/// recordings (at most four at a time). The file is written whole or not at all. `helped`: the helper has just made it, so
/// what it has is taken as it is (a conversation at work in another window has grown again by now).
fn digests(file: Option<&Path>, list: &[Earlier], helped: bool) -> Vec<Talk> {
    let mut kept: HashMap<String, Talk> = file.and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default().lines().filter_map(Talk::read).map(|t| (t.id.clone(), t)).collect();
    let had = kept.len();
    let mut out: Vec<Option<Talk>> = list.iter().map(|e| kept.remove(first_id(e)).filter(|t| helped || t.key == key(e))).collect();
    let missing: Vec<usize> = (0..list.len()).filter(|&i| out[i].is_none()).collect();
    for (i, t) in four(&missing, |&i| (i, digest(&list[i]))) {
        out[i] = Some(t);
    }
    let out: Vec<Talk> = out.into_iter().flatten().collect();
    // (also when one was taken off the lists: its words go from the file too)
    if let Some(f) = file.filter(|_| !missing.is_empty() || had != out.len()) {
        let _ = write(f, &out);
    }
    out
}

fn write(file: &Path, talks: &[Talk]) -> std::io::Result<()> {
    if let Some(d) = file.parent() {
        crate::platform::private_dir(d, true)?;
        crate::platform::make_private(d);
    }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    let mut o = std::io::BufWriter::new(crate::platform::private_file(&tmp, false)?);
    for t in talks {
        writeln!(o, "{}", t.line())?;
    }
    o.flush()?;
    drop(o);
    std::fs::rename(&tmp, file)
}

fn cache_file(cwd: &Path) -> Option<PathBuf> {
    let folder = crate::session_folder(cwd);
    Some(crate::platform::home()?.join(".cache/tazuna/recall").join(format!("{:016x}.jsonl", hash(&folder.to_string_lossy()))))
}

// ---------------------------------------------------------------- finding

/// A query's words, lower case, each once; a plural or a verb's ending goes, so "refunds" finds "refund".
fn words(q: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in q.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 1 || !w.is_ascii()) {
        let stem = ["ing", "ed", "es", "s"].iter().find_map(|end| w.strip_suffix(end)).filter(|r| w.is_ascii() && r.len() >= 4).unwrap_or(w);
        if !stem.is_empty() && !out.iter().any(|o| o == stem) {
            out.push(stem.into());
        }
    }
    out
}

/// Where `word` is in `text` (lower case): anywhere for a longer word ("session" in "loadsession"), at a word's start for a
/// short one ("go" is not in "algorithm").
fn places<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    let short = word.is_ascii() && word.len() < 4;
    text.match_indices(word).map(|(i, _)| i).filter(move |&i| !short || !text[..i].chars().next_back().is_some_and(char::is_alphanumeric))
}

/// The dates (YYYY-MM-DD) in a query as day counts, and the query without them.
fn dates(q: &str) -> (Vec<i64>, String) {
    let (mut days, mut rest) = (vec![], vec![]);
    for w in q.split_whitespace() {
        let t = w.trim_matches(|c: char| !c.is_ascii_digit());
        match crate::accounts::iso_secs(&format!("{t}T00:00:00Z")).filter(|_| t.len() == 10) {
            Some(s) => days.push(s.div_euclid(86_400)),
            None => rest.push(w),
        }
    }
    days.sort_unstable();
    (days, rest.join(" "))
}

struct Hit<'a> {
    talk: &'a Talk,
    n: usize,
    score: f64,
}

/// The messages with the query's words, best first: BM25 over every message, a word in the question counting twice, the
/// whole query as it stands half as much again; of two alike the newer.
fn find<'a>(talks: &'a [Talk], query: &[String], phrase: &str) -> Vec<Hit<'a>> {
    struct Doc<'a> { talk: &'a Talk, n: usize, counts: Vec<f64>, len: f64, whole: bool }
    let mut docs: Vec<Doc> = vec![];
    for t in talks {
        for (i, x) in t.said.iter().enumerate() {
            let (asked, rest) = (x.asked.to_lowercase(), format!("{}\n{}", x.said, x.did).to_lowercase());
            let counts: Vec<f64> = query.iter().map(|w| 2.0 * places(&asked, w).count() as f64 + places(&rest, w).count() as f64).collect();
            let whole = query.len() > 1 && (asked.contains(phrase) || rest.contains(phrase));
            docs.push(Doc { talk: t, n: i + 1, counts, len: (asked.len() + rest.len()) as f64 / 6.0, whole });
        }
    }
    let n = docs.len() as f64;
    let mean = (docs.iter().map(|d| d.len).sum::<f64>() / n.max(1.0)).max(1.0);
    let idf: Vec<f64> = (0..query.len()).map(|w| {
        let df = docs.iter().filter(|d| d.counts[w] > 0.0).count() as f64;
        (1.0 + (n - df + 0.5) / (df + 0.5)).ln()
    }).collect();
    let mut hits: Vec<Hit> = docs.iter().filter_map(|d| {
        let score: f64 = d.counts.iter().zip(&idf).map(|(c, i)| i * c * 2.2 / (c + 1.2 * (0.5 + 0.5 * d.len / mean))).sum();
        (score > 0.0).then_some(Hit { talk: d.talk, n: d.n, score: if d.whole { score * 1.5 } else { score } })
    }).collect();
    let at = |h: &Hit| h.talk.said[h.n - 1].at;
    hits.sort_by(|a, b| b.score.total_cmp(&a.score).then(at(b).cmp(&at(a))));
    hits
}

/// About `room` characters of `text` around where most of the words are, on one line.
fn around(text: &str, query: &[String], room: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= room {
        return text;
    }
    let low = text.to_lowercase();
    // (a letter whose lower case is longer moves what follows: then the start is good enough)
    let at = (low.len() == text.len()).then(|| {
        let all: Vec<(usize, usize)> = query.iter().enumerate().flat_map(|(k, w)| places(&low, w).take(50).map(move |i| (i, k))).collect();
        all.iter().map(|&(i, _)| {
            let near: HashSet<usize> = all.iter().filter(|(j, _)| (i..i + room * 3 / 4).contains(j)).map(|(_, k)| *k).collect();
            (near.len(), std::cmp::Reverse(i))
        }).max().map(|(_, i)| i.0)
    }).flatten().unwrap_or(0);
    let from = text.floor_char_boundary(at.saturating_sub(room / 4));
    let from = if from == 0 { 0 } else { text[from..].find(' ').map_or(from, |i| from + i + 1) };
    let cut: String = text[from..].chars().take(room).collect();
    let more = from + cut.len() < text.len();
    format!("{}{}{}", if from > 0 { "…" } else { "" }, cut.trim_end(), if more { "…" } else { "" })
}

/// "today 14:20", "yesterday 09:05", "Dec 12, 09:05", with the year when it is another one.
fn when(at: u64, now: u64) -> String {
    let (at, now) = (at as i64, now as i64);
    let (off, off_now) = (crate::platform::utc_offset(at), crate::platform::utc_offset(now));
    let (local, today) = (at + off, (now + off_now).div_euclid(86_400));
    let time = format!("{:02}:{:02}", local.rem_euclid(86_400) / 3600, local.rem_euclid(3600) / 60);
    let day = local.div_euclid(86_400);
    match today - day {
        0 => format!("today {time}"),
        1 => format!("yesterday {time}"),
        _ => {
            let (y, this) = (crate::accounts::civil(day).0, crate::accounts::civil(today).0);
            format!("{}{}, {time}", crate::accounts::date(at, off), if y == this { String::new() } else { format!(" {y}") })
        }
    }
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn title(e: &Earlier) -> String {
    let t = e.first.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > 70 { t.chars().take(70).collect::<String>() + "…" } else { t }
}

/// The messages a search shows, in how many conversations, and how many of one: some 700 tokens at most.
const SHOWN: usize = 6;
const OF_ONE: usize = 3;
const LISTED: usize = 15;

/// What a search answers: its text for the model, empty when no message has a word of it. `one`: only one conversation was
/// asked about, by its name. Then more places in it, each with more around it, so that no message has to be read in full
/// for a line of it (that is often ten times as long).
fn found(list: &[Earlier], talks: &[Talk], query: &str, now: u64, one: bool) -> String {
    let (of_one, asked, said) = if one { (5, 160, 700) } else { (OF_ONE, 110, 240) };
    let by: HashMap<&str, &Earlier> = list.iter().map(|e| (first_id(e), e)).collect();
    let (days, rest) = dates(query);
    let on = |x: &Said| days.is_empty() || {
        let d = (x.at as i64 + crate::platform::utc_offset(x.at as i64)).div_euclid(86_400);
        (days[0]..=days[days.len() - 1]).contains(&d)
    };
    let q = words(&rest);
    let head = |t: &Talk| by.get(t.id.as_str()).map(|e| format!("[{}] “{}”", handle(&t.id), title(e))).unwrap_or_default();
    if q.is_empty() {
        // no words: the latest conversations (of those days)
        let mut shown: Vec<(&Talk, usize, &Said)> = talks.iter().filter_map(|t| t.said.iter().enumerate().rev().find(|(_, x)| on(x)).map(|(i, x)| (t, i + 1, x))).collect();
        shown.sort_by_key(|(_, _, x)| std::cmp::Reverse(x.at));
        if shown.is_empty() {
            return if days.is_empty() { "No earlier conversations in this project.".into() } else { "No conversation of this project on that date.".into() };
        }
        let more = shown.len().saturating_sub(LISTED);
        let mut out = format!("{}, latest first. Read one with conversation (its messages) and message (one in full), or search with query.\n", plural(shown.len(), "conversation"));
        for (t, n, x) in shown.into_iter().take(LISTED) {
            // how it was left: the last message is often a "yes"
            let (what, left) = match x.said.get(x.answer..).filter(|a| !a.trim().is_empty()) { Some(a) => ("answered", a), None => ("asked", x.asked.as_str()) };
            out += &format!("{} ({}, {})\n  message {n} {what}: {}\n", head(t), when(x.at, now), plural(t.said.len(), "message"), around(left, &[], 140));
        }
        if more > 0 {
            out += &format!("({more} older not shown)\n");
        }
        return out;
    }
    let hits: Vec<Hit> = find(talks, &q, &rest.trim().to_lowercase()).into_iter().filter(|h| on(&h.talk.said[h.n - 1])).collect();
    // the best messages, those of one conversation together, in the order of its best
    let mut groups: Vec<(&Talk, Vec<usize>)> = vec![];
    let mut shown = 0;
    for h in &hits {
        if shown == SHOWN {
            break;
        }
        match groups.iter_mut().find(|(t, _)| t.id == h.talk.id) {
            Some((_, ns)) if ns.len() == of_one => continue,
            Some((_, ns)) => ns.push(h.n),
            None => groups.push((h.talk, vec![h.n])),
        }
        shown += 1;
    }
    if hits.is_empty() {
        return String::new();
    }
    let of = if hits.len() > shown { format!("The best {shown} of {} messages", hits.len()) } else { plural(shown, "message") };
    let mut out = format!("{of} with these words. Read one in full with its conversation and message.\n");
    for (t, ns) in groups {
        out += &format!("{} ({})\n", head(t), plural(t.said.len(), "message"));
        for n in ns {
            let x = &t.said[n - 1];
            out += &format!("  message {n}, {}: {}\n", when(x.at, now), around(&x.asked, &q, asked));
            // what was said, or the commands and files where only those have the words
            let (low, did) = (x.said.to_lowercase(), x.did.to_lowercase());
            let has = |t: &str| q.iter().any(|w| places(t, w).next().is_some());
            let (what, text) = if !has(&low) && has(&did) { ("did", &x.did) } else { ("reply", &x.said) };
            if !text.trim().is_empty() {
                out += &format!("    {what}: {}\n", around(text, &q, said));
            }
        }
    }
    out
}

/// The words in what the steps printed, which no digest holds: the recordings read as they are, latest first, until five
/// messages have them all in one step.
fn in_output(list: &[Earlier], q: &[String], now: u64) -> String {
    let (mut out, mut hits) = (String::new(), 0);
    let all = |text: &str| { let low = text.to_lowercase(); q.iter().all(|w| places(&low, w).next().is_some()) };
    // most conversations have not a line with them: only one that has is replayed
    let raw = |p: &PathBuf| crate::rec::open(p).is_ok_and(|f| f.split(b'\n').map_while(Result::ok)
        .any(|l| has(&l, b"tool_result") && all(&String::from_utf8_lossy(&l))));
    // (a few at a time, so that what a recent one has is found without reading the rest)
    let with = list.chunks(8).flat_map(|some| {
        let found: HashSet<&str> = four(some, |e| e.recordings.iter().any(raw).then(|| first_id(e))).into_iter().flatten().collect();
        some.iter().filter(move |e| found.contains(first_id(e)))
    });
    for e in with {
        let s = crate::replayed(e);
        let (mut n, mut last) = (0, 0);
        for b in &s.blocks {
            match b {
                Block::Prompt(_) => n += 1,
                Block::Tool(t) if n > last && let Some(r) = t.result.as_deref().filter(|r| all(r)) => {
                    if last == 0 {
                        out += &format!("[{}] “{}” ({})\n", handle(first_id(e)), title(e), when(e.last_at, now));
                    }
                    last = n;
                    hits += 1;
                    out += &format!("  message {n}, a step's output: {}\n", around(r, q, 280));
                }
                _ => {}
            }
            if hits == 5 {
                return out;
            }
        }
    }
    out
}

/// The sessions of the conversation the agent is in now, from the recording being written (LEAN_HERE): every one named in it
/// since the last new or resumed conversation began. It is no earlier one, and its own question would be the best hit.
fn here(recording: &Path) -> HashSet<String> {
    let text = std::fs::read(recording).unwrap_or_default();
    let mut ids = HashSet::new();
    for line in text.rsplit(|b| *b == b'\n') {
        let head = &line[..line.len().min(400)];
        if has(head, b"\"harness_notice\"") && (has(line, "── new conversation".as_bytes()) || has(line, "── resumed session".as_bytes())) {
            break;
        }
        if (has(head, b"\"subtype\":\"init\"") || has(line, b"\"tazuna_session_id\"")) && let Ok(v) = serde_json::from_slice::<Value>(line) {
            ids.extend([&v["e"]["session_id"], &v["e"]["tazuna_session_id"]].iter().filter_map(|i| i.as_str().map(String::from)));
        }
    }
    ids
}

fn is_here(e: &Earlier) -> bool {
    std::env::var_os("LEAN_HERE").is_some_and(|p| { let now = here(Path::new(&p)); e.ids.iter().any(|i| now.contains(i)) })
}

/// The project's conversations but the one the agent is in, latest first.
fn others(base: &Path, cwd: &Path) -> Vec<Earlier> {
    let now = std::env::var_os("LEAN_HERE").map(|p| here(Path::new(&p))).unwrap_or_default();
    crate::sessions_of(base, cwd).into_iter().filter(|e| !e.ids.iter().any(|i| now.contains(i))).collect()
}

/// `tazuna recall-digest FOLDER`: the project's digest brought up to date, in a process of its own. A tool server that read
/// the recordings itself kept some 150 MB for the rest of the session; this one gives all of it back.
pub fn digest_now(folder: &Path) -> anyhow::Result<()> {
    digests(cache_file(folder).as_deref(), &others(&crate::labels::dir()?, folder), false);
    Ok(())
}

/// The digests of `list`, the conversations of `folder`, brought up to date first where the file in `cache` is behind.
fn ready(cache: Option<&Path>, folder: &Path, list: &[Earlier]) -> Vec<Talk> {
    // the helper leaves the file ready; without one (a folder that cannot be written) it is all made here
    let helped = cache.is_some_and(|f| !cfg!(test) && !up_to_date(f, list)) && {
        let null = std::process::Stdio::null;
        std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg("recall-digest").arg(folder).stdin(null()).stdout(null()).stderr(null()).status()).is_ok_and(|s| s.success())
    };
    digests(cache, list, helped)
}

/// Where a conversation has a text: its latest message with it, counted from 1, how the question there begins, and the words
/// around.
#[derive(Debug, PartialEq)]
pub struct Mention {
    pub n: usize,
    pub asked: String,
    pub snippet: String,
}

/// The window's search inside messages: what was asked and said in the conversations of one folder.
pub struct Spoken(HashMap<String, Talk>);

impl Spoken {
    pub fn of(folder: &Path, list: &[Earlier]) -> Spoken {
        let cache = if cfg!(test) { None } else { cache_file(folder) };
        // it asks again with each word typed: a file of the last seconds is taken as it is, though a reply goes on
        let just = cache.as_ref().and_then(|f| std::fs::metadata(f).ok()?.modified().ok()?.elapsed().ok()).is_some_and(|e| e.as_secs() < 10);
        let talks = if just { digests(cache.as_deref(), list, true) } else { ready(cache.as_deref(), folder, list) };
        Spoken(talks.into_iter().map(|t| (t.id.clone(), t)).collect())
    }

    /// `q` in lower case, as it stands.
    pub fn mention(&self, e: &Earlier, q: &str) -> Option<Mention> {
        let t = self.0.get(first_id(e))?;
        t.said.iter().enumerate().rev().find_map(|(i, x)| {
            let snippet = passage(&x.asked, q).or_else(|| passage(&x.said, q))?;
            Some(Mention { n: i + 1, asked: x.asked.chars().take(200).collect(), snippet })
        })
    }
}

/// The words around the first place `text` has `q` (in lower case).
fn passage(text: &str, q: &str) -> Option<String> {
    let at = text.to_ascii_lowercase().find(q)?;
    let (lo, hi) = (text.floor_char_boundary(at.saturating_sub(42)), text.ceil_char_boundary((at + q.len() + 68).min(text.len())));
    Some(format!("{}{}{}", if lo > 0 { "…" } else { "" }, text[lo..hi].replace(['\n', '\r'], " ").trim(), if hi < text.len() { "…" } else { "" }))
}

/// Whether every conversation in `list` is in the digest as it is now.
fn up_to_date(file: &Path, list: &[Earlier]) -> bool {
    // (a folder without conversations has no file)
    if list.is_empty() {
        return true;
    }
    let Ok(f) = std::fs::File::open(file) else { return false };
    // the start of a line is enough: {"v":2,"id":"…","key":"…","x":[…
    let kept: HashSet<String> = std::io::BufReader::new(f).lines().map_while(Result::ok).filter_map(|l| l.split_once("\",\"x\":").map(|(head, _)| head.to_string())).collect();
    list.iter().all(|e| kept.contains(Talk { id: first_id(e).into(), key: key(e), said: vec![] }.line().to_string().split_once("\",\"x\":").map_or("", |(h, _)| h)))
}

/// A call of the tool: `picked` the conversation the user picked for this one, which message N is of when none is named.
pub fn lookup(picked: Option<&str>, input: &Value) -> Result<String, String> {
    let base = crate::labels::dir().map_err(|e| format!("{e:#}"))?;
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    answer(&base, &cwd, cache_file(&cwd).as_deref(), picked, input, crate::session::unix_now())
}

/// A conversation that was named: message N of it in full, the places in it that have the query's words, or its messages.
fn within(e: &Earlier, query: Option<&str>, message: &Value, now: u64) -> Result<String, String> {
    let (list, q) = (std::slice::from_ref(e), words(&dates(query.unwrap_or_default()).1));
    if q.is_empty() || !message.is_null() {
        return recap::read(&crate::replayed(e), message);
    }
    Ok(match found(list, &[digest(e)], query.unwrap_or_default(), now, true) {
        o if !o.is_empty() => o,
        _ => match in_output(list, &q, now) {
            o if o.is_empty() => "Nothing in this conversation has these words. Other words may, or leave query out for its messages.".into(),
            o => format!("Nothing said in it has these words, but a command's output does. Read one in full with its conversation and message.\n{o}"),
        },
    })
}

fn answer(base: &Path, cwd: &Path, cache: Option<&Path>, picked: Option<&str>, input: &Value, now: u64) -> Result<String, String> {
    let text = |k: &str| input[k].as_str().map(str::trim).filter(|t| !t.is_empty());
    let list = others(base, cwd);
    let message = &input["message"];
    let wanted = text("conversation").map(|c| c.trim_matches(['[', ']'])).or(picked.filter(|_| !message.is_null() || text("query").is_none()));
    if let Some(c) = wanted {
        let c = c.trim_start_matches("chat ").to_ascii_lowercase();
        if let Some(e) = list.iter().find(|e| handle(first_id(e)) == c || e.ids.iter().any(|i| *i == c)) {
            return within(e, text("query"), message, now);
        }
        // one of another project, by the ID the user gave (chats.rs): a search never names those
        let f = crate::chats::find(base, std::slice::from_ref(&c), cwd).pop()
            .ok_or_else(|| format!("no conversation {c} on this computer: search this project's with query, or leave everything out for the latest"))?;
        if crate::session_folder(cwd) == f.folder && is_here(&f.e) {
            return Err(format!("{c} is this conversation"));
        }
        let of = if crate::session_folder(cwd) == f.folder { String::new() } else { format!("(a conversation of another project, its files are in {})\n", crate::platform::plain(&f.folder)) };
        return within(&f.e, text("query"), message, now).map(|t| of + &t);
    }
    if !message.is_null() {
        return Err("which conversation? give conversation as a search or the list names it".into());
    }
    let query = text("query").unwrap_or_default();
    if list.is_empty() {
        return Ok("No earlier conversations in this project.".into());
    }
    let talks = ready(cache, cwd, &list);
    let q = words(&dates(query).1);
    let out = found(&list, &talks, query, now, false);
    if !out.is_empty() {
        return Ok(out);
    }
    Ok(match in_output(&list, &q, now) {
        o if o.is_empty() => format!("Nothing in {} of this project has these words. Other words may, or leave query out for the latest conversations.", plural(list.len(), "earlier conversation")),
        o => format!("Nothing said has these words, but a command's output does. Read one in full with its conversation and message.\n{o}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_766_500_000;

    struct Store {
        base: PathBuf,
        repo: PathBuf,
        rows: Vec<Value>,
    }

    impl Store {
        fn new(name: &str) -> Store {
            let base = std::env::temp_dir().join(format!("tazuna-recall-{name}-{}", std::process::id()));
            std::fs::remove_dir_all(&base).ok();
            std::fs::create_dir_all(base.join("repo")).unwrap();
            Store { repo: base.join("repo"), base, rows: vec![] }
        }

        /// A recording begun `ago` seconds before NOW, a line a second.
        fn record(&self, ago: u64, events: &[Value]) -> PathBuf {
            let p = self.base.join(format!("{}-repo-1.jsonl", NOW - ago));
            std::fs::write(&p, events.iter().enumerate().map(|(i, e)| json!({"t": i * 1000, "e": e}).to_string() + "\n").collect::<String>()).unwrap();
            p
        }

        fn row(&mut self, id: &str, ago: u64, prompt: &str, rec: &Path) {
            self.rows.push(json!({"prompt": prompt, "ts": NOW - ago, "meta": {"session_id": id, "cwd": self.repo, "recording": rec, "model": "claude-opus-5-5"}}));
            std::fs::write(self.base.join("runs.jsonl"), self.rows.iter().map(|r| format!("{r}\n")).collect::<String>()).unwrap();
        }

        fn talk(&mut self, id: &str, ago: u64, said: &[(&str, &str)]) -> PathBuf {
            let mut e = vec![init(id)];
            for (q, a) in said {
                e.extend([user(q), text(a), done(a, id)]);
            }
            let rec = self.record(ago, &e);
            self.row(id, ago, said[0].0, &rec);
            rec
        }

        fn cache(&self) -> PathBuf {
            self.base.join("cache/x.jsonl")
        }

        fn ask(&self, input: Value) -> Result<String, String> {
            answer(&self.base, &self.repo, Some(&self.cache()), None, &input, NOW)
        }
    }

    impl Drop for Store {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.base).ok();
        }
    }

    fn init(id: &str) -> Value {
        json!({"type": "system", "subtype": "init", "session_id": id, "model": "claude-opus-5-5"})
    }
    fn user(q: &str) -> Value {
        json!({"type": "harness_user", "text": q})
    }
    fn text(a: &str) -> Value {
        json!({"type": "assistant", "message": {"content": [{"type": "text", "text": a}]}})
    }
    fn done(a: &str, id: &str) -> Value {
        json!({"type": "result", "subtype": "success", "is_error": false, "result": a, "total_cost_usd": 0.01, "session_id": id})
    }
    fn bash(id: &str, command: &str, output: &str) -> [Value; 2] {
        [json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": command}}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": output}]}})]
    }

    /// Found by its words, named as the tool takes it back, and read in full by that name.
    #[test]
    fn a_search_finds_a_message_and_its_name_reads_it() {
        let mut s = Store::new("find");
        s.talk("s-1", 86_400 * 3, &[("why is refund rounding off?", "Banker's rounding: refunds now use quantize."), ("thanks", "Any time.")]);
        s.talk("s-2", 7_200, &[("rename the login page", "Renamed to sign-in.")]);
        let t = s.ask(json!({"query": "refunds rounding"})).unwrap();
        assert!(t.starts_with("1 message with these words.") && t.contains("“why is refund rounding off?” (2 messages)"), "{t}");
        assert!(t.contains("  message 1, ") && t.contains("    reply: Banker's rounding: refunds now use quantize.") && !t.contains("login"), "{t}");
        let name = t.split_once('[').unwrap().1.split_once(']').unwrap().0;
        assert_eq!(name, handle("s-1"));
        let m = s.ask(json!({"conversation": name, "message": 1})).unwrap();
        assert!(m.starts_with("Message 1 of 2\nUser: why is refund rounding off?") && m.contains("quantize"), "{m}");
        assert!(s.ask(json!({"conversation": format!("[{name}]")})).unwrap().starts_with("2 messages;"), "its messages; brackets and all");
        assert!(s.ask(json!({"conversation": "zzzzz"})).unwrap_err().contains("no conversation zzzzz"));
        assert!(s.ask(json!({"message": 1})).unwrap_err().contains("which conversation"));
        assert!(s.ask(json!({"query": "kubernetes"})).unwrap().starts_with("Nothing in 2 earlier conversations of this project"));
        // the conversation the user picked is the one meant where none is named; a search still goes over all of them
        let picked = |input: Value| answer(&s.base, &s.repo, None, Some("s-2"), &input, NOW).unwrap();
        assert!(picked(json!({"message": 1})).contains("rename the login page") && picked(json!({})).starts_with("1 message;"));
        assert!(picked(json!({"query": "refund"})).contains("Banker's"));
    }

    /// Words asked for in one conversation are looked for there only: more places than a search of them all shows, each with
    /// more around it, and what a command printed where nothing said has them.
    #[test]
    fn words_in_one_conversation() {
        let mut s = Store::new("within");
        let long = format!("{} The refund seed is 81731, kept in seeds.toml. {}", "Some other words here. ".repeat(60), "And more of them. ".repeat(60));
        let said: Vec<(String, String)> = (1..=7).map(|i| (format!("refund question {i}"), if i == 4 { long.clone() } else { "Nothing on it.".into() })).collect();
        s.talk("s-1", 86_400 * 3, &said.iter().map(|(q, a)| (q.as_str(), a.as_str())).collect::<Vec<_>>());
        s.talk("s-2", 7_200, &[("the refund seed elsewhere", "It is 5.")]);
        let [call, out] = bash("t1", "pytest -q", "FAILED test_login seed=99120\nmore");
        let rec = s.record(500, &[init("s-3"), user("run the tests"), call, out, text("One fails."), done("One fails.", "s-3")]);
        s.row("s-3", 500, "run the tests", &rec);
        let (a, c) = (handle("s-1"), handle("s-3"));
        let ask = |v: Value| s.ask(v).unwrap();
        let t = ask(json!({"conversation": a, "query": "refund seed"}));
        assert!(t.starts_with("The best 5 of 7 messages with these words. Read one in full") && t.contains(&format!("\n[{a}] “refund question 1” (7 messages)\n  message 4, ")), "{t}");
        assert!(t.contains("    reply: …") && t.contains("The refund seed is 81731, kept in seeds.toml.") && !t.contains("elsewhere"), "{t}");
        let all = ask(json!({"query": "refund seed"}));
        assert!(all.contains("elsewhere") && all.matches("  message ").count() == 4, "a search of them all is as before: {all}");
        let wide = |t: &str| t.lines().find(|l| l.contains("81731")).unwrap().chars().count();
        assert!((600..760).contains(&wide(&t)) && wide(&all) < 280, "{} and {}", wide(&t), wide(&all));
        // a message is meant where both are given; a date alone has no words to look for
        assert!(ask(json!({"conversation": a, "query": "refund", "message": 2})).starts_with("Message 2 of 7\n"));
        assert!(ask(json!({"conversation": a, "query": "2026-12-20"})).starts_with("7 messages;"));
        assert!(ask(json!({"conversation": a, "query": "kubernetes"})).starts_with("Nothing in this conversation has these words. "));
        let t = ask(json!({"conversation": c, "query": "99120"}));
        assert!(t.starts_with("Nothing said in it has these words, but a command's output does.") && t.contains("message 1, a step's output: FAILED test_login seed=99120"), "{t}");
        // the one the user picked is not meant by words alone (they go over all of them), as before
        assert!(answer(&s.base, &s.repo, None, Some("s-3"), &json!({"query": "refund seed"}), NOW).unwrap().contains("elsewhere"));
        // of another project: said first, and never by a search of this one's
        let far = s.base.join("far");
        std::fs::create_dir_all(&far).unwrap();
        crate::chats::tests::talk(&s.base, &far, "far-1", &[("why does the parser stall", "A lock is held over the read.")]);
        let f = handle("far-1");
        for (q, want) in [("parser lock", "1 message with these words."), ("kubernetes", "Nothing in this conversation")] {
            let t = ask(json!({"conversation": f, "query": q}));
            assert!(t.starts_with("(a conversation of another project, its files are in ") && t.split_once(")\n").unwrap().1.starts_with(want), "{t}");
        }
        assert!(!ask(json!({"query": "parser stall"})).contains("lock"));
    }

    /// Without words: the latest first, by how each was left, or those of a day.
    #[test]
    fn the_latest_conversations_and_those_of_a_day() {
        let mut s = Store::new("latest");
        s.talk("s-1", 86_400 * 3, &[("fix the build", "The build is green again."), ("thanks", "Any time.")]);
        s.talk("s-2", 60, &[("rename the login page", "Renamed to sign-in.")]);
        let t = s.ask(json!({})).unwrap();
        assert!(t.starts_with("2 conversations, latest first."), "{t}");
        assert!(t.find("login").unwrap() < t.find("fix the build").unwrap() && t.contains("message 2 answered: Any time."), "{t}");
        let day = |ago: u64| { let at = (NOW - ago) as i64; let (y, m, d) = crate::accounts::civil((at + crate::platform::utc_offset(at)).div_euclid(86_400)); format!("{y}-{m:02}-{d:02}") };
        let t = s.ask(json!({"query": day(86_400 * 3)})).unwrap();
        assert!(t.contains("fix the build") && !t.contains("login"), "{t}");
        assert_eq!(s.ask(json!({"query": "2020-01-01"})).unwrap(), "No conversation of this project on that date.");
        assert!(s.ask(json!({"query": format!("build {}", day(60))})).unwrap().starts_with("Nothing in"), "the word, but not on that day");
        assert_eq!(Store::new("none").ask(json!({"query": "x1"})).unwrap(), "No earlier conversations in this project.");
    }

    /// What only a command printed is found too, from the recordings, and said to be that.
    #[test]
    fn a_commands_output_is_found_where_nothing_said_has_it() {
        let mut s = Store::new("output");
        let [call, out] = bash("t1", "pytest -q", "FAILED test_refund seed=81731\nmore");
        let rec = s.record(500, &[init("s-1"), user("run the tests"), call, out, text("One fails."), done("One fails.", "s-1")]);
        s.row("s-1", 500, "run the tests", &rec);
        let t = s.ask(json!({"query": "81731"})).unwrap();
        assert!(t.starts_with("Nothing said has these words, but a command's output does.") && t.contains("message 1, a step's output: FAILED test_refund seed=81731"), "{t}");
        let t = s.ask(json!({"query": "pytest"})).unwrap();
        assert!(t.contains("    did: pytest -q"), "a command that ran: {t}");
    }

    /// The digest says what a full replay says: streamed words of a stopped reply too, which no finished message holds.
    #[test]
    fn the_digest_is_what_a_full_replay_says() {
        let mut s = Store::new("same");
        let piece = |t: &str| json!({"type": "stream_event", "event": {"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": t}}});
        let begin = [json!({"type": "stream_event", "event": {"type": "message_start", "message": {"usage": {}}}}),
            json!({"type": "stream_event", "event": {"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}})];
        let [call, out] = bash("t1", "cargo test\necho more", &"noise ".repeat(500));
        let edit = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t2", "name": "Edit", "input": {"file_path": "src/a.rs", "old_string": "a", "new_string": "b".repeat(9_000)}}]}});
        let mut e = vec![init("s-1"), user("fix it"), text("Looking."), call, out, edit, text("Fixed."), done("Fixed.", "s-1"), user("and explain")];
        e.extend(begin);
        e.extend([piece("Because the"), piece(" cache was st"), json!({"type": "harness_interrupt"})]);
        let rec = s.record(900, &e);
        s.row("s-1", 900, "fix it", &rec);
        let list = others(&s.base, &s.repo);
        let (d, full) = (digest(&list[0]), recap::said(&crate::replayed(&list[0])));
        assert_eq!(d.said.iter().map(|x| x.w.clone()).collect::<Vec<_>>(), full);
        assert_eq!((d.said[0].said.as_str(), &d.said[0].said[d.said[0].answer..], d.said[0].did.as_str()), ("Looking.\nFixed.", "\nFixed.", "src/a.rs\ncargo test"));
        assert_eq!(d.said[1].said, "Because the cache was st");
        assert_eq!((d.said[0].at, d.said[1].at), (NOW - 900 + 1, NOW - 900 + 8), "each at its own time");
    }

    /// A message keeps the time it was sent at however long the Mac slept before it: the recording's own clock stands still
    /// meanwhile, and the next line that says the wall clock (`w`) is its call's, just after it. One sent in the morning was
    /// the evening's before (2026-12-24).
    #[test]
    fn a_message_after_a_sleep_has_its_own_time() {
        let mut s = Store::new("slept");
        let call = json!({"type": "stream_event", "event": {"type": "message_start", "message": {"usage": {}}}});
        let (began, hour) = (NOW - 90_000, 3_600);
        // seconds by the recording's clock, the wall clock where the line says it, and the event
        let lines = [(0, None, init("s-1")), (1, None, user("fix it")), (2, Some(began + 2), call.clone()), (3, None, text("Fixed.")), (4, None, done("Fixed.", "s-1")),
            // one whose reply ended before a call, 8 hours asleep, then a message
            (4, None, user("again")), (5, None, done("", "s-1")),
            (5, None, user("and explain")), (7, Some(began + 8 * hour + 7), call.clone()), (8, None, text("Because.")), (9, Some(began + 8 * hour + 9), done("Because.", "s-1")),
            // 2 more, from a line of the reply's end on
            (10, None, user("thanks")), (12, Some(began + 10 * hour + 12), call), (13, None, text("Sure.")), (14, None, done("Sure.", "s-1")),
            // no call came after this one: as the last line before it has it
            (15, None, user("one more"))];
        let rec = s.base.join(format!("{began}-repo-1.jsonl"));
        std::fs::write(&rec, lines.iter().map(|(t, w, e)| format!("{{\"t\":{},{}\"e\":{e}}}\n", t * 1000, w.map_or(String::new(), |w: u64| format!("\"w\":{},", w * 1000)))).collect::<String>()).unwrap();
        s.row("s-1", 100, "fix it", &rec);
        let d = digest(&others(&s.base, &s.repo)[0]);
        assert_eq!(d.said.iter().map(|x| (x.asked.as_str(), x.at - began)).collect::<Vec<_>>(),
            [("fix it", 1), ("again", 4), ("and explain", 8 * hour + 5), ("thanks", 10 * hour + 10), ("one more", 10 * hour + 15)]);
    }

    /// The conversation the agent is in is no earlier one, whatever of it is in the log; the one before it in the same
    /// recording (/new) is.
    #[test]
    fn the_conversation_it_is_in_is_left_out() {
        let mut s = Store::new("here");
        let rec = s.record(300, &[init("s-1"), user("the refund bug"), text("Fixed."), done("Fixed.", "s-1"),
            json!({"type": "harness_notice", "text": "── new conversation ──", "error": false}),
            init("s-2"), user("do you remember the refund bug?"), init("s-3")]);
        assert_eq!(here(&rec), HashSet::from(["s-2".to_string(), "s-3".to_string()]));
        s.row("s-1", 300, "the refund bug", &rec);
        s.row("s-2", 200, "do you remember the refund bug?", &rec);
        assert_eq!(crate::sessions_of(&s.base, &s.repo).len(), 2);
        assert!(here(Path::new("/nowhere")).is_empty());
    }

    /// The digest's file: used as it is, read again where a conversation grew, without what was taken off the lists, and
    /// made anew where it is damaged. Only the user can read it.
    #[test]
    fn the_file_follows_the_conversations() {
        let mut s = Store::new("file");
        let rec = s.talk("s-1", 5_000, &[("fix the build", "Green again.")]);
        s.talk("s-2", 4_000, &[("rename the login page", "Renamed.")]);
        s.ask(json!({"query": "build"})).unwrap();
        let file = || std::fs::read_to_string(s.cache()).unwrap();
        assert!(file().lines().count() == 2 && up_to_date(&s.cache(), &others(&s.base, &s.repo)));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(s.cache()).unwrap().permissions().mode() & 0o777, 0o600);
        }
        // used, not read again: a word put into the file is found
        std::fs::write(s.cache(), file().replace("Green again.", "Greenish again.")).unwrap();
        assert!(s.ask(json!({"query": "greenish"})).unwrap().contains("Greenish"));
        // one that grew
        let more = [user("deploy it"), text("Deployed to staging."), done("Deployed to staging.", "s-1")];
        let old = std::fs::read_to_string(&rec).unwrap();
        std::fs::write(&rec, old + &more.iter().map(|e| json!({"t": 9_000, "e": e}).to_string() + "\n").collect::<String>()).unwrap();
        assert!(!up_to_date(&s.cache(), &others(&s.base, &s.repo)));
        assert!(s.ask(json!({"query": "staging"})).unwrap().contains("message 2, "));
        // damaged
        std::fs::write(s.cache(), "{\"v\":1,\"id\":\nnot json").unwrap();
        assert!(s.ask(json!({"query": "login"})).unwrap().contains("Renamed."));
        // taken off the lists: its words leave the file too
        crate::name_conversation(&s.base, "s-2", "hidden", json!(true)).unwrap();
        assert!(s.ask(json!({"query": "login"})).unwrap().starts_with("Nothing in 1 earlier conversation "));
        assert!(!file().contains("login"));
    }

    #[test]
    fn a_querys_words() {
        assert_eq!(words("Refunds, the REFUND rounding (go)"), ["refund", "the", "round", "go"]);
        assert_eq!(words("größe 確定申告 a"), ["größe", "確定申告"]);
        let n = |t: &str, w: &str| places(t, w).count();
        assert_eq!((n("algorithm in go, go-lang", "go"), n("loadsession", "session")), (2, 1), "a short word at a word's start only");
        assert_eq!(dates("what 2026-12-10, login"), (vec![crate::accounts::iso_secs("2026-12-10T00:00:00Z").unwrap() / 86_400], "what login".to_string()));
    }

    #[test]
    fn the_words_around_the_best_place() {
        let long = format!("{} the refund seed is 81731 here {}", "aa ".repeat(200), "bb ".repeat(200));
        let t = around(&long, &words("refund seed"), 60);
        assert!(t.starts_with('…') && t.ends_with('…') && t.contains("refund seed is 81731") && t.chars().count() < 64, "{t}");
        assert_eq!(around(" a\n b ", &[], 10), "a b");
        assert!(around(&"é".repeat(300), &words("é"), 50).chars().count() <= 52);
    }

    /// The setting (Settings: "Look up earlier conversations"), and TAZUNA_RECALL before it.
    #[test]
    fn on_unless_switched_off() {
        assert!(enabled_in(None, None) && enabled_in(None, Some("on\n")) && enabled_in(Some("1"), Some("off")));
        assert!(!enabled_in(None, Some("off\n")) && !enabled_in(Some("0"), None));
    }

    /// The definition is in every request of a live session: it stays short.
    #[test]
    fn a_short_definition() {
        assert!(tool().to_string().len() / 4 < 190, "{}", tool().to_string().len() / 4);
    }
}
