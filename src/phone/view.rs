//! What a phone gets of a conversation: the window's own view (session.rs `view`), lighter, and of it only what changed
//! since the phone last got it. Nothing is lost by it: what a step read or wrote, and older messages, come when they are
//! asked for (host.rs `step`, `more`).

use super::link::slim_input;
use serde_json::{Map, Value, json};

/// What a phone draws besides the messages.
const TOP: [&str; 22] = ["model", "effort", "cwd", "mode", "activity", "cost", "usage", "turns", "context", "context_window", "waiting", "stopping", "compacting", "session_id",
    "untrusted", "asking", "changes", "files", "provider", "worktree_isolated", "limits", "limits_reset"];
/// The messages a conversation opens with: at least so many of the user's, and so many blocks.
const PROMPTS: usize = 3;
const BLOCKS: usize = 40;
/// One message with this many steps is cut in the middle.
const LONGEST: usize = 400;

/// A conversation as its tazuna sends it, put together again from the lines that carry only what changed.
#[derive(Default)]
pub struct Whole {
    pub top: Map<String, Value>,
    pub blocks: Vec<Value>,
}

impl Whole {
    /// A `view` line. False: it goes on from blocks that never came (then it is asked for whole).
    pub fn take(&mut self, mut v: Value) -> bool {
        let from = v["from"].as_u64().unwrap_or(0) as usize;
        if from > self.blocks.len() {
            return false;
        }
        self.blocks.truncate(from);
        if let Value::Array(more) = v["blocks"].take() {
            self.blocks.extend(more);
        }
        if let Value::Object(o) = v {
            self.top = TOP.iter().filter_map(|k| Some((k.to_string(), o.get(*k)?.clone()))).collect();
        }
        true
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
        Some("earlier") => keep(&["kind", "id", "title", "tokens"]),
        _ => b.clone(),
    }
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
        let top: Map<_, _> = w.top.iter().filter(|(k, v)| self.top.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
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
        (self.top, self.blocks, self.begun) = (w.top.clone(), blocks, true);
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
