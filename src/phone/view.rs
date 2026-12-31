//! What a phone gets of a conversation: the window's own view (session.rs `view`), lighter, and of it only what changed
//! since the phone last got it. Nothing is lost by it: what a step read or wrote, and older messages, come when they are
//! asked for (host.rs `step`, `more`). Another of the user's computers gets all of it (`All`), again only what changed.

use super::link::slim_input;
use serde_json::{Map, Value, json};
use std::sync::atomic::{AtomicU64, Ordering};

/// What a phone draws besides the messages.
const TOP: [&str; 23] = ["model", "effort", "cwd", "mode", "activity", "cost", "usage", "turns", "context", "context_window", "waiting", "paused", "stopping", "compacting", "session_id",
    "untrusted", "asking", "changes", "files", "provider", "worktree_isolated", "limits", "limits_reset"];
/// The messages a conversation opens with: at least so many of the user's, and so many blocks.
const PROMPTS: usize = 3;
const BLOCKS: usize = 40;
/// One message with this many steps is cut in the middle.
const LONGEST: usize = 400;

/// The lists of a view that come as only what changed, and where each says from which of its items on.
const LISTS: [(&str, &str); 3] = [("blocks", "from"), ("calls", "calls_from"), ("subagents", "subagents_from")];

/// A number no other item has: an item that keeps its number is as it was.
fn number() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed)
}

/// A conversation as its tazuna sends it, put together again from the lines that carry only what changed.
#[derive(Default)]
pub struct Whole {
    pub top: Map<String, Value>,
    pub blocks: Vec<Value>,
    calls: Vec<Value>,
    subagents: Vec<Value>,
    numbers: [Vec<u64>; 3],
    /// the last of the news it heard (`hear`): one that got lost on the way is noticed
    heard: u64,
}

impl Whole {
    fn list(&mut self, i: usize) -> &mut Vec<Value> {
        [&mut self.blocks, &mut self.calls, &mut self.subagents].into_iter().nth(i).expect("one of three")
    }

    /// Items `more` of list `i` in place of those from `from` on.
    fn put(&mut self, i: usize, from: usize, more: Vec<Value>) {
        self.numbers[i].truncate(from);
        self.numbers[i].extend(more.iter().map(|_| number()));
        let l = self.list(i);
        l.truncate(from);
        l.extend(more);
    }

    /// A `view` line. False: it goes on from blocks that never came (then it is asked for whole).
    pub fn take(&mut self, mut v: Value) -> bool {
        let from = LISTS.map(|(_, k)| v[k].as_u64().unwrap_or(0) as usize);
        if (0..3).any(|i| from[i] > self.numbers[i].len()) {
            return false;
        }
        for (i, (k, at)) in LISTS.iter().enumerate() {
            let more = v[*k].take();
            self.put(i, from[i], if let Value::Array(a) = more { a } else { vec![] });
            if let Value::Object(o) = &mut v {
                o.remove(*k);
                o.remove(*at);
            }
        }
        if let Value::Object(mut o) = v {
            o.remove("type");
            self.top = o;
        }
        true
    }

    /// What `All::news` of the other computer said. False: it goes on from what never came.
    pub fn hear(&mut self, v: &Value) -> bool {
        let n = v["n"].as_u64().unwrap_or(0);
        if v["whole"] == true {
            *self = Self::default();
        } else if n != self.heard + 1 {
            return false;
        }
        self.heard = n;
        for (k, x) in v["top"].as_object().into_iter().flatten() {
            self.top.insert(k.clone(), x.clone());
        }
        for (i, (k, at)) in LISTS.iter().enumerate() {
            let Some(from) = v[*at].as_u64().map(|n| n as usize) else { continue };
            if from > self.numbers[i].len() {
                return false;
            }
            let mut more = v[*k].as_array().cloned().unwrap_or_default();
            // (words that came to the block before them)
            let grows = if i == 0 { v["add"].as_str() } else { None };
            let from = match grows.and_then(|t| Some((t, self.blocks.get(from.checked_sub(1)?)?.clone()))) {
                Some((t, mut b)) => {
                    b["text"] = json!(format!("{}{t}", b["text"].as_str().unwrap_or_default()));
                    more.insert(0, b);
                    from - 1
                }
                None => from,
            };
            self.put(i, from, more);
        }
        true
    }

    /// As it is once its computer cannot be reached: nothing runs or asks as far as one can see from here.
    pub fn still(&mut self) {
        let from = self.blocks.iter().position(|b| b["running"] == true || b["live"] == true || b["queued"] == true).unwrap_or(self.blocks.len());
        let mut last: Vec<Value> = self.blocks[from..].iter().filter(|b| b["queued"] != true).cloned().collect();
        for b in &mut last {
            if b["running"] == true {
                (b["running"], b["stopped"]) = (json!(false), json!(true));
            }
            if b["live"] == true {
                b["live"] = json!(false);
            }
        }
        self.put(0, from, last);
        for k in ["asking", "live", "quiet_since", "waiting", "paused", "compacting_since"] {
            self.top.insert(k.into(), Value::Null);
        }
        for k in ["stopping", "compacting"] {
            self.top.insert(k.into(), json!(false));
        }
        self.top.insert("activity".into(), json!(if self.blocks.is_empty() { "Ready" } else { "Done" }));
        let tasks: Vec<Value> = self.top.get("tasks").and_then(Value::as_array).into_iter().flatten().filter(|t| t["running"] != true).cloned().collect();
        self.top.insert("tasks".into(), json!(tasks));
    }

    /// All of it, as it is kept on disk and as `take` reads it.
    pub fn all(&self) -> Value {
        let mut v: Value = self.top.clone().into();
        (v["type"], v["blocks"], v["calls"], v["subagents"]) = (json!("view"), json!(self.blocks), json!(self.calls), json!(self.subagents));
        v
    }

    /// The first block a phone gets when it opens the conversation; `before`: the next older ones, up to that one.
    pub fn start(&self, before: usize) -> usize {
        let mut prompts = 0;
        for i in (0..before.min(self.blocks.len())).rev() {
            let theirs = self.blocks[i]["kind"] == "prompt";
            prompts += theirs as usize;
            let n = before.min(self.blocks.len()) - i;
            if theirs && prompts >= PROMPTS && n >= BLOCKS || n >= LONGEST {
                return i;
            }
        }
        0
    }
}

/// A block as a phone gets it: a step without what it read or wrote, thinking without its text.
fn slim(b: &Value) -> Value {
    let keep = |keys: &[&str]| -> Value { keys.iter().filter_map(|k| Some((k.to_string(), b.get(*k)?.clone()))).collect::<Map<_, _>>().into() };
    match b["kind"].as_str() {
        Some("tool") => {
            let mut v = keep(&["kind", "id", "name", "error", "declined", "refused", "unclear", "tests", "secs", "running", "stopped"]);
            v["input"] = slim_input(&b["input"]);
            // (on a page, what was pressed there is named by its own lines alone: browse.rs)
            if crate::session::own_name(b["name"].as_str().unwrap_or_default()) == "browser" && let Some(r) = b["result"].as_str() {
                let n = b["input"]["do"].as_array().map_or(1, Vec::len).min(20);
                v["result"] = json!(crate::browse::said_lines(r, n).into_iter().map(|l| crate::session::shown(l, 200)).collect::<Vec<_>>().join("\n"));
            }
            v
        }
        Some("thinking") => keep(&["kind", "tokens", "live", "exact"]),
        Some("verify") => {
            let mut v = b.clone();
            v.as_object_mut().map(|o| o.remove("output"));
            v
        }
        Some("earlier") => keep(&["kind", "id", "title", "tokens", "chats"]),
        _ => b.clone(),
    }
}

/// Up to so many bytes of a conversation go to another computer at once (seal.rs opens 24 MB): of a larger one its newest part.
const LARGE: usize = 12 << 20;

/// What another computer has of a conversation, or the window here of one that is on another computer.
#[derive(Default)]
pub struct All {
    top: Map<String, Value>,
    numbers: [Vec<u64>; 3],
    /// the last block as it has it: a reply that streams goes out once, not again with each word
    last: Option<Value>,
    /// what was sent so far; 0: nothing yet, and the next is `whole`
    sent: u64,
}

impl All {
    /// What `w` has that it has not: None where that is nothing.
    pub fn news(&mut self, w: &Whole) -> Option<Value> {
        let (mut out, begun) = (json!({}), self.sent > 0);
        let changed: Map<_, _> = w.top.iter().filter(|(k, v)| self.top.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone()))
            // (one that is said no more is over)
            .chain(self.top.keys().filter(|k| !w.top.contains_key(*k)).map(|k| (k.clone(), Value::Null))).collect();
        if !changed.is_empty() {
            out["top"] = changed.into();
        }
        for (i, list) in [&w.blocks, &w.calls, &w.subagents].into_iter().enumerate() {
            let (was, is) = (&self.numbers[i], &w.numbers[i]);
            let mut from = was.iter().zip(is).take_while(|(a, b)| a == b).count();
            if begun && from == was.len() && from == is.len() {
                continue;
            }
            if i == 0 && begun && from + 1 == was.len() && let (Some(a), Some(b)) = (&self.last, list.get(from)) && let Some(more) = grown(a, b) {
                out["add"] = json!(more);
                from += 1;
            }
            let (k, at) = LISTS[i];
            (out[at], out[k]) = (json!(from), if i == 0 && !begun { json!(newest(list)) } else { json!(list[from..]) });
        }
        if !begun {
            out["whole"] = json!(true);
        }
        if out.as_object().is_none_or(Map::is_empty) {
            return None;
        }
        (self.top, self.numbers, self.last, self.sent) = (w.top.clone(), w.numbers.clone(), w.blocks.last().cloned(), self.sent + 1);
        out["n"] = json!(self.sent);
        Some(out)
    }

    /// The same as a line for the window here, which takes `take`'s way of saying it; None where nothing changed. `more`: what
    /// this computer has to say beside it, behind the last block.
    pub fn line(&mut self, w: &Whole, more: &[Value]) -> Value {
        let mut v: Value = w.top.clone().into();
        v["type"] = json!("view");
        for (i, list) in [&w.blocks, &w.calls, &w.subagents].into_iter().enumerate() {
            let from = self.numbers[i].iter().zip(&w.numbers[i]).take_while(|(a, b)| a == b).count();
            let (k, at) = LISTS[i];
            v[at] = json!(from);
            v[k] = if i == 0 { list[from..].iter().chain(more).cloned().collect() } else { json!(list[from..]) };
        }
        self.numbers = w.numbers.clone();
        v
    }
}

/// The blocks that go out first: all, or of a very long conversation its newest part, each older one an empty block, so that
/// what counts blocks still finds its own.
fn newest(blocks: &[Value]) -> Vec<Value> {
    let mut size = 0;
    let fit = blocks.iter().rev().take_while(|b| { size += b.to_string().len(); size <= LARGE }).count();
    let left = blocks.len() - fit;
    let empty = json!({"kind": "text", "text": "", "live": false});
    let mut out: Vec<Value> = std::iter::repeat_n(empty, left).chain(blocks[left..].iter().cloned()).collect();
    if left > 0 {
        out[0] = json!({"kind": "notice", "error": false, "text": "This conversation is very long. Its older part is only shown on the computer it runs on."});
    }
    out
}

/// What one phone has of a conversation.
#[derive(Default)]
pub struct Sent {
    /// its first block
    pub base: usize,
    top: Map<String, Value>,
    blocks: Vec<Value>,
    /// it has some of it: before that, `news` says that it is `whole`, and the phone forgets what it had
    begun: bool,
}

impl Sent {
    pub fn from(base: usize) -> Self {
        Self { base, ..Default::default() }
    }

    /// What `w` has that the phone has not: None where that is nothing. The phone takes the blocks from `from` on in place of
    /// its own, and `add` to the end of the block before them: a reply that streams goes out once, not again with each word.
    pub fn news(&mut self, w: &Whole) -> Option<Value> {
        self.base = self.base.min(w.blocks.len());
        let blocks: Vec<Value> = w.blocks[self.base..].iter().map(slim).collect();
        let whole: Map<_, _> = TOP.iter().filter_map(|k| Some((k.to_string(), w.top.get(*k)?.clone()))).collect();
        let top: Map<_, _> = whole.iter().filter(|(k, v)| self.top.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
        let mut from = self.blocks.iter().zip(&blocks).take_while(|(a, b)| a == b).count();
        let mut out = json!({});
        if !top.is_empty() {
            out["top"] = top.into();
        }
        if let (Some(a), Some(b)) = (self.blocks.get(from), blocks.get(from))
            && let Some(more) = grown(a, b)
        {
            out["add"] = json!(more);
            from += 1;
        }
        if !self.begun {
            out["whole"] = json!(true);
        }
        if !self.begun || out.get("add").is_some() || from < blocks.len() || blocks.len() != self.blocks.len() {
            (out["from"], out["blocks"]) = (json!(self.base + from), json!(blocks[from.min(blocks.len())..]));
        }
        if out.as_object().is_none_or(Map::is_empty) {
            return None;
        }
        (self.top, self.blocks, self.begun) = (whole, blocks, true);
        Some(out)
    }
}

/// The text that came to `a`, where that is all the difference.
fn grown(a: &Value, b: &Value) -> Option<String> {
    let (x, y) = (a["text"].as_str()?, b["text"].as_str()?);
    let more = y.strip_prefix(x)?;
    let rest = |v: &Value| v.as_object().map(|o| o.iter().filter(|(k, _)| *k != "text").map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>());
    (rest(a) == rest(b)).then(|| more.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The phone's side of `news` (desktop/phone/state.ts does the same).
    fn put(have: &mut (Map<String, Value>, Vec<Value>), base: usize, v: &Value) {
        for (k, x) in v["top"].as_object().into_iter().flatten() {
            have.0.insert(k.clone(), x.clone());
        }
        if let Some(from) = v["from"].as_u64() {
            let from = from as usize - base;
            have.1.truncate(from);
            if let Some(t) = v["add"].as_str() {
                let last = have.1.last_mut().unwrap();
                last["text"] = json!(format!("{}{t}", last["text"].as_str().unwrap()));
            }
            have.1.extend(v["blocks"].as_array().unwrap().iter().cloned());
        }
    }

    fn view(from: usize, blocks: Value, more: Value) -> Value {
        let mut v = json!({"type": "view", "from": from, "blocks": blocks, "mode": "auto", "calls": [1, 2, 3], "cache": {"x": 1}});
        for (k, x) in more.as_object().into_iter().flatten() {
            v[k] = x.clone();
        }
        v
    }

    #[test]
    fn a_reply_that_streams_goes_out_once() {
        let (mut w, mut sent, mut have) = (Whole::default(), Sent::default(), (Map::new(), vec![]));
        let text = |t: &str, live: bool| json!({"kind": "text", "text": t, "live": live});
        assert!(w.take(view(0, json!([{"kind": "prompt", "text": "hi"}, text("Wor", true)]), json!({}))));
        let n = sent.news(&w).unwrap();
        assert!(n["top"].get("calls").is_none() && n["top"].get("cache").is_none(), "{n}");
        put(&mut have, 0, &n);
        let long = format!("Words{}", " and words".repeat(500));
        assert!(w.take(view(1, json!([text(&long, true)]), json!({}))));
        let n = sent.news(&w).unwrap();
        put(&mut have, 0, &n);
        assert_eq!((n["add"].as_str().unwrap().len(), &n["blocks"], n.get("top")), (long.len() - 3, &json!([]), None));
        assert!(sent.news(&w).is_none(), "nothing new, nothing sent");
        // it ends: the block changes, a new one comes, the mode too
        assert!(w.take(view(1, json!([text(&long, false), {"kind": "done", "ok": true}]), json!({"mode": "ask"}))));
        let n = sent.news(&w).unwrap();
        assert_eq!((&n["top"], &n["from"]), (&json!({"mode": "ask"}), &json!(1)));
        put(&mut have, 0, &n);
        // a queued message goes away again
        assert!(w.take(view(3, json!([{"kind": "prompt", "text": "next", "queued": true}]), json!({"mode": "ask"}))));
        put(&mut have, 0, &sent.news(&w).unwrap());
        assert_eq!(have.1.len(), 4);
        assert!(w.take(view(3, json!([]), json!({"mode": "ask"}))));
        put(&mut have, 0, &sent.news(&w).unwrap());
        assert_eq!(have.1, w.blocks);
        assert_eq!(have.0["mode"], "ask");
        assert!(!w.take(view(9, json!([]), json!({}))), "from blocks that never came");
    }

    /// Everything the window here gets comes to the other computer, whatever changed, and only what changed goes out.
    #[test]
    fn another_computer_has_all_of_it() {
        let (mut here, mut sent, mut there) = (Whole::default(), All::default(), Whole::default());
        let mut same = |here: &Whole, there: &mut Whole| {
            let n = sent.news(here);
            if let Some(n) = &n {
                assert!(there.hear(n));
            }
            // (nothing and null are one)
            let said = |w: &Whole| -> Map<_, _> { w.all().as_object().unwrap().iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect() };
            assert_eq!(said(here), said(there));
            assert!(sent.news(here).is_none(), "nothing new, nothing sent");
            n
        };
        let line = |from: usize, blocks: Value, more: Value| view(from, blocks, more);
        let text = |t: &str, live: bool| json!({"kind": "text", "text": t, "live": live});
        let step = json!({"kind": "tool", "id": "t", "name": "Edit", "input": {"new": "x".repeat(900)}, "result": "done", "running": true});
        assert!(here.take(line(0, json!([{"kind": "prompt", "text": "hi"}, step, text("Wor", true)]), json!({"calls_from": 0}))));
        let n = same(&here, &mut there).unwrap();
        assert_eq!((&n["whole"], n["blocks"][1]["input"]["new"].as_str().map(str::len), &n["calls"]), (&json!(true), Some(900), &json!([1, 2, 3])));
        // words, a call that grew, one more
        assert!(here.take(line(2, json!([text("Words", true)]), json!({"calls_from": 2, "calls": [4, 5]}))));
        let n = same(&here, &mut there).unwrap();
        assert_eq!((&n["add"], &n["blocks"], &n["calls_from"], &n["calls"], n.get("top")), (&json!("ds"), &json!([]), &json!(2), &json!([4, 5]), None));
        // a step of before ends, the reply too; something that is said no more
        assert!(here.take(line(1, json!([{"kind": "tool", "id": "t", "running": false}, text("Words.", false), {"kind": "done"}]), json!({"calls_from": 4, "calls": [], "restored": true}))));
        same(&here, &mut there).unwrap();
        assert!(here.take(line(4, json!([]), json!({"calls_from": 4, "calls": [], "mode": "ask"}))));
        let n = same(&here, &mut there).unwrap();
        assert_eq!((&n["top"], n.get("from")), (&json!({"mode": "ask", "restored": null}), None), "{n}");
        assert!(!here.take(line(9, json!([]), json!({"calls_from": 4}))) && !there.hear(&json!({"n": 5, "from": 9, "blocks": []})), "from blocks that never came");
        assert!(!there.hear(&json!({"n": 7, "top": {"mode": "auto"}})), "one got lost");
        // kept on disk and read again it is the same
        let mut kept = Whole::default();
        assert!(kept.take(there.all()));
        assert_eq!(kept.all(), there.all());
    }

    /// The window of the other computer hears it in the way of its own conversations.
    #[test]
    fn the_window_there_gets_only_what_changed_too() {
        let (mut w, mut told) = (Whole::default(), All::default());
        assert!(w.take(view(0, json!([{"kind": "prompt", "text": "a"}, {"kind": "text", "text": "b", "live": true}]), json!({}))));
        let v = told.line(&w, &[]);
        assert_eq!((&v["type"], &v["from"], v["blocks"].as_array().map(Vec::len), &v["calls"], &v["mode"]), (&json!("view"), &json!(0), Some(2), &json!([1, 2, 3]), &json!("auto")));
        assert!(w.hear(&json!({"n": 1, "add": "c", "from": 2, "blocks": [{"kind": "done"}]})));
        let v = told.line(&w, &[json!({"kind": "notice", "text": "not sent"})]);
        assert_eq!((&v["from"], &v["blocks"], &v["calls_from"], &v["calls"]), (&json!(1), &json!([{"kind": "text", "text": "bc", "live": true}, {"kind": "done"}, {"kind": "notice", "text": "not sent"}]), &json!(3), &json!([])));
        // its computer is gone: what ran there is not said to run
        assert!(w.hear(&json!({"n": 2, "from": 2, "blocks": [{"kind": "tool", "running": true}, {"kind": "prompt", "text": "next", "queued": true}], "top": {"asking": {"id": "1"}, "activity": "Tool", "tasks": [{"running": true}, {"running": false}]}})));
        w.still();
        let v = told.line(&w, &[]);
        assert_eq!((&v["asking"], &v["activity"], &v["tasks"]), (&Value::Null, &json!("Done"), &json!([{"running": false}])));
        assert_eq!(v["blocks"], json!([{"kind": "text", "text": "bc", "live": false}, {"kind": "tool", "running": false, "stopped": true}]));
    }

    #[test]
    fn of_a_very_long_one_the_newest_part_goes_out() {
        let big = json!({"kind": "tool", "input": "x".repeat(1 << 20)});
        let blocks: Vec<Value> = std::iter::repeat_n(big, 20).chain([json!({"kind": "done"})]).collect();
        let out = newest(&blocks);
        assert_eq!((out.len(), &out[0]["kind"], &out[1]["text"], &out[20]["kind"]), (21, &json!("notice"), &json!(""), &json!("done")));
        assert!(out.iter().map(|b| b.to_string().len()).sum::<usize>() <= LARGE + 21 * 60 && out[10]["input"].is_string());
        assert_eq!(newest(&blocks[18..]), blocks[18..]);
    }

    #[test]
    fn a_step_is_light_and_a_long_conversation_opens_at_its_end() {
        let big = "x".repeat(50_000);
        let step = json!({"kind": "tool", "id": "t", "name": "Edit", "input": {"file_path": "a.rs", "new_string": big}, "result": big, "running": false, "error": false});
        let mut w = Whole::default();
        let mut blocks = vec![];
        for i in 0..200 {
            blocks.push(json!({"kind": "prompt", "text": format!("message {i}")}));
            blocks.extend(std::iter::repeat_n(step.clone(), 4));
        }
        w.take(view(0, json!(blocks), json!({})));
        let base = w.start(usize::MAX.min(w.blocks.len()));
        assert_eq!((base % 5, w.blocks[base]["text"].as_str()), (0, Some("message 192")), "from a message of the user's");
        let mut sent = Sent::from(base);
        let n = sent.news(&w).unwrap();
        assert!(n.to_string().len() < 40_000, "{}", n.to_string().len());
        assert_eq!((n["from"].as_u64(), n["blocks"][1].get("result"), &n["blocks"][1]["input"]["file_path"]), (Some(base as u64), None, &json!("a.rs")));
        // a step on a page: the names of what was pressed there, nothing of what the page said
        let on = slim(&json!({"kind": "tool", "id": "b", "name": "mcp__tazuna_window__browser", "input": {"do": [{"do": "click", "on": 3}, {"do": "read"}, {"do": "click", "on": 4}]}, "result": "1. clicked “Save”\n2. read the page\nA page | a.example\n3. of its own list\n3. click: “Next” is covered: div"}));
        assert_eq!(on["result"], "1. clicked “Save”\n2. read the page\n3. click: “Next” is covered: div");
        // the older ones: up to where it began, and a short one whole
        assert_eq!((w.start(base), w.start(3), Whole::default().start(0)), (920, 0, 0));
    }
}
