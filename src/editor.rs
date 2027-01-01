//! The composer's text editing: a cursor, readline-style keys, and history of sent messages (kept across sessions).

use std::ops::Range;
use std::path::PathBuf;
use unicode_segmentation::UnicodeSegmentation;

const HISTORY_MAX: usize = 500;
/// Undo steps kept; the oldest go first.
const UNDO_MAX: usize = 200;
/// A pause this long ends a typing run: the next key starts an undo step of its own.
const RUN_PAUSE: std::time::Duration = std::time::Duration::from_millis(1000);

/// The box as an undo step finds it: text, cursor, and the stash (an undone ctrl-x takes the message back out of it).
type Snapshot = (String, usize, Option<String>);

#[derive(Default)]
pub struct Editor {
    pub text: String,
    /// Byte index, always on a char boundary.
    pub cursor: usize,
    history: Vec<String>,
    /// Position while browsing history (None: editing the draft).
    browsing: Option<usize>,
    draft: String,
    file: Option<PathBuf>,
    /// A message put aside with ctrl-x.
    stash: Option<String>,
    /// Where a mouse selection started (the cursor is its other end).
    pub anchor: Option<usize>,
    /// Undo and redo: the text, cursor and stash before each step, newest last (design review 13: Cmd+Z did nothing). A
    /// run of typed keys or of backspaces is one step: `run` is where its last key left the cursor, when, and whether it
    /// typed.
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    run: Option<(usize, std::time::Instant, bool)>,
    /// Vim's normal mode: the keys of a command that isn't whole yet ("2d"), and what the last d, c, x or y took (true:
    /// whole lines), for p.
    keys: String,
    taken: (String, bool),
}

/// A pasted image in a message: the file tazuna saved it in, `@/tmp/tazuna-images-4242/image-1-1280x800.png` (the window's
/// `/tmp/tazuna-desktop-images/paste-1.png` too). The keys take it as one letter, and its file name stands for it on screen:
/// three rows of a temp folder's path stood in the box, and one backspace made it a path to nothing (review 42).
/// Each as (all of it, its file name).
pub fn pictures(text: &str) -> Vec<(Range<usize>, Range<usize>)> {
    let mut out: Vec<(Range<usize>, Range<usize>)> = vec![];
    for (at, _) in text.match_indices("tazuna-") {
        let folder = &text[at..];
        if !(folder.starts_with("tazuna-images-") || folder.starts_with("tazuna-desktop-images")) || out.last().is_some_and(|o| at < o.0.end) {
            continue;
        }
        // in quotes where the folder's path has a space (a Windows user's name)
        let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let word = text[line..at].rfind(char::is_whitespace).map_or(line, |i| line + i + text[line + i..].chars().next().map_or(1, char::len_utf8));
        let quoted = text[line..at].rfind('"').map(|i| line + i).filter(|&q| text[..q].chars().next_back().is_none_or(|c| c.is_whitespace() || c == '@') && text[line..q].matches('"').count() % 2 == 0);
        let (from, end) = match quoted {
            Some(q) => match folder.find(['"', '\n']).filter(|&i| folder[i..].starts_with('"')) {
                Some(i) => (if text[..q].ends_with('@') { q - 1 } else { q }, at + i),
                None => continue,
            },
            None => (word, folder.find(char::is_whitespace).map_or(text.len(), |i| at + i)),
        };
        let name = text[at..end].rfind(['/', '\\']).map_or(end, |i| at + i + 1);
        if name < end && text[from..].starts_with(['@', '"', '/']) && text[name..end].contains('.') {
            out.push((from..end + usize::from(quoted.is_some()), name..end));
        }
    }
    out
}

/// What the keys take as one letter: a pasted image, and a chat named by its ID (chats.rs), whose title stands for it. Each with
/// what the screen shows of it.
pub type Piece = (Range<usize>, Shown);

#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    /// A part of the text: an image's file name.
    Part(Range<usize>),
    Chat(&'static str),
}

impl Shown {
    pub fn of<'a>(&self, text: &'a str) -> &'a str {
        match self {
            Shown::Part(r) => &text[r.clone()],
            Shown::Chat(t) => t,
        }
    }
}

pub fn pieces(text: &str) -> Vec<Piece> {
    let mut out: Vec<Piece> = pictures(text).into_iter().map(|(all, name)| (all, Shown::Part(name))).collect();
    let chats = crate::chats::shown_in(text);
    if !chats.is_empty() {
        out.retain(|p| !chats.iter().any(|c| c.0.start < p.0.end && p.0.start < c.0.end));
        out.extend(chats.into_iter().map(|(at, t)| (at, Shown::Chat(t))));
        out.sort_by_key(|p| p.0.start);
    }
    out
}

/// Where what stands right after `at` ends, and where what stands right before it starts: a letter with its marks, a joined
/// emoji, a pasted image (`pics`).
fn after(text: &str, pics: &[Piece], at: usize) -> Option<usize> {
    pics.iter().find(|p| p.0.start == at).map(|p| p.0.end).or_else(|| text[at..].graphemes(true).next().map(|g| at + g.len()))
}

fn before(text: &str, pics: &[Piece], at: usize) -> Option<usize> {
    pics.iter().find(|p| p.0.end == at).map(|p| p.0.start).or_else(|| text[..at].graphemes(true).next_back().map(|g| at - g.len()))
}

/// What a letter counts as when the keys go by words: 0 a space, 1 a sign, above that a word's. A word ends where the script
/// changes, as Vim has it: a Japanese sentence has no spaces, and one `w` went over all of it.
fn kind(unit: &str, big: bool) -> u8 {
    let c = unit.chars().next().unwrap_or(' ');
    let k = match c {
        _ if c.is_whitespace() => 0,
        '@' | '"' | '/' if unit.len() > 4 => 7, // a pasted image
        '\u{3040}'..='\u{309f}' => 3,
        '\u{30a0}'..='\u{30ff}' => 4,
        '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}' => 5,
        '_' => 2,
        _ if c.is_alphanumeric() => 2,
        '\u{2600}'..='\u{27bf}' | '\u{1f000}'..='\u{1faff}' => 6,
        _ => 1,
    };
    if big { k.min(1) } else { k }
}

impl Editor {
    /// Loads earlier messages from `file` (one JSON string per line) and appends new ones there.
    pub fn with_history(file: PathBuf) -> Self {
        let history = std::fs::read_to_string(&file)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<String>(l).ok())
            .collect::<Vec<_>>();
        let start = history.len().saturating_sub(HISTORY_MAX);
        Editor { history: history[start..].to_vec(), file: Some(file), ..Default::default() }
    }

    /// The selected text's byte range, when there is some.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor.filter(|&a| a <= self.text.len() && self.text.is_char_boundary(a))?;
        (a != self.cursor).then(|| (a.min(self.cursor), a.max(self.cursor)))
    }

    /// Removes the selected text; true when there was some. The selection ends either way.
    fn cut_selection(&mut self) -> bool {
        let sel = self.selection();
        self.anchor = None;
        let Some((a, z)) = sel else { return false };
        self.text.replace_range(a..z, "");
        self.cursor = a;
        true
    }

    /// The text as it is now becomes an undo step, before an edit changes it; what was undone can no longer be redone.
    fn step(&mut self) {
        if self.undo.len() == UNDO_MAX {
            self.undo.remove(0);
        }
        self.undo.push((self.text.clone(), self.cursor, self.stash.clone()));
        self.redo.clear();
        self.run = None;
    }

    /// A key that goes on the run before it (typing, or backspacing: `typing`) adds no step: right where the last one
    /// left the cursor, within a pause, and for typing not at a word's start, so an undo takes back a word at a time.
    fn run_on(&mut self, typing: bool, word_start: bool, now: std::time::Instant) {
        let on = self.anchor.is_none() && !word_start && self.run.is_some_and(|(at, when, t)| at == self.cursor && t == typing && now.duration_since(when) < RUN_PAUSE);
        if !on {
            self.step();
        }
    }

    /// A paste (or anything else put in whole) replaces the selection, as one undo step.
    pub fn insert(&mut self, s: &str) {
        self.step();
        self.put(s);
    }

    fn put(&mut self, s: &str) {
        self.cut_selection();
        self.text.insert_str(self.cursor, s);
        self.cursor += s.len();
        self.browsing = None;
    }

    /// A typed character: a run of them is one undo step.
    pub fn type_char(&mut self, c: char) {
        self.type_at(c, std::time::Instant::now());
    }

    fn type_at(&mut self, c: char, now: std::time::Instant) {
        let word_start = !c.is_whitespace() && self.text[..self.cursor].chars().next_back().is_some_and(char::is_whitespace);
        self.run_on(true, word_start, now);
        self.put(c.encode_utf8(&mut [0; 4]));
        self.run = Some((self.cursor, now, true));
    }

    pub fn backspace(&mut self) {
        self.run_on(false, false, std::time::Instant::now());
        if !self.cut_selection() && self.cursor > 0 {
            let end = self.cursor;
            self.left();
            self.text.replace_range(self.cursor..end, "");
        }
        self.run = Some((self.cursor, std::time::Instant::now(), false));
    }

    pub fn delete(&mut self) {
        self.run_on(false, false, std::time::Instant::now());
        if !self.cut_selection() && self.cursor < self.text.len() {
            let start = self.cursor;
            self.right();
            self.text.replace_range(start..self.cursor, "");
            self.cursor = start;
        }
        self.run = Some((self.cursor, std::time::Instant::now(), false));
    }

    /// Cmd+Z, ctrl+z, ctrl+_: the text and cursor before the last step. False when there is none.
    pub fn undo(&mut self) -> bool {
        let Some(back) = self.undo.pop() else { return false };
        let now = self.restore(back);
        self.redo.push(now);
        true
    }

    /// Cmd+Shift+Z, ctrl+shift+z: the step undone last, again. False when there is none.
    pub fn redo(&mut self) -> bool {
        let Some(again) = self.redo.pop() else { return false };
        let now = self.restore(again);
        self.undo.push(now);
        true
    }

    /// The box as `to` has it; returns how it was.
    fn restore(&mut self, (text, cursor, stash): Snapshot) -> Snapshot {
        let was = (std::mem::replace(&mut self.text, text), self.cursor, std::mem::replace(&mut self.stash, stash));
        (self.cursor, self.anchor, self.browsing, self.run) = (cursor, None, None, None);
        was
    }

    pub fn left(&mut self) {
        self.cursor = before(&self.text, &pieces(&self.text), self.cursor).unwrap_or(0);
    }

    pub fn right(&mut self) {
        self.cursor = after(&self.text, &pieces(&self.text), self.cursor).unwrap_or(self.text.len());
    }

    /// The text between the cursor and `to` taken out, as one undo step (none where there is nothing between).
    fn cut_to(&mut self, to: usize) {
        if self.selection().is_none() && to == self.cursor {
            return;
        }
        self.step();
        if !self.cut_selection() {
            let (a, z) = (to.min(self.cursor), to.max(self.cursor));
            self.text.replace_range(a..z, "");
            self.cursor = a;
        }
    }

    /// Option+← and Option+→ (ctrl with them on Linux and Windows): over signs and spaces, then to the word's far end.
    pub fn jump(&mut self, right: bool) {
        self.cursor = self.jumped(right);
    }

    fn jumped(&self, right: bool) -> usize {
        let (t, pics, mut at, mut word) = (&self.text, pieces(&self.text), self.cursor, 0);
        while let Some(next) = if right { after(t, &pics, at) } else { before(t, &pics, at) } {
            let k = kind(&t[at.min(next)..at.max(next)], false);
            if word > 0 && k != word {
                break;
            }
            word = if k > 1 { k } else { 0 };
            at = next;
        }
        at
    }

    /// Option+⌫, and Option with delete: what Option+arrow would pass, within the line; at the line's edge its line break.
    pub fn kill_jump(&mut self, right: bool) {
        let (to, s, e) = (self.jumped(right), self.line_start(), self.line_end());
        self.cut_to(match right {
            true if self.cursor < e => to.min(e),
            false if self.cursor > s => to.max(s),
            true => after(&self.text, &[], e).unwrap_or(e),
            false => before(&self.text, &[], s).unwrap_or(0),
        });
    }

    /// Ctrl+Home and ctrl+End, cmd+↑ and cmd+↓: the start and the end of all that is typed.
    pub fn to_edge(&mut self, end: bool) {
        self.cursor = if end { self.text.len() } else { 0 };
    }

    fn line_start(&self) -> usize {
        self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1)
    }

    fn line_end(&self) -> usize {
        self.text[self.cursor..].find('\n').map_or(self.text.len(), |i| self.cursor + i)
    }

    pub fn home(&mut self) {
        self.cursor = self.line_start();
    }

    pub fn end(&mut self) {
        self.cursor = self.line_end();
    }

    /// Ctrl-U (cmd-backspace on a Mac): delete back to the start of the line; at the start of a line, the line break
    /// before it, so pressing it again goes on into the line above (it stopped there, and took a backspace first).
    pub fn kill_to_start(&mut self) {
        self.step();
        if self.cut_selection() {
            return;
        }
        let s = self.line_start();
        if let Some(c) = self.text[..self.cursor].chars().next_back().filter(|_| s == self.cursor) {
            self.cursor -= c.len_utf8();
            self.text.remove(self.cursor);
            return;
        }
        self.text.replace_range(s..self.cursor, "");
        self.cursor = s;
    }

    /// Ctrl-K: delete to the end of the line; at its end the line break, as ctrl-u does at a line's start (it did nothing, and
    /// an undo after it neither).
    pub fn kill_to_end(&mut self) {
        let e = self.line_end();
        self.cut_to(if e > self.cursor { e } else { after(&self.text, &[], e).unwrap_or(e) });
    }

    /// Ctrl-W: delete back over whitespace, then to the previous whitespace; at a line's start the line break before it.
    pub fn kill_word(&mut self) {
        let (s, to) = (self.line_start(), self.by_word(false, true));
        self.cut_to(if self.cursor > s { to.max(s) } else { before(&self.text, &[], s).unwrap_or(0) });
    }

    /// Up: the line above in multi-line input; on the first line, the previous message from history.
    pub fn up(&mut self) {
        let s = self.line_start();
        if s > 0 {
            let prev_start = self.text[..s - 1].rfind('\n').map_or(0, |i| i + 1);
            self.cursor = self.under(prev_start, s - 1);
            return;
        }
        let i = match self.browsing {
            None if self.history.is_empty() => return,
            Some(0) => return,
            None => self.history.len() - 1,
            Some(i) => i - 1,
        };
        self.step();
        if self.browsing.is_none() {
            self.draft = std::mem::take(&mut self.text);
        }
        self.browsing = Some(i);
        self.text = self.history[i].clone();
        self.cursor = self.text.len();
    }

    /// Down: the line below; on the last line, the next message from history, then back to the draft.
    pub fn down(&mut self) {
        let e = self.line_end();
        if e < self.text.len() {
            let next_end = self.text[e + 1..].find('\n').map_or(self.text.len(), |i| e + 1 + i);
            self.cursor = self.under(e + 1, next_end);
            return;
        }
        let Some(i) = self.browsing else { return };
        self.step();
        if i + 1 < self.history.len() {
            self.browsing = Some(i + 1);
            self.text = self.history[i + 1].clone();
        } else {
            self.browsing = None;
            self.text = std::mem::take(&mut self.draft);
        }
        self.cursor = self.text.len();
    }

    /// The cursor's column on the line `start..end`, or that line's end if it is shorter: counted in whole letters, never
    /// between one and its marks.
    fn under(&self, start: usize, end: usize) -> usize {
        let (pics, mut at, mut col) = (pieces(&self.text), self.line_start(), 0);
        while let Some(next) = after(&self.text, &pics, at).filter(|_| at < self.cursor) {
            (at, col) = (next, col + 1);
        }
        let mut at = start;
        for _ in 0..col {
            at = after(&self.text, &pics, at).unwrap_or(end).min(end);
        }
        at
    }

    /// The word the cursor is at the end of, and where it starts: what Tab completes ("/com", "@src/ma").
    pub fn token(&self) -> (usize, &str) {
        let before = &self.text[..self.cursor];
        let start = before.rfind([' ', '\n', '\t']).map_or(0, |i| i + 1);
        (start, &before[start..])
    }

    /// Tab: the word at the cursor becomes `with`.
    pub fn complete(&mut self, with: &str) {
        self.step();
        let (start, _) = self.token();
        // Completing @ma|in.rs must not append the suffix a second time. Leave any
        // unrelated words and punctuation alone, and keep the whole edit undoable.
        let suffix = self.text[self.cursor..].split(char::is_whitespace).next().unwrap_or_default();
        let end = if with.trim_end().ends_with(suffix) { self.cursor + suffix.len() } else { self.cursor };
        let with = if self.text[end..].starts_with(char::is_whitespace) { with.trim_end() } else { with };
        let quoted;
        let with = if let Some(path) = with.strip_prefix('@').filter(|p| p.trim_end().contains(char::is_whitespace) && !p.contains('"')) {
            quoted = format!("@\"{}\"{}", path.trim_end(), &path[path.trim_end().len()..]);
            &quoted
        } else { with };
        self.text.replace_range(start..end, with);
        self.cursor = start + with.len();
        self.browsing = None;
        self.anchor = None;
    }

    /// Ctrl-X: puts the message aside and clears the composer, or brings a stashed message back when the composer is
    /// empty (with both, they swap). A stash also comes back by itself after the next message is sent.
    pub fn toggle_stash(&mut self) -> &'static str {
        self.step();
        match (self.text.is_empty(), self.stash.take()) {
            (true, Some(s)) => {
                self.replace_text(s);
                "unstashed"
            }
            (true, None) => "nothing to stash",
            (false, old) => {
                let text = std::mem::take(&mut self.text);
                self.replace_text(String::new());
                self.stash = Some(text);
                if let Some(o) = old {
                    self.replace_text(o);
                    "swapped with the stash"
                } else {
                    "stashed: it comes back after you send the next message (ctrl-x brings it back now)"
                }
            }
        }
    }

    /// The start of the next word (`right`), or of this one or the one before; `big`: words are what stands between spaces.
    fn by_word(&self, right: bool, big: bool) -> usize {
        let (t, pics, mut at) = (&self.text, pieces(&self.text), self.cursor);
        let step = |at: usize| {
            let next = if right { after(t, &pics, at) } else { before(t, &pics, at) }?;
            Some((next, kind(&t[at.min(next)..at.max(next)], big)))
        };
        let run = |mut at: usize, k: u8| {
            while let Some((next, _)) = step(at).filter(|n| n.1 == k) {
                at = next;
            }
            at
        };
        if !right {
            at = run(at, 0);
        }
        if let Some((_, k)) = step(at).filter(|n| n.1 > 0) {
            at = run(at, k);
        }
        if right { run(at, 0) } else { at }
    }

    /// The last letter of this word, or of the next one from there.
    fn word_end(&self, big: bool) -> usize {
        let (t, pics, mut at, mut last) = (&self.text, pieces(&self.text), self.cursor, self.cursor);
        at = after(t, &pics, at).unwrap_or(at);
        let mut word = 0;
        while let Some(next) = after(t, &pics, at) {
            let k = kind(&t[at..next], big);
            if word > 0 && k != word {
                break;
            }
            if k > 0 {
                (word, last) = (k, at);
            }
            at = next;
        }
        last
    }

    /// Where a Vim motion leads from the cursor, `n` times, and what an operator over it takes: 'e' up to there, 'i' the
    /// letter there too, 'l' whole lines. None: no such motion.
    fn motion(&mut self, keys: &str, n: Option<usize>) -> Option<(usize, char)> {
        let (from, times) = (self.cursor, n.unwrap_or(1));
        let big = keys.starts_with(['W', 'B', 'E']);
        let mut how = 'e';
        // the start of line `k`, from 1
        let line = |t: &str, k: usize| t.split_inclusive('\n').take(k.saturating_sub(1)).map(str::len).sum::<usize>().min(t.rfind('\n').map_or(0, |i| i + 1));
        match keys {
            "0" => self.home(),
            "^" => {
                self.home();
                self.cursor += self.text[self.cursor..self.line_end()].find(|c: char| !c.is_whitespace()).unwrap_or(0);
            }
            "$" => self.end(),
            "gg" => (self.cursor, how) = (line(&self.text, times), 'l'),
            "G" => (self.cursor, how) = (line(&self.text, n.unwrap_or(usize::MAX)), 'l'),
            // to a letter of this line ("fx"), or just before it ("tx"); F and T to the left
            _ if keys.len() > 1 && keys.starts_with(['f', 'F', 't', 'T']) => {
                let (pics, to, right) = (pieces(&self.text), &keys[1..], keys.starts_with(['f', 't']));
                let whole = |i: &usize| after(&self.text, &pics, *i) == Some(i + to.len());
                let hits = |a: usize, z: usize| self.text[a..z].match_indices(to).map(|m| a + m.0).filter(whole).collect::<Vec<_>>();
                let at = if right { hits(after(&self.text, &pics, from).unwrap_or(from).min(self.line_end()), self.line_end()).get(times - 1).copied() } else { hits(self.line_start(), from).iter().rev().nth(times - 1).copied() }?;
                how = if right { 'i' } else { 'e' };
                self.cursor = match &keys[..1] { "t" => before(&self.text, &pics, at).unwrap_or(at), "T" => at + to.len(), _ => at };
            }
            _ => for _ in 0..times {
                match keys {
                    "h" if self.cursor > self.line_start() => self.left(),
                    "l" | " " if self.cursor < self.line_end() => self.right(),
                    "h" | "l" | " " => {}
                    "w" | "W" => self.cursor = self.by_word(true, big),
                    "b" | "B" => self.cursor = self.by_word(false, big),
                    "e" | "E" => (self.cursor, how) = (self.word_end(big), 'i'),
                    "j" | "k" => {
                        how = 'l';
                        let (s, e) = (self.line_start(), self.line_end());
                        if keys == "j" && e < self.text.len() { self.down() } else if keys == "k" && s > 0 { self.up() }
                    }
                    _ => return None,
                }
            },
        }
        Some((std::mem::replace(&mut self.cursor, from), how))
    }

    /// One key in vim's normal mode; a command of several ("2dw", "gg") waits for its last. Returns true when the key
    /// switches to insert mode.
    pub fn vim_normal(&mut self, c: char) -> bool {
        self.keys.push(c);
        let keys = std::mem::take(&mut self.keys);
        let count = |k: &str| {
            let d = if k.starts_with('0') { 0 } else { k.bytes().take_while(u8::is_ascii_digit).count() };
            (k[..d].parse::<usize>().ok().map(|n| n.min(9999)), d)
        };
        let (n, d) = count(&keys);
        let mut what = &keys[d..];
        let (mut op, mut m) = (what.chars().next().filter(|c| matches!(c, 'd' | 'c' | 'y')), None);
        if op.is_some() {
            let (more, d) = count(&what[1..]);
            (m, what) = (more, &what[1 + d..]);
        }
        // (those that take a letter and do nothing here keep it: "mx" is no x)
        if matches!((op, what), (_, "" | "g" | "f" | "F" | "t" | "T") | (None, "r" | "m" | "q" | "z" | "Z" | "@" | "'" | "\"" | "`") | (Some(_), "i" | "a")) {
            self.keys = keys;
            return false;
        }
        let n = match (n, m) { (None, None) => None, (a, b) => Some(a.unwrap_or(1) * b.unwrap_or(1)) };
        let times = n.unwrap_or(1);
        // the short ones, as what they stand for
        for (short, o, motion) in [("x", 'd', "l"), ("X", 'd', "h"), ("D", 'd', "$"), ("C", 'c', "$"), ("s", 'c', "l"), ("S", 'c', "c"), ("Y", 'y', "y")] {
            if op.is_none() && what == short {
                (op, what) = (Some(o), motion);
                break;
            }
        }
        if let Some(o) = op {
            return self.operate(o, what, n) && o == 'c';
        }
        match what {
            "i" => return true,
            "I" => {
                self.cursor = self.motion("^", None).map_or(self.cursor, |m| m.0);
                return true;
            }
            "a" => {
                self.cursor = self.motion("l", None).map_or(self.cursor, |m| m.0);
                return true;
            }
            "A" => {
                self.end();
                return true;
            }
            "o" => {
                self.end();
                self.insert("\n");
                return true;
            }
            "O" => {
                self.home();
                self.insert("\n");
                self.left();
                return true;
            }
            "u" => for _ in 0..times {
                self.undo();
            },
            "p" | "P" if !self.taken.0.is_empty() => {
                let (text, lines) = self.taken.clone();
                let text = text.repeat(times);
                if lines {
                    // whole lines go under this one, or over it, and the cursor to the first of them
                    if what == "p" { self.end() } else { self.home() }
                    let at = self.cursor + usize::from(what == "p");
                    self.insert(&if what == "p" { format!("\n{}", text.trim_end_matches('\n')) } else { text });
                    self.cursor = at;
                } else {
                    if what == "p" && self.cursor < self.line_end() { self.right() }
                    self.insert(&text);
                    self.left();
                }
            }
            // (j and k go on into the messages before, as the arrows do)
            "j" => (0..times).for_each(|_| self.down()),
            "k" => (0..times).for_each(|_| self.up()),
            _ => match what.strip_prefix('r').filter(|r| !r.is_empty()) {
                Some(with) if self.cursor < self.line_end() => {
                    let to = after(&self.text, &pieces(&self.text), self.cursor).unwrap_or(self.cursor);
                    self.step();
                    self.text.replace_range(self.cursor..to, with);
                }
                _ => self.cursor = self.motion(what, n).map_or(self.cursor, |m| m.0),
            },
        }
        false
    }

    /// d, c or y over a motion ("w"), the word the cursor is in ("iw", with the space after it "aw") or, the operator's own
    /// letter, whole lines. False: no such motion, or nowhere for it to go.
    fn operate(&mut self, op: char, over: &str, n: Option<usize>) -> bool {
        let (from, e) = (self.cursor, self.line_end());
        let on = after(&self.text, &pieces(&self.text), from).map_or(0, |z| kind(&self.text[from..z], false));
        let (mut a, mut z, lines) = if over.chars().eq([op]) {
            (from, self.motion("j", Some(n.unwrap_or(1) - 1)).map_or(from, |m| m.0), true)
        } else if matches!(over, "iw" | "aw") {
            let (a, z) = self.word_here();
            let space = if over == "aw" { self.text[z..e].len() - self.text[z..e].trim_start().len() } else { 0 };
            (a, z + space, false)
        } else {
            // `cw` changes the word and leaves the space after it, as Vim does
            let over = match over { "w" if op == 'c' && on > 0 => "e", "W" if op == 'c' && on > 0 => "E", o => o };
            let Some((to, how)) = self.motion(over, n) else { return false };
            let to = if how == 'i' { after(&self.text, &pieces(&self.text), to).unwrap_or(to) } else { to };
            // the last word of a line: up to its end, not into the next one
            let to = if matches!(over, "w" | "W") && to > e && from < e && n.unwrap_or(1) == 1 { e } else { to };
            (from.min(to), from.max(to), how == 'l')
        };
        if lines {
            a = self.text[..a].rfind('\n').map_or(0, |i| i + 1);
            z = self.text[z..].find('\n').map_or(self.text.len(), |i| z + i);
        }
        if a == z && !lines {
            return true;
        }
        self.taken = (format!("{}{}", &self.text[a..z], if lines { "\n" } else { "" }), lines);
        if op == 'y' {
            self.cursor = if lines { self.cursor } else { a };
            return true;
        }
        if lines && op == 'd' {
            // with the line break after them, or the one before the last line
            if z < self.text.len() { z += 1 } else { a = a.saturating_sub(1) }
        }
        self.step();
        self.text.replace_range(a..z, "");
        self.cursor = a;
        if lines && op == 'd' {
            self.home();
        }
        true
    }

    /// The run of like letters the cursor stands in, within its line (`iw`).
    fn word_here(&self) -> (usize, usize) {
        let (t, pics, mut a, mut z) = (&self.text, pieces(&self.text), self.cursor, self.cursor);
        let Some(k) = after(t, &pics, z).map(|q| kind(&t[z..q], false)) else { return (a, z) };
        while let Some(p) = before(t, &pics, a).filter(|&p| kind(&t[p..a], false) == k) {
            a = p;
        }
        while let Some(q) = after(t, &pics, z).filter(|&q| kind(&t[z..q], false) == k) {
            z = q;
        }
        (a.max(self.line_start()), z.min(self.line_end()))
    }

    /// Esc into normal mode: a command half typed is dropped, and the cursor goes back onto the letter typed last.
    pub fn vim_rest(&mut self) {
        self.keys.clear();
        if self.cursor > self.line_start() {
            self.left();
        }
    }

    /// In normal mode the cursor stands on a letter, never past a line's last.
    pub fn vim_on_letter(&mut self) {
        if self.anchor.is_none() && self.cursor > self.line_start() && self.cursor == self.line_end() {
            self.left();
        }
    }

    /// A message `take` gave out that did not go: back in the box, and a draft that came out of the stash for it back in there.
    pub fn untake(&mut self, text: String) {
        if !self.text.is_empty() {
            self.stash = Some(std::mem::take(&mut self.text));
        }
        self.set(text);
    }

    /// Replaces the whole text (back from the external editor), cursor at the end: one undo step.
    pub fn set(&mut self, text: String) {
        self.step();
        self.replace_text(text);
    }

    /// Esc: the draft cleared, as one undo step.
    pub fn clear(&mut self) {
        self.step();
        self.replace_text(String::new());
    }

    fn replace_text(&mut self, text: String) {
        self.cursor = text.len();
        self.text = text;
        self.browsing = None;
    }

    /// Ctrl-C at idle: the box cleared, its text kept in history (and its file) so ↑ brings it back; a stashed message stays
    /// stashed.
    #[inline(never)]
    pub fn shelve(&mut self) {
        let stash = self.stash.take();
        self.take();
        self.stash = stash;
    }

    /// Enter: the message to send. It goes into history (and its file) unless it repeats the last one. Undo starts over:
    /// a sent message is not taken back into the box.
    pub fn take(&mut self) -> String {
        let text = std::mem::take(&mut self.text);
        self.clear();
        if let Some(stashed) = self.stash.take() {
            self.set(stashed); // a stashed message comes back once this one is sent
        }
        (self.undo, self.redo, self.run) = (Vec::new(), Vec::new(), None);
        let t = text.trim().to_string();
        if !t.is_empty() && self.history.last() != Some(&t) {
            self.history.push(t.clone());
            if let Some(f) = &self.file {
                use std::io::Write;
                if let Ok(mut h) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
                    let _ = h.write_all(format!("{}\n", serde_json::Value::String(t)).as_bytes());
                }
            }
        }
        text
    }
}

/// Tab completions for the word at the cursor: slash commands at the start of a message, `@` file paths anywhere.
/// Paths that start with the typed text, or whose file name does, come before other matches.
pub fn suggest(token: &str, at_start: bool, commands: &[String], files: &[String]) -> Vec<String> {
    const MAX: usize = 6;
    if let Some(cmd) = token.strip_prefix('/').filter(|_| at_start) {
        return commands.iter().filter(|c| c.starts_with(cmd)).take(MAX).map(|c| format!("/{c}")).collect();
    }
    let Some(want) = token.strip_prefix('@') else { return vec![] };
    let want = want.to_lowercase();
    let name = |f: &str| f.rsplit('/').next().unwrap_or(f).to_lowercase();
    let mut hits: Vec<(u8, &String)> = files
        .iter()
        .filter_map(|f| {
            let l = f.to_lowercase();
            let rank = if l.starts_with(&want) || name(f).starts_with(&want) { 0 } else if l.contains(&want) { 1 } else { return None };
            Some((rank, f))
        })
        .collect();
    hits.sort_by_key(|(r, f)| (*r, f.len()));
    hits.into_iter().take(MAX).map(|(_, f)| format!("@{f}")).collect()
}

/// The slash commands whose names start with `prefix`, then those that hold it elsewhere, each with what it does: the
/// list that opens over the message box when it holds only `/...` (OpenCode's command menu, the user's ask 2026-11-16).
/// `mine`: the user's own commands (behave.rs) with their descriptions; claude's names for them ("tazuna:x") are left
/// out, since a typed /x runs them.
/// Claude's commands come after tazuna's own (theirs said "Claude: …", `claude_row`); they led the list on a model that is
/// not Claude (design review 14).
pub fn command_menu(prefix: &str, commands: &[String], mine: &[(String, String)]) -> Vec<(String, String)> {
    let p = prefix.to_lowercase();
    let mut all: Vec<&String> = commands.iter().filter(|c| !c.starts_with("tazuna:")).chain(mine.iter().map(|m| &m.0)).collect();
    all.sort();
    all.dedup();
    let about = |c: &str| mine.iter().find(|m| m.0 == c).map_or_else(|| describe(c).to_string(), |m| m.1.clone());
    let starts = all.iter().filter(|c| c.starts_with(&p));
    let inside = all.iter().filter(|c| !c.starts_with(&p) && c.contains(&p));
    let mut rows: Vec<(String, String)> = starts.chain(inside).map(|c| (format!("/{c}"), about(c))).collect();
    // the ones used every day first, then by name; the way out last, where "/ex" and enter meant /explorer. From A to Z the
    // list opened on /add-dir, /agent and /bad (review 55)
    const FIRST: [&str; 14] = ["/model", "/effort", "/new", "/resume", "/compact", "/diff", "/mode", "/usage", "/review", "/rewind", "/copy", "/mcp", "/login", "/keys"];
    // (a name typed whole is the one meant: "/mode" and enter opened /model)
    rows.sort_by_key(|r| (r.0[1..] != p, claude_row(&r.1).is_some(), r.0 == "/exit", !r.0[1..].starts_with(&p), FIRST.iter().position(|f| *f == r.0).unwrap_or(FIRST.len())));
    rows.truncate(60);
    rows
}

/// A menu row's description when the command is Claude's: without its "Claude: ", for the menu's Claude group.
pub fn claude_row(about: &str) -> Option<&str> {
    about.strip_prefix("Claude: ")
}

/// claude's common built-in commands (those `describe` knows): the menu's guess on Claude before claude has listed its
/// own (live.rs, `commands`).
pub const CLAUDE_COMMON: [&str; 10] = ["agents", "clear", "compact", "config", "context", "fast", "init", "output-style", "rename", "security-review"];

/// What a slash command does, in a few words: tazuna's own, then claude's common ones; anything else is one of claude's
/// commands or skills from the repo or the user.
pub fn describe(cmd: &str) -> &'static str {
    match cmd {
        "add-dir" => "Another folder the agent may work in (remove, or none to list)",
        "agent" => "Send to the coding agent, past the chat router",
        "back" => "Back to your own chat on this computer",
        "open" => "A page there, or what runs there, in your browser (/open FILE or PORT)",
        "terminal" => "A terminal on that computer, in this chat's folder",
        "good" | "bad" => "Rate the last run (kept on this machine)",
        "build" => "Plan and build something big, with subagents for the parts (/build WHAT, or TODO.md)",
        "subagents" => "Which models help with a big job, and when (/subagents)",
        "boss" => "A lead model directs Haiku workers (on, off, or a model)",
        "chat" => "A plain chat, or back to the profile before it",
        "changelog" => "What each tazuna version changed (click one for its notes)",
        "copy" => "Copy the last reply to the clipboard (/copy code for its last code block)",
        "desktop" => "Open this conversation in tazuna Desktop",
        "update" => "Install the newest tazuna (the next start runs it)",
        "create" => "Make a command, skill or tool for every model (enable, discard)",
        "hook" => "A command of yours after each turn that changed files, at no token cost (off)",
        "data" => "Which providers may see your code (trusted, any)",
        "diff" => "What this conversation changed, file by file",
        "effort" => "The model's effort level",
        "mode" => "The permission mode: auto, full, ask, edits, review or plan",
        "exit" => "Leave tazuna (ctrl-d too); tazuna -c comes back to it",
        "explorer" => "The model that searches the repo for the main one",
        "firecrawl" => "Whether Firecrawl reads pages that block tazuna (on, off)",
        "id" => "Copy this chat's ID, to name it in a message of any other",
        "image" => "Pictures by an image model: /image and what it shows (alone: which model)",
        "music" => "Music or a sound: /music and what it should sound like (alone: which model)",
        "speak" => "A text read aloud, as a file: /speak and the words (alone: which model)",
        "transcribe" => "A recording written down: /transcribe and its path (alone: which model)",
        "jira" => "A ticket's text as the message: /jira KEY [request]",
        "keep-warm" => "Whether Claude's cache is kept while you are away (on, off)",
        "keys" => "All keyboard shortcuts",
        "pause-at-limit" => "Claude pauses at 99% of the plan and goes on after the reset (on, off, skip)",
        "login" => "Save a provider's API key, or sign in (ChatGPT, Copilot, SuperGrok)",
        "automations" => "Messages that send themselves at a time (add, run, on, off)",
        "phone" => "Your conversations on your phone: connect one, or take it off",
        "sync" => "What all your computers used, together: link this one, or unlink it",
        "loop" => "Build TODO.md's items one run at a time (/loop stop)",
        "mcp" => "Your MCP servers for every model (on, off, add)",
        "model" => "Pick the model and its effort",
        "new" => "A fresh conversation",
        "preset" => "A preset's settings for the rest of the session",
        "profile" => "How much of the repo's setup loads (repo, lean, chat)",
        "listen" => "Who listens to recordings for the agent (a number picks one, off)",
        "see" => "Who looks at pictures for a model that can't (a number picks one, off)",
        "recall" => "Whether the agent may look up earlier conversations (on, off)",
        "resume" => "Continue an earlier conversation of this folder",
        "project" => "File this conversation in a project of this folder (none takes it out)",
        "review" => "A review of each finished change (on, off, a model)",
        "route" => "Whether general questions may go to a chat (on, off)",
        "verify" => "Tests and type checks after edits (on, off)",
        "rewind" => "Go back to before an earlier message",
        "usage" => "The plan's 5-hour and weekly use, the API balance; /usage track <provider>",
        "vim" => "Vim keys in the message box (on, off)",
        "clear" => "Claude: clear the conversation",
        // the own loop's too (2026-11-27): not in the menu's Claude group
        "compact" => "Summarise the conversation to free context",
        "context" => "Claude: what fills the context",
        "config" => "Claude: its settings",
        "init" => "Claude: write a CLAUDE.md for this repository",
        "security-review" => "Claude: a security review of the pending changes",
        "agents" => "Claude: its subagents",
        "rename" => "Claude: rename this conversation",
        "fast" => "Claude: fast mode",
        "output-style" => "Claude: how answers are written",
        _ => "Claude: a command or skill",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_command_menu_lists_matches_with_what_they_do() {
        let cmds: Vec<String> = ["compact", "diff", "model", "new", "review", "security-review", "my-skill"].map(String::from).to_vec();
        let m = super::command_menu("re", &cmds, &[]);
        assert_eq!(m.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(), ["/review", "/security-review"], "names that start with it first");
        assert_eq!(m[0].1, "A review of each finished change (on, off, a model)");
        assert_eq!(super::command_menu("", &cmds, &[]).len(), 7);
        assert_eq!(super::command_menu("my", &cmds, &[])[0].1, "Claude: a command or skill");
        // tazuna's own first (/compact among them: the own loop's too), then Claude's
        let all: Vec<String> = super::command_menu("", &cmds, &[]).into_iter().map(|r| r.0).collect();
        assert_eq!(all, ["/model", "/new", "/compact", "/diff", "/review", "/my-skill", "/security-review"], "the everyday ones first");
        let own: Vec<String> = crate::session::OWN_COMMANDS.map(String::from).to_vec();
        let named = |p: &str| super::command_menu(p, &own, &[]).into_iter().map(|r| r.0).collect::<Vec<_>>();
        assert_eq!((named("")[..3].to_vec(), named("").last().unwrap().as_str()), (["/model", "/effort", "/new"].map(String::from).to_vec(), "/exit"));
        assert_eq!([&named("mode")[0], &named("mod")[0], &named("exit")[0]], ["/mode", "/model", "/exit"], "a name typed whole comes first");
        assert_eq!(named("re")[..4], ["/resume", "/review", "/rewind", "/recall"].map(String::from), "by use, then by name, then those that only hold it");
        // the user's own command: its description, and claude's plugin name for it left out
        let with = [cmds.clone(), vec!["tazuna:standup".into()]].concat();
        let m = super::command_menu("st", &with, &[("standup".into(), "Write today's standup".into())]);
        assert_eq!(m, [("/standup".to_string(), "Write today's standup".to_string())]);
    }

    #[test]
    fn a_selection_is_replaced_or_removed() {
        let mut e = super::Editor::default();
        e.insert("hello world");
        (e.anchor, e.cursor) = (Some(0), 5);
        assert_eq!(e.selection(), Some((0, 5)));
        e.insert("bye");
        assert_eq!((e.text.as_str(), e.cursor, e.anchor), ("bye world", 3, None), "typing replaces it");
        (e.anchor, e.cursor) = (Some(9), 3); // dragged right to left
        e.backspace();
        assert_eq!((e.text.as_str(), e.cursor), ("bye", 3));
        (e.anchor, e.cursor) = (Some(1), 1);
        e.backspace();
        assert_eq!(e.text, "ye", "a click without a drag selects nothing: a plain backspace");
    }

    #[test]
    fn ctrl_c_clears_the_box_and_up_brings_the_text_back() {
        let mut e = Editor::default();
        e.insert("long draft");
        e.toggle_stash();
        e.insert("half typed");
        e.shelve();
        assert!(e.text.is_empty(), "cleared, the stash not put back");
        e.up();
        assert_eq!(e.text, "half typed");
        e.down();
        assert_eq!(e.toggle_stash(), "unstashed");
        assert_eq!(e.text, "long draft");
    }

    #[test]
    fn stash_sets_the_message_aside_and_brings_it_back_after_sending() {
        let mut e = Editor::default();
        e.insert("long draft");
        e.toggle_stash();
        assert!(e.text.is_empty());
        e.insert("quick question");
        assert_eq!(e.take(), "quick question");
        assert_eq!(e.text, "long draft"); // back by itself after sending
        e.toggle_stash();
        assert_eq!(e.toggle_stash(), "unstashed");
        assert_eq!(e.text, "long draft");
    }

    /// `keys` typed in normal mode over `text`, the cursor at its start: the text then, "|" before the letter the cursor is on.
    fn vim(text: &str, keys: &str) -> String {
        let mut e = Editor::default();
        e.insert(text);
        e.cursor = 0;
        let mut typing = false;
        for c in keys.chars() {
            if typing { e.type_char(c) } else { typing = e.vim_normal(c) }
            if !typing {
                e.vim_on_letter(); // as the main loop does before each frame
            }
        }
        format!("{}|{}", &e.text[..e.cursor], &e.text[e.cursor..])
    }

    #[test]
    fn vim_normal_mode_moves_and_edits() {
        for (text, keys, want) in [
            ("fix the parser bug", "w", "fix |the parser bug"), ("fix the parser bug", "wdw", "fix |parser bug"), ("fix parser bug", "we", "fix parse|r bug"),
            ("fix parser bug", "$b", "fix parser |bug"), ("one", "Ax", "onex|"), ("one\ntwo", "jdd", "|one"), ("one\ntwo\nsix", "jdd", "one\n|six"),
            // a word changed keeps the space after it; the last word of a line leaves the line below alone
            ("one two three", "cwX", "X| two three"), ("one two", "wcwX", "one X|"), ("one\ntwo", "dw", "|\ntwo"), ("a  b", "lcwX", "aX|b"),
            // the cursor stays on a letter, and on its line
            ("one two", "$", "one tw|o"), ("one two", "$x", "one t|w"), ("ab\ncd", "$llx", "|a\ncd"), ("ab\ncd", "jhhx", "ab\n|d"), ("one", "$aX", "oneX|"),
            // counts, motions for d, c and y, and what was taken put back
            ("a b c d", "2w", "a b |c d"), ("a b c d", "d2w", "|c d"), ("a b c d", "2d2w", "|"), ("abcdef", "3x", "|def"), ("one two", "wd$", "one| "), ("one two", "$db", "one |o"),
            ("one two", "wd0", "|two"), ("a\nb\nc", "Gx", "a\nb\n|"), ("a\nb\nc", "Gggx", "|\nb\nc"), ("a\nb\nc\nd", "2Gdj", "a\n|d"), ("a\nb\nc", "2dd", "|c"), ("a\nb\nc", "dG", "|"),
            ("a\nb", "ddp", "b\n|a"), ("a\nb", "yyP", "|a\na\nb"), ("a\nb", "yy2p", "a\n|a\na\nb"), ("one two", "dwP", "one| two"), ("ab", "xp", "b|a"), ("one two", "wyiwP", "one tw|otwo"),
            ("say one-two now", "wciwX", "say X|-two now"), ("one-two three", "dW", "|three"), ("one-two three", "W", "one-two |three"), ("one two", "rX", "|Xne two"), ("  one", "$^x", "  |ne"),
            ("one", "OX", "X|\none"), ("one\ntwo", "oX", "one\nX|\ntwo"), ("one two", "wCX", "one X|"), ("one two", "SX", "X|"), ("one two", "sX", "X|ne two"), ("  one", "$IX", "  X|one"),
            ("one two", "dwu", "|one two"), ("one two", "xxuu", "|one two"), ("one", "dzx", "|ne"), ("one two", "yw$p", "one twoone| "),
            // to a letter of the line; one that isn't there, and keys of no use here, change nothing and take their letter
            ("one, two", "f,x", "one| two"), ("one, two", "dt,", "|, two"), ("one, two", "ct,X", "X|, two"), ("one, two", "$dF,", "one|o"), ("a.b.c", "2f.x", "a.b|c"), ("cafe\u{301} e", "fex", "cafe\u{301}| "),
            ("one\ntwo", "fwx", "|ne\ntwo"), ("one", "cfzx", "|ne"), ("one", "mxqx\"x", "|one"), ("one two six", "wdaw", "one |six"), ("one two", "cawX", "X|two"), ("one two", "$Fox", "|ne two"), ("one two", "$2Fox", "one t|w"),
        ] {
            assert_eq!(vim(text, keys), want, "{keys} over {text:?}");
        }
    }

    /// By words and by letters, a letter keeps its marks and an emoji its parts; a script's change ends a word (review 42:
    /// `e` then `x` over "cafe\u{301}s" took the e and left its accent on the f).
    #[test]
    fn vim_keeps_a_letter_and_its_marks_together() {
        for (text, keys, want) in [
            ("cafe\u{301}s noirs", "ex", "cafe\u{301}| noirs"), ("cafe\u{301} noir", "ex", "caf| noir"), ("re\u{301}sume\u{301} two", "wx", "re\u{301}sume\u{301} |wo"), ("x cafe\u{301}s", "$bx", "x |afe\u{301}s"),
            ("ok 👨‍👩‍👧 yes", "wx", "ok | yes"), ("ok 👨‍👩‍👧 yes", "$bbx", "ok | yes"), ("नमस्ते दुनिया अब", "wx", "नमस्ते |निया अब"), ("नमस्ते दुनिया", "dw", "|दुनिया"),
            ("設定ページを開く", "w", "設定|ページを開く"), ("設定ページを開く", "ww", "設定ページ|を開く"), ("設定ページを開く", "$b", "設定ページを|開く"), ("👍🏽b", "x", "|b"),
        ] {
            assert_eq!(vim(text, keys), want, "{keys} over {text:?}");
        }
    }

    /// Option with an arrow: to the word's far end, the marks and signs between passed; what it passes is what Option+⌫ takes.
    #[test]
    fn option_goes_by_words() {
        let mut e = Editor::default();
        let mut stops = vec![];
        e.insert("fix src/main.rs, cafe\u{301} 設定ページ");
        for _ in 0..7 {
            e.jump(false);
            stops.push(e.text[e.cursor..].split(' ').next().unwrap().to_string());
        }
        assert_eq!(stops, ["ページ", "設定ページ", "cafe\u{301}", "rs,", "main.rs,", "src/main.rs,", "fix"]);
        for want in ["fix", "fix src", "fix src/main", "fix src/main.rs", "fix src/main.rs, cafe\u{301}"] {
            e.jump(true);
            assert_eq!(&e.text[..e.cursor], want);
        }
        e.kill_jump(false);
        assert_eq!(e.text, "fix src/main.rs,  設定ページ");
        e.kill_jump(true);
        assert_eq!(e.text, "fix src/main.rs, ページ");
        // at a line's edge its line break, and no undo step where there is nothing to take
        e.clear();
        e.insert("one\ntwo");
        e.home();
        e.kill_jump(false);
        assert_eq!((e.text.as_str(), e.cursor), ("onetwo", 3));
        e.to_edge(true);
        e.kill_jump(true);
        e.kill_to_end();
        assert!(e.undo() && e.text == "one\ntwo");
        e.to_edge(false);
        e.kill_to_end();
        e.kill_to_end();
        assert_eq!(e.text, "two", "ctrl-k at a line's end takes its line break");
        e.undo();
        e.right();
        e.kill_word();
        assert_eq!(e.text, "two", "ctrl-w at a line's start takes the line break before it");
    }

    /// A pasted image is one letter to the keys, and only tazuna's own files are.
    #[test]
    fn a_pasted_image_goes_as_one() {
        let shot = "@/var/folders/9c/T/tazuna-images-42/image-1-1280x800.png";
        let text = format!("see {shot} now");
        assert_eq!(pictures(&text), [(4..4 + shot.len(), 4 + shot.len() - 20..4 + shot.len())]);
        assert_eq!(&text[pictures(&text)[0].1.clone()], "image-1-1280x800.png");
        let mut e = Editor::default();
        e.insert(&text);
        e.cursor = 4 + shot.len();
        e.left();
        assert_eq!(e.cursor, 4);
        e.right();
        e.backspace();
        assert_eq!(e.text, "see  now", "one backspace takes it, no broken path left");
        assert!(e.undo());
        e.cursor = 0;
        e.jump(true);
        e.jump(true);
        assert_eq!(&e.text[e.cursor..], " now");
        e.kill_jump(false);
        assert_eq!(e.text, "see  now");
        // in quotes where the folder has a space, the window's own, two in a row
        let named = |t: &str| pictures(t).into_iter().map(|p| (t[p.0].to_string(), t[p.1].to_string())).collect::<Vec<_>>();
        let win = r#""C:\Users\Max M\Temp\tazuna-images-7\image-2-10x10.png""#;
        assert_eq!(named(&format!("see {win} now")), [(win.to_string(), "image-2-10x10.png".to_string())]);
        assert_eq!(named("/tmp/tazuna-desktop-images/paste-1.png @/tmp/tazuna-images-7/image-3.png").len(), 2);
        for other in ["see tazuna-images-7 there", "@/tmp/tazuna-images-7/", "cd /tmp/tazuna-images-7", "https://x.y/tazuna-notes.png", "\"/tmp/tazuna-images-7/a b.png"] {
            assert!(named(other).is_empty(), "{other}: {:?}", named(other));
        }
    }

    use super::*;

    /// A chat's ID whose title is known is one letter to the keys too; one that is not known stays what was typed.
    #[test]
    fn a_named_chat_goes_as_one() {
        let mut e = Editor::default();
        e.insert("as in chat ed7k2, please");
        e.cursor = "as in chat ed7k2".len();
        e.left();
        assert_eq!(e.cursor, "as in chat ed7k".len(), "not known yet");
        crate::chats::know("ed7k2", "Fix it");
        e.cursor = "as in chat ed7k2".len();
        e.left();
        assert_eq!(e.cursor, "as in ".len());
        e.right();
        e.backspace();
        assert_eq!(e.text, "as in , please");
        assert!(e.undo() && e.text == "as in chat ed7k2, please");
        e.cursor = 0;
        (0..3).for_each(|_| e.jump(true));
        assert_eq!(&e.text[e.cursor..], ", please");
        // beside a pasted image, in order
        let p = pieces("chat ed7k2 @/tmp/tazuna-images-7/image-3.png [ed7k2]");
        assert_eq!(p.iter().map(|p| p.1.of("chat ed7k2 @/tmp/tazuna-images-7/image-3.png [ed7k2]")).collect::<Vec<_>>(), ["chat “Fix it”", "image-3.png", "chat “Fix it”"]);
    }

    /// Undo (design review 13): a typing run is one step, broken at a word's start, a pause or a cursor move; a paste, a
    /// kill and a stash are one step each; redo goes until new typing; the cursor comes back too; at most UNDO_MAX steps.
    #[test]
    fn undo_takes_back_a_step_and_redo_brings_it_again() {
        let mut e = Editor::default();
        let t0 = std::time::Instant::now();
        for (k, c) in "hello world".chars().enumerate() {
            e.type_at(c, t0 + std::time::Duration::from_millis(50 * k as u64));
        }
        assert!(e.undo() && e.text == "hello " && e.cursor == 6, "a word at a time: {:?}", e.text);
        assert!(e.undo() && e.text.is_empty() && !e.undo());
        assert!(e.redo() && e.text == "hello " && e.redo() && e.text == "hello world" && !e.redo());
        // a pause ends the run
        e.type_at('!', t0 + std::time::Duration::from_secs(5));
        e.type_at('?', t0 + std::time::Duration::from_secs(7));
        assert!(e.undo() && e.text == "hello world!");
        // new typing ends redo
        e.type_char('x');
        assert!(!e.redo() && e.text == "hello world!x");
        // a paste is one step, the cursor comes back with the text
        e.home();
        e.insert("pasted text ");
        assert!(e.undo() && e.text == "hello world!x" && e.cursor == 0);
        // backspaces are one run; a cursor move ends it
        e.end();
        e.backspace();
        e.backspace();
        e.left();
        e.backspace();
        assert_eq!(e.text, "hello word");
        assert!(e.undo() && e.text == "hello world" && e.undo() && e.text == "hello world!x");
        // a kill and a stash
        e.kill_word();
        assert!(e.undo() && e.text == "hello world!x");
        e.toggle_stash();
        assert!(e.text.is_empty() && e.undo() && e.text == "hello world!x" && e.stash.is_none(), "an undone stash is out of the stash too");
        // sending starts over
        e.take();
        assert!(!e.undo());
        // the cap
        for k in 0..(UNDO_MAX + 50) {
            e.insert(&format!("{k} "));
        }
        let mut n = 0;
        while e.undo() {
            n += 1;
        }
        assert_eq!(n, UNDO_MAX);
        assert!(e.text.starts_with("0 1 2 ") && e.text.ends_with("49 "), "the oldest steps went: {}", e.text);
    }

    #[test]
    fn line_kill_goes_on_into_the_line_above() {
        let mut e = Editor::default();
        e.insert("first\nsecond");
        e.kill_to_start();
        assert_eq!(e.text, "first\n");
        e.kill_to_start();
        assert_eq!((e.text.as_str(), e.cursor), ("first", 5), "at a line's start: the line break, not nothing");
        e.kill_to_start();
        assert_eq!(e.text, "");
        e.kill_to_start();
        assert_eq!(e.text, "", "at the very start: nothing to delete");
    }

    #[test]
    fn edit_whole_graphemes() {
        for glyph in ["e\u{301}", "👩🏽‍💻", "🇯🇵", "手", "\r\n"] {
            let mut e = Editor::default();
            e.insert(&format!("a{glyph}b"));
            e.left(); e.left();
            assert_eq!(e.cursor, 1);
            e.right();
            assert_eq!(e.cursor, 1 + glyph.len());
            e.backspace();
            assert_eq!(e.text, "ab");
            assert!(e.undo());
            e.left(); e.delete();
            assert_eq!(e.text, "ab");
            assert_eq!(e.cursor, 1);
        }
    }

    #[test]
    fn edits_at_the_cursor() {
        let mut e = Editor::default();
        e.insert("helo wörld");
        for _ in 0..7 {
            e.left();
        }
        e.insert("l");
        assert_eq!(e.text, "hello wörld");
        e.end();
        e.backspace();
        assert_eq!(e.text, "hello wörl");
        e.kill_word();
        assert_eq!(e.text, "hello ");
        e.insert("a\nsecond line");
        e.home();
        e.kill_to_end();
        assert_eq!(e.text, "hello a\n");
        e.up();
        assert_eq!(e.cursor, 0, "up keeps the column (0)");
        e.kill_to_end();
        assert_eq!(e.text, "\n");
    }

    #[test]
    fn suggests_commands_and_files() {
        let cmds: Vec<String> = ["compact", "clear", "cost", "magic"].map(String::from).to_vec();
        let files: Vec<String> = ["src/main.rs", "src/ui/mod.rs", "README.md", "domain/main_test.go"].map(String::from).to_vec();
        assert_eq!(suggest("/c", true, &cmds, &files), vec!["/compact", "/clear", "/cost"]);
        assert!(suggest("/c", false, &cmds, &files).is_empty(), "commands only start a message");
        assert_eq!(suggest("@main", true, &cmds, &files), vec!["@src/main.rs", "@domain/main_test.go"]);
        assert_eq!(suggest("@ui/", true, &cmds, &files), vec!["@src/ui/mod.rs"]);
        assert!(suggest("plain", true, &cmds, &files).is_empty());
    }

    #[test]
    fn completes_the_word_at_the_cursor() {
        let mut e = Editor::default();
        e.insert("look at @src/ma");
        assert_eq!(e.token(), (8, "@src/ma"));
        e.complete("@src/main.rs ");
        assert_eq!(e.text, "look at @src/main.rs ");
        assert_eq!(e.token(), (21, ""));

        e.replace_text("See @main.rs then @test".into());
        e.cursor = "See @ma".len();
        e.complete("@src/main.rs ");
        assert_eq!(e.text, "See @src/main.rs then @test");
        assert!(e.undo() && e.text == "See @main.rs then @test");
        assert!(e.redo());
        e.cursor = e.text.len();
        e.complete("@docs/test 例.png");
        assert_eq!(e.text, "See @src/main.rs then @\"docs/test 例.png\"");
        assert_eq!(e.cursor, e.text.len());
    }

    /// A message that did not go comes back whole, with the stash as it was, and once in the history.
    #[test]
    fn a_message_that_did_not_go_comes_back() {
        let mut e = Editor::default();
        e.insert("later");
        e.toggle_stash();
        e.insert("now, please");
        let text = e.take();
        assert_eq!(e.text, "later", "sent: the stash comes out");
        e.untake(text);
        assert_eq!((e.text.as_str(), e.stash.as_deref(), e.cursor), ("now, please", Some("later"), 11));
        let text = e.take();
        assert_eq!((text.as_str(), e.text.as_str()), ("now, please", "later"), "sent after all: the stash comes out then");
        assert_eq!(e.history.iter().filter(|h| *h == "now, please").count(), 1);
    }

    #[test]
    fn browses_history_and_keeps_the_draft() {
        let dir = std::env::temp_dir().join(format!("tazuna-editor-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("history.jsonl");
        let mut e = Editor::with_history(file.clone());
        e.insert("first");
        assert_eq!(e.take(), "first");
        e.insert("second\nline");
        e.take();
        e.insert("draft");
        e.up();
        assert_eq!(e.text, "second\nline");
        e.up();
        assert_eq!(e.text, "second\nline".to_string(), "on the last line, up moves within the message first");
        e.up();
        assert_eq!(e.text, "first");
        e.down();
        e.down();
        e.down();
        assert_eq!(e.text, "draft", "back to what was being typed");
        let again = Editor::with_history(file);
        assert_eq!(again.history, vec!["first", "second\nline"], "history survives a restart");
        std::fs::remove_dir_all(&dir).ok();
    }
}
