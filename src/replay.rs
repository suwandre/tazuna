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
        let text = crate::rec::read(path).with_context(|| format!("reading {}", path.display()))?;
        let (mut events, mut walls, mut bases, mut last) = (Vec::new(), Vec::new(), Vec::new(), 0.0);
        let (mut prompt, mut effort, mut damaged) = (String::new(), String::from("?"), 0);
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            // (one such line once hid the whole conversation, without a word)
            let r: Value = match serde_json::from_str(line) {
                Ok(r) => r,
                Err(_) => { damaged += 1; continue }
            };
            if let Some(p) = r["prompt"].as_str() {
                // header written by recordings/record.py: the prompt and effort are not part of the stream
                prompt = p.to_string();
                effort = r["effort"].as_str().unwrap_or("?").to_string();
                continue;
            }
            let t = r["t"].as_f64().unwrap_or(last);
            last = t;
            events.push((t, r["e"].clone()));
            let w = r["w"].as_f64();
            walls.push(w);
            bases.extend(w.map(|w| (t, w - t)));
        }
        anyhow::ensure!(damaged == 0 || !events.is_empty(), "{} is no recording", path.display());
        let mut r = Replay { prompt, effort, events, walls, bases, damaged, next: 0, clock: 0.0, speed: 1.0, paused: false };
        if !raw_timing {
            r.squash();
        }
        Ok(r)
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

#[cfg(test)]
mod tests {
    use super::*;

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
