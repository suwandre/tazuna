//! A conversation open in the terminal (main.rs `run_live`), on a phone: as the window's loop tells the host about its own
//! (link.rs). The terminal draws from the session itself and makes no view: one is made here, and only while a phone looks.

use super::link::{Link, brief};
use crate::{SentView, asking_now, live::Live, session::Session, shown_view, ui::Changed};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// At most this often: as the window's loop says its views.
const PACE: Duration = Duration::from_millis(50);

pub struct Door {
    link: Link,
    sent: SentView,
    /// the view as last told: one with nothing new in it is not told again (the mouse moved over the terminal)
    last: Value,
    owed: bool,
    told: Option<Instant>,
}

impl Door {
    pub fn new(base: &Path) -> Self {
        Self { link: Link::new(base), sent: SentView::default(), last: Value::Null, owed: true, told: None }
    }

    /// Each pass of the loop: connected while a phone is set up. What one wants comes in at `tx`.
    pub fn look(&mut self, tx: &Sender<Value>) {
        self.link.look(tx);
    }

    /// How the conversation stands, after something in it may have changed (`news`): a line about it, and the whole while a
    /// phone looks. `files`: what it changed, as the files panel has it.
    pub fn tell(&mut self, news: bool, s: &Session, live: &Live, reviewing: Option<&str>, files: &[Changed]) {
        if !self.link.is_up() {
            return;
        }
        if self.link.fresh() {
            (self.sent, self.last, self.owed) = (SentView::default(), Value::Null, true);
        }
        self.owed |= news || self.link.unsaid();
        if !self.owed || self.told.is_some_and(|t| t.elapsed() < PACE) {
            return;
        }
        (self.owed, self.told) = (false, Some(Instant::now()));
        let mut v = if self.link.watched() { shown_view(s, live, &mut self.sent, None, reviewing) } else { json!({"stopping": s.is_stopping(), "paused": s.paused_now(), "asking": asking_now(live, reviewing)}) };
        v["files"] = files.iter().map(|f| json!({"path": f.path, "added": f.added, "removed": f.removed})).collect();
        self.link.brief(brief(s, live, &v));
        if self.link.watched() && v != self.last {
            self.link.tell(&v);
            self.last = v;
        }
    }

    /// Whether the host is there, proven.
    pub fn met(&self) -> bool {
        self.link.is_met()
    }

    /// Something about the user's other computers, or a conversation of theirs (far/term.rs).
    pub fn pcs(&mut self, v: Value, tx: &Sender<Value>) {
        self.link.ask(v, tx);
    }

    /// What another computer asked of this conversation, to that one alone.
    pub fn answer(&self, to: &Value, v: &Value) {
        self.link.answer(to, &v.to_string());
    }

    /// What `/phone` asks of the host (ui/phone.rs); its answer comes in at `tx`.
    pub fn ask(&mut self, mut v: Value, tx: &Sender<Value>) {
        v["op"] = json!("phone");
        self.link.ask(v, tx);
    }

    /// A phone's message that the agent did not take: back in the box there.
    pub fn back(&mut self, text: &str) {
        self.link.tell(&json!({"type": "send_rejected", "text": text}));
    }
}
