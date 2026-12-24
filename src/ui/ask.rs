//! Claude's own questions to the user (AskUserQuestion) in the terminal's box: one after another, each answered by its
//! number or in one's own words, as the window's card and a phone's do. Until 0.15 the box had their JSON, and a y that
//! answered nothing.

use super::*;
use ratatui::crossterm::event::KeyCode;
use serde_json::Value;
use std::time::{Duration, Instant};

struct Question {
    text: String,
    multi: bool,
    /// each choice, and what it means
    choices: Vec<(String, String)>,
}

pub struct Questions {
    all: Vec<Question>,
    /// the answers so far: the one asked now is the next
    said: Vec<String>,
    /// what is picked of it, where more than one can be right
    picks: Vec<usize>,
    /// the box had words in it when they came: those are a message, no answer
    drafted: bool,
    /// one of them took an answer: the keys from there on are for them, without a pause before each
    begun: bool,
    /// when the one asked now came up
    since: Instant,
}

/// The next question takes no key for this long: a number pressed twice answers one.
const TWICE_MS: u64 = 250;

#[derive(Debug, PartialEq)]
pub enum Press {
    /// a letter for the box
    Typing,
    Took,
    /// each is answered
    Done(Vec<String>),
    Skip,
}

impl Questions {
    /// `questions`: as `asking_view` has them, safe to show.
    pub fn of(questions: &Value, drafted: bool) -> Option<Self> {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let all: Vec<Question> = questions.as_array()?.iter().map(|q| Question { text: text(&q["question"]), multi: q["multi"] == true,
            choices: q["options"].as_array().into_iter().flatten().take(9).map(|o| (text(&o["label"]), text(&o["description"]))).collect() }).collect();
        (!all.is_empty()).then_some(Self { all, said: vec![], picks: vec![], drafted, begun: false, since: Instant::now() })
    }

    fn now(&self) -> &Question {
        &self.all[self.said.len().min(self.all.len() - 1)]
    }

    fn answer(&mut self, a: String) -> Press {
        self.said.push(a);
        self.picks.clear();
        (self.begun, self.since) = (true, Instant::now());
        if self.said.len() == self.all.len() { Press::Done(std::mem::take(&mut self.said)) } else { Press::Took }
    }

    /// A key while the box is empty. `counts`: it is no part of a word typed on as the question came (main.rs
    /// `answer_key_counts`).
    pub fn key(&mut self, k: KeyCode, counts: bool) -> Press {
        let counts = if self.begun { self.since.elapsed() >= Duration::from_millis(TWICE_MS) } else { counts };
        match k {
            KeyCode::Char(c @ '1'..='9') if (c as usize - '1' as usize) < self.now().choices.len() => {
                let i = c as usize - '1' as usize;
                if !counts {
                    return Press::Took;
                }
                if !self.now().multi {
                    return self.answer(self.now().choices[i].0.clone());
                }
                self.begun = true;
                match self.picks.iter().position(|p| *p == i) {
                    Some(at) => drop(self.picks.remove(at)),
                    None => self.picks.push(i),
                }
                Press::Took
            }
            KeyCode::Enter if counts && !self.picks.is_empty() => {
                self.picks.sort();
                let said = self.picks.iter().map(|i| self.now().choices[*i].0.clone()).collect::<Vec<_>>().join(", ");
                self.answer(said)
            }
            KeyCode::Enter => Press::Took,
            KeyCode::Backspace => {
                if self.said.pop().is_some() {
                    self.since = Instant::now();
                }
                self.picks.clear();
                Press::Took
            }
            KeyCode::Esc => if counts { Press::Skip } else { Press::Took },
            _ => Press::Typing,
        }
    }

    /// Whether enter on what is typed answers with it.
    pub fn takes(&self, text: &str) -> bool {
        !self.drafted && !text.trim().is_empty() && !text.starts_with('/')
    }

    /// The box was emptied: what is typed from here on is for the question.
    pub fn emptied(&mut self) {
        self.drafted = false;
    }

    pub fn own(&mut self, text: &str) -> Press {
        self.answer(text.trim().to_string())
    }

    /// `text`: what is typed under it.
    pub(super) fn rows(&self, th: &Theme, width: u16, text: &str, (waiting, by): (usize, &str), tall: usize) -> Vec<Line<'static>> {
        let (q, room) = (self.now(), (width as usize).saturating_sub(4).max(10));
        let (warn, bold) = (st(th.warn).add_modifier(Modifier::BOLD), st(th.text).add_modifier(Modifier::BOLD));
        let mut head = vec![];
        for (i, l) in wrap_words(&q.text, room).into_iter().enumerate() {
            head.push(Line::from(vec![Span::styled(if i == 0 { " ? " } else { "   " }, warn), Span::styled(l, warn)]));
        }
        let mut beside = vec![];
        if self.all.len() > 1 {
            beside.push(format!("{} of {}", self.said.len() + 1, self.all.len()));
        }
        if waiting > 0 {
            beside.push(format!("{waiting} more waiting"));
        }
        let beside = format!("   {}", beside.join("   "));
        if beside.trim() != "" {
            if head[0].width() + beside.width() <= width as usize { head[0].spans.push(Span::styled(beside, st(th.faint))) } else { head.push(Line::from(Span::styled(ellipsis(&beside, width as usize), st(th.faint)))) }
        }
        if !by.is_empty() {
            head.extend(wrap_words(&format!("asked by {by}"), room).into_iter().map(|l| Line::from(vec![Span::raw("   "), Span::styled(l, st(th.dim))])));
        }
        // what each choice means: beside it in a column of its own where that leaves room to read, else under it; on a short
        // screen a row at most each
        let lead = if q.multi { 5 } else { 3 };
        let col = q.choices.iter().map(|c| c.0.width()).max().unwrap_or(0);
        let beside = lead + col + 3 + 28 <= room;
        let list = |short: bool| -> Vec<Line<'static>> {
            q.choices.iter().enumerate().flat_map(|(i, (label, about))| {
                let on = self.picks.contains(&i);
                let mark = Span::styled(format!("   {}{}  ", i + 1, if q.multi { if on { " ✓" } else { "  " } } else { "" }), st(th.accent).add_modifier(Modifier::BOLD));
                let names = if beside { vec![label.clone()] } else { wrap_words(label, room - lead) };
                let mut out: Vec<Line> = names.into_iter().enumerate().map(|(n, l)| Line::from(vec![if n == 0 { mark.clone() } else { Span::raw(" ".repeat(3 + lead)) }, Span::styled(l, if on || !q.multi { bold } else { st(th.text) })])).collect();
                let (w, at) = if beside { (room - lead - col - 3, 3 + lead + col + 3) } else { (room - lead, 3 + lead) };
                let mut about = if about.is_empty() { vec![] } else { wrap_words(about, w) };
                if short && about.len() > 1 {
                    about = vec![ellipsis(&about.join(" "), w)];
                }
                for (n, l) in about.into_iter().enumerate() {
                    if beside && n == 0 {
                        out[0].spans.push(Span::raw(" ".repeat(col + 3 - label.width())));
                        out[0].spans.push(Span::styled(l, st(th.dim)));
                    } else {
                        out.push(Line::from(vec![Span::raw(" ".repeat(at)), Span::styled(l, st(th.dim))]));
                    }
                }
                out
            }).collect()
        };
        let mut rows = list(false);
        if head.len() + rows.len() + 1 > tall {
            rows = list(true);
        }
        head.extend(rows);
        let n = q.choices.len();
        let (nums, picked) = (match n { 0 => String::new(), 1 => "1".into(), _ => format!("1-{n}") }, !self.picks.is_empty());
        let hints: Vec<String> = if !text.is_empty() {
            vec![if self.takes(text) { "enter answers with this" } else if text.starts_with('/') { "enter runs the command" } else { "answer with an empty box" }.into()]
        } else {
            [(n > 0).then(|| if q.multi { format!("{nums} picks") } else { format!("{nums} answers") }), picked.then(|| "enter goes on".into()), Some("esc skips".into()), Some("or type your own".into()),
                (!self.said.is_empty()).then(|| "backspace goes back".into())].into_iter().flatten().collect()
        };
        let mut foot = Line::from(Span::raw("   "));
        for h in hints {
            let (k, what) = h.split_once(' ').unwrap_or((&h, ""));
            let gap = if foot.spans.len() > 1 { "   " } else { "" };
            if foot.width() + gap.len() + h.width() > width as usize {
                continue;
            }
            let plain = matches!(k, "or" | "answer");
            foot.spans.extend([Span::raw(gap), Span::styled(k.to_string(), if plain { st(th.faint) } else { st(th.accent).add_modifier(Modifier::BOLD) }), Span::styled(format!(" {what}"), if plain { st(th.faint) } else { bold })]);
        }
        head.push(foot);
        head
    }
}

/// The question over the message box, as it takes answers: Claude's own with its choices, or whether a call may run.
pub(super) fn rows(v: &View, th: &Theme, width: u16, typed: bool) -> Vec<Line<'static>> {
    let whose = (v.ask_more, v.ask_by.as_str());
    match (&v.questions, &v.asking) {
        (Some(q), Some(_)) => q.rows(th, width, if typed { &v.input } else { "" }, whose, SCREEN_HEIGHT.get() as usize * 3 / 5),
        (_, Some(q)) => asking_rows(q, th, width, v.confirm && !typed, typed, whose),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;
    use serde_json::json;

    fn two() -> Questions {
        Questions::of(&json!([{"question": "Which clock should the test use?", "header": "Clock", "multi": false,
                "options": [{"label": "A fake one", "description": "Fast, and the same every time"}, {"label": "The real one", "description": "As it runs in production"}]},
            {"question": "Where else?", "header": "Where", "multi": true, "options": [{"label": "The token test", "description": ""}, {"label": "The queue test", "description": ""}, {"label": "The mail test", "description": ""}]}]), false).unwrap()
    }

    fn drawn(q: &Questions, w: u16, text: &str, tall: usize) -> Vec<String> {
        q.rows(&DARK, w, text, (0, ""), tall).iter().map(|l| l.to_string().trim_end().to_string()).collect()
    }

    /// as if the question had been up for a while
    fn rested(q: &mut Questions) {
        q.since = Instant::now().checked_sub(Duration::from_secs(1)).unwrap();
    }

    #[test]
    fn each_is_answered_by_its_number_or_in_ones_own_words() {
        let mut q = two();
        assert_eq!(q.key(Char('2'), false), Press::Took, "typed on as it came: nothing");
        assert_eq!((q.key(Char('3'), true), q.key(Char('y'), true), q.key(Enter, true)), (Press::Typing, Press::Typing, Press::Took), "no such choice, a word, nothing picked");
        assert_eq!(q.key(Char('2'), true), Press::Took);
        assert!(drawn(&q, 80, "", 30)[0].contains("Where else?   2 of 2"));
        q.key(Char('2'), true);
        assert!(q.picks.is_empty(), "pressed twice: one answer");
        rested(&mut q);
        assert_eq!((q.key(Char('3'), false), q.key(Char('2'), false), q.key(Char('1'), false), q.key(Char('2'), false)), (Press::Took, Press::Took, Press::Took, Press::Took), "one after another, no pause between");
        assert_eq!(q.key(Enter, false), Press::Done(vec!["The real one".into(), "The token test, The mail test".into()]));
        let mut q = two();
        assert!(q.takes("a clock I hand in") && !q.takes("/model") && !q.takes(" "));
        assert_eq!((q.own(" a clock I hand in "), q.key(Backspace, true)), (Press::Took, Press::Took));
        rested(&mut q);
        assert_eq!((q.key(Char('1'), false), &q.said[..]), (Press::Took, &["A fake one".to_string()][..]), "back, and answered otherwise");
        assert_eq!(q.own("nowhere"), Press::Done(vec!["A fake one".into(), "nowhere".into()]));
        assert_eq!((two().key(Esc, true), two().key(Esc, false)), (Press::Skip, Press::Took));
        // a message was being written as it came: enter sends that, as ever
        let mut q = Questions { drafted: true, ..two() };
        assert!(!q.takes("and also the docs"));
        q.emptied();
        assert!(q.takes("a fake one"));
        assert!(Questions::of(&json!([]), false).is_none() && Questions::of(&Value::Null, false).is_none());
    }

    #[test]
    fn it_is_whole_at_any_width() {
        let mut q = two();
        let wide = drawn(&q, 80, "", 30);
        assert_eq!(wide, [" ? Which clock should the test use?   1 of 2", "   1  A fake one     Fast, and the same every time", "   2  The real one   As it runs in production", "   1-2 answers   esc skips   or type your own"], "{wide:#?}");
        let small = drawn(&q, 36, "", 30);
        assert_eq!(small, [" ? Which clock should the test use?", "   1 of 2", "   1  A fake one", "      Fast, and the same every time", "   2  The real one", "      As it runs in production", "   1-2 answers   esc skips"], "{small:#?}");
        assert!(drawn(&q, 80, "my own", 30).last().unwrap().contains("enter answers with this"));
        q.key(Char('1'), true);
        rested(&mut q);
        q.key(Char('2'), true);
        let more = drawn(&q, 90, "", 30);
        assert_eq!(more[1..], ["   1    The token test", "   2 ✓  The queue test", "   3    The mail test", "   1-3 picks   enter goes on   esc skips   or type your own   backspace goes back"], "{more:#?}");
        // on a short screen what a choice means takes a row at most
        let long = Questions::of(&json!([{"question": "Q?", "multi": false, "options": (0..4).map(|i| json!({"label": format!("Choice {i}"), "description": "words ".repeat(40)})).collect::<Vec<_>>()}]), false).unwrap();
        assert!(drawn(&long, 60, "", 40).len() > 12 && drawn(&long, 60, "", 12).len() <= 10);
        for w in 14..100 {
            assert!(long.rows(&DARK, w, "", (2, "the agent “check the tests”"), 40).iter().all(|l| l.width() <= w as usize), "{w}");
        }
    }
}
