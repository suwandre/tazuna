//! Replays a recorded run (`{"t": ms, "e": event}` per line) on a virtual clock.

use anyhow::{Context, Result};
use serde_json::Value;
use std::path::Path;

pub struct Replay {
    pub prompt: String,
    pub effort: String,
    events: Vec<(f64, Value)>,
    /// Each event's wall clock where its line says it (`w`, Unix ms: a call's start, a reply's end, live.rs record), beside
    /// `events`.
    pub walls: Vec<Option<f64>>,
    /// Those lines alone: the raw `t` of each, and the Unix ms its `t` counts from (later after each sleep).
    bases: Vec<(f64, f64)>,
    /// Lines that are no JSON: cut off by a full disk or a crash. What they held is missing, the rest is here.
    pub damaged: usize,
    next: usize,
    pub clock: f64,
    pub speed: f64,
    pub paused: bool,
}

/// Idle gaps (waiting on the model) longer than this are shortened so the replay stays watchable.
const MAX_GAP_MS: f64 = 1200.0;

impl Replay {
    pub fn load(path: &Path, raw_timing: bool) -> Result<Self> {
        let mut r = Self::read(path, false)?;
        if !raw_timing {
            r.squash();
        }
        Ok(r)
    }

    /// A conversation to open again: its events at their own times, the streamed pieces of one text as one, at the first's.
    /// Each on its own is some 2 kB in memory for a word or two, and 20 MB of recordings held 127 (2026-12-28).
    pub fn whole(path: &Path) -> Result<Self> {
        Self::read(path, true)
    }

    fn read(path: &Path, join: bool) -> Result<Self> {
        let mut from = crate::rec::open(path).with_context(|| format!("reading {}", path.display()))?;
        let (mut events, mut walls, mut bases, mut last) = (Vec::<(f64, Value)>::new(), Vec::new(), Vec::new(), 0.0);
        let (mut prompt, mut effort, mut damaged) = (String::new(), String::from("?"), 0);
        let mut line = Vec::new();
        loop {
            line.clear();
            match std::io::BufRead::read_until(&mut from, b'\n', &mut line) {
                Ok(0) => break,
                Ok(_) => {}
                // (a packed one damaged halfway: what came before it is here)
                Err(_) => { damaged += 1; break }
            }
            if line.trim_ascii().is_empty() {
                continue;
            }
            // (one such line once hid the whole conversation, without a word)
            let Ok(mut r) = serde_json::from_slice::<Value>(&line).or_else(|_| serde_json::from_str(&String::from_utf8_lossy(&line))) else {
                damaged += 1;
                continue;
            };
            if let Some(p) = r["prompt"].as_str() {
                // header written by recordings/record.py: the prompt and effort are not part of the stream
                prompt = p.to_string();
                effort = r["effort"].as_str().unwrap_or("?").to_string();
                continue;
            }
            let t = r["t"].as_f64().unwrap_or(last);
            last = t;
            let (e, w) = (r["e"].take(), r["w"].as_f64());
            if join && w.is_none() && events.last_mut().is_some_and(|(_, before)| joined(before, &e)) {
                continue;
            }
            events.push((t, e));
            walls.push(w);
            bases.extend(w.map(|w| (t, w - t)));
        }
        anyhow::ensure!(damaged == 0 || !events.is_empty(), "{} is no recording", path.display());
        Ok(Replay { prompt, effort, events, walls, bases, damaged, next: 0, clock: 0.0, speed: 1.0, paused: false })
    }

    /// Shorten gaps for playback, not for restoring a conversation's timings.
    fn squash(&mut self) {
        let (mut last, mut shift) = (0.0, 0.0);
        for e in &mut self.events {
            let t = e.0;
            if t - last > MAX_GAP_MS {
                shift += t - last - MAX_GAP_MS;
            }
            last = t;
            e.0 = t - shift;
        }
    }

    /// The Unix ms that `t` (raw timing) counts from, by the last line up to it that says the wall clock: `t` stands still
    /// while the Mac sleeps. None before the first such line, and in a recording from before there were any.
    pub fn base_at(&self, t: f64) -> Option<f64> {
        self.bases[..self.bases.partition_point(|b| b.0 <= t)].last().map(|b| b.1)
    }

    /// Every event, wherever the replay stands.
    pub fn events(&self) -> &[(f64, Value)] {
        &self.events
    }

    pub fn finished(&self) -> bool {
        self.next == self.events.len()
    }

    /// Advance the clock by `dt_ms` real milliseconds and return the events that became due.
    pub fn tick(&mut self, dt_ms: f64) -> &[(f64, Value)] {
        if !self.paused {
            self.clock += dt_ms * self.speed;
        }
        let start = self.next;
        while self.next < self.events.len() && self.events[self.next].0 <= self.clock {
            self.next += 1;
        }
        &self.events[start..self.next]
    }

    /// Jump straight to `n` events in (snapshot mode).
    pub fn take(&mut self, n: usize) -> &[(f64, Value)] {
        let end = n.min(self.events.len());
        let start = self.next.min(end);
        self.next = end;
        self.clock = self.events.get(end.saturating_sub(1)).map_or(0.0, |e| e.0);
        &self.events[start..end]
    }
}

/// The next streamed piece of the same text (or thinking, or tool input) put behind `before`, which then says how many it is
/// (`session.rs`: a call that came in a few pieces has no speed). False: it is not one.
fn joined(before: &mut Value, e: &Value) -> bool {
    let kind = |e: &Value| match e["event"]["delta"]["type"].as_str() {
        Some("text_delta") => Some("text"),
        Some("thinking_delta") => Some("thinking"),
        Some("input_json_delta") => Some("partial_json"),
        _ => None,
    };
    let Some(field) = kind(e).filter(|k| e["type"] == "stream_event" && kind(before) == Some(*k)) else { return false };
    let same = ["type", "parent_tool_use_id", "session_id", "tazuna_chat"].iter().all(|k| before.get(k) == e.get(k)) && before["event"]["index"] == e["event"]["index"];
    let (true, Some(more)) = (same, e["event"]["delta"][field].as_str()) else { return false };
    let d = &mut before["event"]["delta"];
    let first = d["tazuna_pieces"].is_null();
    let Value::String(all) = &mut d[field] else { return false };
    // a model's <think> tags are taken out of its text piece by piece (session.rs): one that may hold a part of a tag stays
    // as it came
    let tag = |t: &str| field == "text" && t.contains(['<', '>']);
    if tag(more) || (first && tag(all)) {
        return false;
    }
    all.push_str(more);
    d["tazuna_pieces"] = (d["tazuna_pieces"].as_u64().unwrap_or(1) + 1).into();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A conversation opened again from its joined pieces is the one its pieces make: every text, count and time of it.
    #[test]
    fn joined_pieces_make_the_same_conversation() {
        use serde_json::json;
        let f = std::env::temp_dir().join(format!("tazuna-joined-{}.jsonl", std::process::id()));
        let (mut held, mut pieces) = (0, 0);
        for seed in 1..60u64 {
            let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut roll = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x % n };
            let own = seed % 2 == 0;
            let model = if own { "deepseek-v4" } else { "claude-opus-5-5" };
            let (mut log, mut t) = (String::from("{\"t\":0,\"prompt\":\"\",\"effort\":\"low\"}\n"), 0);
            let mut say = |wait: u64, w: bool, e: Value| {
                t += wait;
                let w = if w { format!("\"w\":{},", 1_766_500_000_000 + t) } else { String::new() };
                log += &format!("{{\"t\":{t},{w}\"e\":{e}}}\n");
            };
            say(1, true, json!({"type": "harness_route", "provider": if own { json!("DeepSeek") } else { json!(null) }, "model": model}));
            say(1, false, json!({"type": "harness_user", "text": "go"}));
            for call in 0..6 {
                let st = |e: Value| json!({"type": "stream_event", "event": e, "parent_tool_use_id": null, "session_id": "s", "uuid": format!("{call}")});
                say(roll(3000), true, st(json!({"type": "message_start", "message": {"id": format!("m{call}"), "model": model, "usage": {"input_tokens": 9}}})));
                for index in 0..1 + roll(3) {
                    let (block, delta, field) = [("text", "text_delta", "text"), ("thinking", "thinking_delta", "thinking"), ("tool_use", "input_json_delta", "partial_json")][roll(3) as usize];
                    say(1, false, st(json!({"type": "content_block_start", "index": index, "content_block": {"type": block, "id": format!("t{call}-{index}"), "name": "bash", "input": {}}})));
                    for _ in 0..roll(30) {
                        let word = ["Some words. ", "\n\n", "<think>so", "</think>then", "grün ", "{\"a\":"][roll(6) as usize];
                        // now and then something else between two pieces, a piece of a subagent's or of the block before
                        match roll(12) {
                            0 => say(1, false, json!({"type": "system", "subtype": "thinking_tokens", "estimated_tokens_delta": 5})),
                            1 => say(1, false, json!({"type": "stream_event", "event": {"type": "content_block_delta", "index": index, "delta": {"type": delta, field: "x"}}, "parent_tool_use_id": "t9", "session_id": "s"})),
                            _ => {}
                        }
                        say(roll(200), false, st(json!({"type": "content_block_delta", "index": index, "delta": {"type": delta, field: word}})));
                    }
                    say(1, false, st(json!({"type": "content_block_stop", "index": index})));
                }
                say(1, false, st(json!({"type": "message_delta", "usage": {"input_tokens": 9, "output_tokens": roll(300)}, "delta": {}})));
                say(1, false, st(json!({"type": "message_stop"})));
            }
            say(5, true, json!({"type": "result", "subtype": "success", "result": "done", "total_cost_usd": 0.1, "duration_ms": 9}));
            std::fs::write(&f, &log).unwrap();
            let shown = |r: &Replay| {
                let mut s = crate::session::Session::new("", "");
                s.replaying = true;
                r.events().iter().for_each(|(t, e)| s.apply(e, *t));
                (s.view().to_string(), format!("{:?}", s.calls))
            };
            let (each, whole) = (Replay::load(&f, true).unwrap(), Replay::whole(&f).unwrap());
            assert_eq!(shown(&each), shown(&whole), "seed {seed}");
            assert_eq!(whole.walls.len(), whole.events.len());
            (held, pieces) = (held + whole.events.len(), pieces + each.events.len());
        }
        assert!(held * 3 < pieces * 2, "{held} of {pieces}");
        std::fs::remove_file(&f).unwrap();
    }

    #[test]
    fn a_line_cut_off_costs_itself_alone() {
        let f = std::env::temp_dir().join(format!("tazuna-cut-{}.jsonl", std::process::id()));
        let line = |n: u32| format!("{{\"t\":{n},\"e\":{{\"type\":\"x\",\"text\":\"grün {n}\"}}}}\n").into_bytes();
        // the second one ends inside its ü
        let cut = line(2)[..line(2).iter().position(|b| *b > 127).unwrap() + 1].to_vec();
        std::fs::write(&f, [b"{\"t\":0,\"prompt\":\"\",\"effort\":\"low\"}\n".to_vec(), line(1), cut, b"\n\n".to_vec(), line(3), line(4)[..9].to_vec()].concat()).unwrap();
        let r = Replay::load(&f, true).unwrap();
        assert_eq!(r.events().iter().map(|e| e.0).collect::<Vec<_>>(), [1.0, 3.0]);
        assert_eq!((r.damaged, r.effort.as_str(), r.events()[1].1["text"].as_str()), (2, "low", Some("grün 3")));
        std::fs::write(&f, "no recording\n").unwrap();
        assert!(Replay::load(&f, true).is_err());
        std::fs::remove_file(&f).unwrap();
    }
}
