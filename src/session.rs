//! Session state built from Claude Code `stream-json` events.

use serde_json::{Value, json};

mod back;
mod ran;
pub use back::Came;

/// A session's blocks, and the first one that may have changed since the window's last view: the window's core built and
/// compared the whole conversation ten times a second while a reply streamed, a fifth of a processor core on a long one
/// (Sign-off, 2026-12-23). `drawn` is the same since the terminal's last frame. Reading is a `Vec`'s; every way to change one
/// goes through here and is noted.
pub struct Blocks {
    list: Vec<Block>,
    changed: std::cell::Cell<usize>,
    drawn: std::cell::Cell<usize>,
    /// Whose blocks these are: no two lists in a run have the same, wherever they are in memory.
    pub id: u64,
}

impl Default for Blocks {
    fn default() -> Blocks {
        Vec::new().into()
    }
}

impl std::ops::Deref for Blocks {
    type Target = Vec<Block>;
    fn deref(&self) -> &Vec<Block> {
        &self.list
    }
}

impl<I: std::slice::SliceIndex<[Block]>> std::ops::Index<I> for Blocks {
    type Output = I::Output;
    fn index(&self, i: I) -> &I::Output {
        &self.list[i]
    }
}

impl std::ops::IndexMut<usize> for Blocks {
    fn index_mut(&mut self, i: usize) -> &mut Block {
        self.touch(i);
        &mut self.list[i]
    }
}

impl<'a> IntoIterator for &'a Blocks {
    type Item = &'a Block;
    type IntoIter = std::slice::Iter<'a, Block>;
    fn into_iter(self) -> Self::IntoIter {
        self.list.iter()
    }
}

impl From<Vec<Block>> for Blocks {
    fn from(list: Vec<Block>) -> Blocks {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Blocks { list, changed: Default::default(), drawn: Default::default(), id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }
    }
}

impl Blocks {
    fn touch(&self, i: usize) {
        self.changed.set(self.changed.get().min(i));
        self.drawn.set(self.drawn.get().min(i));
    }

    /// The first block that may have changed since this was asked last (the length: none did).
    fn take_changed(&self) -> usize {
        self.changed.replace(usize::MAX).min(self.list.len())
    }

    /// The same for the terminal's rows.
    pub fn take_drawn(&self) -> usize {
        self.drawn.replace(usize::MAX).min(self.list.len())
    }

    pub fn push(&mut self, b: Block) {
        self.touch(self.list.len());
        self.list.push(b);
    }

    pub fn insert(&mut self, i: usize, b: Block) {
        self.touch(i);
        self.list.insert(i, b);
    }

    pub fn remove(&mut self, i: usize) -> Block {
        self.touch(i);
        self.list.remove(i)
    }

    pub fn truncate(&mut self, n: usize) {
        self.touch(n);
        self.list.truncate(n);
    }

    pub fn split_off(&mut self, n: usize) -> Vec<Block> {
        self.touch(n);
        self.list.split_off(n.min(self.list.len()))
    }

    pub fn drain(&mut self, r: std::ops::RangeInclusive<usize>) {
        self.touch(*r.start());
        self.list.drain(r);
    }

    pub fn retain(&mut self, keep: impl FnMut(&Block) -> bool) {
        self.touch(0);
        self.list.retain(keep);
    }

    pub fn pop_if(&mut self, f: impl FnOnce(&mut Block) -> bool) -> Option<Block> {
        self.touch(self.list.len().saturating_sub(1));
        self.list.pop_if(f)
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut Block> {
        self.touch(i);
        self.list.get_mut(i)
    }

    pub fn last_mut(&mut self) -> Option<&mut Block> {
        self.touch(self.list.len().saturating_sub(1));
        self.list.last_mut()
    }

    /// The first block that `f` says yes to, to change.
    fn first_mut(&mut self, f: impl FnMut(&Block) -> bool) -> Option<&mut Block> {
        let i = self.list.iter().position(f)?;
        self.touch(i);
        self.list.get_mut(i)
    }

    /// The newest block that `f` says yes to, to change.
    fn newest_mut(&mut self, f: impl FnMut(&Block) -> bool) -> Option<&mut Block> {
        let i = self.list.iter().rposition(f)?;
        self.touch(i);
        self.list.get_mut(i)
    }

    /// The tool calls that are still open (`f`), each to be ended (or its time to be moved).
    fn end_tools(&mut self, f: impl Fn(&Tool) -> bool, mut end: impl FnMut(&mut Tool)) {
        for i in 0..self.list.len() {
            if matches!(&self.list[i], Block::Tool(t) if f(t)) {
                self.touch(i);
                if let Block::Tool(t) = &mut self.list[i] {
                    end(t);
                }
            }
        }
    }

    #[cfg(test)]
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Block> {
        self.touch(0);
        self.list.iter_mut()
    }

    #[cfg(test)]
    pub fn extend(&mut self, more: impl IntoIterator<Item = Block>) {
        more.into_iter().for_each(|b| self.push(b));
    }
}

pub enum Block {
    Prompt(String),
    Text { text: String, live: bool },
    /// `exact`: the count claude reported when the call ended; before that (and in the own loop) an estimate.
    /// `text`: the reasoning itself where the model shows it (the own loop's providers; claude's stream sends none).
    Thinking { tokens: u64, live: bool, exact: bool, text: String },
    Tool(Tool),
    Done(Summary),
    /// Harness messages: stopped runs, process exits.
    /// `ended`: the run ended on it (a message that could not start): that message's turn is over.
    Notice { text: String, error: bool, ended: bool },
    /// tazuna running the tests after claude said it was done.
    Verify(Verify),
    /// A model call the provider refused, tried again by the own loop: one block for all its tries. Each try was a
    /// notice line of its own, cut mid-sentence, under a status that still said "thinking" (design review, 2026-11-19).
    Retry(Retry),
    /// The first session after an upgrade: the versions it brought (versions::update_news), drawn as a block of its own.
    News(crate::versions::News),
    /// An earlier conversation's summary that went in front of the message before it (recap.rs): what was sent, for its card.
    Earlier(crate::recap::Recap),
}

pub struct Retry {
    /// What failed, in words; `raw`: the provider's own text, shown when the block is opened.
    pub why: String,
    pub raw: String,
    /// Tries that failed so far, and how many there are at most, where that is said (claude's).
    pub tries: u32,
    pub of: Option<u32>,
    /// When the first of them failed (ms into the session): how long it has been failing.
    pub since_ms: f64,
    /// When the next try starts (ms into the session); None once the retrying is over.
    pub next_ms: Option<f64>,
    /// The last try failed as well: the run ended on this error.
    pub gave_up: bool,
}

pub struct Verify {
    pub cmd: String,
    /// The runner found no tests.
    pub no_tests: bool,
    /// The tests outran the time limit: no result.
    pub timed_out: bool,
    /// The test command is not on this machine (the shell's exit 127): no result.
    pub cannot_run: bool,
    /// The user stopped it: no result.
    pub stopped: bool,
    pub round: u64,
    /// None while the tests run.
    pub ok: Option<bool>,
    pub secs: f64,
    pub output: String,
    /// The last check of a message that took more than one round: what it all came to.
    pub whole: Option<Whole>,
}

pub struct Tool {
    pub id: String,
    pub name: String,
    pub input: Value,
    pub result: Option<String>,
    pub error: bool,
    pub started_ms: f64,
    pub done_ms: Option<f64>,
    /// A subagent this call started (Task/Agent): how many tool calls it has made, and the latest one.
    pub sub: Option<(usize, String)>,
    /// An edit's place in its file (`locate`): found by its old text when it was asked for, by its new text when its result
    /// came, so the screen reads no file while it draws (design review 13).
    pub at: Option<Located>,
    /// A command's tests, where its output sums them up: how many passed, how many failed (ran.rs, `tests_said`).
    pub tests: Option<(u64, u64)>,
    /// What a build says of itself at its end, where a pipe hides its exit code: false, it failed (ran.rs, `last_word`).
    pub word: Option<bool>,
    /// The lines of its result, where only the beginning came over from another computer (back.rs).
    pub lines: Option<usize>,
}

/// Where an edit is in its file: the line it starts on, and the lines just above and under it.
pub type Located = (usize, Option<String>, Option<String>);

/// Where `needle` is in the file at `path`, when the file holds it exactly once (twice, the edit's place cannot be told);
/// None for anything but a regular file up to 4 MB, which is all it reads.
pub fn locate(path: &std::path::Path, needle: &str) -> Option<Located> {
    // a regular file only, and not a big one: /dev/zero, a FIFO or a tty would never end the read (on the screen's thread)
    let m = std::fs::metadata(path).ok()?;
    if needle.is_empty() || !m.is_file() || m.len() > 4 << 20 {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let mut found = text.match_indices(needle);
    let (at, _) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let line = text[..at].matches('\n').count() + 1;
    let near = |i: usize| text.lines().nth(i).map(String::from);
    Some((line, if line > 1 { near(line - 2) } else { None }, near(line - 1 + needle.lines().count())))
}

/// A line of an edit's old text and its place in the new one: both, or only one where it went or came.
pub type Paired = (Option<usize>, Option<usize>);

/// An edit's old text beside its new one, line by line, as git tells them apart: what went stands before what came in its
/// place. Past 250,000 pairs of lines only what the two share at either end counts as kept.
pub fn line_diff(o: &[&str], n: &[&str]) -> Vec<Paired> {
    let p = o.iter().zip(n).take_while(|(a, b)| a == b).count();
    let q = o[p..].iter().rev().zip(n[p..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (a, b) = (&o[p..o.len() - q], &n[p..n.len() - q]);
    let mut out: Vec<Paired> = (0..p).map(|k| (Some(k), Some(k))).collect();
    let (mut i, mut j, mut came) = (0, 0, vec![]);
    if a.len() * b.len() <= 250_000 {
        // how many lines the two still have in common from each pair of places on
        let w = b.len() + 1;
        let mut left = vec![0u32; (a.len() + 1) * w];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                left[i * w + j] = if a[i] == b[j] { left[(i + 1) * w + j + 1] + 1 } else { left[(i + 1) * w + j].max(left[i * w + j + 1]) };
            }
        }
        while i < a.len() && j < b.len() {
            if a[i] == b[j] {
                out.append(&mut came);
                out.push((Some(p + i), Some(p + j)));
                (i, j) = (i + 1, j + 1);
            } else if left[i * w + j + 1] >= left[(i + 1) * w + j] {
                came.push((None, Some(p + j)));
                j += 1;
            } else {
                out.push((Some(p + i), None));
                i += 1;
            }
        }
    }
    out.extend((p + i..p + a.len()).map(|k| (Some(k), None)));
    out.append(&mut came);
    out.extend((p + j..p + b.len()).map(|k| (None, Some(k))));
    out.extend((0..q).map(|k| (Some(o.len() - q + k), Some(n.len() - q + k))));
    out
}

/// The change that begins at `at`: the old lines that went, and the new ones that came in their place.
pub fn change_at(d: &[Paired], at: usize) -> (Vec<usize>, Vec<usize>) {
    let gone: Vec<usize> = d[at..].iter().map_while(|x| x.0.filter(|_| x.1.is_none())).collect();
    let came = d[at + gone.len()..].iter().map_while(|x| x.1.filter(|_| x.0.is_none())).collect();
    (gone, came)
}

/// The lines an edit adds and removes: what its old and new text share is context, not change.
pub fn change_counts(old: &str, new: &str) -> (u64, u64) {
    let d = line_diff(&old.lines().collect::<Vec<_>>(), &new.lines().collect::<Vec<_>>());
    (d.iter().filter(|x| x.0.is_none()).count() as u64, d.iter().filter(|x| x.1.is_none()).count() as u64)
}

/// A file a run changed with its edit tools (the line under its answer): the lines added and removed, or written over
/// whole (a write onto a file that was there: its lines are all new, "+200" said nothing of what changed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileChange {
    pub path: String,
    pub added: u64,
    pub removed: u64,
    pub rewritten: bool,
    /// Its lines are not known: a command wrote it, and git showed changes in it before.
    pub uncounted: bool,
    /// Git showed no change in it before the run: git's count of its lines is the run's (`count_files`).
    pub clean: bool,
}

/// A run's files where git had a word in it (a command wrote one, or its lines were counted): what the edit tools' steps do
/// not say. [path, added, removed, bits: 1 rewritten, 2 uncounted, 4 clean] each.
fn files_view(files: &[FileChange]) -> Option<Value> {
    files.iter().any(|f| f.clean || f.uncounted).then(|| files.iter().map(|f| json!([f.path, f.added, f.removed, u8::from(f.rewritten) + 2 * u8::from(f.uncounted) + 4 * u8::from(f.clean)])).collect())
}

/// What all rounds of a message came to, under its last check: its answer, the fixes that failing checks asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    pub files: Vec<FileChange>,
    /// The rounds that fixed a failed check.
    pub fixes: u64,
    /// None: one of the rounds' cost is not known.
    pub cost: Option<f64>,
    pub estimate: bool,
    pub basis: Basis,
    /// On a plan: nothing of it was billed.
    pub plan: bool,
    pub secs: f64,
}

/// The repo profiles' server with the `earlier` tool alone. Its own name, not the lean tools' "lean": claude shows a model
/// that tool by name only until it asks for more, so the name says what it is for; and Opus 5.6 wrote "mcp__lane__earlier" in
/// three first calls of five (bench/earlier, 2026-12-24).
pub const HISTORY: &str = "tazuna_history";

/// One of tazuna's own tools by its own name ("bash", not "mcp__lean__bash"); any other as it is.
pub fn own_name(name: &str) -> &str {
    ["lean", HISTORY, crate::browse::SERVER].iter().find_map(|s| name.strip_prefix("mcp__")?.strip_prefix(s)?.strip_prefix("__")).unwrap_or(name)
}

/// A step of the agent's plan (`Session::plan`): "todo", "doing", "done" or "dropped", since when it is at it (session
/// time), and how long it took.
#[derive(Clone, Debug, Default)]
pub struct Step {
    pub text: String,
    pub status: &'static str,
    since: Option<f64>,
    pub secs: Option<f64>,
}

impl Step {
    /// Behind it: done, or left out.
    pub fn over(&self) -> bool {
        matches!(self.status, "done" | "dropped")
    }
}

/// What claude gives a call that the user's stop cut off: tazuna answers its questions itself, so nothing else says it.
const CUT: &str = "The user doesn't want to proceed with this tool use";

impl Tool {
    /// What an edit tool replaced, as (old, new) pairs, borrowed from its input: a write or a notebook cell all new. None
    /// for any other tool.
    pub fn replaced(&self) -> Option<Vec<(&str, &str)>> {
        fn s(v: &Value) -> &str {
            v.as_str().unwrap_or_default()
        }
        Some(match own_name(&self.name) {
            "Edit" | "edit" => vec![(crate::ui::tool_arg(self, "old"), crate::ui::tool_arg(self, "new"))],
            "MultiEdit" => self.input["edits"].as_array().into_iter().flatten().map(|e| (s(&e["old_string"]), s(&e["new_string"]))).collect(),
            "Write" | "write" => vec![("", s(&self.input["content"]))],
            "NotebookEdit" => vec![("", s(&self.input["new_source"]))],
            _ => return None,
        })
    }

    /// A call that did not run because it was not allowed. Its result is the sentence written for the model ("The user
    /// declined this. Ask what they want instead…"), which the screen showed in red as an error and counted as a failure
    /// (design review 11).
    pub fn declined(&self) -> bool {
        self.no().is_some()
    }

    /// The word for a call that was not allowed: "declined" by the user, or "refused" for them, by tazuna's reviewer, an
    /// automation's rights, a run with nobody there (live.rs `respond`, `answer_reviewed`): "✗ ran rm -rf build failed" stood
    /// for one that never ran (review 55).
    pub fn no(&self) -> Option<&'static str> {
        let said = self.result.as_deref().filter(|_| self.error)?;
        if said.starts_with("The user declined this") {
            return Some("declined");
        }
        ["tazuna's reviewer refused this", "The user did not let this automation do that", "No user is present in this run"].iter().any(|w| said.starts_with(w)).then_some("refused")
    }

    /// Its result is only a sentence for the model, which says nothing the word on its row does not.
    pub fn unsaid(&self) -> bool {
        self.no() == Some("declined") || self.stopped() && self.result.as_deref().is_some_and(|r| r.starts_with(CUT) || r == "interrupted")
    }

    /// A command, whichever loop ran it.
    pub fn is_command(&self) -> bool {
        self.name.to_lowercase().ends_with("bash")
    }

    /// It ran and went wrong: by its own word, by its tests', or by a build's whose exit code a pipe hides.
    pub fn failed(&self) -> bool {
        (self.error || self.tests.is_some_and(|n| n.1 > 0) || self.word == Some(false)) && !self.declined() && !self.stopped()
    }

    /// Nothing tells how it went: a pipe hides the exit code, and its output has no count and no last word ("make | tail -5").
    pub fn unclear(&self) -> bool {
        self.is_command() && self.result.is_some() && self.tests.is_none() && self.word.is_none() && !self.error && ran::piped(crate::ui::tool_arg(self, "command"))
    }

    pub fn secs(&self) -> Option<f64> {
        self.done_ms.map(|d| (d - self.started_ms) / 1000.0)
    }

    /// At work: no result yet, nor cut off by its run's end.
    pub fn open(&self) -> bool {
        self.result.is_none() && self.done_ms.is_none()
    }

    /// Cut off by the user's stop, or by its run's end: no result, the note the tool server ends a killed command's output
    /// with, or claude's own sentence for it ("✗ ran npm run build failed" stood for a stop, review 55).
    pub fn stopped(&self) -> bool {
        match &self.result {
            None => self.done_ms.is_some(),
            Some(r) => self.error && (r.starts_with(CUT) || r == "interrupted") || r.trim_end().lines().last().is_some_and(|l| l.starts_with("[stopped by the user")),
        }
    }
}

/// A finished turn on the agent that changed files (the desktop's change card): the work tree before and after it as git
/// trees (turns.rs), its files, its `done` block (where the card goes), whether it was undone. Kept as recorded events
/// (`harness_turn`, `harness_undone`), so a conversation opened again has its cards: they lived in the app server alone,
/// and a resumed conversation said "Changes 0" beside the agent's files (review 12).
pub struct Change {
    pub before: String,
    pub after: String,
    pub files: Vec<crate::turns::File>,
    pub at_block: usize,
    pub undone: bool,
}

impl Change {
    /// The event that records it.
    #[inline(never)]
    pub fn event(before: &str, after: &str, files: &[crate::turns::File]) -> Value {
        json!({"type": "harness_turn", "before": before, "after": after,
            "files": files.iter().map(Self::file).collect::<Vec<_>>()})
    }

    /// A file as the record and the window have it.
    pub fn file(f: &crate::turns::File) -> Value {
        let mut v = json!({"path": f.path, "added": f.added, "removed": f.removed, "status": f.status.to_string()});
        if f.shared {
            v["shared"] = json!(true);
        }
        if f.big {
            v["big"] = json!(true);
        }
        v
    }

    /// The files that are this turn's alone: what Undo puts back.
    pub fn own(&self) -> Vec<crate::turns::File> {
        self.files.iter().filter(|f| !f.shared).cloned().collect()
    }
}

/// The turn Undo applies to: the last one that stands, but for those it would leave alone whole.
pub fn last_undoable(changes: &[Change]) -> Option<usize> {
    changes.iter().rposition(|t| !t.undone && t.files.iter().any(|f| !f.shared))
}

pub struct Summary {
    pub ok: bool,
    pub secs: f64,
    /// Model turns in this run (not the whole session).
    pub turns: u64,
    pub cost: f64,
    /// Session totals when the run finished.
    pub usage: Usage,
    /// The user stopped this run.
    pub stopped: bool,
    pub routed_chat: bool,
    /// This run's own cost and tokens: the totals less the previous run's. Under each answer these are what it took; the
    /// totals were shown there until 0.1.183 ("$12.13, 4.8M tokens" under a 31 s reply, design review 6). `run_cost` None:
    /// no amount can be told (a stopped turn on a Claude model without list prices in the core), and none is in the totals.
    pub run_cost: Option<f64>,
    pub run_usage: Usage,
    /// How this run was paid, as it ran; None when no model had said itself yet (a recording without an init event).
    pub bill: Option<Bill>,
    /// `run_cost` is tazuna's estimate at list prices: nobody reported it (a stopped turn: claude says $0; a hard stop or a
    /// crash: no result at all).
    pub estimate: bool,
    /// Where `run_cost` is from on SubRouter, whose price depends on the provider it picks (meter.rs).
    pub basis: Basis,
    /// Tries the provider may have billed that are not in `run_cost`: empty replies sent again, timed-out or cut-off
    /// replies tried again (the own loop says so).
    pub uncounted: u32,
    /// Its subagents' model calls (in its cost, not among the calls), fixed when it ended; those of a background subagent
    /// that go on after it count in the run whose total they are in (they kept counting on the first, design review 12).
    pub sub_calls: usize,
    /// The files its edit tools changed, fixed when it ended: the line under the answer was worked out again every frame.
    pub changes: Vec<FileChange>,
    /// What its tests came to, if that still holds at its end (ran.rs, `at_the_end`).
    pub tests: Option<(u64, u64)>,
    /// It compacted the conversation (claude's /compact or its own mid-turn, the own loop's): some or all of its cost went there.
    pub compaction: bool,
    /// When it ended, Unix ms (None: not known, a recording without its start in its name).
    pub ended_at: Option<f64>,
    /// No result came: the process that ran it went (a crash, a kill), which is no failure of the model's.
    pub cut: bool,
    /// It failed on something only the user can set right, and where.
    pub need: Option<Need>,
    /// Its figure is still to come (`cost_settled`): the name it comes under.
    pub settling: Option<String>,
    /// What recordings listened to on the way cost (hear.rs), by who was paid: in `run_cost`, in none of its model calls,
    /// and paid on a plan too.
    pub heard: Vec<(String, f64, String)>,
    /// No reply: pictures the user asked for, whose card says the rest (make.rs).
    pub made: bool,
    /// What its helpers on other models cost (team.rs), by who was paid, and whether that was a plan: in `run_cost`.
    pub helped: Vec<(String, f64, bool)>,
}

/// What a failed turn waits for: the way out under it, before another model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Need {
    /// Another key for the provider.
    Key,
    /// Signing in to the provider again.
    SignIn,
    /// Signing in to Claude Code.
    Claude,
    /// Money on the provider's account.
    Balance,
}

impl Need {
    fn name(self) -> &'static str {
        match self {
            Need::Key => "key",
            Need::SignIn => "sign_in",
            Need::Claude => "claude",
            Need::Balance => "balance",
        }
    }
}

/// What a run's cost rests on, where that is neither the provider's figure nor its one price.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Basis {
    #[default]
    Told,
    /// What the account's balance went down by while it ran.
    Balance,
    /// Counted at the cheapest provider's price: it cost that or more.
    AtLeast,
    /// The same alone; what is missing is in the figure of the run after it, which began before the account had booked all.
    RestNext,
}

impl Basis {
    fn name(self) -> Option<&'static str> {
        match self {
            Self::Told => None,
            Self::Balance => Some("balance"),
            Self::AtLeast => Some("at_least"),
            Self::RestNext => Some("rest_next"),
        }
    }

    fn of(e: &Value) -> Self {
        match e["tazuna_basis"].as_str() {
            Some("balance") => Self::Balance,
            Some("at_least") => Self::AtLeast,
            Some("rest_next") => Self::RestNext,
            _ => Self::Told,
        }
    }

    /// How near the sum of several runs is, in their order.
    pub fn of_sum<'a>(runs: impl Iterator<Item = &'a Summary>) -> Self {
        let mut sum = Self::Told;
        let mut last = Self::Told;
        for d in runs {
            last = d.basis;
            sum = match (sum, last) {
                (Self::AtLeast, _) | (_, Self::AtLeast) => Self::AtLeast,
                (s, Self::Told) => s,
                _ => Self::Balance,
            };
        }
        if last == Self::RestNext { Self::AtLeast } else { sum }
    }
}

/// How one run was paid, fixed when it ended: a receipt under an answer says this, not what the conversation's model of
/// now would cost (the window said "not billed" under answers a provider had billed, design review 11).
#[derive(Clone, Debug, PartialEq)]
pub struct Bill {
    pub model: String,
    /// On a plan (Claude's, or the own loop on a plan's key such as Mistral Vibe): nothing billed, the cost is at API prices.
    pub plan: bool,
    /// Who was paid (models::paid_to, models::claude_payer); on a plan's own loop the plan's provider ("Mistral Vibe"); None
    /// on the Claude plan, on a machine of the user's, through a gateway claude does not name, and in recordings from
    /// before 0.1.193.
    pub provider: Option<String>,
    /// USD per million (uncached input, cached input, output) as the run was priced; None where the core has no prices.
    /// A cache write's surcharge is not in it (the own loop charges one at 1.25x input, Claude's list at 1.5x): a call's
    /// `cost` holds what it was charged.
    pub price_m: Option<(f64, f64, f64)>,
    /// The run's calls went to more than one provider (the own loop changed route inside it): their names in order, and
    /// then neither `provider` nor `price_m` stands for the whole run.
    pub providers: Vec<String>,
}

impl Bill {
    /// Whose plan paid: the plan's provider ("Mistral Vibe"), "Claude" for claude's; None when billed.
    pub fn plan_name(&self) -> Option<&str> {
        self.plan.then(|| self.provider.as_deref().unwrap_or("Claude"))
    }

    /// A plan's own loop with no reference price (most plan catalogs list 0): its $0 is no price, so the plan shows alone
    /// (the user, 2026-11-25).
    pub fn unpriced_plan(&self) -> bool {
        self.plan && self.provider.is_some() && self.price_m.is_none()
    }
}

/// A model call in flight's own state, swapped with the session's while a router chat answer's stream is applied (main.rs
/// chat_turn): the chat's start and end neither reset nor end the agent's call it overlaps.
#[derive(Default)]
struct Flight {
    start: Option<f64>,
    first: Option<f64>,
    est: f64,
    deltas: u32,
    thinking: Vec<usize>,
    input: Option<Usage>,
    row: usize,
    retry_from: Option<f64>,
    think_text: f64,
    thought: bool,
    ready: Option<f64>,
}

/// One model call's bill, fixed as it ran: its model, the prices and the provider in force when it began, and what the
/// own loop charged for it (None on claude and in recordings from before 0.1.193: its cost is then an estimate).
/// `unreported`: the provider sent no usage, so nobody knows the cost (it read "Paid to X $0", design review 12);
/// `uncounted`: tries before its answer the provider may have billed, not in its cost. `plan`: it ran on a plan
/// (`on_plan` as it began).
struct CallBill {
    timing: Option<usize>,
    plan: bool,
    model: String,
    price: Option<(f64, f64, f64)>,
    provider: Option<String>,
    cost: Option<f64>,
    unreported: bool,
    uncounted: u32,
    /// What the call was for when not the agent's turn: the own loop's compaction ("Compaction" on its row).
    role: Option<&'static str>,
    /// A router chat answer's call: a process and a cache of its own.
    chat: bool,
    /// How long after the step before it began (ms, the wall clock; None: not known).
    idle_ms: Option<f64>,
    /// It read next to nothing back of what the step before had sent (the own loop; `lost_cache`).
    lost: Option<Lost>,
}

/// A cache that has expired, for the terminal's message box: the tokens the next message re-reads without it (0: warm, small
/// or not known), whether that is a guess (the own loop's providers do not say how long they keep one), and then what those
/// tokens cost there.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Cold {
    pub tokens: u64,
    pub guess: bool,
    pub usd: Option<f64>,
}

/// The step before, whichever loop ran it: what the next one can hope to read back from the provider's cache.
struct LastStep {
    /// When it ended, Unix ms (the wall clock; None: a recording that does not say).
    at: Option<f64>,
    model: String,
    provider: Option<String>,
    /// What it sent (0: compacted or cleared since, so nothing of it comes back by intent).
    sent: u64,
    /// This model has read from the cache at this provider before.
    hit: bool,
}

/// Why a call of the own loop read next to nothing from the cache.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lost {
    pub why: LostWhy,
    /// How long after the step before it began, ms.
    pub idle_ms: Option<f64>,
    /// Nothing at all came from the cache (else a small part).
    pub all: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LostWhy {
    /// The step before was too long ago.
    Pause,
    /// The step before ran on another model: a cache of its own.
    Model,
    /// The step before went to another provider.
    Provider,
    /// None of these: the provider no longer had it.
    Gone,
}

impl LostWhy {
    pub fn key(self) -> &'static str {
        match self {
            LostWhy::Pause => "pause",
            LostWhy::Model => "model",
            LostWhy::Provider => "provider",
            LostWhy::Gone => "gone",
        }
    }
}

impl Lost {
    /// Why, in words: "nothing cached: 4 h 22 min since the last step, too long for the provider's cache" (the window says the
    /// same, Receipt.tsx `lostSaid`).
    pub fn said(&self) -> String {
        let since = self.idle_ms.map(|ms| pause_str(ms / 1000.0));
        let why = match (self.why, since) {
            (LostWhy::Pause, Some(t)) => format!("{t} since the last step, too long for the provider's cache"),
            (LostWhy::Pause, None) => "too long since the last step for the provider's cache".into(),
            (LostWhy::Model, _) => "the step before ran on another model".into(),
            (LostWhy::Provider, _) => "the step before went to another provider".into(),
            (LostWhy::Gone, Some(t)) => format!("the provider no longer had it, {t} after the last step"),
            (LostWhy::Gone, None) => "the provider no longer had it".into(),
        };
        format!("{} cached: {why}", if self.all { "nothing" } else { "little" })
    }
}

/// A pause: "12 s", "42 min", "4 h 22 min", "3 days".
fn pause_str(secs: f64) -> String {
    let (s, m) = (secs.round() as u64, (secs / 60.0).round() as u64);
    match (s, m) {
        (0..60, _) => format!("{} s", s.max(1)),
        (_, 0..60) => format!("{m} min"),
        (_, 60..2880) if m % 60 == 0 => format!("{} h", m / 60),
        (_, 60..2880) => format!("{} h {} min", m / 60, m % 60),
        _ => format!("{} days", m / 1440),
    }
}

/// From when on the own loop's cache is said to have probably expired: no provider there says how long it keeps one. In all
/// our recordings (2026-12-30, 12,905 calls of 20k tokens and more, on the model of the call before) the cache was still there
/// for 97% of the calls within 10 minutes, 88% within 30, 12 of 20 within an hour and 4 of 18 after that.
const OWN_CACHE_MS: f64 = 3_600_000.0;
/// A pause that explains a lost cache: under ten minutes nearly every call still finds it (97%).
const PAUSE_MS: f64 = 600_000.0;
/// The context from which a cold cache is worth a word (`rebuild`'s, on Claude).
const COLD_FROM: u64 = 50_000;

/// The provider sells cached input for less: only then is there something to lose.
fn sells_cache(price: Option<(f64, f64, f64)>) -> bool {
    price.is_some_and(|p| p.1 < p.0)
}

/// Claude's list prices per million (uncached input, cached input, output) where the core has them: Opus 5.5's, the
/// rates of `Usage::estimate`. ponytail: one model; a table when the others' prices are in the core.
// not inlined into the event loop: a release build (lto, one codegen unit) did not finish in 15 minutes with these in `apply`
#[inline(never)]
fn claude_list(model: &str) -> Option<(f64, f64, f64)> {
    model.starts_with("claude-opus-5-5").then_some((4.0, 0.4, 20.0))
}

/// The wall clock in Unix ms.
#[inline(never)]
pub fn wall_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64)
}

#[inline(never)]
fn price_of(e: &Value) -> Option<(f64, f64, f64)> {
    e["price_per_m"].as_array().filter(|p| p.len() == 3).map(|p| (p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0), p[2].as_f64().unwrap_or(0.0)))
}

/// `u` at `price` (per million: uncached input, cached input, output), else at Claude's list prices.
#[inline(never)]
fn priced(u: &Usage, price: Option<(f64, f64, f64)>) -> f64 {
    match price {
        Some((i, c, o)) => ((u.input + u.cache_write) as f64 * i + u.cache_read as f64 * c + u.output as f64 * o) / 1e6,
        None => u.estimate(),
    }
}

/// One model call's timing: how long from its input being ready (the prompt sent, the last tool's result in) to its first
/// streamed token, how long it then generated, and its output tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CallTime {
    pub ttft_ms: Option<f64>,
    pub gen_ms: f64,
    pub out: u64,
    /// The whole call, from its input being ready to its end: what end to end counts (the wait included).
    pub total_ms: f64,
}

/// One model call in a finished turn, for CLI Zen's unfolded per-call receipt table (review 25, S1).
pub struct TurnCall {
    pub model: String,
    pub role: &'static str,
    pub total_in: u64,
    pub cached: u64,
    pub out: u64,
    pub ttft_ms: Option<f64>,
    pub tps: Option<f64>,
    pub cost: Option<f64>,
    pub lost: Option<Lost>,
}

/// (mean time to first token in ms, output tokens a second while writing, output tokens a second end to end) over
/// `calls`; None where unknown. Writing: the output over the time after the first token, of the calls where that can be
/// measured (`gen_ms` > 0). End to end: all output over all the calls' whole time, the wait included (how fast answers
/// reach you; every call has it).
pub fn speed(calls: &[CallTime]) -> (Option<f64>, Option<f64>, Option<f64>) {
    let firsts: Vec<f64> = calls.iter().filter_map(|c| c.ttft_ms).collect();
    let ttft = (!firsts.is_empty()).then(|| firsts.iter().sum::<f64>() / firsts.len() as f64);
    let rate = |cs: Vec<&CallTime>, ms: fn(&CallTime) -> f64| {
        let t: f64 = cs.iter().map(|c| ms(c)).sum();
        (t > 0.0).then(|| cs.iter().map(|c| c.out).sum::<u64>() as f64 / t * 1000.0)
    };
    let tps = rate(calls.iter().filter(|c| c.gen_ms > 0.0).collect(), |c| c.gen_ms);
    let e2e = rate(calls.iter().filter(|c| c.total_ms > 0.0 && c.out > 0).collect(), |c| c.total_ms);
    (ttft, tps, e2e)
}

/// The calls (by row) that read back less than half of what the call before had in the cache, from each call's row, what it
/// left in the cache and what it read. A context cut in between (`cuts`: the first row after a compaction or `/clear`) is
/// smaller by intent: three compactions read as three misses (review 40).
pub fn misses(calls: impl Iterator<Item = (usize, u64, u64)>, cuts: &[usize]) -> Vec<usize> {
    let mut before: Option<(usize, u64)> = None;
    calls.filter_map(|(row, left, read)| {
        let (at, cached) = before.replace((row, left))?;
        (read * 2 < cached && !cuts.iter().any(|c| (at + 1..=row).contains(c))).then_some(row)
    }).collect()
}

#[derive(Default, Clone, Copy)]
pub struct Usage {
    pub input: u64,
    pub cache_write: u64,
    pub cache_read: u64,
    pub output: u64,
}

impl Usage {
    pub fn total_in(&self) -> u64 {
        self.input + self.cache_write + self.cache_read
    }

    pub fn cache_hit(&self) -> f64 {
        let t = self.total_in();
        if t == 0 { 0.0 } else { self.cache_read as f64 / t as f64 }
    }

    /// Rough $ estimate until Claude Code reports the exact total at the end.
    // ponytail: Opus 5.5 rates hardcoded ($/M: in 4, cache write 6, cache read 0.4, out 20; cache write calibrated on one
    // recorded run, ~3% off); per-model table when other models matter
    pub fn estimate(&self) -> f64 {
        (self.input as f64 * 4.0 + self.cache_write as f64 * 6.0 + self.cache_read as f64 * 0.4 + self.output as f64 * 20.0) / 1e6
    }
}

/// What the agent is doing right now (drives the status bar and spinners).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Activity {
    /// Live mode, waiting for the user's next message.
    Ready,
    Starting,
    Waiting,
    Thinking,
    Writing,
    Tool,
    /// tazuna is running the tests.
    Verifying,
    Done,
}

pub struct Session {
    pub blocks: Blocks,
    /// What the blocks' view took from beside them last time (`view_since`).
    seen: std::cell::RefCell<(String, Option<usize>, Vec<usize>, u64)>,
    /// Usage per model turn (index = turn - 1).
    pub turn_usage: Vec<Usage>,
    /// The own loop's model prices per million (uncached input, cached input, output), from its init event.
    pub price_m: Option<(f64, f64, f64)>,
    /// Who the own loop's calls are paid to, from its init event (and a route switch's); None on claude.
    pub provider: Option<String>,
    /// Who answers them, by name, whoever is paid (a model server too): the errors say it (`named`).
    served_by: Option<String>,
    /// Tokens in the latest request: how full the context is.
    pub context: u64,
    /// The model's context window, as claude's result reports it; None until then and after a switch. The own loop's
    /// engine says what of it a request's input may fill (less the output Anthropic or a Chat cap counts against it), and
    /// the model's whole window beside it (`context_window_full`) where they differ.
    pub context_window: Option<u64>,
    pub context_window_full: Option<u64>,
    /// The live thinking count before its latest step and when that step came (ms): the screen counts up between them.
    think_from: (u64, f64),
    now_ms: f64,
    /// When the harness last said anything (ms into the session): "no output for 45 s" counts from there (`silent_for`).
    heard_ms: f64,
    /// The wall clock (Unix ms) then: `epoch_ms` is from the last call's start, so none before the first call and hours early
    /// after the Mac slept.
    heard_wall: f64,
    pub model: String,
    pub effort: String,
    pub cwd: String,
    pub usage: Usage,
    pub turns: u64,
    pub activity: Activity,
    /// Exact $ reported at the last result (summed across processes).
    pub exact_cost: Option<f64>,
    /// The total as another computer says it, of a conversation there (`take_view`).
    told_cost: Option<f64>,
    /// Cost of processes that already exited: claude reports cost cumulatively per process, from $0 after a restart.
    cost_base: f64,
    /// The same split by who pays: own-loop providers (`paid`, real money) and claude on the plan (`plan`, at API prices),
    /// of exited processes (`_base`) and of the current one (`_now`).
    paid_base: f64,
    plan_base: f64,
    paid_now: f64,
    plan_now: f64,
    /// Claude's plan usage, 0-100: the 5-hour and 7-day windows as its last rate_limit_event reported them, and as the
    /// first one in this session did (the difference is this session's share, plus whatever else used the plan meanwhile).
    pub limits: Option<(f64, f64)>,
    pub limits_start: Option<(f64, f64)>,
    /// When the plan windows were read (Unix seconds): claude reports them only now and then, so a session opens with the
    /// last reading of any earlier one.
    pub limits_at: Option<u64>,
    /// When the 5-hour window resets (Unix seconds), as the last reading said.
    pub limits_reset: Option<u64>,
    /// SubRouter's balance in USD, where a SubRouter key is set.
    pub balance: Option<f64>,
    /// Each keyed provider's reading (accounts::credits): its name, its short line where its API tells, and whether it
    /// needs you (the core's state: low, used up, past zero, a key that may not read it).
    pub credits: Vec<(String, Option<String>, bool)>,
    /// Part of the cost is priced at list rates: a stopped turn reported $0.
    pub estimated: bool,
    /// Part of the cost is counted at the cheapest provider's price: all of it is that or more. `floor`: the calls in
    /// progress are.
    pub at_least: bool,
    pub floor: bool,
    /// Runs whose figure is still to come (`cost_settled`): at the cheapest price until then.
    settling: Vec<String>,
    /// Time the agent spent working (message to its last token, the tests), summed over finished runs; `run_since`: when
    /// the work in progress began (ms into the session), what "Working N s" counts from. Set and cleared in `clock_on` and
    /// `clock_off` alone: only a message set it, so the tests, the rounds that fix them and a message queued behind
    /// another stood at "Working 0 s", and a hard stop left it set for the next reply (design review 11).
    busy_ms: f64,
    run_since: Option<f64>,
    /// claude's runs are billed, not on the plan: an API key, Bedrock, Vertex, a gateway (models::claude_payer).
    claude_billed: bool,
    /// The own loop's route is a plan's key (Mistral Vibe, its init's `plan`): its calls are at a reference price, plan
    /// money like claude's on the Claude plan (the user, 2026-11-25).
    plan_route: bool,
    /// The plans that paid a run, each once: its name (the plan's provider, "Claude" for claude's) and whether it had no
    /// reference price. Kept here, not read off the receipts: after a rewind cut them the money read "on Claude plan".
    pub plans: Vec<(String, bool)>,
    /// `call_bill`'s length at the last result: the calls from there on are the run in progress.
    billed: usize,
    /// Subagent calls already counted into a run's `sub_calls`.
    subs_counted: usize,
    /// Completed model call timings, in order; the one in flight: when it started, when its first token came, its output so
    /// far (estimated: thinking as claude estimates it, text and tool input at ~4 characters a token) and its thinking
    /// blocks, which get the exact count when it ends.
    pub calls: Vec<CallTime>,
    /// Where each model call began: the number of blocks then, by call (turn_usage's order). The desktop puts each call
    /// under its reply, with the tools it called.
    call_blocks: Vec<usize>,
    /// Each call's model and prices as it began (turn_usage's order): its cost stays what it was after a `/model` switch.
    call_bill: Vec<CallBill>,
    call_start: Option<f64>,
    first_token: Option<f64>,
    /// The own loop's provider is sending keep-alive comments and no output yet (cleared when the call answers or ends).
    pub waiting_note: Option<String>,
    /** Where the own loop's pass note (engine.rs GREEN: "check the diff against the request once, then finish with a short
     * summary") came in: the first paragraph of the reply's next words answers it, not the user (`check_split`). */
    pub check_at: Option<usize>,
    /// A compaction runs (claude's `status: "compacting"`, by /compact or by itself mid-turn; the own loop's the same since
    /// 2026-11-27): when it began (ms into the session), None otherwise. The screens say "compacting the conversation" while
    /// it lasts, not "thinking"; the view gives its start on the wall clock (`compacting_since`) for the window's timer.
    /// Over at claude's `compact_result`, the own loop's `status: null`, the boundary, a failure or the turn's end.
    pub compacting: Option<f64>,
    /// It waits for the plan's next window (pause.rs): which one is full, when that ends (Unix seconds), and since when it
    /// waits (ms into the session).
    pub paused: Option<(String, u64, f64)>,
    /// The run in progress compacted the conversation (or tried to): its done block says so (`compaction`), so the window
    /// can say what its cost went into (a /compact's receipt read "$0.344 | 1 min 2 s" and nothing more, 2026-12-01).
    run_compacted: bool,
    /// What the run in progress has paid listeners (`Summary::heard`).
    run_heard: Vec<(String, f64, String)>,
    /// What a model that makes pictures made here, by the call it belongs to (make.rs): each card whole, as it was last said.
    pub made: Vec<(String, Value)>,
    /// The same of its helpers (team.rs), and whether a plan had it.
    run_helped: Vec<(String, f64, bool)>,
    /// The retry block of the call being tried again now (its place in `blocks`); None once it answered or the run ended.
    retry: Option<usize>,
    /// Each subagent's own messages, by the call that started it: ctrl-b opens one as a conversation of its own.
    pub sub_events: std::collections::HashMap<String, Vec<(f64, Value)>>,
    /// Claude's subagents in this conversation, running and ended, from its task events (subagents.rs).
    pub subs: Vec<crate::subagents::Sub>,
    /// A conversation is being read back from its recordings (main.rs restart_session): its subagents' transcripts are read
    /// when the window shows one (`read_sub`), not all of them before the first view.
    pub replaying: bool,
    /// The Unix ms that the times of the recording being read back count from here on (main.rs read_back), so its replies
    /// keep their own end times.
    pub replay_base: Option<f64>,
    call_est: f64,
    /// The call in flight's input as its message_start says it (Claude's does; the own loop's says nothing): its live numbers.
    call_in: Option<Usage>,
    /// The call in flight's row in `turn_usage` (a router chat answer's call may come after it).
    call_row: usize,
    /// The first row of `turn_usage` after each time the context was cut (a compaction, `/clear`).
    cuts: Vec<usize>,
    /// How long the conversation was open before this start, from its recordings (ms, whole seconds: the clock's tick stays).
    pub earlier_ms: f64,
    /// When the request that answered the call in flight went out, where it was tried again (ms into the session): its time
    /// to first token counts from there, not from the first refused try.
    retry_from: Option<f64>,
    /// The call's thinking text in its estimate (tokens), until claude's own thinking estimates come (`call_thought`): then
    /// it is left out, as the estimates count the same thinking (129 of 1,011 recorded calls counted both).
    call_think_text: f64,
    call_thought: bool,
    /// The live text opened `<think>`: its words go to a thinking row until `</think>` (`think_tags`).
    tag_think: bool,
    /// A router chat answer's call while it streams beside the agent's (`Flight`).
    chat_call: Flight,
    /// How many pieces the call in flight has streamed (a speed needs a few, not one handed over at the end).
    call_deltas: u32,
    call_thinking: Vec<usize>,
    /// When the last call started (ms into the session) and the cache life claude wrote it with (5 minutes or 1 hour, from
    /// its usage): each call that reads the cache renews it, counted from the request's start (Anthropic's docs: a reply
    /// that streams for 4 minutes leaves a 5-minute cache 1 minute). None on the own loop's providers.
    pub last_call_ms: Option<f64>,
    last_step: Option<LastStep>,
    /// When the call in flight began, Unix ms (`wall_now`).
    call_wall: Option<f64>,
    pub cache_ttl_ms: Option<f64>,
    /// Since when (ms into the session) Claude's cache is known to be cold whatever its life said: an effort change, or a
    /// change of Claude model, starts a process that writes it again. Until the next call's end; a call in flight renews it.
    cold_since: Option<f64>,
    /// How often the cache was kept warm since the last call (live.rs `keep_warm`), and what that cost.
    warmed: (u32, f64),
    /// A router chat answer's stream is being read (`chat_stream`): its own process and cache, not the conversation's.
    in_chat: bool,
    /// When the next call's input was ready: the prompt sent or a tool's result in. Claude's "requesting" note comes when
    /// the answer is already streaming (15 ms before the first token after a 2 s pause, 2026-11-03), too late to time it.
    ready_at: Option<f64>,
    usage_at_result: Usage,
    /// The totals when the transcript was last cut (`truncate`): the next run's share counts from here, not from the last
    /// Done left, which would hand it the cut part's spend.
    cut_at: Option<(f64, Usage)>,
    /// An interrupt was requested; the next result ends a stopped run.
    stopping: bool,
    /// The open permission questions, oldest first, each as its tool and input: the screen marks the call the front one
    /// is about (with two calls in one message it marked the newest, and the question was about the first).
    pub asked: std::collections::VecDeque<(String, Value)>,
    /// Since when a permission question has been open (None: none is), and how long questions were open in the run so far:
    /// the wait is the user's, not the run's ("Done 21 s" for 2 s of work, design review 14).
    asking_since: Option<f64>,
    asked_ms: f64,
    /// Messages typed while a run goes on that wait their turn (live.rs `held`): drawn as queued under it, and a message
    /// of the transcript only once they are sent (`harness_held_start`). They were drawn as sent, amid the reply's retries
    /// (design review 14).
    pub queued: std::collections::VecDeque<String>,
    /// What a tazuna process that is gone left unsent in this conversation, in order: the messages behind its last reply,
    /// then the box's text (`harness_left`). Back in the box when the conversation is opened again (main.rs); a message sent
    /// since means the user has seen it.
    pub unsent: Vec<String>,
    /// The message a tazuna process that is gone was still waiting on, with nothing of an answer yet (`harness_left`, or a
    /// recording that just ends). In the terminal it is in the box again too: it stood there as stopped, and "go on" went to
    /// a model that never got it. The window has its Retry.
    pub unanswered: Option<String>,
    /// What the run failing now waits for, until its Done has it.
    need: Option<Need>,
    /// The finished runs it opened with (`-c`, /resume): what tazuna says as it ends counts from there (ui `recap`).
    pub sitting: usize,
    /// Its last run is another window's, at work there (`at_work_elsewhere`), until a message goes out from here.
    theirs: bool,
    /// The worktree claude keeps this session in (its refusal of a command or an edit outside it, EnterWorktree's result,
    /// or its `activeWorktreeSession` in ~/.claude.json, live.rs `claude_worktree`); None once it left (ExitWorktree, an
    /// init in another folder) or where nothing says so. The view's `worktree_isolated`.
    pub worktree: Option<String>,
    /// The other computer it runs on; None: this one.
    pub on: Option<On>,
    /// The folders added to the conversation (`/add-dir`, the desktop's Add folder…), as live.rs keeps them.
    pub add_dirs: Vec<String>,
    /// The wall clock (Unix ms) at the session's 0 ms, as of the last call's start or retry: the window's countdown to the
    /// next try, and the times of the call in flight (`live_view`).
    epoch_ms: f64,
    /// Esc during verification: the run ends when the tests return, as stopped (the status said a green "✓ done").
    pub verify_cancelled: bool,
    /// Bumped whenever a new block appears or a tool finishes (effects key off it).
    pub new_blocks: usize,
    pub finished_tools: usize,
    /// Completed runs (one per result event).
    pub results: usize,
    /// The profile the router chose (live mode).
    pub profile: String,
    /// Permission mode in tazuna's words: auto, full, ask, edits, review, plan.
    pub mode: String,
    /// The router's choice at the start (its `harness_route` event), for its line again after a model picked before the
    /// first message (and the welcome's facts, ui::start_facts).
    pub lane: Value,
    /// Slash commands claude offers in this session (built-ins, the repo's commands and skills), plus tazuna's own.
    pub commands: Vec<String>,
    /// Each finished turn's changed files, in order.
    pub changes: Vec<Change>,
    /// The notices of sends the app refused (`mark_rejected`), by block.
    rejected: Vec<usize>,
    /// Claude's to-do list (TodoWrite): (status, text).
    pub todos: Vec<(String, String)>,
    /// What the agent means to do, step by step (team.rs `Plan`): the pill over the box and the list. It stays until your
    /// next message once all of it is done.
    pub plan: Vec<Step>,
    /// A `/build` is under way and has no plan yet: it reads first (`planning`). `built`: this conversation has the plan's tool.
    builds: bool,
    built: bool,
    /// How many subagents there were before it: those of an earlier plan had other steps under the same numbers.
    plan_subs: usize,
    /// The last thing the user sent, to tell what a command result belongs to.
    pub last_prompt: String,
    /// The current model message arrived as content blocks (claude streams them; the own loop sends whole messages).
    streamed: bool,
    /// This call's text came as a stream (its message then adds no text block of its own).
    streamed_text: bool,
}

/// Another computer of the user's, whose conversation is shown (far/term.rs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct On {
    pub name: String,
    /// since when it can't be reached ("4m ago"); None: it can
    pub off: Option<String>,
    /// it lets this one read, not write
    pub reads: bool,
    /// it does not show its conversations here any more
    pub shut: bool,
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What the runs in `blocks` cost together (None: one of them nobody knows), and how near that is.
fn spent_in(blocks: &[Block]) -> (Option<f64>, Basis) {
    let runs = || blocks.iter().filter_map(|b| if let Block::Done(d) = b { Some(d) } else { None });
    (runs().map(|d| d.run_cost).sum(), Basis::of_sum(runs()))
}

/// A run's own share of the session's totals: `cost` and `usage` less those at the previous run's end. The totals only
/// grow (a new conversation is a new Session, a /clear's restarted count is folded in): where they went down, a turn's
/// share was the whole conversation's ("$0 … the same without the cache $4.14" after /clear, design review 12).
fn run_share(blocks: &[Block], cost: f64, usage: Usage, cut: Option<(f64, Usage)>) -> (f64, Usage) {
    let Some((pc, pu)) = cut.or_else(|| blocks.iter().rev().find_map(|b| if let Block::Done(d) = b { Some((d.cost, d.usage)) } else { None })) else { return (cost, usage) };
    ((cost - pc).max(0.0), Usage { input: usage.input.saturating_sub(pu.input), cache_write: usage.cache_write.saturating_sub(pu.cache_write),
        cache_read: usage.cache_read.saturating_sub(pu.cache_read), output: usage.output.saturating_sub(pu.output) })
}

/// The newest plan reading in the session recordings under `dir` (claude's rate_limit_event): (5-hour %, 7-day %, read
/// at, when the 5-hour window resets). A window whose reset time has passed since counts from 0.
pub fn last_limits(dir: &std::path::Path) -> Option<(f64, f64, u64, Option<u64>)> {
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    files.sort();
    let now = unix_now();
    // what the last look found, and when it was: only what was written to since is read. Without a Claude plan no recording
    // has a reading, and each start read through 200 of them for nothing (30 to 130 ms, 2026-12-28)
    let kept_at = dir.with_file_name("plan-reading.json");
    let kept: Value = std::fs::read(&kept_at).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    let written = |f: &std::path::Path| std::fs::metadata(f).and_then(|m| m.modified()).ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
    let new: Vec<_> = files.iter().rev().take(200).filter(|f| kept["looked"].as_u64().is_none_or(|l| written(f).is_none_or(|w| w + 2 >= l))).collect();
    // the newest files first; a file's name starts with the second it began, each line carries its offset in ms
    let found = new.iter().find_map(|f| {
        let began: u64 = f.file_name()?.to_str()?.split('-').next()?.parse().ok()?;
        let text = crate::rec::read(f).unwrap_or_default();
        let mut d: Value = text.lines().rev().filter(|l| l.contains("\"rate_limit_event\"")).find_map(|l| serde_json::from_str(l).ok())?;
        Some(json!({"at": began + d["t"].as_u64().unwrap_or(0) / 1000, "windows": d["e"]["rate_limit_info"]["unifiedWindows"].take()}))
    });
    let read = [found.unwrap_or_default(), kept["reading"].clone()].into_iter().max_by_key(|r| r["at"].as_u64())?;
    if !new.is_empty() {
        let _ = std::fs::write(&kept_at, json!({"looked": now, "reading": read}).to_string());
    }
    let w = &read["windows"];
    let pct = |k: &str| {
        let u = w[k]["utilization"].as_f64()? * 100.0;
        Some(if w[k]["resetsAt"].as_u64().is_some_and(|r| r < now) { 0.0 } else { u })
    };
    let reset = w["five_hour"]["resetsAt"].as_u64().filter(|r| *r >= now);
    Some((pct("five_hour")?, pct("seven_day")?, read["at"].as_u64()?, reset))
}

/// tazuna's own slash commands, beside claude's in a session's list. Most are the terminal's (panels, switches): the
/// window lists only the ones a sent message runs (main.rs, "complete").
/// Keeping a paused conversation's cache warm (`warm_due`): from how many tokens on, how often in one pause, up to what share
/// of either of the plan's limits, and how its line begins.
const WARM_FROM: u64 = 100_000;
const WARM_TIMES: u32 = 2;
const WARM_LIMIT: f64 = 90.0;
const WARM_SAID: &str = "Claude's cache kept warm while you were away";

pub const OWN_COMMANDS: [&str; 51] = ["add-dir", "agent", "automations", "good", "bad", "boss", "build", "changelog", "chat", "copy", "create", "data", "desktop", "diff", "effort", "exit", "explorer", "firecrawl", "hook", "id", "image", "jira", "keep-warm", "keys", "listen", "login", "loop", "mcp", "mode", "model", "music", "new", "pause-at-limit", "phone", "preset", "profile", "project", "recall", "resume", "review", "route", "verify", "rewind", "see", "speak", "subagents", "sync", "transcribe", "usage", "update", "vim"];

impl Session {
    pub fn new(prompt: &str, effort: &str) -> Self {
        Session {
            sitting: 0,
            theirs: false,
            // live sessions start empty; their messages arrive as `harness_user` events
            blocks: if prompt.trim().is_empty() { vec![] } else { vec![Block::Prompt(prompt.trim().to_string())] }.into(),
            seen: Default::default(),
            turn_usage: Vec::new(),
            price_m: None,
            provider: None,
            context: 0,
            // unknown (null in the view, no stand-in) until a result reports it
            context_window: None,
            context_window_full: None,
            think_from: (0, 0.0),
            now_ms: 0.0,
            heard_ms: 0.0,
            heard_wall: 0.0,
            model: String::new(),
            effort: effort.to_string(),
            cwd: String::new(),
            usage: Usage::default(),
            turns: 0,
            activity: if prompt.trim().is_empty() { Activity::Ready } else { Activity::Starting },
            exact_cost: None,
            told_cost: None,
            cost_base: 0.0,
            paid_base: 0.0,
            plan_base: 0.0,
            paid_now: 0.0,
            plan_now: 0.0,
            limits: None,
            limits_start: None,
            limits_at: None,
            limits_reset: None,
            balance: None,
            credits: Vec::new(),
            estimated: false,
            at_least: false,
            settling: vec![],
            floor: false,
            busy_ms: 0.0,
            run_since: None,
            claude_billed: false,
            served_by: None,
            plan_route: false,
            plans: vec![],
            billed: 0,
            subs_counted: 0,
            calls: vec![],
            call_blocks: vec![],
            call_bill: vec![],
            call_start: None,
            first_token: None,
            sub_events: Default::default(),
            subs: vec![],
            replaying: false,
            replay_base: None,
            waiting_note: None,
            check_at: None,
            compacting: None,
            paused: None,
            run_compacted: false,
            run_heard: Vec::new(),
            made: Vec::new(),
            run_helped: Vec::new(),
            retry: None,
            call_est: 0.0,
            call_in: None,
            call_row: 0,
            cuts: vec![],
            earlier_ms: 0.0,
            retry_from: None,
            call_think_text: 0.0,
            call_thought: false,
            tag_think: false,
            chat_call: Flight::default(),
            call_deltas: 0,
            call_thinking: vec![],
            last_call_ms: None,
            last_step: None,
            call_wall: None,
            cache_ttl_ms: None,
            cold_since: None,
            warmed: (0, 0.0),
            in_chat: false,
            ready_at: None,
            usage_at_result: Usage::default(),
            cut_at: None,
            stopping: false,
            asked: Default::default(),
            asking_since: None,
            asked_ms: 0.0,
            queued: Default::default(),
            unsent: vec![],
            unanswered: None,
            need: None,
            worktree: None, on: None,
            add_dirs: Vec::new(),
            epoch_ms: 0.0,
            verify_cancelled: false,
            new_blocks: 1,
            finished_tools: 0,
            results: 0,
            profile: String::new(),
            lane: Value::Null,
            mode: "auto".into(),
            commands: OWN_COMMANDS.map(String::from).to_vec(),
            todos: Vec::new(),
            plan: Vec::new(),
            builds: false,
            built: false,
            plan_subs: 0,
            changes: Vec::new(),
            rejected: Vec::new(),
            last_prompt: String::new(),
            streamed: false,
            streamed_text: false,
        }
    }

    /// The screen for a new conversation (`/new`, `/resume`): the old one's messages, tools, files, tokens and costs left
    /// behind; the session's settings and the machine's readings kept (model, folder, profile, mode, commands, plan
    /// windows, SubRouter balance).
    pub fn fresh(&self) -> Session {
        let mut s = Session::new("", &self.effort);
        (s.model, s.cwd, s.profile, s.mode, s.commands) = (self.model.clone(), self.cwd.clone(), self.profile.clone(), self.mode.clone(), self.commands.clone());
        (s.limits, s.limits_at, s.balance, s.context_window, s.context_window_full) = (self.limits, self.limits_at, self.balance, self.context_window, self.context_window_full);
        s.credits = self.credits.clone();
        s
    }

    /// The live thinking count to show at `now_ms`: from the total before the latest step up to `tokens` over the second
    /// after that step came, eased, so it reads as counting rather than jumping by 50-200.
    pub fn thinking_shown(&self, tokens: u64, now_ms: f64) -> u64 {
        let (from, at) = self.think_from;
        if from >= tokens {
            return tokens;
        }
        let p = ((now_ms - at) / 1000.0).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - p) * (1.0 - p);
        from + ((tokens - from) as f64 * eased) as u64
    }

    /// The conversation's own calls that said what they used, each with its row in `turn_usage`: not the one in flight or a
    /// stopped one (nothing counted), a subagent's, a chat answer's beside it, or a compaction's summary.
    fn own_rows(&self) -> impl DoubleEndedIterator<Item = (usize, &Usage)> {
        self.turn_usage.iter().enumerate().filter(|(i, u)| u.total_in() > 0 && self.call_bill.get(*i).is_none_or(|b| b.role.is_none() && !b.chat))
    }

    /// The latest finished call's share of its input read from the cache (Claude Code's cache meters show this one). It went
    /// away while the next call ran (review 40).
    pub fn last_call_hit(&self) -> Option<f64> {
        self.own_rows().next_back().map(|(_, u)| u.cache_hit())
    }

    /// The model calls the total paid for, Claude's subagents' among them (as far as their messages came).
    pub fn paid_calls(&self) -> u64 {
        self.turns + self.subs_counted as u64
    }

    /// What Claude re-reads without its cache after a model or effort switch, or once the cache has expired: the whole
    /// context, written again at the cache-write price (1.25x input for a 5-minute cache, 2x for an hour). None when
    /// it is too small to mention, or on the own loop. In the user's sessions (2026-11-10) the first call after
    /// `/effort` read 13k from the cache and wrote 24k again: only the fixed start of the prompt survived.
    pub fn rebuild(&self) -> Option<(u64, Option<f64>)> {
        if self.context < COLD_FROM || self.price_m.is_some() {
            return None;
        }
        // ponytail: list prices per M input (2026-11), a model not in the list gets the tokens without a price
        let m = self.model.as_str();
        let input = if m.contains("opus") { Some(4.0) } else if m.contains("sonnet") { Some(2.0) } else if m.contains("haiku") { Some(0.10) } else if m.contains("fable") { Some(8.0) } else { None };
        let write = if self.cache_ttl_ms.is_some_and(|t| t < 3_600_000.0) { 1.25 } else { 2.0 };
        Some((self.context, input.map(|p| self.context as f64 / 1e6 * p * write)))
    }

    /// Milliseconds the cache stays warm after `now_ms`, from the latest call's start (the one in flight renewed it), None
    /// when unknown.
    pub fn cache_left(&self, now_ms: f64) -> Option<f64> {
        Some((self.warm_until()? - now_ms).max(0.0))
    }

    /// When the cache goes cold (ms into the session): the latest call's start plus the life claude wrote it with, or since
    /// when it is cold already (`cold_since`) while no call is in flight.
    fn warm_until(&self) -> Option<f64> {
        let until = self.call_start.or(self.last_call_ms)? + self.cache_ttl_ms?;
        Some(match (self.cold_since, self.call_start) {
            (Some(c), None) => c.min(until),
            _ => until,
        })
    }

    /// The wall clock at the event being applied, Unix ms: now, or in a recording read back the base it says plus the event's
    /// time (None: it says none).
    fn wall_now(&self) -> Option<f64> {
        if self.replaying { self.replay_base.map(|b| b + self.now_ms) } else { Some(wall_ms()) }
    }

    /// The own loop's cache once it has probably expired: from when on (Unix ms, `OWN_CACHE_MS` after the last step), the
    /// tokens the next message then re-reads, and what they cost at the input price (None on a plan). None on Claude (its
    /// own is `warm_until`), with a small context, while a call runs, where cached input costs no less (free models, a server
    /// of your own), and after a change of model or provider, whose cache is another.
    pub fn own_cache(&self) -> Option<(f64, u64, Option<f64>)> {
        let l = self.last_step.as_ref()?;
        let here = !self.on_claude() && self.call_start.is_none() && self.compacting.is_none() && self.context >= COLD_FROM && sells_cache(self.price_m);
        let same = l.sent > 0 && l.model == self.model && l.provider == self.provider;
        let usd = self.price_m.filter(|_| !self.on_plan(false)).map(|p| self.context as f64 / 1e6 * p.0);
        (here && same).then_some((l.at? + OWN_CACHE_MS, self.context, usd))
    }

    /// What the next message re-reads because the cache is cold: Claude's by its life, the own loop's probably. None while it
    /// is warm or not known.
    pub fn cold_now(&self, now_ms: f64) -> Option<Cold> {
        if self.cache_left(now_ms) == Some(0.0) {
            return self.rebuild().map(|r| Cold { tokens: r.0, guess: false, usd: None });
        }
        self.own_cache().filter(|c| wall_ms() >= c.0).map(|c| Cold { tokens: c.1, guess: true, usd: c.2 })
    }

    /// Call `row` ended after sending and reading `t`: whether it lost the cache of the step before it, and it is the step
    /// before from here on.
    #[inline(never)]
    fn step_ended(&mut self, row: usize, t: &Usage) {
        let (own, at) = (!self.on_claude(), self.wall_now());
        let Some(b) = self.call_bill.get_mut(row) else { return };
        let before = self.last_step.take();
        let same = before.as_ref().is_some_and(|l| l.model == b.model && l.provider == b.provider);
        if let Some(l) = before.as_ref().filter(|_| own && sells_cache(b.price)) {
            let could = l.sent.min(t.total_in());
            let why = if l.model != b.model { Some(LostWhy::Model) }
                else if l.provider != b.provider { Some(LostWhy::Provider) }
                else if b.idle_ms.is_some_and(|i| i >= PAUSE_MS) { Some(LostWhy::Pause) }
                // (a provider that never gave any back has lost nothing)
                else { l.hit.then_some(LostWhy::Gone) };
            b.lost = why.filter(|_| could >= COLD_FROM && t.cache_read * 2 < could).map(|why| Lost { why, idle_ms: b.idle_ms, all: t.cache_read == 0 });
        }
        self.last_step = Some(LastStep { at, model: b.model.clone(), provider: b.provider.clone(), sent: t.total_in(), hit: t.cache_read > 0 || same && before.is_some_and(|l| l.hit) });
    }

    /// The context is a new one from the next call on (compacted, cleared): none of the old one comes back, by intent.
    fn context_cut(&mut self) {
        self.cuts.push(self.turn_usage.len());
        if let Some(l) = &mut self.last_step {
            l.sent = 0;
        }
    }

    /// Whether it is time to keep Claude's cache for another hour (live.rs `keep_warm`): nothing runs, it was written for an
    /// hour and that hour is nearly up, and it is large enough to matter. Coming back to a cold one stores all of it again at
    /// twice the input price; reading it costs a fortieth of that. Twice in a pause at most, so for about two and a half
    /// hours: on the user's 252 conversations of 40 days a third time and more saved next to nothing further, as most pauses
    /// that long are nights (2026-12-29). Not with the plan nearly used up. By the wall clock: a Mac that slept past the hour
    /// finds the cache gone, and is not to pay for it with nobody there.
    pub fn warm_due(&self) -> bool {
        self.warm_due_at(wall_ms())
    }

    fn warm_due_at(&self, now: f64) -> bool {
        let Some(until) = self.warm_until().filter(|_| self.call_start.is_none() && self.compacting.is_none()) else { return false };
        // (ten minutes for a computer that was busy or offline; under one, the answer may come too late)
        let in_time = (60_000.0..=600_000.0).contains(&(self.epoch_ms + until - now));
        let room = self.limits.is_none_or(|(h5, d7)| d7 < WARM_LIMIT && (h5 < WARM_LIMIT || self.limits_reset.is_some_and(|r| now / 1000.0 >= r as f64)));
        in_time && room && self.price_m.is_none() && self.cache_ttl_ms == Some(3_600_000.0) && self.context >= WARM_FROM && self.warmed.0 < WARM_TIMES
    }

    /// The cache was kept warm, or was not (`kept`): its life counts from here, what it cost joins the totals but no reply's
    /// receipt, and one line says so, the same one for a second time.
    #[inline(never)]
    fn kept_warm(&mut self, e: &Value, at_ms: f64) {
        let usd = e["usd"].as_f64().unwrap_or(0.0);
        let before = self.warmed;
        self.warmed = (before.0 + 1, before.1 + usd);
        if usd > 0.0 {
            self.exact_cost = Some(self.exact_cost.unwrap_or(self.cost_base) + usd);
            if self.on_plan(false) { self.plan_now += usd } else { self.paid_now += usd }
            // the next reply's share counts from the last one's total
            if let Some(k) = self.blocks.iter().rposition(|b| matches!(b, Block::Done(_))) && let Some(Block::Done(d)) = self.blocks.get_mut(k) {
                d.cost += usd;
            }
            if let Some(c) = &mut self.cut_at {
                c.0 += usd;
            }
        }
        if e["kept"] != true {
            // nothing spent: nothing to say (an older claude does not know the request)
            if usd > 0.0 {
                let text = format!("Claude's cache was gone before it could be kept warm: storing it again took ${usd:.2}, so it isn't tried again here");
                self.push_aside(Block::Notice { text, error: false, ended: false });
            }
            return;
        }
        // (a message sent meanwhile has a call of its own)
        if self.call_start.is_none() && self.run_since.is_none() {
            self.set_epoch(at_ms);
            self.last_call_ms = Some(at_ms);
        }
        let Some(store) = e["store_usd"].as_f64().filter(|_| usd > 0.0) else { return };
        // (as the window says a plan's share: lib/live.ts)
        let (about, of) = if self.on_plan(false) { ("≈ ", " of plan usage") } else { ("", "") };
        let text = format!("{WARM_SAID}: {about}${:.2}{of}, storing it again takes {about}${store:.2}", self.warmed.1);
        match self.blocks.last_mut() {
            Some(Block::Notice { text: t, .. }) if before.0 > 0 && t.starts_with(WARM_SAID) => *t = text,
            _ => self.push_aside(Block::Notice { text, error: false, ended: false }),
        }
    }

    /// The wall clock again at `at_ms` (a call's start, a retry). The session's clock stops while the Mac sleeps (Instant),
    /// so the times kept from before it (the last call's start, the cache gone cold) move by the difference: they stay where
    /// they were on the wall clock. A retry after an hour's sleep read the cache as warm for that hour more.
    fn set_epoch(&mut self, at_ms: f64) {
        let (was, now) = (self.epoch_ms, wall_ms() - at_ms);
        if was != 0.0 {
            (self.last_call_ms, self.cold_since) = (self.last_call_ms.map(|t| t + was - now), self.cold_since.map(|t| t + was - now));
        }
        self.epoch_ms = now;
    }

    /// The agent's call in flight ends without its message_delta (a stop, a process gone, its result first). It was sent, so
    /// it wrote the cache all the same, from its start (warm again after a change that made it cold); whether there was one.
    fn cut_call(&mut self) -> bool {
        let cut = self.call_start.take();
        if cut.is_some() {
            (self.last_call_ms, self.cold_since, self.warmed) = (cut, None, (0, 0.0));
            // (by when it was sent: of a reply cut off in an earlier process, that is hours before this is noticed)
            let sent = self.call_wall;
            if let Some(l) = &mut self.last_step {
                l.at = sent;
            }
        }
        cut.is_some()
    }

    /// The runs with a result on screen.
    pub fn runs_ended(&self) -> usize {
        self.blocks.iter().filter(|b| matches!(b, Block::Done(_))).count()
    }

    /// A conversation read back from its recordings (main.rs restart_session) at `now_ms`: their times are relative to
    /// the recorded process, so the cache counts from `last_wall` (Unix ms: when its
    /// last call began, main.rs last_call_wall; None: not known).
    pub fn replayed(&mut self, now_ms: f64, last_wall: Option<f64>) {
        self.cards_ended();
        self.epoch_ms = wall_ms() - now_ms;
        self.last_call_ms = self.last_call_ms.and(last_wall).map(|w| w - self.epoch_ms);
        // cold at the recordings' end (a switch with no call after it): cold now too
        self.cold_since = self.cold_since.map(|_| now_ms);
    }

    /// The call in flight: when it started, when its first token came, its output so far (estimated). None between calls.
    pub fn in_flight(&self) -> Option<(f64, Option<f64>, f64)> {
        self.call_start.map(|start| (start, self.first_token, self.call_est))
    }

    /// Time the agent has spent working by `now_ms` (into the session): finished runs plus the one in progress. Next to
    /// the session's elapsed time, which includes the user's own.
    pub fn busy(&self, now_ms: f64) -> f64 {
        self.busy_ms + self.working_for(now_ms)
    }

    /// How long the work in progress has been at it by `now_ms` (0 when nothing runs): since its message, the call that
    /// began it, or the tests; the waits for the user's answers left out (`clock_off`).
    pub fn working_for(&self, now_ms: f64) -> f64 {
        let since = |t: f64| (now_ms - t).max(0.0);
        let asked = self.asked_ms + self.asking_since.map_or(0.0, since) + self.paused.as_ref().map_or(0.0, |p| since(p.2));
        self.run_since.map_or(0.0, |r| (now_ms - r - asked).max(0.0))
    }

    /// The run in progress's output tokens so far: its finished calls' as reported, the one in flight's as estimated (the
    /// working row's "↓ 1.2k tokens", design review 13).
    pub fn run_output(&self) -> u64 {
        self.usage.output.saturating_sub(self.usage_at_result.output) + self.call_start.map_or(0, |_| self.call_est as u64)
    }

    /// Work begins at `at_ms` (a message, a call, the tests, a fix round) unless some already runs.
    #[inline(never)]
    fn clock_on(&mut self, at_ms: f64) {
        if self.run_since.is_none() {
            // a run's own questions only: one asked between runs (a background agent's) is not this run's wait
            (self.asked_ms, self.asking_since) = (0.0, (!self.asked.is_empty()).then_some(at_ms));
        }
        self.run_since.get_or_insert(at_ms);
    }

    /// It stopped at `at_ms` (a result, the tests' end, a hard stop or the process gone): its time joins the work done
    /// (`secs`: the process's own count of it, where it gave one), less the time its permission questions waited for the
    /// user ("Done 21 s" for 2 s of work, design review 14): the seconds it worked.
    #[inline(never)]
    fn clock_off(&mut self, at_ms: f64, secs: f64) -> f64 {
        self.answered(at_ms);
        self.go_on(at_ms);
        let ran = if secs > 0.0 { secs * 1000.0 } else { self.run_since.map_or(0.0, |r| (at_ms - r).max(0.0)) };
        let ran = (ran - std::mem::take(&mut self.asked_ms)).max(0.0);
        self.busy_ms += ran;
        self.run_since = None;
        ran / 1000.0
    }

    /// A page's question (browse.rs) comes in the middle of its step, which has done something before it: the wait for the
    /// user is taken out of the step's time, not all that went before. Whether `tool` is that one.
    fn page_waited(&mut self, tool: &str, at_ms: f64) -> bool {
        let web = tool == crate::firecrawl::TOOL;
        if tool != crate::browse::TOOL && tool != crate::make::TOOL && !web {
            return false;
        }
        if let (Some(since), Some(Block::Tool(t))) = (self.asking_since, self.blocks.newest_mut(|b| matches!(b, Block::Tool(x) if x.open() && (own_name(&x.name) == own_name(tool) || web && matches!(x.name.as_str(), "fetch" | "search"))))) {
            t.started_ms += (at_ms - since.max(t.started_ms)).max(0.0);
        }
        true
    }

    /// A card of made pictures, new or changed. A new one belongs to the call that asked for it: the one at work with its
    /// words, else the oldest without a card; a subagent's to the call it runs in, the only one on this screen.
    fn card(&mut self, m: &Value) {
        let known = self.made.iter().position(|(_, x)| x["id"] == m["id"]);
        let first = m["own"] != true && !m["takes"].as_array().into_iter().flatten().any(|t| t["files"].as_array().is_some_and(|f| !f.is_empty()));
        let call = match known {
            Some(i) => { self.made[i].1 = m.clone(); self.made[i].0.clone() }
            None if first => {
                let open: Vec<&Tool> = self.blocks.iter().filter_map(|b| if let Block::Tool(t) = b { Some(t) } else { None }).filter(|t| t.open() && !self.made.iter().any(|x| x.0 == t.id)).collect();
                let mine = || open.iter().filter(|t| own_name(&t.name) == "make");
                // (a recording is named as the call wrote its path, on the card it is whole)
                let named = |t: &Tool| m["kind"] == "written" && m["call"].as_str().is_some_and(|p| [&t.input["from"], &t.input["from"][0]].iter().filter_map(|f| f.as_str()).any(|f| p.ends_with(f.trim_start_matches("./"))));
                let Some(id) = mine().find(|t| t.input["prompt"] == m["call"] || named(t)).or_else(|| mine().next()).or(open.last()).map(|t| t.id.clone()) else { return };
                self.made.push((id.clone(), m.clone()));
                id
            }
            None => return,
        };
        if let Some(Block::Tool(t)) = self.blocks.newest_mut(|b| matches!(b, Block::Tool(t) if t.id == call)) && m["own"] == true {
            t.result = Some(crate::make::words(m));
        }
    }

    /// The message on screen as `said` went out with tazuna's note before it.
    pub fn sent_as(&mut self, said: &str, sent: &str) {
        if let Some(Block::Prompt(p)) = self.blocks.newest_mut(|b| matches!(b, Block::Prompt(_))) && p == said {
            *p = sent.into();
        }
    }

    /// Cards whose pictures were still on their way when the process that made them went.
    fn cards_ended(&mut self) {
        for i in 0..self.made.len() {
            if matches!(self.made[i].1["state"].as_str(), Some("making" | "asks")) && !crate::make::under_way(self.made[i].1["id"].as_str().unwrap_or_default()) {
                let mut m = self.made[i].1.clone();
                (m["state"], m["why"]) = (json!("failed"), json!("tazuna was closed before it came."));
                self.card(&m);
            }
        }
    }

    /// The pause as a window and a phone get it.
    pub fn paused_now(&self) -> Option<Value> {
        self.paused.as_ref().map(|(window, until, _)| json!({"window": window, "until": until, "at": crate::pause::moment(*until)}))
    }

    /// A pause for the plan ends at `at_ms`: it was no work, neither the run's nor the steps' it held.
    fn go_on(&mut self, at_ms: f64) {
        let Some((.., since)) = self.paused.take() else { return };
        if self.run_since.is_none() {
            return;
        }
        self.asked_ms += (at_ms - since).max(0.0);
        self.blocks.end_tools(Tool::open, |t| t.started_ms += (at_ms - since.max(t.started_ms)).max(0.0));
    }

    /// The open questions are answered (or gone) at `at_ms`: their wait joins the run's time spent asking.
    fn answered(&mut self, at_ms: f64) {
        if let Some(t) = self.asking_since.take() {
            self.asked_ms += (at_ms - t).max(0.0);
        }
    }

    /// Real money (own-loop providers) and plan use at API prices (claude), both exact as reported.
    pub fn split_cost(&self) -> (f64, f64) {
        (self.paid_base + self.paid_now, self.plan_base + self.plan_now)
    }

    /// A process ended (restart, escalation, model switch): its reported costs are final, the next one starts from $0.
    fn close_process(&mut self) {
        self.cost_base = self.exact_cost.unwrap_or(self.cost_base);
        (self.paid_base, self.plan_base) = (self.paid_base + self.paid_now, self.plan_base + self.plan_now);
        (self.paid_now, self.plan_now) = (0.0, 0.0);
    }

    /// The session as the desktop app draws it (`tazuna app-server`, 2026-11-15): blocks and the numbers around them,
    /// from the same state the terminal UI renders. An explicit shape rather than serde on the internals, so the app's
    /// protocol stays stable when this struct changes. ponytail: a full snapshot each time; diffs when long threads lag.
    pub fn view(&self) -> Value {
        self.view_from(0, 0)
    }

    /// A stop was asked for, and the run has not ended.
    pub fn is_stopping(&self) -> bool {
        self.stopping && !matches!(self.activity, Activity::Ready | Activity::Done)
    }

    /// The view, its blocks only from the first on that may have changed since the last one asked for here, and which that
    /// is. What a block shows is its own, but for a few things beside it (`seen`) and a hand-off marker, which later
    /// blocks of its turn hide or show again (`hidden`). Its model calls likewise (`calls_from`; `calls` is kept for the next).
    pub fn view_since(&self, calls: &mut Vec<u64>) -> (usize, Value) {
        let mut from = self.blocks.take_changed();
        let now = (self.profile.clone(), self.check_at, self.rejected.clone(), self.epoch_ms.to_bits());
        if self.seen.replace(now.clone()) != now {
            from = 0;
        }
        let turn = self.blocks[..from].iter().rposition(|b| matches!(b, Block::Prompt(_))).unwrap_or(0);
        if let Some(i) = (turn..from).find(|&i| matches!(&self.blocks[i], Block::Text { text, live } if may_hand_off(text, *live))) {
            from = i;
        }
        let calls_from = self.calls_changed(calls);
        let mut v = self.view_from(from, calls_from);
        v["calls_from"] = json!(calls_from);
        (from, v)
    }

    fn view_from(&self, from: usize, calls_from: usize) -> Value {
        fn usage(u: &Usage) -> Value {
            json!({"input": u.input, "cache_write": u.cache_write, "cache_read": u.cache_read, "output": u.output})
        }
        fn cut(t: &str, n: usize) -> String {
            if t.chars().count() > n { format!("{}…", t.chars().take(n).collect::<String>()) } else { t.to_string() }
        }
        let blocks: Vec<Value> = self.blocks.iter().enumerate().skip(from).map(|(i, b)| match b {
            Block::Prompt(text) => json!({"kind": "prompt", "text": text}),
            // the answer to the pass note apart (`check`), for the steps' fold
            Block::Text { text, live } => match self.check_split(i).filter(|_| !self.hidden(i)) {
                Some((check, rest)) => json!({"kind": "text", "text": rest, "check": check, "live": live}),
                None => json!({"kind": "text", "text": if self.hidden(i) { "" } else { text }, "live": live}),
            },
            Block::Thinking { tokens, live, exact, text } => json!({"kind": "thinking", "tokens": tokens, "live": live, "exact": exact, "text": text.chars().take(20_000).collect::<String>()}),
            Block::Tool(t) => { let mut v = json!({"kind": "tool", "id": t.id, "name": t.name, "input": t.input, "result": t.result.as_deref().filter(|_| !t.unsaid()).map(|r| cut(r, 4000)), "tests": t.tests,
                "error": t.error || t.failed(), "declined": t.declined(), "refused": t.no() == Some("refused"), "unclear": t.unclear(), "secs": t.secs(), "running": t.done_ms.is_none(), "stopped": t.stopped(), "sub": t.sub.as_ref().map(|(n, last)| json!({"calls": n, "last": last}))});
                // (what the cut left out of it, for a row that counts its lines and says how it ended: back.rs)
                if let Some(r) = t.result.as_deref().filter(|r| !t.unsaid() && r.chars().nth(4000).is_some()) {
                    (v["lines"], v["tail"]) = (json!(t.lines.unwrap_or_else(|| r.lines().count())), json!(cut(r.trim_end().lines().last().unwrap_or_default(), 300)));
                }
                if let Some(at) = &t.at {
                    v["at"] = json!(at);
                }
                // (Unix ms: its time goes on from there wherever it is looked at, and however late; not known before a call)
                if t.done_ms.is_none() && self.epoch_ms > 0.0 {
                    v["since"] = json!((self.epoch_ms + t.started_ms).round() as u64);
                }
                if let Some((_, m)) = self.made.iter().find(|m| m.0 == t.id) {
                    v["made"] = m.clone();
                }
                v
            }
            Block::Done(d) => {
                let mut v = json!({"kind": "done", "ok": d.ok, "secs": d.secs, "turns": d.turns, "cost": d.cost, "usage": usage(&d.usage), "stopped": d.stopped,
                    "run_cost": d.run_cost, "run_usage": usage(&d.run_usage)});
                if let Some(t) = d.ended_at {
                    v["ended_at"] = json!(t.round() as u64);
                }
                if d.routed_chat {
                    v["routed_chat"] = json!(true);
                }
                if d.made {
                    v["made"] = json!(true);
                }
                // how the run was paid, where it is known: absent otherwise, and the window then says only its total
                if let Some(b) = &d.bill {
                    (v["model"], v["plan"], v["provider"], v["price_m"]) = (json!(b.model), json!(b.plan), json!(b.provider), json!(b.price_m.map(|(i, c, o)| [i, c, o])));
                    if !b.providers.is_empty() {
                        v["providers"] = json!(b.providers);
                    }
                }
                // its subagents' model calls are in its cost and not among `calls`: how many, so the window can say why
                // the rows do not add up to the total; an estimate says so, and tries not in the total are counted
                if d.sub_calls > 0 {
                    v["sub_calls"] = json!(d.sub_calls);
                }
                if d.estimate {
                    v["estimate"] = json!(true);
                }
                if d.basis != Basis::Told {
                    v["basis"] = json!(d.basis.name());
                }
                if d.uncounted > 0 {
                    v["uncounted"] = json!(d.uncounted);
                }
                if !d.heard.is_empty() {
                    // (what it was paid for, where that was no listening)
                    v["heard"] = d.heard.iter().map(|(via, c, what)| if what == "hear" { json!([via, c]) } else { json!([via, c, what]) }).collect();
                }
                if !d.helped.is_empty() {
                    v["helped"] = json!(d.helped);
                }
                if let Some(f) = files_view(&d.changes) {
                    v["changed"] = f;
                }
                if d.compaction {
                    v["compaction"] = json!(true);
                }
                if let Some(n) = d.need {
                    v["need"] = json!(n.name());
                }
                v
            }
            // a switch that carries the conversation to another model (live.rs switch): a line where it continues
            Block::Notice { text, error, ended } => {
                let mut v = match text.split_once(": the conversation continues on ").filter(|_| text.starts_with("model: ")) {
                    Some((_, model)) => json!({"kind": "notice", "text": format!("── continued on {model} ──"), "error": error}),
                    None if *ended => json!({"kind": "notice", "text": text, "error": error, "ended": true}),
                    None => json!({"kind": "notice", "text": text, "error": error}),
                };
                if self.rejected.contains(&i) {
                    v["rejected"] = json!(true);
                }
                v
            }
            // the app has no block of its own for it: a notice, an error once the run ended on it
            Block::News(n) => json!({"kind": "notice", "error": false, "text": crate::versions::news_text(&n.from, &n.to, &n.items)}),
            // its size as tokens at about 4 characters each, as the window says it ("about 2.1k tokens")
            Block::Earlier(r) => json!({"kind": "earlier", "id": r.id, "title": r.title, "text": r.text, "tokens": r.text.chars().count().div_ceil(4), "chats": r.chats.iter().map(crate::chats::Chat::json).collect::<Vec<_>>()}),
            // `retry_at` (Unix ms) while the next try is coming, for the window's countdown (design review 14)
            Block::Retry(r) => {
                let mut v = json!({"kind": "notice", "error": r.gave_up, "text": format!("{}: {} {} failed{} ({})", r.why, r.tries,
                    if r.tries == 1 { "try" } else { "tries" }, if r.next_ms.is_some() { ", trying again" } else { "" }, r.raw), "tries": r.tries});
                if let Some(t) = r.next_ms {
                    v["retry_at"] = json!((self.epoch_ms + t).round() as u64);
                }
                if let Some(of) = r.of {
                    v["of"] = json!(of);
                }
                v
            }
            Block::Verify(v) => {
                let mut e = json!({"kind": "verify", "cmd": v.cmd, "ok": v.ok, "secs": v.secs, "round": v.round, "no_tests": v.no_tests,
                    "timed_out": v.timed_out, "cannot_run": v.cannot_run, "stopped": v.stopped, "output": cut(&v.output, 4000)});
                if let Some(w) = &v.whole {
                    e["whole"] = json!({"fixes": w.fixes, "cost": w.cost, "plan": w.plan, "secs": w.secs, "estimate": w.estimate, "basis": w.basis.name()});
                    if let Some(f) = files_view(&w.files) {
                        e["whole"]["changed"] = f;
                    }
                }
                e
            }
        }).collect();
        // the messages waiting their turn, after what runs now
        let blocks: Vec<Value> = blocks.into_iter().chain(self.queued.iter().map(|t| json!({"kind": "prompt", "text": t, "queued": true}))).collect();
        // Claude's cache (null on the own loop and before claude's first call): its life, until when it stays warm (Unix
        // ms), what the next message re-reads once it is cold (`rebuild`; null where that gives none), and whether the plan
        // pays (not an API key, Bedrock or a gateway)
        let rebuild = self.rebuild();
        let live = self.live_view();
        // claude says a call only once its answer begins, so until then `live` is null: since when nothing came (Unix ms), or
        // the window said nothing of a call Claude held for four minutes (2026-12-24)
        let quiet = self.quiet_since().filter(|_| live.is_null()).map(|at| (self.heard_wall + at - self.heard_ms).round() as u64);
        let cache = self.warm_until().map(|until| json!({"ttl_ms": self.cache_ttl_ms, "warm_until": (self.epoch_ms + until).round() as u64,
            "rebuild": rebuild.map(|r| r.0), "rebuild_usd": rebuild.and_then(|r| r.1), "plan": !self.claude_billed}));
        json!({"type": "view", "blocks": blocks, "model": self.model, "effort": self.effort, "cwd": self.cwd, "profile": self.profile,
            "mode": self.mode, "activity": format!("{:?}", self.activity), "cost": self.cost(), "usage": usage(&self.usage), "turns": self.turns,
            "context": self.context, "context_window": self.context_window, "context_window_full": self.context_window_full, "limits": self.limits, "limits_at": self.limits_at, "limits_reset": self.limits_reset, "balance": self.balance,
            "calls": self.calls_view(calls_from), "live": live, "quiet_since": quiet, "cache": cache,
            // the own loop's, which no provider gives a life: from when on it has probably expired (Unix ms), and what the next
            // message re-reads then
            "own_cache": self.own_cache().map(|(from, tokens, usd)| json!({"cold_from": from.round() as u64, "tokens": tokens, "usd": usd})),
            // (since when it works, the waits for the user's answers moved out of it: a terminal that shows it from another
            // computer counts on from there, back.rs)
            "works_since": self.run_since.map(|t| (self.epoch_ms + t + self.asked_ms).round() as u64),
            // the provider holds the call open with no output yet (the core's keep-alive note): the window says so rather
            // than "thinking" (review 16: two minutes of "thinking" on a call that never started)
            "waiting": self.waiting_note,
            // held until the plan has room again: which window is full, and when it starts anew (Unix seconds)
            "paused": self.paused_now(),
            // the user's stop went and the run has not ended yet: the window says "Stopping…" (a stop of 8.7 s looked like
            // clicks that did nothing, 2026-12-12)
            "stopping": self.is_stopping(),
            // /compact taken here: the own loop's always (its init lists it), claude's where its init lists it (none under
            // --disable-slash-commands: plain chats, the Lean profile); `compacting` while one runs, since when (Unix ms)
            "compact": self.commands.iter().any(|c| c == "compact"), "compacting": self.compacting.is_some(),
            "compacting_since": self.compacting.map(|t| (self.epoch_ms + t).round() as u64),
            "subagents": self.subs.iter().map(crate::subagents::Sub::view).collect::<Vec<_>>(),
            "plan": self.plan_view(), "planning": self.planning(),
            "worktree_isolated": self.worktree.as_ref().map(|p| json!({"path": p})), "add_dirs": self.add_dirs})
    }

    /// The call in flight, for the window's live numbers (desktop/DESIGN.md, Motion): the agent's, else a router chat
    /// answer's; none while it waits to be tried again. When it began (or its answering try went out) and when its first
    /// token came (Unix ms); its output so far as estimated while it streams (`call_est`: text, reasoning and tool input at
    /// ~4 characters a token, Claude's thinking by its own estimates) and the pieces streamed (`deltas`, for the speed's
    /// rule in `stream`); its input (Claude's message_start says it; for the own loop, the context the last call left plus
    /// that call's output, cached at that call's share); the input's cost and the output's price per million at the call's
    /// prices (null where `calls_view` would give it no `model`: a rough figure the window hides), so the window prices
    /// the output it counts; and its row in `calls`. Null between calls; the exact numbers come with its end, in `calls`.
    #[inline(never)]
    fn live_view(&self) -> Value {
        let c = &self.chat_call;
        let (start, first, est, deltas, input, row, retry_from) = match (self.call_start, c.start) {
            (Some(s), _) => (s, self.first_token, self.call_est, self.call_deltas, self.call_in, self.call_row, self.retry_from),
            (None, Some(s)) => (s, c.first, c.est, c.deltas, c.input, c.row, c.retry_from),
            (None, None) => return Value::Null,
        };
        if self.retry.is_some() {
            return Value::Null;
        }
        let input = input.unwrap_or_else(|| {
            let prev = self.turn_usage[..row.min(self.turn_usage.len())].iter().rev().find(|u| u.total_in() > 0);
            let all = self.context + prev.map_or(0, |u| u.output);
            let cached = (all as f64 * prev.map_or(0.0, Usage::cache_hit)) as u64;
            Usage { input: all - cached, cache_read: cached, ..Usage::default() }
        });
        let b = self.call_bill.get(row);
        let price = b.map_or(self.price_m, |b| b.price);
        // Usage::estimate's output rate where the call has no prices of its own (Claude's)
        let priced_in = b.filter(|b| !b.model.is_empty() && (price.is_some() || claude_list(&b.model).is_some())).map(|_| (priced(&input, price), price.map_or(20.0, |p| p.2)));
        let at = |ms: f64| (self.epoch_ms + ms).round() as u64;
        json!({"started": at(retry_from.map_or(start, |r| r.max(start))), "first": first.map(at), "out": est as u64, "deltas": deltas, "in": input.total_in(),
            "cached": input.cache_read, "in_cost": priced_in.map(|p| p.0), "out_m": priced_in.map(|p| p.1), "row": row})
    }

    /// Each model call for the desktop's per-turn view: where it began (a block index), its tokens (new input: sent
    /// uncached or written into the cache), its timing as /calls shows it (None: in flight, or not measured) and its
    /// cost at the prices in force when it began (the session's prices of now until 0.1.192: after `/model` from a cheap
    /// model to Opus every earlier call read at Opus's rates). `model` goes with a cost the core can stand for: the own
    /// loop's prices, or Claude's where the list has the model; without it the cost is a rough figure the window hides.
    /// The calls here are the conversation's own: a subagent's run under its tool call, so `role` is null.
    /// `cost` is what the own loop charged for the call (its provider's own figure where it sends one, a cache write at
    /// its surcharge): a run's calls add up to its `run_cost`; null where the provider reported no usage (not known). On
    /// claude, and in older recordings, it is an estimate at list prices and the call says so (`estimate`): claude's exact
    /// total comes with the result alone. `provider`: who that call was paid to (the own loop can change route inside a
    /// run).
    fn calls_view(&self, from: usize) -> Vec<Value> {
        self.turn_usage.iter().zip(&self.call_blocks).enumerate().skip(from).map(|(i, (u, &block))| {
            let c = self.call_time(i);
            let b = self.call_bill.get(i);
            let price = b.map_or(self.price_m, |b| b.price);
            let (charged, unreported) = (b.and_then(|b| b.cost), b.is_some_and(|b| b.unreported));
            let cost = (!unreported).then(|| charged.unwrap_or_else(|| priced(u, price)));
            let mut v = json!({"block": block, "fresh": u.input + u.cache_write, "cached": u.cache_read, "out": u.output, "cost": cost,
                "first_ms": c.and_then(|c| c.ttft_ms), "tps": c.filter(|c| c.gen_ms > 0.0).map(|c| c.out as f64 / c.gen_ms * 1000.0),
                "total_ms": c.map(|c| c.total_ms)});
            // the own loop's call in flight has its charge still to come, not a list price ("about" came and went with
            // each call)
            let flying = self.call_start.is_some() && i == self.call_row || self.chat_call.start.is_some() && i == self.chat_call.row;
            if charged.is_none() && !unreported && !(flying && price.is_some()) {
                v["estimate"] = json!(true);
            }
            if let Some(b) = b.filter(|b| !b.model.is_empty() && (price.is_some() || claude_list(&b.model).is_some())) {
                (v["model"], v["role"], v["provider"]) = (json!(b.model), Value::Null, json!(b.provider));
            }
            if let Some(r) = b.and_then(|b| b.role) {
                v["role"] = json!(r);
            }
            // on a plan (at API prices, not billed): a reply still running says so as a finished one does
            if b.is_some_and(|b| b.plan) {
                v["plan"] = json!(true);
            }
            if let Some(l) = b.and_then(|b| b.lost) {
                v["lost"] = json!({"why": l.why.key(), "idle_ms": l.idle_ms.map(f64::round)});
            }
            v
        }).collect()
    }

    /// The first of `calls_view`'s rows that is not as it was when this was asked last, by the figures it is made of (`old`:
    /// their hashes, kept for the next time). A long session has thousands of rows, and only the one in flight changes.
    #[inline(never)]
    fn calls_changed(&self, old: &mut Vec<u64>) -> usize {
        use std::hash::Hasher;
        let n = self.turn_usage.len().min(self.call_blocks.len());
        let mut first = n.min(old.len());
        old.resize(n, 0);
        for (i, was) in old.iter_mut().enumerate() {
            let mut h = std::hash::DefaultHasher::new();
            self.hash_call(i, &mut h);
            let now = h.finish();
            if *was != now {
                (*was, first) = (now, first.min(i));
            }
        }
        first
    }

    /// The figures of the call in row `i`.
    fn hash_call(&self, i: usize, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        let (u, c, b) = (&self.turn_usage[i], self.call_time(i), self.call_bill.get(i));
        let bits = |x: Option<f64>| x.map(f64::to_bits);
        let price = |p: Option<(f64, f64, f64)>| p.map(|p| [p.0.to_bits(), p.1.to_bits(), p.2.to_bits()]);
        let flying = self.call_start.is_some() && i == self.call_row || self.chat_call.start.is_some() && i == self.chat_call.row;
        (self.call_blocks[i], u.input, u.cache_write, u.cache_read, u.output, flying).hash(h);
        c.map(|c| (bits(c.ttft_ms), c.gen_ms.to_bits(), c.out, c.total_ms.to_bits())).hash(h);
        b.map(|b| (&b.model, &b.provider, b.role, price(b.price), bits(b.cost), b.unreported, b.plan, b.lost.map(|l| (l.why.key(), bits(l.idle_ms), l.all)))).hash(h);
        if b.is_none() {
            price(self.price_m).hash(h);
        }
    }

    /// The figures of all calls as one number: what an opened "Done" shows of them is as it was while this is.
    pub fn calls_sum(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        (&self.model, self.turns).hash(&mut h);
        (0..self.turn_usage.len().min(self.call_blocks.len())).for_each(|i| self.hash_call(i, &mut h));
        h.finish()
    }

    /// Model calls belonging to the turn ending at `done_block` (after the previous `Block::Done`), for CLI Zen's
    /// expandable per-call receipt table (review 25, S1).
    pub fn turn_calls(&self, done_block: usize) -> Vec<TurnCall> {
        let from = self.blocks[..done_block].iter().rposition(|b| matches!(b, Block::Done(_))).map_or(0, |k| k + 1);
        self.turn_usage.iter().zip(&self.call_blocks).enumerate().filter(|&(_, (_, &block))| block >= from && block <= done_block).map(|(i, (u, _))| {
            let c = self.call_time(i);
            let b = self.call_bill.get(i);
            let price = b.map_or(self.price_m, |b| b.price);
            let (charged, unreported) = (b.and_then(|b| b.cost), b.is_some_and(|b| b.unreported));
            let cost = (!unreported).then(|| charged.unwrap_or_else(|| priced(u, price)));
            TurnCall {
                model: b.map(|b| b.model.clone()).filter(|m| !m.is_empty()).unwrap_or_else(|| self.model.clone()),
                role: b.and_then(|b| b.role).unwrap_or(""),
                total_in: u.total_in(),
                cached: u.cache_read,
                out: u.output,
                ttft_ms: c.and_then(|c| c.ttft_ms),
                tps: c.filter(|c| c.gen_ms > 0.0).map(|c| c.out as f64 / c.gen_ms * 1000.0),
                cost,
                lost: b.and_then(|b| b.lost),
            }
        }).collect()
    }

    /// The call state and `f` trade places (`Flight`).
    #[inline(never)]
    fn swap_flight(&mut self, f: &mut Flight) {
        std::mem::swap(&mut self.call_start, &mut f.start);
        std::mem::swap(&mut self.first_token, &mut f.first);
        std::mem::swap(&mut self.call_est, &mut f.est);
        std::mem::swap(&mut self.call_deltas, &mut f.deltas);
        std::mem::swap(&mut self.call_thinking, &mut f.thinking);
        std::mem::swap(&mut self.call_in, &mut f.input);
        std::mem::swap(&mut self.call_row, &mut f.row);
        std::mem::swap(&mut self.retry_from, &mut f.retry_from);
        std::mem::swap(&mut self.call_think_text, &mut f.think_text);
        std::mem::swap(&mut self.call_thought, &mut f.thought);
        std::mem::swap(&mut self.ready_at, &mut f.ready);
    }

    /// A router chat answer's stream (main.rs chat_turn): its blocks and its call's numbers as any call's, its call state
    /// apart from the agent's (a chat's start reset the agent's live count, its result ended the agent's call).
    #[inline(never)]
    fn chat_stream(&mut self, ev: &Value) {
        let mut f = std::mem::take(&mut self.chat_call);
        self.swap_flight(&mut f);
        self.in_chat = true;
        self.stream(ev);
        self.in_chat = false;
        self.swap_flight(&mut f);
        self.chat_call = f;
    }

    /// A call starts: its input where its message_start says it, and the wall clock now for its live times.
    #[inline(never)]
    fn call_began(&mut self, ev: &Value) {
        let u = &ev["message"]["usage"];
        let n = |k: &str| u[k].as_u64().unwrap_or(0);
        self.call_in = u["input_tokens"].is_u64().then(|| Usage { input: n("input_tokens"), cache_write: n("cache_creation_input_tokens"), cache_read: n("cache_read_input_tokens"), output: 0 });
        self.set_epoch(self.now_ms);
        (self.retry_from, self.call_think_text, self.call_thought, self.tag_think) = (None, 0.0, false, false);
    }

    pub fn call_time(&self, row: usize) -> Option<&CallTime> {
        self.calls.get(self.call_bill.get(row)?.timing?)
    }

    /// The model calls a subagent made under tool call `id`: its assistant messages, one per message id.
    #[inline(never)]
    fn sub_calls(&self, id: &str) -> usize {
        let mut ids: Vec<&str> = self.sub_events.get(id).into_iter().flatten().filter(|(_, e)| e["type"] == "assistant")
            .map(|(_, e)| e["message"]["id"].as_str().unwrap_or_default()).collect();
        ids.dedup();
        ids.len()
    }

    /// Exact cost so far plus an estimate for tokens used since the last reported result.
    pub fn cost(&self) -> f64 {
        if let Some(c) = self.told_cost {
            return c;
        }
        let (u, b) = (&self.usage, &self.usage_at_result);
        let since = Usage {
            input: u.input - b.input,
            cache_write: u.cache_write - b.cache_write,
            cache_read: u.cache_read - b.cache_read,
            output: u.output - b.output,
        };
        self.exact_cost.unwrap_or(0.0) + self.estimate(&since)
    }

    /// Usage at this session's model's prices when the own loop reported them (per million: uncached input, cached
    /// input, output), else at Claude's list prices. A live own-loop turn was priced like Claude: ~$3 shown while a
    /// Luna turn ran, $0.007 when it ended (2026-11-06).
    /// Claude's by its model: until 2026-12-29 every one ran at Opus's rates, $0.64 shown while a Haiku turn ran, $0.02 when
    /// it ended.
    pub fn estimate(&self, u: &Usage) -> f64 {
        let Some((i, c, o)) = crate::subagents::list(&self.model, self.context).filter(|_| self.price_m.is_none()) else { return priced(u, self.price_m) };
        // (a write costs 1.25x the input for five minutes and 2x for an hour; 1.5x fits recordings that don't say)
        let write = self.cache_ttl_ms.map_or(1.5, |t| if t < 3_600_000.0 { 1.25 } else { 2.0 });
        (u.input as f64 * i + u.cache_write as f64 * i * write + u.cache_read as f64 * c + u.output as f64 * o) / 1e6
    }

    /// The run in progress is the own loop's: its results say so (`marked`), its init brought prices (a chat answer on its
    /// route has no init of its own and read "not billed" under a `claude-…` id through SubRouter, design review 12), or, in
    /// older recordings, its model is not claude's.
    #[inline(never)]
    fn own_loop(&self, marked: bool) -> bool {
        marked || self.price_m.is_some() || !self.model.is_empty() && !self.model.starts_with("claude-")
    }

    /// The conversation runs on claude, not on tazuna's own loop.
    pub fn on_claude(&self) -> bool {
        !self.own_loop(false)
    }

    /// The plan route in use, when it has no reference price: its provider, for the header before its first result.
    pub fn unpriced_plan_now(&self) -> Option<&str> {
        self.provider.as_deref().filter(|_| self.plan_route && self.price_m.is_none_or(|p| p == (0.0, 0.0, 0.0)))
    }

    /// Whether the run in progress is on a plan: the own loop on a plan's key (Mistral Vibe), or claude on its login with
    /// nothing that bills it elsewhere (models::claude_payer). The receipt and the header's split ask this alone; the run
    /// log asks claude_payer and models::on_plan too (live.rs).
    #[inline(never)]
    fn on_plan(&self, marked: bool) -> bool {
        self.plan_route || !self.own_loop(marked) && !self.claude_billed
    }

    /// What was used since the last result cost, for a run that ended without a total of its own (claude's stopped turn
    /// reports $0; a hard stop or a crash, nothing): the own loop's calls as it charged them, the rest at list prices (then
    /// `true`: an estimate). None where the rest has no list price in the core (a Claude model but Opus 5.5: its tokens at
    /// Opus's rates read as Sonnet's price, design review 12). A call the provider sent no usage for is not known: 0.
    #[inline(never)]
    fn unbilled(&self) -> (Option<f64>, bool) {
        let (u, b) = (self.usage, self.usage_at_result);
        let mut rest = [u.input - b.input, u.cache_write - b.cache_write, u.cache_read - b.cache_read, u.output - b.output];
        let mut charged = 0.0;
        for (c, t) in self.call_bill.iter().zip(&self.turn_usage).skip(self.billed).filter(|(c, _)| c.cost.is_some() || c.unreported) {
            charged += c.cost.unwrap_or(0.0);
            for (r, n) in rest.iter_mut().zip([t.input, t.cache_write, t.cache_read, t.output]) {
                *r = r.saturating_sub(n);
            }
        }
        let rest = Usage { input: rest[0], cache_write: rest[1], cache_read: rest[2], output: rest[3] };
        if rest.total_in() + rest.output == 0 {
            return (Some(charged), false);
        }
        // claude's: Usage::estimate, its calibrated rates (a cache write at 1.5x), as the header's live figure
        let listed = self.price_m.is_some() || !self.model.starts_with("claude-") || claude_list(&self.model).is_some();
        (listed.then(|| charged + self.estimate(&rest)), true)
    }

    /// The run in progress ends: its `done` block, with its own share of the totals, how it was paid, and its subagents'
    /// calls and tries not in the total (its calls', and `lost`: those of a call that never answered); the calls from here
    /// on are the next run's.
    #[inline(never)]
    fn end_run(&mut self, ok: bool, secs: f64, turns: u64, stopped: bool, marked: bool, priced: bool, (estimate, basis): (bool, Basis), lost: u32, routed_chat: bool) {
        let (cost, usage) = (self.cost(), self.usage);
        // after a cut, from where it was cut (the Done left is older than that)
        let (run_cost, run_usage) = run_share(&self.blocks, cost, usage, self.cut_at.take());
        let bill = self.bill(marked);
        if let Some(p) = bill.as_ref().and_then(|b| b.plan_name().map(|n| (n.to_string(), b.unpriced_plan()))).filter(|p| !self.plans.contains(p)) {
            self.plans.push(p);
        }
        let uncounted = self.call_bill.iter().skip(self.billed).map(|b| b.uncounted).sum::<u32>() + lost;
        let subs: usize = self.sub_events.keys().map(|id| self.sub_calls(id)).sum();
        let sub_calls = subs.saturating_sub(std::mem::replace(&mut self.subs_counted, subs));
        self.billed = self.call_bill.len();
        let changes = self.run_changes();
        // a router chat's own answer compacted nothing of the agent's
        let compaction = !routed_chat && std::mem::take(&mut self.run_compacted);
        // when it ended, for the window's receipt (the user, 2026-12-09): now, or the recording's base plus its time
        let ended_at = self.wall_now();
        let need = self.need.take();
        let (heard, helped) = (std::mem::take(&mut self.run_heard), std::mem::take(&mut self.run_helped));
        let tests = ran::at_the_end(&self.blocks, &self.cwd);
        self.push(Block::Done(Summary { ok, secs, turns, cost, usage, stopped, routed_chat, run_cost: priced.then_some(run_cost), run_usage, bill, estimate, basis, uncounted, sub_calls, changes, tests, compaction, ended_at, cut: false, need, settling: None, heard, made: false, helped }));
    }

    /// The files the run ending now changed with its edit tools, in the order first changed (design review 13). A write
    /// is a rewrite where claude says it updated the file, or where the session read or changed that path before (the own
    /// loop's write answers "ok" either way, and the file is not looked at: a replay would find it written already).
    fn run_changes(&self) -> Vec<FileChange> {
        let from = self.blocks.iter().rposition(|b| matches!(b, Block::Done(_))).map_or(0, |k| k + 1);
        let path_of = |t: &Tool| crate::ui::tool_arg(t, "path").to_string();
        let mut out: Vec<FileChange> = Vec::new();
        for (i, b) in self.blocks.iter().enumerate().skip(from) {
            let Block::Tool(t) = b else { continue };
            let Some(pairs) = t.replaced().filter(|_| t.result.is_some() && !t.error && !path_of(t).is_empty()) else { continue };
            let path = path_of(t);
            let rel = crate::ui::repo_path(&self.cwd, &path);
            let write = matches!(crate::ui::short_name(&t.name), "write");
            let result = t.result.as_deref().unwrap_or_default();
            let seen = || self.blocks[..i].iter().any(|b| matches!(b, Block::Tool(x) if path_of(x) == path && matches!(crate::ui::short_name(&x.name), "read" | "edit" | "write")));
            let rewritten = write && !result.starts_with("File created") && (result.contains("has been updated") || seen());
            let k = out.iter().position(|c| c.path == rel).unwrap_or_else(|| {
                out.push(FileChange { path: rel, added: 0, removed: 0, rewritten: false, uncounted: false, clean: false });
                out.len() - 1
            });
            out[k].rewritten |= rewritten;
            for (old, new) in pairs {
                let (a, r) = change_counts(old, new);
                (out[k].added, out[k].removed) = (out[k].added + a, out[k].removed + r);
            }
        }
        out
    }

    /// The blocks of the message in progress or just done.
    fn asked_from(&self) -> usize {
        self.blocks.iter().rposition(|b| matches!(b, Block::Prompt(_))).map_or(0, |k| k + 1)
    }

    /// The last check has its result: with more than one round behind it, what they all came to stands under it.
    fn sum_up(&mut self) {
        let from = self.asked_from();
        let runs: Vec<&Summary> = self.blocks[from..].iter().filter_map(|b| if let Block::Done(d) = b { Some(d) } else { None }).collect();
        let checks: Vec<&Verify> = self.blocks[from..].iter().filter_map(|b| if let Block::Verify(v) = b { Some(v) } else { None }).collect();
        if runs.len() < 2 || checks.len() < 2 {
            return;
        }
        let files = self.files_since(from);
        let (cost, basis) = spent_in(&self.blocks[from..]);
        let whole = Whole {
            files,
            fixes: checks.len() as u64 - 1,
            cost,
            estimate: runs.iter().any(|d| d.estimate),
            basis,
            plan: runs.iter().all(|d| d.bill.as_ref().is_some_and(|b| b.plan)),
            secs: runs.iter().map(|d| d.secs).sum::<f64>() + checks.iter().map(|v| v.secs).sum::<f64>(),
        };
        if let Some(Block::Verify(v)) = self.blocks.newest_mut(|b| matches!(b, Block::Verify(_))) {
            v.whole = Some(whole);
        }
    }

    /// What the runs from block `from` on changed, together.
    fn files_since(&self, from: usize) -> Vec<FileChange> {
        let mut files: Vec<FileChange> = vec![];
        for c in self.blocks[from..].iter().filter_map(|b| if let Block::Done(d) = b { Some(d) } else { None }).flat_map(|d| &d.changes) {
            match files.iter_mut().find(|f| f.path == c.path) {
                Some(f) => (f.added, f.removed, f.rewritten) = (f.added + c.added, f.removed + c.removed, f.rewritten || c.rewritten),
                None => files.push(c.clone()),
            }
        }
        files
    }

    /// The last message's checks failed and nothing fixed them.
    pub fn checks_fail(&self) -> bool {
        self.blocks[self.asked_from()..].iter().rev().find_map(|b| if let Block::Verify(v) = b { Some(v) } else { None })
            .is_some_and(|v| v.ok == Some(false) && !v.timed_out && !v.cannot_run && !v.stopped)
    }

    /// Where the files of the message just done stand: under its last check when it took rounds, else on its answer's line.
    fn files_told(&mut self) -> Option<&mut Vec<FileChange>> {
        let from = self.asked_from();
        let at = self.blocks[from..].iter().rposition(|b| matches!(b, Block::Verify(v) if v.whole.is_some()))
            .or_else(|| self.blocks[from..].iter().rposition(|b| matches!(b, Block::Done(_))))?;
        match &mut self.blocks[from + at] {
            Block::Verify(v) => v.whole.as_mut().map(|w| &mut w.files),
            Block::Done(d) => Some(&mut d.changes),
            _ => None,
        }
    }

    /// `harness_files`: the files a message changed, those its commands wrote too (its edit tools' alone were named).
    fn report(&mut self, e: &Value) {
        let told: Vec<(String, bool)> = e["files"].as_array().into_iter().flatten().filter_map(|f| Some((f[0].as_str()?.to_string(), f[1] == true))).collect();
        // those an earlier round's line names already stay there
        let from = self.asked_from();
        let mut dones: Vec<&Summary> = self.blocks[from..].iter().filter_map(|b| if let Block::Done(d) = b { Some(d) } else { None }).collect();
        dones.pop();
        let named: Vec<String> = dones.iter().flat_map(|d| &d.changes).map(|c| c.path.clone()).collect();
        let whole = self.blocks[from..].iter().any(|b| matches!(b, Block::Verify(v) if v.whole.is_some()));
        let Some(files) = self.files_told() else { return };
        for (path, clean) in told.into_iter().filter(|f| whole || !named.contains(&f.0)) {
            match files.iter_mut().find(|f| f.path == path) {
                Some(f) => f.clean = clean,
                None => files.push(FileChange { path, added: 0, removed: 0, rewritten: false, uncounted: true, clean }),
            }
        }
    }

    /// Git's count of the lines changed since the last commit (path, added, removed), for the files of the message just
    /// done that had no change before it. True when one of them was told now.
    pub fn count_files(&mut self, counts: &[(&str, u64, u64)]) -> bool {
        let mut new = false;
        for f in self.files_told().into_iter().flatten().filter(|f| f.clean) {
            if let Some((_, a, r)) = counts.iter().find(|c| c.0 == f.path) {
                new |= f.uncounted || (f.added, f.removed) != (*a, *r);
                (f.added, f.removed, f.uncounted, f.rewritten) = (*a, *r, false, false);
            }
        }
        new
    }

    /// The end of a recording being replayed: its process is gone, and the messages it still held never went. One that
    /// closed in order said so itself (`harness_left`); a crash left them queued.
    pub fn process_gone(&mut self) {
        self.unsent.extend(self.queued.drain(..));
        self.paused = None;
        if self.blocks.iter().rev().find_map(|b| if let Block::Done(d) = b { Some(d.cut) } else { None }) == Some(true) {
            self.unanswered = self.no_answer_yet();
        }
    }

    /// The last message, with no word and no step of an answer after it.
    pub fn no_answer_yet(&self) -> Option<String> {
        let at = self.blocks.iter().rposition(|b| matches!(b, Block::Prompt(_)))?;
        let Block::Prompt(p) = &self.blocks[at] else { return None };
        let some = self.blocks[at..].iter().any(|b| matches!(b, Block::Text { .. } | Block::Tool(_)));
        (!some && !crate::live::is_command(p)).then(|| p.clone())
    }

    /// The message last put on screen did not go: it is back in the box.
    pub fn taken_back(&mut self, text: &str) {
        self.blocks.pop_if(|b| matches!(b, Block::Prompt(p) if p == text));
    }

    /// It ends inside a reply: no result came for the last one, and nobody stopped it.
    pub fn ends_cut(&self) -> bool {
        self.blocks.iter().rev().find_map(|b| if let Block::Done(d) = b { Some(d.cut) } else { None }).unwrap_or(false)
    }

    /// Opened while another window works on it: what that one still waits on or has not sent is its own, and its run has not
    /// ended (main.rs `continue_from`).
    pub fn at_work_elsewhere(&mut self) {
        self.theirs = true;
        self.unsent.clear();
        self.unanswered = None;
        if let Some(at) = self.blocks.iter().rposition(|b| matches!(b, Block::Done(_))).filter(|&k| matches!(&self.blocks[k], Block::Done(d) if d.cut)) {
            self.blocks.remove(at);
        }
        // the check it runs, which ended here with the recording so far
        if let Some(Block::Verify(v)) = self.blocks.newest_mut(|b| matches!(b, Block::Verify(_) | Block::Prompt(_))).filter(|b| matches!(b, Block::Verify(v) if v.stopped)) {
            (v.ok, v.stopped, v.secs) = (None, false, 0.0);
        }
    }

    /// A run the process took with it (a hard stop, a crash): no result comes, so it ends here, with what it spent so far
    /// in the totals and its own receipt, and the call `cut` off as one whose cost nobody knows. Its calls went under the
    /// next answer's receipt and its spend left the conversation's total (design review 12).
    #[inline(never)]
    fn close_run(&mut self, secs: f64, stopped: bool, cut: bool) {
        if self.theirs {
            return; // not ours to end: "resumed session …" ended it right after it was opened (the user's phone, 2026-12-24)
        }
        let asked = self.blocks.iter().rev().take_while(|b| !matches!(b, Block::Done(_))).any(|b| matches!(b, Block::Prompt(_)));
        if self.call_bill.len() == self.billed && !asked {
            return;
        }
        if let Some(b) = self.call_bill.last_mut().filter(|_| cut) {
            b.unreported = true;
        }
        let (spent, estimate) = self.unbilled();
        let s = spent.unwrap_or(0.0);
        if self.on_plan(false) {
            self.plan_now += s;
        } else {
            self.paid_now += s;
        }
        self.exact_cost = Some(self.exact_cost.unwrap_or(self.cost_base) + s);
        self.usage_at_result = self.usage;
        self.estimated |= estimate;
        let turns = (self.call_bill.len() - self.billed) as u64;
        // on SubRouter what ran is counted at the cheapest price; nobody asked its account
        self.at_least |= self.floor;
        let basis = if self.floor { Basis::AtLeast } else { Basis::Told };
        self.end_run(false, secs, turns, stopped, false, spent.is_some(), (estimate || spent.is_none(), basis), 0, false);
        if let Some(Block::Done(d)) = self.blocks.last_mut() {
            d.cut = !stopped;
        }
    }

    /// How the run that just ended was paid. Paid as its cost was split (`on_plan`).
    #[inline(never)]
    fn bill(&self, marked: bool) -> Option<Bill> {
        let own = self.own_loop(marked);
        let paid = !self.on_plan(marked);
        // who the run's calls were paid to, in order, each once, and the first one's prices; a call that used nothing (a
        // refused one) paid nobody
        let (mut providers, mut price): (Vec<String>, Option<(f64, f64, f64)>) = (vec![], None);
        for (b, u) in self.call_bill.iter().zip(&self.turn_usage).skip(self.billed) {
            if let Some(p) = b.provider.as_ref().filter(|p| u.total_in() + u.output > 0 && !providers.contains(p)) {
                providers.push(p.clone());
                price = price.or(b.price);
            }
        }
        let mixed = paid && providers.len() > 1;
        // a plan's own loop names its plan's provider ("Mistral Vibe", for "on Mistral Vibe plan"), and without a reference
        // price it has none: plan, no money, never $0 at API prices (the user, 2026-11-25)
        (!self.model.is_empty()).then(|| Bill { model: self.model.clone(), plan: !paid,
            provider: if mixed { None } else { providers.first().cloned().or_else(|| self.provider.clone()).filter(|_| paid || own) },
            price_m: if mixed { None } else if own { price.or(self.price_m).filter(|p| paid || *p != (0.0, 0.0, 0.0)) } else { claude_list(&self.model) },
            providers: if mixed { providers } else { vec![] } })
    }

    /// A chat's hand-off (`[[agent]]`, live.rs) never shows in a chat's reply (a chat-profile session's, a router chat
    /// answer): one that starts with it, nor, while it streams, the first characters that may still become it. An agent's
    /// answer shows as it is, one that starts with the marker too.
    /// The words that answer the own loop's pass note, split off the reply (review 16: answers opened "The diff matches the
    /// request exactly: …", spoken to a note the user never sees): in the note's turn, the first words after it with more
    /// than their first paragraph (the summary the note asks for), as (that paragraph, the rest). A one-paragraph line before
    /// a step ("Let me check the diff.") is a step's note already; one paragraph alone at the end is the answer.
    pub fn check_split(&self, i: usize) -> Option<(&str, &str)> {
        let at = self.check_at?;
        let split = |text: &str| {
            let (check, rest) = text.trim_start().split_once("\n\n")?;
            (!rest.trim().is_empty() && !check.trim_start().starts_with(['#', '-', '*', '|', '`', '>'])).then(|| (check.trim().len(), rest.len()))
        };
        let first = self.blocks.iter().enumerate().skip(at).take_while(|(_, b)| !matches!(b, Block::Prompt(_)))
            .find(|(_, b)| matches!(b, Block::Text { text, live: false } if split(text).is_some()))?.0;
        let Some(Block::Text { text, .. }) = self.blocks.get(i).filter(|_| i == first) else { return None };
        let (check, rest) = text.trim_start().split_once("\n\n")?;
        Some((check.trim(), rest.trim_start()))
    }

    pub fn hidden(&self, i: usize) -> bool {
        let Some(Block::Text { text, live }) = self.blocks.get(i) else { return false };
        if !may_hand_off(text, *live) {
            return false;
        }
        // its turn: between the messages before and after it
        let prompt = |b: &Block| matches!(b, Block::Prompt(_));
        let from = self.blocks[..i].iter().rposition(prompt).map_or(0, |p| p + 1);
        let to = self.blocks[i..].iter().position(prompt).map_or(self.blocks.len(), |p| i + p);
        let said = |line: &str| self.blocks[from..to].iter().any(|b| matches!(b, Block::Notice { text, .. } if text.starts_with(line)));
        !said("answered by the agent") && (self.profile == "chat" || said("answered as a chat"))
    }

    /// The app's send started nothing (main.rs send_rejected): the notices it left from block `from` on carry `rejected` in
    /// the view, so the window pairs them with the refusal exactly; by timing, an unrelated error in the same tick passed for
    /// it (design review 13).
    pub fn mark_rejected(&mut self, from: usize) {
        // the refusal's own notice: the last one since the send began
        if let Some(i) = (from..self.blocks.len()).rev().find(|&i| matches!(self.blocks[i], Block::Notice { .. })) {
            self.rejected.push(i);
        }
    }

    /// Blocks went (`gone`, by index): the refusal marks stay on the blocks they were on.
    fn unmark(&mut self, gone: impl Fn(usize) -> bool) {
        self.rejected = self.rejected.iter().filter(|&&i| !gone(i)).map(|&i| i - (0..i).filter(|&j| gone(j)).count()).collect();
        // a subagent's place (the blocks before its start and its end) loses the blocks that went before it: an edited
        // message's cut part, a retried reply, a chat's hand-off line
        let moved = |b: usize| b - (0..b).filter(|&j| gone(j)).count();
        for x in &mut self.subs {
            (x.block, x.ended_block) = (moved(x.block), x.ended_block.map(moved));
        }
    }

    /// The transcript back to its first `n` blocks (/rewind, the window's edit from a message), and the model calls made
    /// from there on with it: the window's receipts and token counts kept the calls of the cut part (design review 13).
    pub fn truncate(&mut self, n: usize) {
        self.blocks.truncate(n);
        self.plan.clear();
        self.builds = false;
        self.sitting = self.sitting.min(self.runs_ended());
        self.unmark(|i| i >= n);
        let k = self.call_blocks.partition_point(|&b| b < n);
        self.call_blocks.truncate(k);
        self.turn_usage.truncate(k);
        self.call_bill.truncate(k);
        self.calls.truncate(self.call_bill.iter().rev().find_map(|b| b.timing).map_or(0, |i| i + 1));
        self.billed = self.billed.min(k);
        self.cuts.retain(|c| *c <= k);
        (self.cut_at, self.usage_at_result) = (Some((self.cost(), self.usage)), self.usage);
    }

    fn push(&mut self, b: Block) {
        self.end_live();
        self.end_retry();
        self.push_aside(b);
    }

    /// The call that was tried again answered, or the run ended: its block stops counting down.
    fn end_retry(&mut self) {
        if let Some(Block::Retry(r)) = self.retry.take().and_then(|i| self.blocks.get_mut(i)) {
            r.next_ms = None;
        }
    }

    /// A model call failed and is tried again `secs` from now: the block of its earlier tries is updated, a first one starts
    /// one. What the failed try had streamed goes with it: the answer starts over, and its half stood above the whole one
    /// (review 43). `chat`: a router chat's call, beside the agent's.
    fn try_again(&mut self, (why, raw): (String, String), secs: f64, tries: Option<(u32, Option<u32>)>, chat: bool, at_ms: f64) {
        let next_ms = Some(at_ms + secs * 1000.0);
        self.set_epoch(at_ms);
        // the call's next try: its time to first token counts from there
        // and what the failed try streamed is not this try's: its first token stayed and the time to first token
        // came out negative (the window's chart drew a line far below its card, 2026-11-30)
        match (chat, self.call_start.is_some()) {
            (true, _) => (self.chat_call.retry_from, self.chat_call.first, self.chat_call.deltas, self.chat_call.est) = (next_ms, None, 0, 0.0),
            (false, true) => (self.retry_from, self.first_token, self.call_deltas, self.call_est) = (next_ms, None, 0, 0.0),
            // claude says its call began once it answers
            _ if tries.is_some() => self.ready_at = next_ms,
            _ => {}
        }
        if !chat && self.call_start.is_some() && let Some(from) = self.call_blocks.last().copied().filter(|f| *f < self.blocks.len()) {
            // (only where nothing else came after it: a notice under the half keeps both)
            if self.blocks[from..].iter().all(|b| match b { Block::Text { .. } | Block::Thinking { .. } => true, Block::Tool(t) => t.input.is_null(), _ => false }) {
                self.blocks.truncate(from);
                self.call_thinking.clear();
                self.tag_think = false;
                (self.streamed, self.streamed_text) = (false, false);
                self.check_at = self.check_at.filter(|c| *c < from);
            }
        }
        match self.retry.and_then(|i| self.blocks.get_mut(i)) {
            Some(Block::Retry(r)) => (r.why, r.raw, r.next_ms, r.tries, r.of) = (why, raw, next_ms, tries.map_or(r.tries + 1, |t| t.0), tries.and_then(|t| t.1)),
            _ => {
                let (n, of) = tries.unwrap_or((1, None));
                self.push(Block::Retry(Retry { why, raw, tries: n, of, since_ms: at_ms, next_ms, gave_up: false }));
                self.retry = Some(self.blocks.len() - 1);
            }
        }
        if matches!(self.activity, Activity::Writing | Activity::Thinking | Activity::Tool) {
            self.activity = Activity::Waiting;
        }
    }

    /// The calls at work now, the one that began first in front (the own loop runs them one after another; claude some side
    /// by side).
    pub fn open_calls(&self) -> Vec<&Tool> {
        let mut open: Vec<&Tool> = self.blocks.iter().rev().take_while(|b| !matches!(b, Block::Done(_))).filter_map(|b| match b {
            Block::Tool(t) if t.open() => Some(t),
            _ => None,
        }).collect();
        open.reverse();
        open
    }

    /// Seconds the run has gone without a word from the model or the harness by `now_ms`, once they are worth saying
    /// (`SILENT_MS`): a call held open for minutes read "thinking" as one that began a second ago did (review 43). None while
    /// a command, a compaction or the tests run: those take their time.
    pub fn silent_for(&self, now_ms: f64) -> Option<f64> {
        const SILENT_MS: f64 = 30_000.0;
        let ms = now_ms - self.quiet_since()?;
        (ms >= SILENT_MS).then_some(ms / 1000.0)
    }

    /// The last word of the run (ms into the session), while its silence is one to count (`silent_for`'s cases).
    fn quiet_since(&self) -> Option<f64> {
        // (claude going on by itself, a background task ended: its call is out, and no message or answer began the run yet)
        let at = self.heard_ms.max(self.run_since.or((self.activity == Activity::Waiting).then_some(0.0))?);
        (self.compacting.is_none() && self.paused.is_none() && self.retry_in(at).is_none() && matches!(self.activity, Activity::Starting | Activity::Waiting | Activity::Thinking | Activity::Writing)
            && self.open_calls().is_empty()).then_some(at)
    }

    /// Seconds until the own loop tries a refused model call again; None while no call is being retried.
    pub fn retry_in(&self, now_ms: f64) -> Option<f64> {
        match self.retry.and_then(|i| self.blocks.get(i)) {
            Some(Block::Retry(r)) => r.next_ms.map(|t| ((t - now_ms) / 1000.0).max(0.0)),
            _ => None,
        }
    }

    /// A block beside the model's stream (tazuna's own notices: "copied 12 chars", a hint): the text or thinking being
    /// streamed stays live. Through `push` such a notice ended it: the spinner froze and what came after was dropped.
    fn push_aside(&mut self, b: Block) {
        self.blocks.push(b);
        self.new_blocks += 1;
    }

    /// The own loop says its model's window (claude's comes with its result): what fits, and the whole of it.
    fn window_said(&mut self, e: &Value) {
        if let Some(w) = e["context_window"].as_u64() {
            (self.context_window, self.context_window_full) = (Some(w), e["context_window_full"].as_u64().filter(|f| *f != w));
        }
    }

    fn end_live(&mut self) {
        if let Some(Block::Text { live, .. } | Block::Thinking { live, .. }) = self.live_block() {
            *live = false;
        }
    }

    /// A reply that closes reasoning it never opened: "…so the cleanest probe is…</think>\n\nLet me probe testnet". Qwen-style
    /// chat templates put `<think>` in the prompt, so the model's text starts inside its thinking and only the end tag comes
    /// (the user's local Qwen through llama.cpp with reasoning parsing off, 2026-12-08: pages of reasoning stood as the
    /// answer). Once the tag arrives, the live text before it becomes a thinking row and the rest stays the answer. Only a
    /// text block with no `<think>` of its own (`ThinkTags` in the engine splits those).
    fn orphan_think(&mut self) {
        const CLOSE: &str = "</think>";
        let Some(i) = self.blocks.iter().rposition(|b| matches!(b, Block::Text { live: true, .. })) else { return };
        let Block::Text { text, .. } = &self.blocks[i] else { return };
        let Some(at) = text.find(CLOSE).filter(|_| !text.contains("<think>")) else { return };
        let thought = text[..at].trim().to_string();
        let rest = text[at + CLOSE.len()..].trim_start().to_string();
        let tokens = (thought.chars().count() / 4) as u64;
        self.blocks[i] = Block::Thinking { tokens, live: false, exact: false, text: thought };
        self.call_thinking.push(i);
        let answer = Block::Text { text: rest, live: true };
        if i + 1 == self.blocks.len() {
            self.push(answer);
        } else {
            self.blocks.insert(i + 1, answer);
        }
    }

    /// Reasoning a reply writes into its text, `<think>…</think>` first (Gemini 4 Neon on a Devin sign-in, 2026-12-09: the
    /// tags and the steps stood in the answer, since the engine moves them to the reasoning only once the call ends). From
    /// `<think>` on the words go to a live thinking row; at `</think>` it ends and the rest is the answer.
    fn think_tags(&mut self) {
        const OPEN: &str = "<think>";
        const CLOSE: &str = "</think>";
        if !self.tag_think {
            let Some(i) = self.blocks.iter().rposition(|b| matches!(b, Block::Text { live: true, .. })) else { return };
            let Block::Text { text, .. } = &self.blocks[i] else { return };
            let Some(rest) = text.trim_start().strip_prefix(OPEN) else { return };
            let rest = rest.to_string();
            self.blocks[i] = Block::Thinking { tokens: (rest.chars().count() / 4) as u64, live: true, exact: false, text: rest };
            self.call_thinking.push(i);
            self.tag_think = true;
        }
        let Some(i) = self.blocks.iter().rposition(|b| matches!(b, Block::Thinking { live: true, .. })) else { return };
        let Block::Thinking { text, .. } = &self.blocks[i] else { return };
        let Some(at) = text.find(CLOSE) else { return };
        let (thought, rest) = (text[..at].trim().to_string(), text[at + CLOSE.len()..].trim_start().to_string());
        self.blocks[i] = Block::Thinking { tokens: (thought.chars().count() / 4) as u64, live: false, exact: false, text: thought };
        self.tag_think = false;
        let answer = Block::Text { text: rest, live: true };
        if i + 1 == self.blocks.len() {
            self.push(answer);
        } else {
            self.blocks.insert(i + 1, answer);
        }
    }

    /// The text or thinking block still being streamed: the newest live one, not simply the last block (a notice such as
    /// "copied 12 chars" can land after it mid-stream, and the stream then went into the notice: the thinking counter
    /// stopped and text written meanwhile was lost, 2026-11-02).
    fn live_block(&mut self) -> Option<&mut Block> {
        self.blocks.newest_mut(|b| matches!(b, Block::Text { live: true, .. } | Block::Thinking { live: true, .. }))
    }

    /// Apply one event that happened `at_ms` into the run.
    /// The user's own MCP servers (tazuna's list) that did not connect. claude.ai connectors waiting for a login stay
    /// quiet: claude.ai lists those, and an account has several.
    fn mcp_failures(&mut self, e: &Value) {
        let ours: Vec<String> = crate::mcpc::servers().into_iter().map(|s| s.0).collect();
        for m in e["mcp_servers"].as_array().into_iter().flatten().filter(|m| matches!(m["status"].as_str(), Some("failed" | "needs-auth"))) {
            let name = m["name"].as_str().unwrap_or_default().to_string();
            if ours.contains(&name) {
                let why = m["error"].as_str().map_or_else(|| format!("did not connect (/mcp login {name} if it needs a login)"), String::from);
                self.push_aside(Block::Notice { text: format!("MCP {name}: {why}"), error: true, ended: false });
            }
        }
    }

    pub fn apply(&mut self, e: &Value, at_ms: f64) {
        self.now_ms = at_ms;
        // (a provider's keep-alive is no output; nor is what the user or tazuna does beside the run)
        if !matches!(e["subtype"].as_str(), Some("call_waiting" | "cost_settled")) && e["queued"] != true && !matches!(e["type"].as_str(), Some("harness_info" | "harness_mode" | "harness_warm" | "rate_limit_event")) {
            (self.heard_ms, self.heard_wall) = (at_ms, wall_ms());
        }
        if let Some(parent) = e["parent_tool_use_id"].as_str() {
            // a subagent's own messages: they belong under the call that started it, not in the main transcript
            self.sub_events.entry(parent.to_string()).or_default().push((at_ms, e.clone()));
            self.subagent(parent, e);
            return;
        }
        let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
        // claude started again with another prompt or tools (boss mode, MCP, a profile, /explorer…: live.rs marks them):
        // its cache is written anew
        if e["cold"] == true {
            self.cold_since = Some(at_ms);
        }
        match (e["type"].as_str(), e["subtype"].as_str()) {
            // claude's tasks: a subagent's start, steps and end (its commands' too, which subagents.rs leaves out), and the
            // user's stop of one
            (Some("system"), Some(t)) if t.starts_with("task_") => self.task_event(e, at_ms),
            (Some("harness_task_stop"), _) => self.task_event(e, at_ms),
            // claude refused a Stop (live.rs): the subagent goes on, and the user is told why
            (Some("harness_task_stop_failed"), _) => {
                self.task_event(e, at_ms);
                let title = self.subs.iter().find(|x| Some(x.id.as_str()) == e["task"].as_str()).map_or("the subagent".to_string(), |x| crate::team::plain(&x.title).to_string());
                self.push_aside(Block::Notice { text: format!("Couldn't stop {title}: {}", s(&e["error"])), error: true, ended: false });
            }
            // claude's process went (a kill, a crash): its subagents went with it
            (Some("harness_tasks_end"), _) => {
                let n = self.blocks.len();
                crate::subagents::process_end(&mut self.subs, n, e["tazuna_w"].as_f64());
            }
            (Some("system"), Some("init")) => {
                self.model = s(&e["model"]);
                self.price_m = price_of(e);
                // who pays claude's runs (models::claude_payer): its key's source and the billing variables tazuna saw set
                // where it runs; the receipt must not say "on your plan, not billed" under an API key, Bedrock or a gateway
                let set: Vec<&str> = e["tazuna_env"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                let (plan, payer) = crate::models::claude_payer(e["apiKeySource"].as_str(), |k| set.contains(&k));
                self.claude_billed = self.model.starts_with("claude-") && self.price_m.is_none() && !plan;
                self.plan_route = e["plan"] == true;
                self.floor = e["price_floor"] == true;
                self.provider = e["provider"].as_str().map(String::from).or_else(|| payer.filter(|_| self.claude_billed).map(String::from));
                self.served_by = e["served_by"].as_str().map(String::from);
                // claude reports another folder than the worktree it was in: it left it
                let cwd = s(&e["cwd"]);
                if !self.cwd.is_empty() && cwd != self.cwd && self.worktree.as_ref().is_some_and(|w| !std::path::Path::new(&cwd).starts_with(w)) {
                    self.worktree = None;
                }
                self.cwd = cwd;
                // what ~/.claude.json says (live.rs): a path, or null where it lists no worktree for this session
                if let Some(w) = e.get("tazuna_worktree") {
                    self.worktree = w.as_str().map(String::from);
                }
                let mut cmds: Vec<String> = e["slash_commands"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(String::from)).collect();
                cmds.extend(OWN_COMMANDS.map(String::from));
                cmds.sort();
                cmds.dedup();
                self.commands = cmds;
                self.window_said(e);
                self.activity = Activity::Waiting;
                self.mcp_failures(e);
            }
            (Some("system"), Some("mcp_status")) => self.mcp_failures(e),
            // the user's own server, whose list did not answer at the start (engine.rs `read_window`)
            (Some("system"), Some("context_window")) => self.window_said(e),
            (Some("system"), Some("cost_settled")) => self.settled(e),
            (Some("system"), Some("call_waiting")) => self.waiting_note = e["message"].as_str().map(String::from),
            (Some("system"), Some("status")) => {
                // repeated every ~30 s while it runs: the first one is its start. A status null that only reports a mode
                // change (claude's, the user switched during it) does not end it
                if e["status"] == "compacting" {
                    if self.compacting.is_none() {
                        // the wall clock now, for the window's timer (no call may have set it yet: a /compact first thing)
                        self.set_epoch(at_ms);
                        self.compacting = Some(at_ms);
                    }
                    self.run_compacted = true;
                } else if !(e["status"].is_null() && e["permissionMode"].is_string() && e["compact_result"].is_null()) {
                    self.compacting = None;
                }
                // claude's compaction that did not take (`compact_result` "failed", its reason in `compact_error`): said
                // plainly where the turn is, as the own loop's `compact_failed` is
                if e["compact_result"].as_str().is_some_and(|r| r != "success") {
                    let why = e["compact_error"].as_str().map(str::trim).filter(|w| !w.is_empty());
                    self.push(Block::Notice { text: why.map_or_else(|| "Compaction failed".into(), |w| format!("Compaction failed: {}", shown(w, 300))), error: true, ended: false });
                }
                // review and auto run as acceptEdits underneath: claude's report of that does not rename them
                if let Some(m) = e["permissionMode"].as_str() && !(matches!(self.mode.as_str(), "review" | "auto") && m == "acceptEdits") {
                    self.mode = mode_name(m).to_string();
                }
                // a status with nothing in it after the turn ended (claude reports a mode change that way) is no new turn:
                // it left a finished session "working", so the next message was queued behind nothing and Stop showed
                // (2026-11-30, a switch to Full after the reply)
                if e["status"].is_string() || !matches!(self.activity, Activity::Ready | Activity::Done) {
                    self.activity = Activity::Waiting;
                }
            }
            // the own loop's compaction did not take: said where the turn is, in its words; auto-compaction going off for the
            // conversation is no error (`compact_note`)
            (Some("system"), Some(sub @ ("compact_failed" | "compact_note"))) if e["message"].is_string() => {
                self.compacting = None;
                self.push(Block::Notice { text: s(&e["message"]), error: sub == "compact_failed", ended: false });
            }
            (Some("system"), Some("compact_boundary")) => {
                self.compacting = None;
                // the context is the summary now: its result has no usage and no call ends after it, so the old size (and the
                // strip's 94% with its Compact) stayed until the next message
                if let Some(n) = e["compact_metadata"]["post_tokens"].as_u64() {
                    self.context = n;
                }
                self.context_cut();
                self.push(Block::Notice { text: "── context compacted: earlier turns are now a summary ──".into(), error: false, ended: false });
            }
            // a refused call that is tried again ("HTTP 429: …, trying again in 8s"; " · trying again in" before 0.3.7):
            // the block of the call's earlier tries is updated, a first try starts one
            (Some("system"), Some("call_retry")) if e["message"].is_string() => {
                let msg = s(&e["message"]);
                let (raw, secs) = msg.rsplit_once(", trying again in ").or_else(|| msg.rsplit_once(" · trying again in ")).map_or((msg.as_str(), 0.0), |(w, t)| (w, t.trim_end_matches('s').parse().unwrap_or(0.0)));
                // (a router's chat answer runs beside the conversation, on a provider of its own)
                let chat = e["tazuna_chat"] == true;
                let why = named(&retry_words(raw), self.served_by.as_deref().filter(|_| !chat));
                self.try_again((why, shown(raw, 4000)), secs, None, chat, at_ms);
            }
            // claude's own (it tries up to ten more times, half a minute apart at the end): the screen said "thinking" through
            // an outage of minutes (review 43)
            (Some("system"), Some("api_retry")) => {
                let tries = (e["attempt"].as_u64().unwrap_or(1).max(1) as u32, e["max_retries"].as_u64().map(|n| n as u32 + 1));
                self.try_again(claude_retry_words(e), e["retry_delay_ms"].as_f64().unwrap_or(0.0) / 1000.0, Some(tries), false, at_ms);
            }
            // the own loop's provider events: shown, not only in the session file (a pool that went down and a conversation
            // that moved were invisible until a run looked stuck, 2026-10-28)
            (Some("system"), Some(sub)) if e["message"].is_string() => {
                // the own loop moved to another route: its prices and who is paid, for the calls from here on
                if sub == "route_switch" && e["price_per_m"].is_array() {
                    (self.price_m, self.provider, self.plan_route) = (price_of(e), e["provider"].as_str().map(String::from), e["plan"] == true);
                    self.served_by = e["served_by"].as_str().map(String::from);
                    self.floor = e["price_floor"] == true;
                }
                let what = match sub {
                    "route_switch" => "route",
                    "group_switch" => "provider group",
                    "conversation_moved" => "conversation moved to another pool, without its reasoning",
                    "thinking_dropped" => "the provider refused the thinking: sent again without it",
                    "reasoning_dropped" => "the provider refused the reasoning: sent again without it",
                    "reasoning_resent" => "the provider asked for the reasoning: sent again with it",
                    "cache_key_dropped" => "the provider refused the cache key: sent again without it",
                    "images_dropped" if e["eyes"] == true => "the model takes no images: another model looks at them for it",
                    "images_dropped" => "the model takes no images: they were left out, it answers blind. Another model can look at them for it: pick one in Settings, Models by job, or with /see",
                    "call_lost" => "provider",
                    "reasoning_as_text" => "earlier reasoning goes back to the model as text",
                    "resume_failed" => "session",
                    _ => return,
                };
                // whole (the transcript cuts it until clicked), a known provider refusal said in plain words: a route switch
                // read "HTTP 403: 请求内容未通过安全检查…" and could not be opened (2026-11-06)
                let msg = s(&e["message"]);
                let text = match refusal(&msg) {
                    // (most have the provider's own words with them)
                    Some((plain, _)) if plain.contains("(HTTP ") => format!("{}, {plain}", msg.split(": HTTP").next().unwrap_or_default()),
                    Some((plain, _)) if plain != plain_start(&msg) => format!("{}, {plain} ({})", msg.split(": HTTP").next().unwrap_or_default(), msg.trim()),
                    _ => msg,
                };
                self.push(Block::Notice { text: format!("{what}: {}", shown(&text, 4000)), error: false, ended: false });
            }
            (Some("harness_user"), _) if e["queued"] == true => self.queued.push_back(s(&e["text"])),
            (Some("harness_user"), _) => {
                self.theirs = false;
                self.unsent.clear();
                self.unanswered = None;
                self.clock_on(at_ms);
                self.ready_at = Some(at_ms);
                self.last_prompt = s(&e["text"]);
                self.push(Block::Prompt(s(&e["text"])));
                self.activity = Activity::Waiting;
                self.verify_cancelled = false;
                if self.plan.iter().all(|p| p.over()) {
                    self.plan.clear();
                }
                self.builds = crate::team::job(&self.last_prompt).is_some();
            }
            (Some("harness_team"), _) => self.built = e["on"] == true,
            (Some("harness_left"), _) => {
                self.unsent = e["unsent"].as_array().into_iter().flatten().map(s).collect();
                self.unanswered = e["unanswered"].as_str().and_then(|_| self.no_answer_yet());
            }
            (Some("harness_earlier"), _) => {
                let r = crate::recap::Recap::of(e);
                r.chats.iter().for_each(|c| crate::chats::know(&c.handle, &c.title));
                self.push(Block::Earlier(r));
            }
            // a recording was listened to, by a model of its own provider (hear.rs): on top of what the process reports, paid
            (Some("harness_heard"), _) => {
                let c = e["cost"].as_f64().filter(|c| c.is_finite() && *c > 0.0).unwrap_or(0.0);
                self.cost_base += c;
                self.paid_base += c;
                self.exact_cost = self.exact_cost.map(|x| x + c);
                // the user's own pictures: no part of the reply that runs or comes next, so of what was before it
                if e["own"] == true {
                    if let Some(k) = self.blocks.iter().rposition(|b| matches!(b, Block::Done(_))) && let Some(Block::Done(d)) = self.blocks.get_mut(k) {
                        d.cost += c;
                    }
                } else {
                    let via = s(&e["via"]);
                    let what = e["what"].as_str().unwrap_or("hear");
                    match self.run_heard.iter_mut().find(|(v, _, w)| *v == via && w == what) {
                        Some((_, sum, _)) => *sum += c,
                        None if c > 0.0 => self.run_heard.push((via, c, what.into())),
                        None => {}
                    }
                }
            }
            // pictures the user asked for at the message box (make.rs): their words, the card, and no reply to wait for
            (Some("harness_make"), _) => {
                self.theirs = false;
                self.unsent.clear();
                self.unanswered = None;
                let m = &e["made"];
                let id = s(&m["id"]);
                self.push(Block::Prompt(s(&e["text"])));
                self.push(Block::Tool(Tool { id: id.clone(), name: crate::make::TOOL.into(), input: json!({"prompt": m["call"], "title": m["title"], "count": m["want"], "kind": m["kind"]}), result: Some(String::new()), error: false,
                    started_ms: at_ms, done_ms: Some(at_ms), sub: None, at: None, tests: None, word: None, lines: None }));
                self.made.push((id, m.clone()));
                self.end_run(true, 0.0, 0, false, false, false, (false, Basis::Told), 0, false);
                if let Some(Block::Done(d)) = self.blocks.last_mut() {
                    d.made = true;
                }
                if self.activity == Activity::Ready {
                    self.activity = Activity::Done;
                }
            }
            // a card as it is now: a picture came, it was changed, put in the project
            (Some("harness_made"), _) => self.card(&e["made"]),
            // a helper on another model has worked (team.rs): on top of what the process reports, as a listener is
            (Some("harness_helped"), _) => {
                let (c, plan, via) = (e["cost"].as_f64().filter(|c| c.is_finite() && *c > 0.0).unwrap_or(0.0), e["plan"] == true, s(&e["via"]));
                self.cost_base += c;
                *(if plan { &mut self.plan_base } else { &mut self.paid_base }) += c;
                self.exact_cost = Some(self.exact_cost.unwrap_or(0.0) + c);
                // one that was stopped says it after the turn it worked in has ended: that turn's all the same
                let late = self.blocks.iter().rposition(|b| matches!(b, Block::Done(_) | Block::Prompt(_))).filter(|i| matches!(self.blocks[*i], Block::Done(_)) && matches!(self.activity, Activity::Ready | Activity::Done));
                let to = match late.and_then(|i| self.blocks.get_mut(i)) {
                    Some(Block::Done(d)) => &mut d.helped,
                    _ => &mut self.run_helped,
                };
                match to.iter_mut().find(|h| h.0 == via && h.2 == plan) {
                    Some(h) => h.1 += c,
                    None if c > 0.0 => to.push((via, c, plan)),
                    None => {}
                }
                if let Some(at) = late {
                    if let Some(x) = &mut self.cut_at {
                        x.0 += c;
                    }
                    self.cost_late(at, c);
                }
            }
            (Some("harness_plan"), _) => self.planned(e, at_ms),
            // held between two steps, or before a message, until the plan has room again (live.rs `watch_pause`)
            (Some("harness_paused"), _) => {
                self.go_on(at_ms);
                self.paused = Some((s(&e["window"]), e["until"].as_u64().unwrap_or(0), at_ms));
            }
            (Some("harness_resumed"), _) => self.go_on(at_ms),
            (Some("harness_interrupt"), _) => {
                self.go_on(at_ms);
                self.stopping = true;
                if e["tazuna_chat"] == true {
                    self.chat_call = Flight::default();
                }
            }
            // a queued message the user's stop gave back to the box (live.rs stop): its line says so in its place, so the
            // blocks after it keep their places (design review 13)
            (Some("harness_unqueued"), _) => {
                let text = s(&e["text"]);
                let first: String = text.lines().next().unwrap_or_default().chars().take(80).collect();
                let more = if first.chars().count() < text.trim_end().chars().count() { "…" } else { "" };
                let said = Block::Notice { text: format!("not sent, back in the box: {first}{more}"), error: false, ended: false };
                // one drawn as queued (not a block yet): said under the transcript, where it was; never in place of a message
                // with the same words that did go
                if let Some(q) = self.queued.iter().rposition(|q| *q == text) {
                    self.queued.remove(q);
                    self.push_aside(said);
                } else if e["queued"] == true {
                } else if let Some(i) = self.blocks.iter().rposition(|b| matches!(b, Block::Prompt(p) if *p == text)) {
                    self.blocks[i] = said;
                    self.last_prompt = self.blocks.iter().rev().find_map(|b| if let Block::Prompt(p) = b { Some(p.clone()) } else { None }).unwrap_or_default();
                }
            }
            // the window's Retry (live.rs retry): the last message's failed try goes (its error, its receipt, a card), its
            // calls go under the new reply's receipt, and the work on it begins again under the same message
            // what came after it stays (a switch's "continued on" line: the new reply comes under it)
            (Some("harness_retry"), _) => {
                let p = self.blocks.iter().rposition(|b| matches!(b, Block::Prompt(_)));
                let d = p.and_then(|p| self.blocks[p..].iter().rposition(|b| matches!(b, Block::Done(_))).map(|d| p + d));
                if let (Some(p), Some(d)) = (p, d) {
                    self.blocks.drain(p + 1..=d);
                    self.unmark(|i| (p + 1..=d).contains(&i));
                    let moved = |i: usize| if i <= p { i } else if i <= d { p + 1 } else { i - (d - p) };
                    self.changes.retain(|c| c.at_block <= p || c.at_block > d);
                    for c in &mut self.changes {
                        c.at_block = moved(c.at_block);
                    }
                    for b in &mut self.call_blocks {
                        *b = moved(*b);
                    }
                    (self.retry, self.stopping) = (None, false);
                    self.call_thinking.clear();
                    self.new_blocks += 1;
                }
                self.clock_on(at_ms);
                self.ready_at = Some(at_ms);
                self.activity = Activity::Waiting;
            }
            // a turn's changes (main.rs), its card under the turn's answer
            (Some("harness_turn"), _) => {
                let files = e["files"].as_array().into_iter().flatten().map(|f| crate::turns::File { path: s(&f["path"]), added: f["added"].as_u64(),
                    removed: f["removed"].as_u64(), status: f["status"].as_str().and_then(|x| x.chars().next()).unwrap_or('M'), shared: f["shared"] == true, big: f["big"] == true }).collect();
                let at_block = self.blocks.iter().rposition(|b| matches!(b, Block::Done(_))).unwrap_or(0);
                self.changes.push(Change { before: s(&e["before"]), after: s(&e["after"]), files, at_block, undone: false });
            }
            (Some("harness_undone"), _) => {
                if let Some(c) = self.changes.iter_mut().rev().find(|c| !c.undone && c.after == s(&e["after"])) {
                    c.undone = true;
                }
            }
            // an undo taken back (the desktop's Redo): the card is the turn's again
            (Some("harness_redone"), _) => {
                if let Some(c) = self.changes.iter_mut().rev().find(|c| c.undone && c.after == s(&e["after"])) {
                    c.undone = false;
                }
            }
            (Some("harness_verify_start"), _) => {
                self.clock_on(at_ms);
                self.push(Block::Verify(Verify { cmd: s(&e["cmd"]), no_tests: false, timed_out: false, cannot_run: false, stopped: false, round: e["round"].as_u64().unwrap_or(1), ok: None, secs: 0.0, output: String::new(), whole: None }));
                self.activity = Activity::Verifying;
            }
            (Some("harness_verify_done"), _) => {
                if let Some(Block::Verify(v)) = self.blocks.newest_mut(|b| matches!(b, Block::Verify(_))) {
                    // (its paths from the project's folder, as every other here: whole ones were cut before the file's name)
                    let output = match self.cwd.trim_end_matches('/') {
                        "" => s(&e["output"]),
                        here => s(&e["output"]).replace(&format!("/private{here}/"), "").replace(&format!("{here}/"), ""),
                    };
                    (v.ok, v.secs, v.output) = (e["ok"].as_bool(), e["secs"].as_f64().unwrap_or(0.0), output);
                    v.no_tests = e["no_tests"] == true;
                    v.timed_out = e["timed_out"] == true;
                    v.cannot_run = e["cannot_run"] == true;
                    v.stopped = e["stopped"] == true;
                }
                self.finished_tools += 1; // pulse like a finished tool
                self.clock_off(at_ms, 0.0);
                self.activity = if e["final"] == true { Activity::Done } else { Activity::Waiting };
                if e["final"] == true {
                    self.sum_up();
                }
            }
            // the message is done with, its checks and their fixes too: every file it changed
            (Some("harness_files"), _) => self.report(e),
            (Some("harness_verify_feedback"), _) => {
                // (to whichever model runs: it said "to claude" on every one)
                let text = format!("↻ sent the failure back to be fixed (round {} of {})", e["round"], e["max"]);
                self.push(Block::Notice { text, error: false, ended: false });
                self.clock_on(at_ms);
                self.activity = Activity::Waiting;
            }
            (Some("harness_route"), _) => {
                // a conversation opened again as it was: "started on …" once, not once for each time it was opened
                let again = self.replaying && (s(&e["model"]), s(&e["effort"]), s(&e["profile"])) == (self.model.clone(), self.effort.clone(), self.profile.clone())
                    && self.blocks.iter().any(|b| matches!(b, Block::Prompt(_)));
                (self.model, self.effort) = (s(&e["model"]), s(&e["effort"]));
                self.profile = s(&e["profile"]);
                self.lane = e.clone();
                if !again {
                    self.push(Block::Notice { text: lane_text(e), error: false, ended: false });
                }
            }
            (Some("harness_profile"), _) => {
                self.profile = s(&e["profile"]);
                self.push(Block::Notice { text: s(&e["text"]), error: false, ended: false });
            }
            (Some("harness_escalate"), _) => {
                // the old process is gone: its reported cost is final. The hand-over to the stronger model is work ("Working
                // 0 s" until its first call)
                self.close_process();
                self.clock_on(at_ms);
                (self.model, self.effort) = (s(&e["model"]), s(&e["effort"]));
                (self.provider, self.price_m) = (None, None);
                let text = format!("↑ tests failed on the cheap lane: fixing on {} {}", self.model.trim_start_matches("claude-"), self.effort);
                self.push(Block::Notice { text, error: false, ended: false });
            }
            (Some("harness_verify_cancel"), _) => {
                self.activity = Activity::Ready;
                self.verify_cancelled = true;
            }
            // UI-only message (not from the process): no effect on cost or tools
            (Some("harness_review_start"), _) => {
                self.push(Block::Notice { text: format!("review: {} is checking the change against the task", s(&e["model"])), error: false, ended: false })
            }
            (Some("harness_review_done"), _) => {
                let n = e["issues"].as_array().map_or(0, Vec::len);
                let text = match (e["error"].as_str(), e["ok"] == true) {
                    (Some(err), _) => format!("review skipped: {err}"),
                    (None, true) => "review: no problems found".to_string(),
                    (None, false) => format!("review: {n} problem{} sent back", if n == 1 { "" } else { "s" }),
                };
                self.push(Block::Notice { text, error: false, ended: false })
            }
            (Some("harness_review"), _) => {
                self.clock_on(at_ms); // a round of its own, after the result
                self.push(Block::Notice { text: "self-review: checking the change against the task".into(), error: false, ended: false })
            }
            (Some("harness_permission"), _) => {
                self.asked.push_back((s(&e["tool"]), e["input"].clone()));
                if self.run_since.is_some() {
                    self.asking_since.get_or_insert(at_ms);
                }
                // the question itself is drawn from live's queue; the transcript only gets the plan to approve
                if e["tool"] == "ExitPlanMode" {
                    let plan: String = e["input"]["plan"].as_str().unwrap_or_default().chars().map(|c| if invisible(c) || (c.is_control() && c != '\n') { '�' } else { c }).collect();
                    self.push(Block::Text { text: format!("**Plan**\n\n{plan}"), live: false });
                }
                self.activity = Activity::Waiting;
            }
            (Some("harness_permission_cleared"), _) => {
                self.asked.clear();
                self.answered(at_ms);
                self.push(Block::Notice { text: "open permission questions dropped: claude stopped".into(), error: false, ended: false });
            }
            (Some("harness_permission_done"), _) => {
                // the step runs from the answer: the wait for it was the user's ("Ran ls -la 7.7 s" after 7 s of it, review 12).
                // Only the call the question names: one from inside a subagent is not on this screen, and the oldest open call
                // then is the subagent's own (its minutes read as seconds)
                // (`also`: the ones an "always" answered with it, by their places behind it)
                let about = self.asked.front().cloned();
                let also: Vec<usize> = e["also"].as_array().into_iter().flatten().filter_map(|i| i.as_u64().map(|i| i as usize)).collect();
                for i in also.iter().copied().rev().chain([0]) {
                    let Some((tool, input)) = self.asked.remove(i) else { continue };
                    if self.page_waited(&tool, at_ms) {
                        continue;
                    }
                    if let Some(Block::Tool(t)) = self.blocks.newest_mut(|b| matches!(b, Block::Tool(x) if x.open() && x.name == tool && x.input == input)) {
                        t.started_ms = at_ms;
                    }
                }
                if self.asked.is_empty() {
                    self.answered(at_ms);
                }
                self.mode = mode_name(e["mode"].as_str().unwrap_or_default()).to_string();
                // a stop answers every open question with no: "■ Stopped" says it, once (review 43: four "declined bash" lines)
                if e["stop"] == true {
                    return;
                }
                let verb = match (e["allow"] == true, e["always"] == true) {
                    (true, true) => "allowed for this session:",
                    (true, false) => "allowed",
                    _ => "declined",
                };
                // the lean tools by their own names ("allowed bash"), and what it was: with four questions in a row "allowed
                // bash" four times said nothing (review 43)
                let tool = s(&e["tool"]);
                if tool == crate::firecrawl::TOOL {
                    let text = if e["allow"] == true { "Firecrawl reads what tazuna can't (/firecrawl off ends it)" } else { "Firecrawl is off (/firecrawl on brings it back)" };
                    let text = e["unsaved"].as_str().map_or(text.to_string(), |why| format!("{text}, but only for now: not saved, {why}"));
                    return self.push(Block::Notice { text, error: false, ended: false });
                }
                let more = if also.is_empty() { String::new() } else { format!(" ({} more that waited with it)", also.len()) };
                let what = about.map(|(_, i)| asked_what(&tool, &i, &self.cwd)).unwrap_or_default();
                self.push(Block::Notice { text: format!("{verb} {}{what}{more}", crate::ui::short_name(&tool)), error: false, ended: false });
            }
            // claude took a question back (a hook answered it, the call it was about is gone): nobody's answer is needed
            (Some("harness_permission_gone"), _) => {
                if let Some((tool, _)) = e["at"].as_u64().and_then(|i| self.asked.remove(i as usize)) {
                    self.page_waited(&tool, at_ms);
                }
                if self.asked.is_empty() {
                    self.answered(at_ms);
                }
            }
            (Some("harness_mode"), _) => {
                self.mode = mode_name(e["mode"].as_str().unwrap_or_default()).to_string();
                // shift-tab through the modes changes one line, not one line a press (design review 4)
                match self.blocks.last_mut() {
                    Some(Block::Notice { text, .. }) if text.starts_with("mode: ") => *text = format!("mode: {}", self.mode),
                    _ => self.push(Block::Notice { text: format!("mode: {}", self.mode), error: false, ended: false }),
                }
            }
            // the first session after an upgrade: its versions as a block of their own (ui news_lines)
            (Some("harness_news"), _) => {
                let items = e["items"].as_array().map(|a| a.iter().filter_map(|i| Some((i[0].as_str()?.to_string(), i[1].as_str()?.to_string()))).collect()).unwrap_or_default();
                self.push_aside(Block::News(crate::versions::News { from: s(&e["from"]), to: s(&e["to"]), items }));
            }
            // tazuna's own line (a hook that failed, a setting saved): beside the run, which goes on. `ended`: a message on
            // screen that could not start, so nothing runs for it
            // the conversation's added folders as they are now (live.rs add_dir), with its line
            (Some("harness_dirs"), _) => {
                self.add_dirs = e["dirs"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(String::from)).collect();
                self.push_aside(Block::Notice { text: s(&e["text"]), error: false, ended: false });
            }
            (Some("harness_warm"), _) => self.kept_warm(e, at_ms),
            (Some("harness_info"), _) => {
                self.push_aside(Block::Notice { text: s(&e["text"]), error: e["error"] == true, ended: e["ended"] == true });
                if e["ended"] == true {
                    self.clock_off(at_ms, 0.0);
                    self.activity = Activity::Ready;
                }
            }
            // the agent takes a chat's message (live.rs hand_off) in a process of its own (the one before it is gone). The
            // chat's reply that handed it over goes (its text, the thinking before it, its receipt, its "answered as a chat"
            // line), and only its (`q`: another router chat's answer may stand after the same message); its cost stays in
            // the totals and joins the agent's answer. The line over that answer, if any, names the question when later
            // messages came before the agent was free
            (Some("harness_handoff"), _) => {
                self.close_process();
                let q = s(&e["q"]);
                let last = self.blocks.iter().rposition(|b| matches!(b, Block::Prompt(_)));
                let at = self.blocks.iter().rposition(|b| matches!(b, Block::Prompt(p) if *p == q)).or(last);
                let from = at.map_or(0, |i| i + 1);
                let marker = self.blocks[from..].iter().position(|b| matches!(b, Block::Text { text, .. } if crate::live::hands_off(text) || crate::live::missed_hand_off(text).is_some()));
                if let Some(m) = marker.map(|i| from + i) {
                    let think = self.blocks[..m].iter().rev().take_while(|b| matches!(b, Block::Thinking { .. })).count();
                    let done = self.blocks[m..].iter().position(|b| matches!(b, Block::Done(_))).map(|i| m + i);
                    let chat = self.blocks[from..m].iter().position(|b| matches!(b, Block::Notice { text, .. } if text.starts_with("answered as a chat"))).map(|i| from + i);
                    let gone = |i: usize| (m - think..=m).contains(&i) || Some(i) == done || Some(i) == chat;
                    let mut i = 0;
                    self.blocks.retain(|_| {
                        i += 1;
                        !gone(i - 1)
                    });
                    self.unmark(gone);
                    self.call_thinking.clear();
                }
                let line = s(&e["text"]);
                if !line.is_empty() {
                    let line = if at == last { line } else { format!("{line}: {}", shown(&q, 60)) };
                    self.push(Block::Notice { text: line, error: false, ended: false });
                }
                self.clock_on(at_ms);
                self.ready_at = Some(at_ms);
                self.activity = Activity::Waiting;
            }
            // a message held while the tests ran is sent now: its work begins here, not at its first call's start
            (Some("harness_held_start"), _) => {
                self.clock_on(at_ms);
                self.ready_at = Some(at_ms);
                // a message drawn as queued goes out now: a message of the transcript from here (by its text; a recording from
                // before it was named: the first). One not drawn as queued is on screen already.
                let at = match e["text"].as_str() {
                    Some(t) => self.queued.iter().position(|q| q == t),
                    None => (!self.queued.is_empty()).then_some(0),
                };
                if let Some(text) = at.and_then(|i| self.queued.remove(i)) {
                    self.last_prompt = text.clone();
                    self.push(Block::Prompt(text));
                    self.activity = Activity::Waiting;
                    self.verify_cancelled = false;
                }
            }
            // the own loop's reasoning before a message: a thinking row like claude's, its size estimated (~4 characters a token)
            // A streamed call sends its thinking deltas first and the whole text after its words: the call's streamed row
            // takes the text, in its place before them (two rows showed, an empty one before the words and the full one after
            // them: design reviews 15 and 16)
            (Some("reasoning"), _) => {
                let (text, from) = (s(&e["text"]), self.call_blocks.last().copied().unwrap_or(self.blocks.len()).min(self.blocks.len()));
                let est = (text.chars().count() / 4) as u64;
                // (empty, or holding the start of the same text where a stream's deltas carry it)
                // (the streamed words may start with a line break the whole text has too)
                let streamed = (from..self.blocks.len()).find(|&i| matches!(&self.blocks[i], Block::Thinking { text: t, .. } if t.is_empty() || text.trim_start().starts_with(t.trim())));
                match streamed {
                    Some(at) => {
                        // a later row of the same call streamed part of the same text: it is in this one now, not twice
                        for i in at + 1..self.blocks.len() {
                            if matches!(&self.blocks[i], Block::Thinking { text: t, .. } if !t.trim().is_empty() && text.contains(t.trim()))
                                && let Block::Thinking { text: t, .. } = &mut self.blocks[i]
                            {
                                t.clear();
                            }
                        }
                        if let Some(Block::Thinking { tokens, live, exact, text: t }) = self.blocks.get_mut(at) {
                            (*t, *live) = (text, false);
                            if !*exact {
                                *tokens = (*tokens).max(est);
                            }
                        }
                    }
                    None => self.push(Block::Thinking { tokens: est, live: false, exact: false, text }),
                }
            }
            // claude's thinking estimate, about once a second (50-150 tokens, then the rest when it ends); the exact count
            // comes with the call's end. Its stream's thinking_delta carries the same steps rounded to 50.
            (Some("system"), Some("thinking_tokens")) => {
                let n = e["estimated_tokens_delta"].as_u64().unwrap_or(0);
                if !self.call_thought {
                    (self.call_est, self.call_thought) = (self.call_est - self.call_think_text, true);
                }
                self.call_est += n as f64;
                if let Some(&i) = self.call_thinking.last()
                    && let Some(Block::Thinking { tokens, .. }) = self.blocks.get_mut(i)
                {
                    self.think_from = (*tokens, at_ms);
                    *tokens += n;
                }
            }
            // a replayed recording's process ended there (`/resume` replays several, without their notices); a run it was
            // in ends with it, as after a hard stop
            (Some("harness_process_end"), _) => {
                let n = self.blocks.len();
                crate::subagents::process_end(&mut self.subs, n, e["tazuna_w"].as_f64());
                let cut = self.cut_call();
                let secs = self.clock_off(at_ms, 0.0);
                // a check it ran went with it
                if let Some(Block::Verify(v)) = self.blocks.newest_mut(|b| matches!(b, Block::Verify(v) if v.ok.is_none())) {
                    (v.ok, v.stopped, v.secs) = (Some(false), true, secs);
                    self.activity = Activity::Done;
                }
                self.close_run(secs, false, cut);
                self.close_process();
            }
            // the list's price for the model in use changed (live.rs `reprice`)
            (Some("harness_price"), _) => {
                self.price_m = price_of(e);
                if let Some(text) = e["text"].as_str() {
                    self.push(Block::Notice { text: text.to_string(), error: false, ended: false });
                }
            }
            (Some("harness_effort"), _) => {
                self.effort = s(&e["effort"]);
                // claude starts again at the new level and counts its cost from $0 (recordings from before `tazuna_anew`);
                // its cache stays warm. The own loop's engine goes on, its count too
                if self.on_claude() {
                    self.close_process();
                }
                if let Some(m) = e["model"].as_str() {
                    self.model = m.to_string(); // a level that is its own id (OmniRoute's)
                }
                self.push(Block::Notice { text: s(&e["text"]), error: false, ended: false });
            }
            (Some("harness_switch"), _) => {
                // /model: the old process is gone
                self.close_process();
                (self.model, self.effort) = (s(&e["model"]), s(&e["effort"]));
                // picked before the first message: the route line names the model that runs, without the lane's cascade
                // (a pick ends it, live.rs picked). It named the router's Sonnet and its escalation over an own-loop model
                // (review 12)
                let picked = !self.blocks.iter().any(|b| matches!(b, Block::Prompt(_)));
                if picked && let Some(Block::Notice { text, .. }) = self.blocks.first_mut(|b| matches!(b, Block::Notice { text, .. } if text.starts_with("lane "))) {
                    let mut lane = self.lane.clone();
                    (lane["model"], lane["effort"], lane["escalate"]) = (e["model"].clone(), e["effort"].clone(), Value::Null);
                    *text = lane_text(&lane);
                }
                (self.provider, self.served_by) = (e["provider"].as_str().map(String::from), None); // (its own start names it)
                self.price_m = if e["free"] == true { Some((0.0, 0.0, 0.0)) } else { None };
                (self.context_window, self.context_window_full) = (None, None); // the next model reports its own
                // claude going on with another Claude model (`goes_on`) writes its cache anew: cold from here, its life kept
                // (the part vanished, just when the next message re-reads the most); to or from the own loop, none known
                if e["goes_on"] == true {
                    self.cold_since = Some(at_ms);
                } else {
                    (self.cache_ttl_ms, self.cold_since) = (None, None);
                }
                self.push(Block::Notice { text: s(&e["text"]), error: false, ended: false });
            }
            (Some("rate_limit_event"), _) => {
                let w = &e["rate_limit_info"]["unifiedWindows"];
                if let (Some(h5), Some(d7)) = (w["five_hour"]["utilization"].as_f64(), w["seven_day"]["utilization"].as_f64()) {
                    self.limits = Some((h5 * 100.0, d7 * 100.0));
                    self.limits_start.get_or_insert((h5 * 100.0, d7 * 100.0));
                    self.limits_at = Some(unix_now());
                    self.limits_reset = w["five_hour"]["resetsAt"].as_u64();
                }
            }
            // the process is gone (a hard stop, an exit, a restart; tazuna's other lines are `harness_info`)
            (Some("harness_notice"), _) => {
                let stopped = std::mem::take(&mut self.stopping);
                // a killed process ends its call without message_delta or result: "waiting for first token" kept counting
                let cut = self.cut_call();
                self.first_token = None;
                // and no result either: its run ends here, or the next reply would count from the killed one's start
                let secs = self.clock_off(at_ms, 0.0);
                // claude signed out ends with its refusal: the run has said why, and "claude exited (code 1)" under it stood where
                // the window has Retry
                let said = e["exited"] == true && matches!(self.blocks.last(), Some(Block::Done(d)) if !d.ok && !d.stopped);
                if !said {
                    self.push(Block::Notice { text: s(&e["text"]), error: e["error"].as_bool().unwrap_or(false), ended: false });
                }
                // a compaction it was running went with it (its run, if any, says it compacted)
                self.compacting = None;
                let runs = self.blocks.len();
                self.close_run(secs, stopped, cut);
                self.run_compacted = false;
                // it ended before the model said a word: it failed, nothing was cut off ("✗ Cut off 0.1 s" under a key that is
                // not set, review 55)
                let said = self.blocks[..runs].iter().rev().take_while(|b| !matches!(b, Block::Prompt(_))).any(|b| matches!(b, Block::Text { .. } | Block::Tool(_) | Block::Thinking { .. }));
                if e["exited"] == true && !said && self.blocks.len() > runs && let Some(Block::Done(d)) = self.blocks.last_mut() {
                    d.cut = false;
                    d.need = e["text"].as_str().filter(|t| t.starts_with(crate::engine::NO_KEY)).map(|_| Need::Key);
                }
                // the process ended: its reported cost is final, the next one starts from $0
                self.close_process();
                self.blocks.end_tools(|t| t.result.is_none(), |t| (t.result, t.error, t.done_ms) = (Some("interrupted".into()), true, Some(at_ms)));
                self.activity = Activity::Ready;
            }
            (Some("stream_event"), _) if e["tazuna_chat"] == true => self.chat_stream(&e["event"]),
            (Some("stream_event"), _) => self.stream(&e["event"]),
            // claude's own error as a message ("Not logged in · Please run /login"): its result says it, once, as the
            // error; it showed as the answer too (review 12)
            (Some("assistant"), _) if e["is_api_error_message"] == true => {}
            (Some("assistant"), _) => {
                // Full message: tool inputs arrive complete here (partial JSON is not worth rendering). The own loop
                // streams no content blocks, only the message: its text and tool calls are drawn from here.
                // since 0.1.98 the own loop streams its text and reasoning but not its tool calls: those still come from
                // here, and its text too when none was streamed
                for c in e["message"]["content"].as_array().into_iter().flatten() {
                    match c["type"].as_str() {
                        Some("text") if !self.streamed_text && !s(&c["text"]).trim().is_empty() => self.push(Block::Text { text: s(&c["text"]), live: false }),
                        Some("tool_use") if !self.streamed || self.tool_mut(&s(&c["id"])).is_none() => {
                            self.stream(&json!({"type": "content_block_start", "content_block": c}))
                        }
                        _ => {}
                    }
                }
                for c in e["message"]["content"].as_array().into_iter().flatten() {
                    if c["type"] == "tool_use" && c["name"] == "TodoWrite" {
                        self.todos = c["input"]["todos"].as_array().into_iter().flatten().map(|t| (s(&t["status"]), s(&t["content"]))).collect();
                    }
                    if c["type"] == "tool_use" {
                        let (id, cwd) = (s(&c["id"]), self.cwd.clone());
                        if let Some(t) = self.tool_mut(&id) {
                            // a step runs from its whole input: claude's row stands from its first word on, and the time the
                            // model took to write the command was the step's (15 commands of 33 s read 60 s, review 40)
                            if t.input.is_null() && t.done_ms.is_none() {
                                t.started_ms = at_ms;
                            }
                            t.input = c["input"].clone();
                            // an edit asked for: where its old text is now
                            if crate::ui::short_name(&t.name) == "edit" && t.result.is_none() {
                                t.at = locate(&std::path::Path::new(&cwd).join(crate::ui::tool_arg(t, "path")), crate::ui::tool_arg(t, "old"));
                            }
                        }
                    }
                }
            }
            (Some("user"), _) => {
                for c in e["message"]["content"].as_array().into_iter().flatten() {
                    // the own loop's pass note, a text part of its own: the words after it answer it first (`check_split`)
                    if c["type"] == "text" && c["text"].as_str().is_some_and(|t| t.starts_with(&crate::engine::GREEN[..40])) {
                        self.check_at = Some(self.blocks.len());
                    }
                    if c["type"] != "tool_result" {
                        continue;
                    }
                    let text = match &c["content"] {
                        Value::String(t) => t.clone(),
                        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
                        _ => String::new(),
                    };
                    let error = c["is_error"].as_bool().unwrap_or(false);
                    self.ready_at = Some(at_ms);
                    let cwd = self.cwd.clone();
                    if let Some(t) = self.tool_mut(&s(&c["tool_use_id"])) {
                        // an edit done: where its new text landed
                        if crate::ui::short_name(&t.name) == "edit" {
                            t.at = if error { None } else { locate(&std::path::Path::new(&cwd).join(crate::ui::tool_arg(t, "path")), crate::ui::tool_arg(t, "new")) };
                        }
                        // a command that ran and failed is a failure on screen too: the lean tool server reports it as
                        // text alone ("[exit 1]", which every provider's model reads the same), and the step was ticked
                        // green (design review, 2026-11-19)
                        let command = t.is_command();
                        t.error = error || (command && exit_line(&text).is_some());
                        if command {
                            let cmd = crate::ui::tool_arg(t, "command");
                            // (not of a file read or searched, or a log fetched: those are another run's numbers)
                            let tests = if ran::reads_only(cmd) { None } else { ran::tests_said(cmd, &text) };
                            let word = if t.error { None } else { ran::last_word(cmd, &text) };
                            (t.tests, t.word) = (tests, word);
                        }
                        // claude's worktree isolation: entered, something outside it refused, or left
                        let wt = match t.name.as_str() {
                            "ExitWorktree" if !error => Some(None),
                            "EnterWorktree" if !error => e["tool_use_result"]["worktreePath"].as_str().filter(|p| !p.is_empty()).map(String::from)
                                .or_else(|| text.strip_prefix("Created worktree at “")?.split_once('”').map(|(p, _)| p.to_string()))
                                .or_else(|| isolated_in(&text))
                                .or_else(|| t.input["path"].as_str().map(String::from))
                                .map(Some),
                            // refusals only: a file read that quotes the words is no refusal
                            _ if error => isolated_in(&text).map(Some),
                            _ => None,
                        };
                        t.result = Some(text);
                        t.done_ms = Some(at_ms);
                        self.finished_tools += 1;
                        if let Some(w) = wt {
                            self.worktree = w;
                        }
                    }
                }
                self.activity = Activity::Waiting;
            }
            (Some("result"), _) => {
                self.waiting_note = None;
                if e["tazuna_chat"] != true { self.builds = false }
                // the turn's end (an answer, an error, a stop) ends a compaction in it; a router chat's answer beside it does not
                if e["tazuna_chat"] != true {
                    self.compacting = None;
                }
                self.end_live();
                // a call still open when the run ends was cut off (a stop, an error) and gets no result: it ends here, as
                // stopped. It kept its spinner in the terminal and went on counting seconds in the window: "Asked a
                // subagent 502 s" under a reply stopped 1.4 s after the call began (the user, 2026-11-20)
                self.blocks.end_tools(|t| t.done_ms.is_none(), |t| t.done_ms = Some(at_ms));
                // a stopped call never ends with message_delta; a chat answer's result ends its own call, not the agent's
                if e["tazuna_chat"] == true {
                    self.chat_call = Flight::default();
                } else {
                    self.cut_call();
                    self.first_token = None;
                }
                // a slash command answered without a model turn (/cost, /context …): its text is the only output
                let text = s(&e["result"]);
                if e["num_turns"] == 0 && self.last_prompt.starts_with('/') {
                    if self.last_prompt.trim() == "/clear" {
                        self.todos.clear();
                        self.plan.clear();
                        self.context = 0;
                        self.context_cut();
                        self.push(Block::Notice { text: "── conversation cleared: claude starts fresh from here ──".into(), error: false, ended: false });
                    } else if !text.trim().is_empty() && e["is_error"] != true {
                        // a refusal is said once, as the failure below (a failed /compact showed it twice)
                        self.push(Block::Text { text, live: false });
                    }
                }
                let (mut priced, mut estimate) = (true, false);
                // the first result of a process that took over (live.rs `respawn`): what the one before it reported is final
                if e["tazuna_anew"] == true {
                    self.close_process();
                }
                if let Some(mut c) = e["total_cost_usd"].as_f64() {
                    let paid = !self.on_plan(e["tazuna_paid"] == true);
                    let prev = if paid { self.paid_now } else { self.plan_now };
                    let (u, b) = (self.usage, self.usage_at_result);
                    let since = Usage { input: u.input - b.input, cache_write: u.cache_write - b.cache_write, cache_read: u.cache_read - b.cache_read, output: u.output - b.output };
                    if e["tazuna_chat"] == true {
                        // a chat answer's own process (main.rs chat_turn): its one total is all its own, beside the
                        // conversation's process, whose count goes on (it was read as a stopped turn, then lost in the next)
                        let now = self.exact_cost.unwrap_or(self.cost_base) - self.cost_base;
                        self.cost_base += c;
                        if paid {
                            self.paid_base += c;
                        } else {
                            self.plan_base += c;
                        }
                        c = now;
                    } else if c <= prev && since.total_in() + since.output > 0 {
                        // a stopped turn reports nothing for itself (claude: total_cost_usd 0 after 21k tokens, 2026-11-02):
                        // its calls as charged or at list prices, and the cost is marked as an estimate
                        let (spent, est) = self.unbilled();
                        (priced, estimate) = (spent.is_some(), est || spent.is_none());
                        c = prev + spent.unwrap_or(0.0);
                        self.estimated = true;
                    } else if c + 1e-9 < prev {
                        // claude counts from $0 again after /clear: what it reported before stays in the totals
                        self.close_process();
                    }
                    self.exact_cost = Some(self.cost_base + c);
                    self.usage_at_result = self.usage;
                    if paid {
                        self.paid_now = c;
                    } else {
                        self.plan_now = c;
                    }
                }
                if let Some(w) = e["modelUsage"].as_object().and_then(|m| m.values().next()).and_then(|m| m["contextWindow"].as_u64()) {
                    self.context_window = Some(w);
                }
                let ok = e["subtype"] == "success" && !e["is_error"].as_bool().unwrap_or(false);
                let secs = self.clock_off(at_ms, e["duration_ms"].as_f64().unwrap_or(0.0) / 1000.0);
                let turns = e["num_turns"].as_u64().unwrap_or(0);
                let stopped = std::mem::take(&mut self.stopping);
                // why it failed, in the transcript: the result carried it but only "Failed" showed (a provider's content
                // filter refused a question, 2026-11-05)
                if !ok && !stopped {
                    if let Some(why) = e["result"].as_str().filter(|r| !r.trim().is_empty()) {
                        // claude's own login: tazuna's words for it, on claude only (a gateway's "OAuth token has expired" is not
                        // claude's)
                        let on_claude = !self.own_loop(e["tazuna_paid"] == true);
                        let signed_out = on_claude && claude_login_error(why);
                        if signed_out { crate::accounts::claude_signed_out_seen(); }
                        let who = self.served_by.clone().filter(|_| !on_claude && e["tazuna_chat"] != true);
                        let (said, need) = if on_claude { claude_refusal(why) } else { refusal(why).map(|(w, n)| (named(&w, who.as_deref()), n)) }.unwrap_or_else(|| (plain_start(why), None));
                        self.need = need;
                        // the call that was being tried again failed for good: its block says so, not a second one
                        match self.retry.and_then(|i| self.blocks.get_mut(i)) {
                            // (claude's own block keeps its words: the result's are "API Error: 529 {…}"; the own loop's
                            // says the last try's reason as it said the earlier ones': "OpenRouter is rate limiting this
                            // model", not "try again in a moment" after thirteen tries)
                            Some(Block::Retry(r)) => {
                                if signed_out {
                                    r.why = said;
                                } else if r.of.is_none() {
                                    r.why = named(&retry_words(why), who.as_deref());
                                }
                                let own = why.strip_prefix("[provider error: ").and_then(|w| w.strip_suffix(']')).unwrap_or(why);
                                (r.raw, r.tries, r.gave_up) = (shown(own, 4000), r.tries + 1, true);
                            }
                            _ => self.push(Block::Notice { text: said, error: true, ended: false }),
                        }
                    }
                }
                let routed_chat = e["tazuna_chat"] == true && e["tazuna_session_id"].is_string();
                let basis = Basis::of(e);
                self.estimated |= basis == Basis::Balance;
                let settling = e["tazuna_settling"].as_str().map(String::from);
                self.at_least |= basis == Basis::AtLeast && settling.is_none();
                self.settling.extend(settling.clone());
                self.end_run(ok, secs, turns, stopped, e["tazuna_paid"] == true, priced, (estimate, basis), e["tazuna_uncounted"].as_u64().unwrap_or(0) as u32, routed_chat);
                if let Some(Block::Done(d)) = self.blocks.last_mut() {
                    d.settling = settling;
                }
                self.activity = Activity::Done;
                self.results += 1;
            }
            _ => {}
        }
    }

    /// The run's figure from the provider's account has come, seconds after its end: its receipt, the last check's sum that
    /// has it in, and the conversation's total.
    #[inline(never)]
    fn settled(&mut self, e: &Value) {
        let Some(k) = self.settling.iter().position(|s| Some(s.as_str()) == e["of"].as_str()) else { return };
        let (id, add, basis) = (self.settling.remove(k), e["add"].as_f64().unwrap_or(0.0), Basis::of(e));
        self.at_least |= basis == Basis::AtLeast;
        self.estimated |= matches!(basis, Basis::Balance | Basis::RestNext);
        // (on top of what the process reports: its count goes on at the cheapest price)
        self.cost_base += add;
        self.paid_base += add;
        self.exact_cost = self.exact_cost.map(|c| c + add);
        if let Some(c) = &mut self.cut_at {
            c.0 += add; // (the next run's share counts from here)
        }
        let Some(at) = self.blocks.iter().rposition(|b| matches!(b, Block::Done(d) if d.settling.as_ref() == Some(&id))) else { return };
        if let Some(Block::Done(d)) = self.blocks.get_mut(at) {
            (d.settling, d.basis) = (None, basis);
        }
        self.cost_late(at, add);
    }

    /// `add` more for the turn that ended at block `at`, and in every sum that has it.
    fn cost_late(&mut self, at: usize, add: f64) {
        if let Some(Block::Done(d)) = self.blocks.get_mut(at) {
            d.run_cost = d.run_cost.map(|c| c + add);
        }
        // the conversation's total at its end and at each end since
        for i in at..self.blocks.len() {
            if matches!(self.blocks[i], Block::Done(_)) && let Some(Block::Done(d)) = self.blocks.get_mut(i) {
                d.cost += add;
            }
        }
        let from = self.blocks[..at].iter().rposition(|b| matches!(b, Block::Prompt(_))).map_or(0, |k| k + 1);
        let sum = self.blocks[at..].iter().take_while(|b| !matches!(b, Block::Prompt(_))).position(|b| matches!(b, Block::Verify(v) if v.whole.is_some()));
        if let Some(n) = sum.map(|n| at + n) {
            let (cost, basis) = spent_in(&self.blocks[from..n]);
            if let Some(Block::Verify(v)) = self.blocks.get_mut(n) && let Some(w) = &mut v.whole {
                (w.cost, w.basis) = (cost, basis);
            }
        }
    }

    /// Part of the conversation's cost is a floor, for good or until its figure comes.
    pub fn is_floor(&self) -> bool {
        self.at_least || !self.settling.is_empty()
    }

    /// The calls that lost the prompt cache (`misses`, the run log's rule too): each sent the context again at full price.
    /// The call in flight read as one until its end, a stopped one for good (review 40).
    pub fn cache_misses(&self) -> usize {
        misses(self.own_rows().map(|(i, u)| (i, u.cache_write + u.cache_read, u.cache_read)), &self.cuts).len()
    }

    fn stream(&mut self, ev: &Value) {
        match ev["type"].as_str() {
            Some("message_start") => {
                self.waiting_note = None;
                self.end_retry(); // claude's call answered (the own loop says so at each call's start)
                (self.streamed, self.streamed_text) = (false, false);
                self.turns += 1;
                // Claude only reports a response start; the own loop marks the actual request start.
                let ready = self.ready_at.take();
                self.call_start = Some(if ev["tazuna_request_start"] == true { self.now_ms } else { ready.unwrap_or(self.now_ms) });
                (self.first_token, self.call_est, self.call_deltas) = (None, 0.0, 0);
                self.call_began(ev);
                self.call_thinking.clear();
                self.turn_usage.push(Usage::default());
                self.call_row = self.turn_usage.len() - 1;
                self.call_blocks.push(self.blocks.len());
                self.call_wall = self.wall_now();
                let idle_ms = self.last_step.as_ref().and_then(|l| Some((self.call_wall? - l.at?).max(0.0)));
                self.call_bill.push(CallBill { idle_ms, lost: None, model: self.model.clone(), price: self.price_m, provider: self.provider.clone(), cost: None, unreported: false, uncounted: 0, timing: None, plan: self.on_plan(false), chat: self.in_chat,
                    role: match ev["tazuna_role"].as_str() {
                        Some("compaction") => Some("Compaction"),
                        Some("subagent") => Some("Subagent"),
                        _ => None,
                    } });
                // a call with nothing running (a queued message's, after the run before it ended): work begins here
                self.clock_on(self.now_ms);
            }
            Some("content_block_start") => {
                self.streamed = true;
                let b = &ev["content_block"];
                match b["type"].as_str() {
                    Some("text") => {
                        self.push(Block::Text { text: String::new(), live: true });
                        self.activity = Activity::Writing;
                        self.streamed_text = true;
                    }
                    Some("thinking") => {
                        self.push(Block::Thinking { tokens: 0, live: true, exact: false, text: String::new() });
                        self.call_thinking.push(self.blocks.len() - 1);
                        self.activity = Activity::Thinking;
                    }
                    Some("tool_use") => {
                        self.push(Block::Tool(Tool {
                            id: b["id"].as_str().unwrap_or_default().to_string(),
                            name: b["name"].as_str().unwrap_or_default().to_string(),
                            input: Value::Null,
                            result: None,
                            error: false,
                            started_ms: self.now_ms,
                            done_ms: None,
                            sub: None,
                            at: None,
                            tests: None,
                            word: None,
                            lines: None,
                        }));
                        self.activity = Activity::Tool;
                    }
                    _ => {}
                }
            }
            Some("content_block_delta") => {
                let d = &ev["delta"];
                self.first_token.get_or_insert(self.now_ms);
                self.call_deltas += d["tazuna_pieces"].as_u64().unwrap_or(1) as u32; // (replay.rs `joined`)
                self.waiting_note = None;
                // reasoning that streams (DeepSeek's thinking) is output as well: without it, a call whose reasoning was
                // shown read as reasoning kept back, and its speed counted the wait before the first token (0.1.137-0.1.147:
                // 88 tok/s shown for 169 on a DeepSeek V4.1 Flash call, 2026-11-16)
                self.call_est += d["text"].as_str().or(d["partial_json"].as_str()).map_or(0, str::len) as f64 / 4.0;
                // claude's thinking is counted by its own estimates once they come, not its summary text on top
                if !self.call_thought {
                    let t = d["thinking"].as_str().map_or(0, str::len) as f64 / 4.0;
                    (self.call_est, self.call_think_text) = (self.call_est + t, self.call_think_text + t);
                }
                if d["type"] == "text_delta" && self.tag_think
                    && let Some(Block::Thinking { text, tokens, .. }) = self.live_block()
                {
                    text.push_str(d["text"].as_str().unwrap_or_default());
                    *tokens = (text.chars().count() / 4) as u64;
                } else if let (Some("text_delta"), Some(Block::Text { text, .. })) = (d["type"].as_str(), self.live_block()) {
                    text.push_str(d["text"].as_str().unwrap_or_default());
                }
                if d["type"] == "text_delta" && self.own_loop(false) {
                    self.think_tags();
                    self.orphan_think();
                }
                // the own loop's reasoning as it streams (a local model's, DeepSeek's): its row takes the words and counts
                // them as they come. It said "Thinking" with nothing under it until the call ended (the user, 2026-12-08,
                // a local Qwen on llama.cpp). claude's thinking text is a summary counted by its own estimates: as before
                if d["type"] == "thinking_delta" && self.own_loop(false)
                    && let Some(Block::Thinking { text, tokens, exact, .. }) = self.live_block()
                {
                    text.push_str(d["thinking"].as_str().unwrap_or_default());
                    if !*exact {
                        *tokens = (text.chars().count() / 4) as u64;
                    }
                }
            }
            Some("content_block_stop") => self.end_live(),
            Some("message_delta") => {
                // the call's own row (a chat answer's call may have come after it), the last for an end with no start
                let row = if self.call_start.is_some() { self.call_row } else { self.turn_usage.len().saturating_sub(1) };
                // the own loop says what it charged for the call (null: the provider reported no usage), and the tries
                // before it the provider may have billed
                if let Some(b) = self.call_bill.get_mut(row) {
                    match ev.get("tazuna_cost") {
                        Some(Value::Null) => b.unreported = true,
                        Some(c) => b.cost = Some(b.cost.unwrap_or(0.0) + c.as_f64().unwrap_or(0.0)),
                        None => {}
                    }
                    b.uncounted += ev["tazuna_uncounted"].as_u64().unwrap_or(0) as u32;
                }
                let u = &ev["usage"];
                let n = |k: &str| u[k].as_u64().unwrap_or(0);
                let t = Usage {
                    input: n("input_tokens"),
                    cache_write: n("cache_creation_input_tokens"),
                    cache_read: n("cache_read_input_tokens"),
                    output: n("output_tokens"),
                };
                self.usage.input += t.input;
                self.usage.cache_write += t.cache_write;
                self.usage.cache_read += t.cache_read;
                self.usage.output += t.output;
                // a router chat answer's call (`in_chat`) is its own process's: the conversation's context and cache stay;
                // so do they through a compaction's summary call (its input is the old conversation, the boundary says the new)
                // and an own-loop subagent's call (a conversation of its own)
                let summary = self.call_bill.get(self.call_row).is_some_and(|b| b.role.is_some());
                if !self.in_chat && !summary {
                    self.context = t.total_in();
                    // the cache's life: claude splits what it wrote by 5-minute and 1-hour entries (a call that wrote
                    // nothing keeps the last one known)
                    let cc = if u["cache_creation"].is_object() { &u["cache_creation"] } else { &u["iterations"][0]["cache_creation"] };
                    if cc["ephemeral_1h_input_tokens"].as_u64().unwrap_or(0) > 0 {
                        self.cache_ttl_ms = Some(3_600_000.0);
                    } else if cc["ephemeral_5m_input_tokens"].as_u64().unwrap_or(0) > 0 {
                        self.cache_ttl_ms = Some(300_000.0);
                    }
                    (self.last_call_ms, self.cold_since, self.warmed) = (self.call_start.or(Some(self.now_ms)), None, (0, 0.0));
                }
                // (a compaction's summary call sends the conversation as it was, so it reads the same cache)
                if !self.in_chat && t.total_in() > 0 && self.call_bill.get(row).is_some_and(|b| b.role != Some("Subagent")) {
                    self.step_ended(row, &t);
                }
                // the exact thinking count, shared among the call's thinking blocks by their estimates
                let thinking = std::mem::take(&mut self.call_thinking);
                if let Some(exact) = u["output_tokens_details"]["thinking_tokens"].as_u64() {
                    let est = |b: Option<&Block>| if let Some(Block::Thinking { tokens, .. }) = b { *tokens } else { 0 };
                    let sum: u64 = thinking.iter().map(|&i| est(self.blocks.get(i))).sum();
                    let n = thinking.len() as u64;
                    for &i in &thinking {
                        if let Some(Block::Thinking { tokens, exact: x, .. }) = self.blocks.get_mut(i) {
                            (*tokens, *x) = (if sum > 0 { exact * *tokens / sum } else { exact / n }, true);
                        }
                    }
                }
                // an own-loop subagent's row comes whole after its call (engine.rs `agents`): no timing of its own
                let start = self.call_start.take().filter(|_| self.call_bill.get(row).is_none_or(|b| b.role != Some("Subagent")));
                if let (Some(start), Some(bill)) = (start, self.call_bill.get_mut(row)) {
                    // the speed is the output over the time after the first token, only where the stream shows the model
                    // writing (all recorded calls of every model, 2026-11-16); otherwise the call has none (gen_ms 0)
                    // rather than a figure that takes the wait in:
                    // - nothing streamed: the first token's time is unknown (unstreamed providers, the own loop before
                    //   streaming);
                    // - under 20 tokens, under 5 streamed pieces or under half a second after the first: too short to
                    //   time (two short calls on Mistral read 545 tok/s, the model's long ones far less);
                    // - faster than 1,000 tok/s: handed over in a burst after it was written (claude: 66 deltas in 57 ms;
                    //   providers buffering); no tested model streams near that, and its first token came late too;
                    // - a model other than Claude whose output mostly never streamed: reasoning kept back before the first
                    //   visible token (ERNIE: 102 tokens over 53 ms, 20 s in). Claude's thinking streams as a summary
                    //   while it thinks (with thinking 124 tok/s, without 155, Opus 5.5 over 1,691 calls), so it counts;
                    // - a count far below what streamed: not this call's usage (8 tokens reported for ~1,500 streamed).
                    let first = self.first_token.take();
                    let after = first.map_or(0.0, |f| self.now_ms - f);
                    let out = t.output as f64;
                    // a reply written out first and replayed afterwards (Mortera's Claude, 2026-11-30: the wait before the
                    // first piece grew with the reply, 2 s for 32 tokens to 67 s for 5,146, then all of it in 0.3-2.6 s at
                    // 400-5,300 tok/s): faster than 250 tok/s after a wait three times as long as the pieces took, or 20
                    // tokens and more in one piece. Its wait is not a first token's and its pace not a writing speed. A
                    // fast provider (1,000 tok/s after 0.3 s) waits less than its pieces take, so it is still timed
                    let wait = first.map(|f| f - self.retry_from.map_or(start, |r| r.max(start)));
                    // (reasoning a provider keeps back is not replayed: its wait is the model thinking, the first token's)
                    let kept_back = !self.model.starts_with("claude-") && self.call_est < 0.5 * out;
                    let replayed = !kept_back && (after > 0.0 && out / after > 0.25 && wait.is_some_and(|w| w >= 3.0 * after))
                        || (first.is_some() && after <= 0.0 && t.output >= 20);
                    let burst = after > 0.0 && out / after > 1.0 || replayed;
                    let measured = first.is_some() && t.output >= 20 && self.call_deltas >= 5 && after >= 500.0 && !burst && !kept_back
                        && self.call_est <= 2.0 * out + 50.0;
                    bill.timing = Some(self.calls.len());
                    self.calls.push(CallTime { ttft_ms: first.filter(|_| !burst).map(|f| f - self.retry_from.map_or(start, |r| r.max(start))).filter(|t| *t >= 0.0), gen_ms: if measured { after } else { 0.0 }, out: t.output,
                        total_ms: self.now_ms - start });
                }
                if let Some(last) = self.turn_usage.get_mut(row) {
                    *last = t;
                }
            }
            _ => {}
        }
    }

    /// A task event or the user's stop of one into the subagents (`subs`), on the wall clock where the event has no stamp.
    #[inline(never)]
    /// The first minutes of a `/build`: it reads, and sets its plan once it knows enough. Nothing said so, and the missing list
    /// looked like a fault (the user, 2026-12-31).
    pub fn planning(&self) -> bool {
        self.builds && self.built && self.plan.is_empty()
    }

    /// The plan as the agent has it now (`harness_plan`): how long each step took is counted here, from its first "doing" on.
    fn planned(&mut self, e: &Value, at_ms: f64) {
        let mut was = std::mem::take(&mut self.plan);
        if was.is_empty() { self.plan_subs = self.subs.len() }
        self.plan = e["steps"].as_array().into_iter().flatten().map(|v| {
            let text = v["text"].as_str().unwrap_or_default();
            let mut p = was.iter().position(|w| w.text == text).map_or_else(|| Step { text: text.into(), ..Default::default() }, |i| was.remove(i));
            p.status = match v["status"].as_str() { Some("doing") => "doing", Some("done") => "done", Some("dropped") => "dropped", _ => "todo" };
            match p.status {
                "doing" => { p.since.get_or_insert(at_ms); p.secs = None; }
                "done" if p.secs.is_none() => p.secs = p.since.map(|t| (at_ms - t).max(0.0) / 1000.0),
                _ => {}
            }
            p
        }).collect();
    }

    /// The subagent that works or worked last on the plan's step `i` (from 0).
    pub fn helper_at(&self, i: usize) -> Option<&crate::subagents::Sub> {
        self.subs.iter().skip(self.plan_subs).rev().find(|x| crate::team::step_of(&x.title) == Some(i + 1))
    }

    /// For the window: each step with the helper that works or worked on it, by the number its title begins with.
    pub fn plan_view(&self) -> Vec<Value> {
        self.plan.iter().enumerate().map(|(i, p)| {
            let by = self.helper_at(i).map(|x| x.id.as_str());
            json!({"text": p.text, "status": p.status, "by": by, "secs": p.secs.map(|s| (s * 10.0).round() / 10.0)})
        }).collect()
    }

    fn task_event(&mut self, e: &Value, at_ms: f64) {
        let w = self.wall_at(at_ms);
        crate::subagents::apply(&mut self.subs, e, self.blocks.len(), w, &self.cwd, !self.replaying);
    }

    /// A subagent the window shows: its transcript read on (a replay read none; lines claude wrote after its end come too),
    /// and its detail with its steps from `from` on. None for one not here.
    #[inline(never)]
    pub fn read_sub(&mut self, id: &str, from: usize) -> Option<Value> {
        let x = self.subs.iter_mut().find(|x| x.id == id)?;
        x.read();
        Some(x.detail(from))
    }

    /// The wall clock (Unix ms) at `at_ms` into the session: from its epoch where a call set it, else now.
    fn wall_at(&self, at_ms: f64) -> f64 {
        if self.epoch_ms > 0.0 { self.epoch_ms + at_ms } else { wall_ms() }
    }

    fn subagent(&mut self, parent: &str, e: &Value) {
        if e["type"] != "assistant" {
            return;
        }
        let calls: Vec<String> = e["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["type"] == "tool_use")
            .map(|c| {
                let i = &c["input"];
                let arg = ["file_path", "path", "pattern", "command", "description"].iter().find_map(|k| i[*k].as_str()).unwrap_or_default();
                format!("{} {}", c["name"].as_str().unwrap_or_default(), arg.lines().next().unwrap_or_default())
            })
            .collect();
        if let (Some(t), Some(last)) = (self.tool_mut(parent), calls.last().cloned()) {
            let n = t.sub.as_ref().map_or(0, |s| s.0) + calls.len();
            t.sub = Some((n, last));
        }
    }

    /// The last message and its block, when its turn ended without an answer (an error, a stop): what Retry sends again.
    /// The answer is the text after the turn's last step; text before it ("I'll check the config.", then a 529) is not one.
    /// A turn you stopped has none, whatever it wrote before the stop: its Retry asks again in place of the part (review 17:
    /// stopped one sentence in, Retry said there was nothing to retry and the button stayed).
    #[inline(never)]
    pub fn retryable(&self) -> Option<(usize, String)> {
        let p = self.blocks.iter().rposition(|b| matches!(b, Block::Prompt(_)))?;
        let after = &self.blocks[p + 1..];
        let failed = after.iter().any(|b| matches!(b, Block::Done(d) if !d.ok));
        let stopped = after.iter().any(|b| matches!(b, Block::Done(d) if d.stopped));
        let from = after.iter().rposition(|b| matches!(b, Block::Tool(_))).map_or(p + 1, |t| p + 2 + t);
        let answered = (from..self.blocks.len()).any(|i| matches!(&self.blocks[i], Block::Text { text, .. } if !text.trim().is_empty() && !self.hidden(i)));
        let Block::Prompt(text) = &self.blocks[p] else { return None };
        (failed && (stopped || !answered)).then(|| (p, text.clone()))
    }

    /// The block of the call the oldest permission question is about: the open call with the question's tool and input,
    /// then its tool alone, then the oldest open call (a question is asked in the calls' order).
    #[inline(never)]
    pub fn asked_call(&self) -> Option<usize> {
        let open = || self.blocks.iter().enumerate().filter_map(|(i, b)| match b {
            Block::Tool(x) if x.result.is_none() && x.done_ms.is_none() => Some((i, x)),
            _ => None,
        });
        let about = self.asked.front().and_then(|(tool, input)| open().find(|(_, x)| x.name == *tool && x.input == *input).or_else(|| open().find(|(_, x)| x.name == *tool)));
        about.or_else(|| open().next()).map(|(i, _)| i)
    }

    fn tool_mut(&mut self, id: &str) -> Option<&mut Tool> {
        match self.blocks.newest_mut(|b| matches!(b, Block::Tool(t) if t.id == id)) {
            Some(Block::Tool(t)) => Some(t),
            _ => None,
        }
    }
}

/// The router's line at a session's start: "lane small: sonnet-5-5 medium, lean profile (tiny repo, 5 tracked files),
/// escalates to Opus 5.5 high if tests fail" (the terminal says it as "started on …", ui::lane_notice).
#[inline(never)]
fn lane_text(e: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let up = e["escalate"].as_str().map_or(String::new(), |x| {
        let (m, effort) = x.split_once(' ').map_or((x, String::new()), |(m, e)| (m, format!(" {e}")));
        format!(", escalates to {}{effort} if tests fail", crate::ui::model_short(m))
    });
    let profile = e["profile"].as_str().filter(|p| !p.is_empty()).map_or(String::new(), |p| format!(", {p} profile"));
    format!("lane {}: {} {}{profile} ({}){up}", s(&e["lane"]), s(&e["model"]).trim_start_matches("claude-"), s(&e["effort"]), s(&e["reason"]))
}

/// Text from the model made safe to show in a permission question: control characters (terminal escapes, carriage
/// returns that could overwrite what is shown) become visible, line breaks become ⏎, and a cut says how much is hidden.
pub fn shown(text: &str, max: usize) -> String {
    let clean: String = text
        .chars()
        .map(|c| match c {
            '\n' => '⏎',
            '\t' => ' ',
            c if c.is_control() || invisible(c) => '�',
            c => c,
        })
        .collect();
    let n = clean.chars().count();
    if n <= max { clean } else { format!("{}… (+{} chars)", clean.chars().take(max).collect::<String>(), n - max) }
}

/// Characters that change how text around them looks without showing themselves: bidirectional overrides (which can
/// make "rm" read as "mr"), zero-width characters, line and paragraph separators, the soft hyphen, the fillers that draw
/// as nothing, and the tag and selector characters a hidden text can be written in.
pub fn invisible(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{34F}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180D}' | '\u{180F}' | '\u{3164}' | '\u{FFA0}' | '\u{1D173}'..='\u{1D17A}' | '\u{E0000}'..='\u{E0FFF}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{2028}' | '\u{2029}' | '\u{FEFF}' | '\u{061C}' | '\u{180E}')
}

/// A permission mode's name in tazuna's words as `Live::set_mode` takes it: claude's name, or tazuna's own auto and
/// review. None: no such mode.
pub fn mode_from(name: &str) -> Option<&'static str> {
    Some(match name {
        "auto" => "auto",
        "full" => "bypassPermissions",
        "ask" => "default",
        "edits" => "acceptEdits",
        "review" => "review",
        "plan" => "plan",
        _ => return None,
    })
}

/// claude's permission mode names in tazuna's words.
pub fn mode_name(m: &str) -> &str {
    match m {
        "bypassPermissions" => "full",
        "default" => "ask",
        "acceptEdits" => "edits",
        "plan" => "plan",
        other => other,
    }
}

/// claude's error for a login that is missing, expired or revoked, in the window's words; the terminal leaves out the
/// window's parts (ui::block_lines). claude's own says "Please run /login", which in tazuna saves API keys (review 12).
pub const CLAUDE_NOT_SIGNED_IN: &str = "Claude Code isn't signed in. Run `claude auth login` in a terminal (or Settings → Providers → Claude), then Retry.";

/// claude's texts for that (its CLI 2.1.330): "Not logged in · Please run /login", "Login expired · Please run /login",
/// "OAuth token revoked · Please run /login", "Session expired. Please run /login to sign in again.", "Failed to
/// authenticate: OAuth session expired and could not be refreshed", "Please run /login · API Error: 401 …"; its CLI
/// 2.1.332: "Failed to authenticate: this login reached its time limit and cannot be renewed. Run `claude auth login` …".
#[inline(never)]
fn claude_login_error(text: &str) -> bool {
    ["Please run /login", "run /login to sign in", "Not logged in", "OAuth session expired", "OAuth token revoked", "OAuth token has expired", "login reached its time limit",
        "Run `claude auth login`"].iter().any(|p| text.contains(p))
}

/// claude refusing an API key its organization doesn't allow: being signed in is not what is wrong.
const CLAUDE_KEY_REFUSED: &str = "Your organization doesn't allow API keys for Claude Code. Unset ANTHROPIC_API_KEY, then run `claude auth login` in a terminal.";

/// What claude (its CLI 2.1.354) says of a turn it could not run, without its codes, its JSON and the commands only its own
/// screen has; None: as it says it.
fn claude_refusal(text: &str) -> Option<(String, Option<Need>)> {
    if text.contains("disabled API key authentication") {
        return Some((CLAUDE_KEY_REFUSED.into(), Some(Need::Claude)));
    }
    if claude_login_error(text) {
        return Some((CLAUDE_NOT_SIGNED_IN.into(), Some(Need::Claude)));
    }
    if text.contains("Credit balance is too low") {
        return Some(("the Anthropic API account claude pays with has no balance left".into(), None));
    }
    // (a certificate or a proxy says so after a colon, and stays)
    let net = text.split_once("Unable to connect to API").map(|(_, rest)| rest.trim()).filter(|rest| !rest.starts_with(':'));
    if let Some(rest) = net.or(text.contains("Connection error.").then_some("")) {
        let code = rest.strip_prefix('(').and_then(|c| c.split_once(')')).map_or(String::new(), |(c, _)| format!(" ({c})"));
        return Some((format!("can't reach Claude: check your internet connection{code}"), None));
    }
    if let Some(rest) = text.trim().strip_prefix("API Error: ") {
        let code: Option<u16> = rest.get(..3).and_then(|c| c.parse().ok());
        let body = rest.get(4..).unwrap_or_default().trim();
        let v: Value = serde_json::from_str(body).unwrap_or_default();
        let said = v["error"]["message"].as_str().unwrap_or(if body.starts_with(['{', '<']) { "" } else { body });
        return code.map(|c| (match c {
            529 => "Claude is overloaded: try again in a moment".into(),
            _ if said.is_empty() => format!("Claude failed (HTTP {c})"),
            500.. => format!("Claude failed (HTTP {c}: {})", shown(said, 200)),
            _ => format!("Claude refused this (HTTP {c}: {})", shown(said, 200)),
        }, None));
    }
    // the commands of claude's own screen, the one for its credits by where it is
    let mine = text.split("Run /model to").next().unwrap_or_default().trim().replace(" · /usage-credits to ", ": `/usage-credits` in claude to ").replace(" · ", ", ");
    (mine != text.trim()).then(|| (plain_start(&mine), None))
}

/// Whether a text is the marker with which a chat hands its message to the agent, or may still become it.
pub fn may_hand_off(text: &str, live: bool) -> bool {
    let t = text.trim_start();
    t.starts_with(crate::live::HANDOFF) || (live && !t.is_empty() && crate::live::HANDOFF.starts_with(t))
}

/// A provider's answer in an error ("[provider error: HTTP 401: Unauthorized (x_y)]"): its status and its own words, without
/// the codes after them.
fn http_said(text: &str) -> Option<(u16, String)> {
    let rest = text.split("HTTP ").nth(1)?;
    let code = rest.get(..3)?.parse().ok()?;
    let said = rest[3..].trim_start_matches(':').trim().trim_end_matches(']').trim_end();
    let codes = |c: &str| c.strip_suffix(')').is_some_and(|c| c.split(", ").all(|w| w.contains('_') && w.bytes().all(|b| b == b'_' || b.is_ascii_lowercase() || b.is_ascii_digit())));
    let said = said.rsplit_once(" (").filter(|(_, c)| codes(c)).map_or(said, |(a, _)| a);
    Some((code, if said.starts_with(['{', '<']) { String::new() } else { shown(said, 200) }))
}

/// How no way to the provider says so (ureq's and the system's words).
const OFFLINE: [&str; 5] = ["failed to lookup address", "network is unreachable", "no route to host", "connection refused", "network is down"];

/// Whether an error says that nothing could be reached, not that something answered.
pub fn offline(text: &str) -> bool {
    let low = text.to_lowercase();
    OFFLINE.iter().any(|w| low.contains(w))
}

/// The same without the provider's own words: for a line with little room.
pub fn refused_shortly(text: &str) -> Option<String> {
    refusal(text).map(|(t, _)| t.split(" (HTTP ").next().unwrap_or(&t).to_string())
}

/// A provider's usual refusals in plain words, with its own beside them, and what would set it right.
fn refusal(result: &str) -> Option<(String, Option<Need>)> {
    let (status, said) = http_said(result).map_or((0, String::new()), |(c, m)| (c, m));
    let low = result.to_lowercase();
    let has = |what: &[&str]| what.iter().any(|w| low.contains(w));
    let with = |what: &str| match (status, said.as_str()) {
        (0, _) => what.to_string(),
        (c, "") => format!("{what} (HTTP {c})"),
        (c, m) => format!("{what} (HTTP {c}: {m})"),
    };
    Some(match status {
        _ if has(&["content_policy_violation"]) => ("the provider's content filter refused this message (its policy, not tazuna's); another provider or other words may go through".into(), None),
        // a model server's own words say what to do
        _ if has(&["model server ", "plan usage limit reached"]) => (plain_start(result), None),
        _ if has(&["sign in again", "not signed in to", "sign out and in again"]) => (plain_start(result), Some(Need::SignIn)),
        402 => (with("the provider account has no balance left"), Some(Need::Balance)),
        _ if has(&["insufficient_quota", "insufficient balance", "credit balance is too low", "requires more credits"]) => (with("the provider account has no balance left"), Some(Need::Balance)),
        401 => (with("the provider refused the key"), Some(Need::Key)),
        404 => (with("the provider doesn't serve this model, or not to this account"), None),
        _ if has(&["model_not_found"]) => (with("the provider doesn't serve this model, or not to this account"), None),
        // (its free models share one allowance: no other of them runs before it is new)
        _ if has(&["free-models-per-day"]) => (with("the provider's free requests for today are used up"), None),
        429 => (with("the provider is rate limiting this model: try again in a moment"), None),
        _ if has(&["rate_limit"]) => (with("the provider is rate limiting this model: try again in a moment"), None),
        500.. => (with("the provider failed"), None),
        400.. => (with("the provider refused this"), None),
        _ if offline(result) => ("can't reach the provider: check your internet connection".into(), None),
        _ => return None,
    })
}

/// A sentence about "the provider" with its name in it, where it has one: a conversation can have a dozen of them behind it,
/// and the error named none (review 55).
fn named(text: &str, who: Option<&str>) -> String {
    let Some(who) = who else { return text.to_string() };
    match text.contains("the provider account") {
        true => text.replacen("the provider account", &format!("the {who} account"), 1),
        false => text.replacen("the provider", who, 1),
    }
}

/// An error's start, without the brackets and the name the own loop puts around it.
fn plain_start(text: &str) -> String {
    text.trim().trim_start_matches('[').trim_end_matches(']').chars().take(300).collect::<String>().replacen("provider error: Model server", "Model server", 1)
}

/// A failed turn's reason in a line: known provider refusals in plain words, anything else cut to its start.
pub fn failure_reason(result: &str) -> String {
    refusal(result).map_or_else(|| plain_start(result), |r| r.0)
}

/// The worktree claude keeps the session in, from a refusal ("This session is isolated in the worktree <path>, but this
/// command …", "… <path>. Edit the worktree copy …") or EnterWorktree's result ("Entered worktree at “<path>” on …").
fn isolated_in(text: &str) -> Option<String> {
    if let Some((_, rest)) = text.split_once("is isolated in the worktree ") {
        let end = [", but ", ". "].iter().filter_map(|m| rest.find(m)).min().unwrap_or(rest.len());
        return Some(rest[..end].trim().trim_end_matches('.').to_string()).filter(|p| !p.is_empty());
    }
    text.strip_prefix("Entered worktree at “")?.split_once('”').map(|(p, _)| p.to_string())
}

/// How a connection that broke says so (ureq's and the system's words: "io: Peer disconnected").
const BROKEN: [&str; 7] = ["peer disconnected", "connection reset", "broken pipe", "unexpected end of file", "unexpectedeof", "connection aborted", "connection closed"];

/// What a permission question was about, after its tool in the line that says how it was answered: ": go test ./...", ":
/// src/main.rs"; "" for a tool with no one thing to name.
fn asked_what(tool: &str, input: &Value, cwd: &str) -> String {
    let what = match crate::ui::short_name(tool) {
        "ExitPlanMode" | "AskUserQuestion" => return String::new(),
        "bash" | "PowerShell" => {
            let cmd = crate::ui::strip_cd(input["command"].as_str().unwrap_or_default().trim(), cwd);
            let first = cmd.lines().next().unwrap_or_default();
            if first.len() < cmd.len() { format!("{first} …") } else { first.to_string() }
        }
        _ => {
            let w = ["file_path", "path", "url", "query", "pattern"].iter().find_map(|k| input[*k].as_str()).unwrap_or_default();
            w.strip_prefix(cwd).and_then(|p| p.strip_prefix('/')).filter(|_| !cwd.is_empty()).unwrap_or(w).to_string()
        }
    };
    if what.is_empty() { String::new() } else { format!(": {}", shown(&what, 80)) }
}

/// claude's `api_retry` in words, and what it reported, for the opened block (its fields: "Handle API retries" in Claude
/// Code's docs for `claude -p`).
fn claude_retry_words(e: &Value) -> (String, String) {
    let (status, kind) = (e["error_status"].as_u64(), e["error"].as_str().unwrap_or("unknown"));
    let http = status.map_or(String::new(), |c| format!(" (HTTP {c})"));
    let why = match kind {
        _ if e["usage_limit"].is_object() => match e["usage_limit"]["rate_limit_type"].as_str().unwrap_or_default() {
            t if t.starts_with("five_hour") => "your Claude plan's 5-hour limit is reached".to_string(),
            t if t.starts_with("seven_day") => "your Claude plan's weekly limit is reached".to_string(),
            _ => "your Claude plan's limit is reached".to_string(),
        },
        "rate_limit" => "Claude is rate limiting this model".into(),
        "overloaded" => "Claude is overloaded".into(),
        "authentication_failed" | "oauth_org_not_allowed" | "cloud_credential_error" => format!("Claude refused the sign-in{http}"),
        "account_on_hold" | "billing_error" => format!("Claude refused the account's billing{http}"),
        "model_not_found" => "Claude does not know this model".into(),
        _ => match (status, e["no_response"]["waited_ms"].as_f64()) {
            (None, Some(ms)) => format!("Claude did not answer in {}", crate::ui::wait_str(ms / 1000.0)),
            (None, None) => "the connection to Claude failed".into(),
            (Some(429), _) => "Claude is rate limiting this model".into(),
            (Some(529), _) => "Claude is overloaded".into(),
            (Some(c), _) => format!("Claude failed (HTTP {c})"),
        },
    };
    let raw = match status {
        Some(c) => format!("HTTP {c}, {}", kind.replace('_', " ")),
        None => format!("no HTTP response, {}", kind.replace('_', " ")),
    };
    (why, raw)
}

fn retry_words(why: &str) -> String {
    let status = why.split("HTTP ").nth(1).and_then(|r| r.get(..3)).and_then(|c| c.parse::<u16>().ok());
    match status {
        _ if why.contains("free-models-per-day") => failure_reason(why),
        Some(429) => "the provider is rate limiting this model".into(),
        Some(c @ 500..) => format!("the provider failed (HTTP {c})"),
        _ if why.contains("timeout") || why.contains("timed out") => "the provider did not answer in time".into(),
        _ if why == crate::engine::CUT_OFF || BROKEN.iter().any(|b| why.to_lowercase().contains(b)) => "the connection to the provider broke off".into(),
        _ => failure_reason(why),
    }
}

/// The last line of a command's output when it says the command failed: "[exit 1]", "[timed out after 120s; …]" (the
/// lean tool server ends a failed command's output with one).
pub fn exit_line(output: &str) -> Option<&str> {
    output.trim_end().lines().last().filter(|l| l.starts_with("[exit ") || l.starts_with("[timed out after "))
}

/// 250 random events of a conversation, whatever a run may send, in whatever order; `then` after each (the event's number,
/// and more of the same dice).
#[cfg(test)]
pub fn random_run(seed: u64, mut then: impl FnMut(&mut Session, usize, &mut dyn FnMut(u64) -> u64)) {
    let st = |e: Value| json!({"type": "stream_event", "event": e, "parent_tool_use_id": null});
    let text = |t: &str| st(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": t}}));
    let kinds = ["harness_info", "harness_notice"];
    let notes = ["answered as a chat", "answered by the agent: needs it", "HTTP 500: boom"];
    let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mut roll = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    let mut s = Session::new("", "high");
    if seed % 3 == 0 {
        s.apply(&json!({"type": "harness_profile", "profile": "chat"}), 0.0);
    }
    for k in 0..250 {
        let (t, id) = (k as f64 * 10.0, format!("t{}", roll(12)));
        let u = json!({"input_tokens": 9, "cache_read_input_tokens": roll(9000), "output_tokens": roll(400), "output_tokens_details": {"thinking_tokens": roll(50)}});
        let e = match roll(43) {
            0..=2 => json!({"type": "harness_user", "text": format!("message {}", roll(4))}),
            3 => json!({"type": "harness_user", "text": format!("queued {k}"), "queued": true}),
            4..=7 => st(json!({"type": "message_start", "message": {"id": format!("m{k}"), "usage": {}}})),
            8..=9 => st(json!({"type": "content_block_start", "content_block": {"type": "text"}})),
            10..=15 => text(["Some words. ", "\n\nMore of it.", "<think>first", "</think>then", crate::live::HANDOFF, "The check passes.\n\nThe answer."][roll(6) as usize]),
            16 => st(json!({"type": "content_block_start", "content_block": {"type": "thinking"}})),
            17 => st(json!({"type": "content_block_delta", "delta": {"type": "thinking_delta", "thinking": "a thought "}})),
            18 => json!({"type": "reasoning", "text": "a thought about it"}),
            19..=21 => json!({"type": "assistant", "message": {"id": format!("m{k}"), "content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": "ls"}}]}}),
            22..=24 => json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "ok", "is_error": roll(4) == 0}]}}),
            25..=26 => st(json!({"type": "message_delta", "usage": u, "tazuna_cost": roll(9) as f64 / 100.0})),
            27..=28 => st(json!({"type": "message_stop"})),
            29..=30 => json!({"type": "result", "subtype": "success", "is_error": roll(4) == 0, "result": "done", "total_cost_usd": k as f64 / 100.0, "duration_ms": 9}),
            31 => json!({"type": kinds[usize::from(roll(4) == 0)], "text": notes[roll(3) as usize], "error": roll(2) == 0}),
            32 => json!({"type": "system", "subtype": "call_retry", "message": "HTTP 429: busy", "delay_s": 2, "model_call": true}),
            33 => json!({"type": "harness_verify_start", "cmd": "make"}),
            34 => json!({"type": "harness_verify_done", "ok": roll(2) == 0, "secs": 1.0, "output": "x", "round": 1}),
            35 => json!({"type": "harness_verify_feedback", "round": 1, "max": 2}),
            36 => json!({"type": "harness_undone", "turn": 0}),
            37 => json!({"type": "harness_process_end"}),
            38 => json!({"type": "harness_handoff", "text": "answered by the agent: needs it", "message": "message 1"}),
            39 => json!({"type": "harness_mode", "mode": "ask"}),
            40 => json!({"type": "harness_retry"}),
            // a chat's answer that is the marker: what comes later in its turn hides it or shows it
            41 => {
                s.apply(&st(json!({"type": "message_start", "message": {"id": format!("m{k}"), "usage": {}}})), t);
                s.apply(&st(json!({"type": "content_block_start", "content_block": {"type": "text"}})), t);
                text(crate::live::HANDOFF)
            }
            _ => json!({"type": "harness_interrupt"}),
        };
        s.apply(&e, t);
        then(&mut s, k, &mut roll);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An edit's two texts side by side: each line of either once and in order, only equal lines beside each other, what
    /// went before what came, and as few of both as can be (counted here by hand).
    #[test]
    fn an_edits_lines_stand_beside_each_other() {
        let lines = |t: &'static str| t.split_whitespace().collect::<Vec<_>>();
        for (old, new, added, removed) in [("", "", 0, 0), ("a", "", 0, 1), ("", "a b", 2, 0), ("a b c", "a b c", 0, 0), ("a b c d", "x b c y", 2, 2), ("a b c", "c a b", 1, 1),
            ("a a b", "a b b", 1, 1), ("a x b x c", "x a x c x", 2, 2), ("p a b q", "p q", 0, 2), ("a b c a b b a", "c b a b a c", 2, 3)] {
            let (o, n) = (lines(old), lines(new));
            let d = line_diff(&o, &n);
            assert_eq!(d.iter().filter_map(|x| x.0).collect::<Vec<_>>(), (0..o.len()).collect::<Vec<_>>(), "{old} > {new}: {d:?}");
            assert_eq!(d.iter().filter_map(|x| x.1).collect::<Vec<_>>(), (0..n.len()).collect::<Vec<_>>(), "{old} > {new}: {d:?}");
            assert!(d.iter().all(|x| !matches!(x, (Some(a), Some(b)) if o[*a] != n[*b])), "{old} > {new}: {d:?}");
            assert!(d.windows(2).all(|w| !(w[0].0.is_none() && w[1].1.is_none())), "what went stands first: {old} > {new}: {d:?}");
            assert_eq!(change_counts(&o.join("\n"), &n.join("\n")), (added, removed), "{old} > {new}: {d:?}");
        }
        // two texts too long to compare line by line: what they share at their ends still counts as kept
        let long = |c: char| format!("top\n{}same\n{}end", format!("{c}\n").repeat(400), format!("{c}\n").repeat(400));
        assert_eq!(change_counts(&long('a'), &long('b')), (801, 801));
    }

    #[test]
    fn only_tazunas_own_tools_lose_their_prefix() {
        for (name, own) in [("mcp__lean__bash", "bash"), ("mcp__tazuna_history__earlier", "earlier"), ("mcp__tazuna_window__browser", "browser"), ("mcp__github__search", "mcp__github__search"), ("mcp__leaner__bash", "mcp__leaner__bash"), ("Bash", "Bash"), ("mcp__lean", "mcp__lean")] {
            assert_eq!(own_name(name), own);
        }
    }

    /// A call that streamed a little, failed and was tried again: its time to first token counts from the new try's
    /// first token, never from the failed try's (that came out negative and drew the chart far below its card).
    #[test]
    fn a_retried_call_times_its_first_token_from_the_new_try() {
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "harness_user", "text": "hi"}), 0.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start", "tazuna_request_start": true}}), 1000.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": "par"}}}), 1500.0);
        s.apply(&json!({"type": "system", "subtype": "call_retry", "message": "stream cut, trying again in 8s"}), 2000.0);
        assert!(s.first_token.is_none(), "the failed try's first token is gone");
        s.apply(&json!({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": "hello"}}}), 13000.0);
        assert_eq!(s.first_token, Some(13000.0));
    }

    /// What a closed or crashed tazuna had not sent comes back when its recording is replayed: what it said it left, else the
    /// messages still queued; one sent after that has made it old.
    #[test]
    fn a_replayed_recording_gives_back_what_was_not_sent() {
        let user = |text: &str, queued: bool| if queued { json!({"type": "harness_user", "text": text, "queued": true}) } else { json!({"type": "harness_user", "text": text}) };
        let mut s = Session::new("", "medium");
        s.apply(&user("one", false), 0.0);
        s.apply(&user("two", true), 1.0);
        s.apply(&user("three", true), 2.0);
        s.process_gone();
        assert_eq!(s.unsent, ["two", "three"], "a crash");
        assert!(s.queued.is_empty(), "nothing is drawn as waiting for a process that is gone");
        let mut s = Session::new("", "medium");
        s.apply(&user("one", false), 0.0);
        s.apply(&json!({"type": "harness_left", "unsent": ["two", "half typed"]}), 1.0);
        s.process_gone();
        assert_eq!(s.unsent, ["two", "half typed"], "closed in order");
        s.apply(&user("two, half typed", false), 2.0);
        assert!(s.unsent.is_empty(), "sent since");
        // the message at work, where nothing of an answer came: left in order, and a recording that just ends
        let left = json!({"type": "harness_left", "unsent": [], "unanswered": "one"});
        let end = json!({"type": "harness_process_end"});
        let word = json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Well"}]}});
        let after = |es: &[&serde_json::Value]| {
            let mut s = Session::new("", "medium");
            s.apply(&user("one", false), 0.0);
            es.iter().for_each(|e| s.apply(e, 1.0));
            s.process_gone();
            s
        };
        assert_eq!(after(&[&left, &end]).unanswered.as_deref(), Some("one"));
        let mut cut = after(&[&end]);
        assert!(cut.unanswered.as_deref() == Some("one") && matches!(cut.blocks.last(), Some(Block::Done(d)) if d.cut && !d.stopped));
        assert!(after(&[&word, &end]).unanswered.is_none() && after(&[&word, &left, &end]).unanswered.is_none(), "it had begun");
        // open in another window that works on it: that one's, and no end of it here
        cut.at_work_elsewhere();
        assert!(cut.unanswered.is_none() && matches!(cut.blocks[..], [Block::Prompt(_)]));
        cut.taken_back("one");
        assert!(cut.blocks.is_empty());
    }

    /// A mode change after the reply: claude reports it as a status with nothing in it, which left the finished session
    /// "working" (the next message queued behind nothing, Stop on screen; 2026-11-30). A status with something in it
    /// (requesting, compacting) still means a turn.
    #[test]
    fn an_empty_status_after_the_turn_is_no_new_turn() {
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "harness_user", "text": "hi"}), 0.0);
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": false, "num_turns": 1}), 10.0);
        assert!(matches!(s.activity, Activity::Done));
        s.apply(&json!({"type": "harness_mode", "mode": "bypassPermissions"}), 20.0);
        s.apply(&json!({"type": "system", "subtype": "status", "status": null, "permissionMode": "bypassPermissions"}), 21.0);
        assert!(matches!(s.activity, Activity::Done), "still done: {:?}", s.activity);
        s.apply(&json!({"type": "system", "subtype": "status", "status": "compacting"}), 30.0);
        assert!(matches!(s.activity, Activity::Waiting), "a /compact is work");
    }

    /// A compaction as claude streams it (the shapes of a recorded /compact, 2026-12-01: `compacting` every ~30 s, then
    /// `compact_result`, init, the boundary, the summary as a user message, a result with no turns): the view says it is
    /// compacting from the first status (one start, not moved by the repeats) until `compact_result`, and the turn's done
    /// block says its cost went into compacting. Claude's own compaction mid-turn is the same; a failed one is said in
    /// words; a mode change during it does not end it; the next turn is no compaction.
    #[test]
    fn a_compaction_shows_while_it_runs_and_marks_its_turn() {
        let mut s = Session::new("", "medium");
        let init = json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "session_id": "a", "slash_commands": ["compact"]});
        s.apply(&init, 0.0);
        s.apply(&json!({"type": "harness_user", "text": "fix it"}), 10.0);
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": false, "num_turns": 3, "total_cost_usd": 14.81}), 20.0);
        let status = |st: Value| json!({"type": "system", "subtype": "status", "status": st, "session_id": "a"});
        s.apply(&json!({"type": "harness_user", "text": "/compact"}), 1000.0);
        s.apply(&json!({"type": "command_lifecycle", "command_uuid": "c", "state": "queued"}), 1043.0);
        s.apply(&json!({"type": "command_lifecycle", "command_uuid": "c", "state": "started"}), 1043.0);
        s.apply(&status(json!("compacting")), 1043.0);
        let v = s.view();
        let since = v["compacting_since"].as_u64().unwrap();
        assert!(v["compacting"] == true && matches!(s.activity, Activity::Waiting), "{}", v["activity"]);
        assert!((since as f64 - wall_ms()).abs() < 5000.0, "its start on the wall clock: {since}");
        s.apply(&status(json!("compacting")), 31_030.0);
        s.apply(&json!({"type": "system", "subtype": "status", "status": null, "permissionMode": "acceptEdits"}), 45_000.0);
        s.apply(&status(json!("compacting")), 61_040.0);
        assert_eq!((s.view()["compacting"].as_bool(), s.view()["compacting_since"].as_u64()), (Some(true), Some(since)), "one start, kept through a mode change");
        s.apply(&json!({"type": "system", "subtype": "status", "status": null, "compact_result": "success", "session_id": "a"}), 63_110.0);
        assert!(s.view()["compacting"] == false && s.view()["compacting_since"].is_null(), "over at its result");
        s.apply(&init, 63_150.0);
        s.apply(&json!({"type": "system", "subtype": "compact_boundary", "compact_metadata": {"trigger": "manual", "pre_tokens": 912_336, "post_tokens": 17_729, "duration_ms": 61_826}}), 63_154.0);
        s.apply(&json!({"type": "user", "message": {"role": "user", "content": "This session is being continued from a previous conversation. Summary: ..."}}), 63_155.0);
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": false, "duration_api_ms": 0, "num_turns": 0, "total_cost_usd": 15.154}), 63_156.0);
        s.apply(&json!({"type": "command_lifecycle", "command_uuid": "c", "state": "completed"}), 63_300.0);
        let v = s.view();
        let blocks = v["blocks"].as_array().unwrap();
        let done = blocks.last().unwrap();
        assert!(blocks.iter().any(|b| b["text"] == "── context compacted: earlier turns are now a summary ──"), "{blocks:?}");
        assert_eq!((&done["kind"], &done["compaction"], done["run_cost"].as_f64().map(|c| (c * 1000.0).round())), (&json!("done"), &json!(true), Some(344.0)), "{done}");
        assert_eq!((v["compacting"].as_bool(), v["context"].as_u64(), s.activity), (Some(false), Some(17_729), Activity::Done));
        assert!(blocks.iter().filter(|b| b["kind"] == "done").count() == 2 && blocks[blocks.len() - 4]["compaction"].is_null(), "the turn before is none");
        // claude compacting by itself mid-turn (`compact_output_chars` on its statuses): the turn's done says so, the next none
        s.apply(&json!({"type": "harness_user", "text": "go on"}), 70_000.0);
        s.apply(&status(json!("requesting")), 70_100.0);
        s.apply(&json!({"type": "system", "subtype": "status", "status": "compacting", "compact_output_chars": 0}), 70_150.0);
        assert!(s.view()["compacting"] == true);
        s.apply(&json!({"type": "system", "subtype": "status", "status": "compacting", "compact_output_chars": 7492}), 100_000.0);
        s.apply(&json!({"type": "system", "subtype": "status", "status": null, "compact_result": "success"}), 162_000.0);
        s.apply(&json!({"type": "system", "subtype": "compact_boundary", "compact_metadata": {"trigger": "auto", "pre_tokens": 967_766, "post_tokens": 18_649}}), 162_010.0);
        assert!(s.view()["compacting"] == false && matches!(s.activity, Activity::Waiting), "the turn goes on");
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 163_000.0);
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": false, "num_turns": 2, "total_cost_usd": 16.0}), 170_000.0);
        assert_eq!(s.view()["blocks"].as_array().unwrap().last().unwrap()["compaction"], json!(true));
        s.apply(&json!({"type": "harness_user", "text": "thanks"}), 180_000.0);
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": false, "num_turns": 1, "total_cost_usd": 16.1}), 181_000.0);
        assert!(s.view()["blocks"].as_array().unwrap().last().unwrap()["compaction"].is_null(), "the next turn is no compaction");
        // a failed one: said plainly, the compacting state over, the turn still marked; a stop mid-compaction ends it too
        s.apply(&json!({"type": "harness_user", "text": "/compact"}), 200_000.0);
        s.apply(&status(json!("compacting")), 200_040.0);
        s.apply(&json!({"type": "system", "subtype": "status", "status": null, "compact_result": "failed", "compact_error": "Conversation too long. Press esc twice to go up a few messages and try again."}), 230_000.0);
        let v = s.view();
        let failed = v["blocks"].as_array().unwrap().last().unwrap().clone();
        assert_eq!((&failed["text"], &failed["error"], &v["compacting"]), (&json!("Compaction failed: Conversation too long. Press esc twice to go up a few messages and try again."), &json!(true), &json!(false)));
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": false, "num_turns": 0, "total_cost_usd": 16.2}), 230_010.0);
        assert_eq!(s.view()["blocks"].as_array().unwrap().last().unwrap()["compaction"], json!(true));
        s.apply(&json!({"type": "harness_user", "text": "/compact"}), 240_000.0);
        s.apply(&status(json!("compacting")), 240_040.0);
        s.apply(&json!({"type": "system", "subtype": "status", "status": null, "compact_result": "failed"}), 241_000.0);
        assert_eq!(s.view()["blocks"].as_array().unwrap().last().unwrap()["text"], json!("Compaction failed"), "no reason given: no colon");
        s.apply(&status(json!("compacting")), 242_000.0);
        s.apply(&json!({"type": "harness_interrupt"}), 243_000.0);
        s.apply(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "num_turns": 0, "total_cost_usd": 16.2}), 243_100.0);
        assert!(s.view()["compacting"] == false && s.compacting.is_none(), "a stop ends it");
    }

    /// The window's edit from a message cuts the transcript and the model calls made after it: the calls' receipts and
    /// token counts kept the cut part's, and the next run's receipt carried the cut run's spend (design review 13).
    #[test]
    fn a_cut_transcript_drops_the_calls_made_after_it() {
        let mut s = Session::new("", "medium");
        // a run: its message, one call with `out` output tokens, the process's running total cost at its end
        let run = |s: &mut Session, text: &str, out: u64, total: f64, at: f64| {
            s.apply(&json!({"type": "harness_user", "text": text}), at);
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), at + 1.0);
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 10, "output_tokens": out}}}), at + 2.0);
            s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": total}), at + 3.0);
        };
        run(&mut s, "first", 100, 0.10, 0.0);
        let cut = s.blocks.len();
        run(&mut s, "second", 200, 0.30, 10.0);
        assert_eq!((s.turn_usage.len(), s.calls.len(), s.calls_view(0).len()), (2, 2, 2));
        s.truncate(cut);
        assert_eq!((s.turn_usage.len(), s.call_blocks.len(), s.call_bill.len(), s.calls.len()), (1, 1, 1, 1));
        assert_eq!(s.calls_view(0)[0]["out"], 100, "the first call's figures stay");
        // the run after the cut: its own calls' tokens and cost, not the cut run's as well
        run(&mut s, "second, again", 50, 0.35, 20.0);
        let Some(Block::Done(d)) = s.blocks.last() else { panic!("a Done") };
        assert_eq!((d.run_usage.output, d.run_usage.input), (50, 10));
        assert!((d.run_cost.unwrap() - 0.05).abs() < 1e-9, "{:?}", d.run_cost);
    }

    #[test]
    fn an_unfinished_call_does_not_take_the_next_calls_timing() {
        let mut s = Session::new("", "medium");
        let start = json!({"type": "stream_event", "event": {"type": "message_start"}});
        let end = json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"output_tokens": 30}}});
        s.apply(&json!({"type": "harness_user", "text": "first"}), 0.0);
        s.apply(&start, 100.0);
        s.apply(&json!({"type": "result", "subtype": "error_during_execution", "errors": ["timeout"]}), 500.0);
        let cut = s.blocks.len();
        s.apply(&json!({"type": "harness_user", "text": "second"}), 600.0);
        s.apply(&start, 700.0);
        s.apply(&end, 1100.0);
        let rows = s.calls_view(0);
        assert!(rows[0]["total_ms"].is_null());
        assert_eq!(rows[1]["total_ms"], 500.0);
        s.truncate(cut);
        assert_eq!(s.calls_view(0).len(), 1);
        assert!(s.calls.is_empty());
    }

    /// An edit is placed only in a regular file up to 4 MB: a device or a FIFO would never end the read (design review 13).
    #[test]
    #[cfg(unix)]
    fn an_edit_is_placed_only_in_a_regular_file() {
        let dir = std::env::temp_dir().join(format!("tazuna-locate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.rs"), "one\ntwo\nthree\n").unwrap();
        assert_eq!(locate(&dir.join("a.rs"), "two"), Some((2, Some("one".into()), Some("three".into()))));
        let fifo = dir.join("pipe");
        let _ = std::process::Command::new("mkfifo").arg(&fifo).status();
        assert_eq!((locate(std::path::Path::new("/dev/zero"), "x"), locate(&fifo, "x"), locate(&dir, "x")), (None, None, None), "returns at once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every recorded call of every model, replayed through this code: the speed it shows against output over the time
    /// after the first token, and calls no real model could make (over 1,500 tok/s, or under 2). Reads the user's
    /// recordings: `cargo test --release audit_speeds -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn audit_speeds() {
        let dir = crate::platform::home().unwrap().join(".local/share/tazuna/sessions");
        // model -> (calls, shown out, shown ms, formula out, formula ms, kept-back calls, burst calls, odd calls)
        let mut by: std::collections::BTreeMap<String, (u32, u64, f64, u64, f64, u32, u32, Vec<String>)> = Default::default();
        for f in std::fs::read_dir(&dir).unwrap().flatten() {
            let Ok(text) = crate::rec::read(&f.path()) else { continue };
            let mut s = Session::new("", "medium");
            for l in text.lines() {
                let Ok(d) = serde_json::from_str::<Value>(l) else { continue };
                let (t, e) = (d["t"].as_f64().unwrap_or(0.0), &d["e"]);
                let before = (s.call_start, s.first_token, s.call_est, s.calls.len());
                s.apply(e, t);
                if s.calls.len() > before.3 {
                    let c = *s.calls.last().unwrap();
                    let (Some(start), first) = (before.0, before.1) else { continue };
                    let m = by.entry(s.model.clone()).or_default();
                    m.0 += 1;
                    if c.out == 0 || c.gen_ms <= 0.0 {
                        continue;
                    }
                    (m.1, m.2) = (m.1 + c.out, m.2 + c.gen_ms);
                    let after_first = first.map(|f| t - f);
                    if let Some(g) = after_first.filter(|g| *g > 0.0) {
                        (m.3, m.4) = (m.3 + c.out, m.4 + g);
                    }
                    let kept = first.is_some() && (c.gen_ms - (t - start)).abs() < 1.0 && c.ttft_ms.is_some();
                    let burst = first.is_some() && c.ttft_ms.is_none();
                    m.5 += kept as u32;
                    m.6 += burst as u32;
                    let shown = c.out as f64 / c.gen_ms * 1000.0;
                    if (shown > 1500.0 || shown < 2.0) && m.7.len() < 3 {
                        m.7.push(format!("{} tok/{:.1}s={shown:.0} (first after {:.1}s, streamed ~{:.0})", c.out, c.gen_ms / 1000.0,
                            first.map_or(f64::NAN, |f| (f - start) / 1000.0), before.2));
                    }
                }
            }
        }
        println!("{:<44} {:>6} {:>9} {:>9} {:>6} {:>6}  odd", "model", "calls", "shown", "formula", "kept", "burst");
        for (model, m) in &by {
            let rate = |o: u64, ms: f64| if ms > 0.0 { format!("{:.0}", o as f64 / ms * 1000.0) } else { "-".into() };
            println!("{:<44} {:>6} {:>9} {:>9} {:>6} {:>6}  {}", model.chars().take(44).collect::<String>(), m.0, rate(m.1, m.2), rate(m.3, m.4), m.5, m.6, m.7.join(" | "));
        }
    }

    #[test]
    fn permission_text_cannot_hide_anything() {
        assert_eq!(shown("ls\nrm -rf ~", 100), "ls⏎rm -rf ~");
        assert_eq!(shown("ok\u{1b}[2K\rfake", 100), "ok�[2K�fake");
        assert_eq!(shown(&"x".repeat(10), 4), "xxxx… (+6 chars)");
        assert_eq!(shown("echo hi\u{202E}fr- mr", 100), "echo hi�fr- mr", "a right-to-left override cannot reverse what is shown");
        assert_eq!(shown("a\u{200B}b\u{2028}c", 100), "a�b�c");
        assert_eq!(shown("rm\u{3164}-\u{AD}rf\u{E0061}", 100), "rm�-�rf�", "fillers, the soft hyphen and tags");
        assert_eq!(shown("naïve – 日本語 한국어 ❤\u{FE0F}", 100), "naïve – 日本語 한국어 ❤\u{FE0F}", "text and an emoji stay");
    }

    #[test]
    fn a_call_cut_off_by_a_stop_ends_with_the_run() {
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "done", "name": "Bash", "input": {"command": "x"}}]}}), 1000.0);
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "done", "content": "ok", "is_error": false}]}}), 2000.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "content_block_start", "content_block": {"type": "tool_use", "id": "cut", "name": "Agent"}}}), 3000.0);
        let state = |s: &Session| -> Vec<(bool, bool, Option<f64>)> { s.view()["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "tool")
            .map(|b| (b["running"] == true, b["stopped"] == true, b["secs"].as_f64())).collect() };
        assert_eq!(state(&s), [(false, false, Some(1.0)), (true, false, None)], "before the stop it runs");
        s.apply(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": ""}), 4400.0);
        assert_eq!(state(&s), [(false, false, Some(1.0)), (false, true, Some(1.4))], "the run ended: the open call ends with it, as stopped, at its 1.4 s");
    }

    #[test]
    fn a_failed_command_and_a_call_given_up_read_as_failures() {
        let mut s = Session::new("", "medium");
        let run = |s: &mut Session, id: &str, out: &str| {
            s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "bash", "input": {"command": "x"}}]}}), 1.0);
            s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": out, "is_error": false}]}}), 2.0);
        };
        run(&mut s, "c1", "cat: nope.txt: No such file or directory\n\n[exit 1]");
        run(&mut s, "c2", "the log says [exit 1] somewhere\nok");
        let errors: Vec<bool> = s.blocks.iter().filter_map(|b| if let Block::Tool(t) = b { Some(t.error) } else { None }).collect();
        assert_eq!(errors, [true, false], "the exit code on the output's last line decides");
        // the last try fails too: the retry block carries the end, no second error under it
        s.apply(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 503: down, trying again in 2s"}), 3.0);
        s.apply(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": "[provider error: HTTP 503: down]"}), 4.0);
        let n = s.blocks.len();
        let (Block::Retry(r), Block::Done(d)) = (&s.blocks[n - 2], &s.blocks[n - 1]) else { panic!() };
        assert!(r.gave_up && r.tries == 2 && r.next_ms.is_none() && !d.ok, "{} {}", r.why, r.tries);
    }

    /// Review 55: thirteen tries on a free model, and neither the retry nor the error said which provider it was.
    #[test]
    fn an_error_names_its_provider() {
        let retry = |s: &mut Session, chat: bool| s.apply(&json!({"type": "system", "subtype": "call_retry", "tazuna_chat": chat, "message": "HTTP 429: busy, trying again in 30s"}), 1.0);
        let end = |s: &mut Session, why: &str| s.apply(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": format!("[provider error: {why}]")}), 2.0);
        let said = |s: &Session| s.view()["blocks"].as_array().unwrap().iter().rev().find(|b| b["kind"] == "notice").unwrap()["text"].as_str().unwrap().to_string();
        let on = |who: Option<&str>| { let mut s = Session::new("", "medium"); s.apply(&json!({"type": "system", "subtype": "init", "model": "glm-5.3", "served_by": who}), 0.0); s };
        let mut s = on(Some("OpenRouter"));
        retry(&mut s, false);
        assert_eq!(said(&s), "OpenRouter is rate limiting this model: 1 try failed, trying again (HTTP 429: busy)");
        end(&mut s, "HTTP 429: busy");
        assert_eq!(said(&s), "OpenRouter is rate limiting this model: 2 tries failed (HTTP 429: busy)");
        for (why, want) in [("HTTP 401: Unauthorized", "Studio refused the key (HTTP 401: Unauthorized)"), ("HTTP 402: Pay first", "the Studio account has no balance left (HTTP 402: Pay first)"),
            ("io: failed to lookup address information", "can't reach Studio: check your internet connection"), ("HTTP 429: Rate limit exceeded: free-models-per-day (resets in 5h 12m)", "Studio's free requests for today are used up (HTTP 429: Rate limit exceeded: free-models-per-day (resets in 5h 12m))")] {
            let mut s = on(Some("Studio"));
            end(&mut s, why);
            assert_eq!(said(&s), want);
        }
        // an address without a name, and a router's chat answer on a provider of its own
        let mut s = on(None);
        end(&mut s, "HTTP 401: Unauthorized");
        assert_eq!(said(&s), "the provider refused the key (HTTP 401: Unauthorized)");
        let mut s = on(Some("OpenRouter"));
        retry(&mut s, true);
        assert!(said(&s).starts_with("the provider is rate limiting"), "{}", said(&s));
        // another model picked: until its own start names it
        s.apply(&json!({"type": "harness_switch", "model": "m", "effort": "low", "text": "now m"}), 3.0);
        assert_eq!(s.served_by, None);
    }

    #[test]
    fn own_loop_call_times_start_at_each_request() {
        let mut s = Session::new("", "medium");
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let start = ev(json!({"type": "message_start", "tazuna_request_start": true}));
        let token = ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "hello"}}));
        let end = ev(json!({"type": "message_delta", "usage": {"output_tokens": 80}}));
        s.apply(&json!({"type": "harness_user", "text": "go"}), 100.0);
        s.apply(&start, 3200.0);
        assert_eq!(s.in_flight(), Some((3200.0, None, 0.0)));
        s.apply(&token, 3600.0);
        s.apply(&end, 7000.0);
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "x", "content": "ok"}]}}), 7100.0);
        s.apply(&start, 7300.0);
        s.apply(&token, 8100.0);
        s.apply(&end, 11_500.0);
        assert_eq!(s.calls.iter().map(|c| (c.ttft_ms, c.total_ms)).collect::<Vec<_>>(), [(Some(400.0), 3800.0), (Some(800.0), 4200.0)]);
    }

    #[test]
    fn a_retry_tells_the_window_when_the_next_try_is() {
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        let wall = |s: &Session| s.view()["blocks"].as_array().unwrap().last().cloned().unwrap();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as f64;
        s.apply(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 429: busy, trying again in 30s"}), 1500.0);
        s.apply(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 429: busy, trying again in 60s"}), 2000.0);
        let b = wall(&s);
        assert_eq!((b["kind"].as_str(), b["error"].as_bool(), b["text"].as_str(), b["tries"].as_u64()),
            (Some("notice"), Some(false), Some("the provider is rate limiting this model: 2 tries failed, trying again (HTTP 429: busy)"), Some(2)));
        let at = b["retry_at"].as_f64().unwrap();
        assert!((at - (now + 60_000.0)).abs() < 5_000.0, "60 s from the try that failed, as Unix ms: {at} vs {now}");
        // answered: no next try to count down to
        s.apply(&json!({"type": "result", "subtype": "success", "result": "ok", "duration_ms": 3000}), 3000.0);
        let b = s.view()["blocks"].as_array().unwrap().iter().find(|b| b["text"].as_str().is_some_and(|t| t.contains("tries failed"))).cloned().unwrap();
        assert!(b.get("retry_at").is_none() && b["tries"] == 2, "{b}");
    }

    /// claude's own retries (`api_retry`): said as the own loop's are, one block, "thinking" no more through an outage
    /// (review 43); the half answer of the try that broke off goes, and the block ends once claude answers.
    #[test]
    fn claudes_retries_are_said_and_a_broken_off_half_goes() {
        let mut s = Session::new("", "medium");
        let retry = |n: u64, status: Value, kind: &str| json!({"type": "system", "subtype": "api_retry", "attempt": n, "max_retries": 10, "retry_delay_ms": 4000, "error_status": status, "error": kind});
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let last = |s: &Session| match s.blocks.last() { Some(Block::Retry(r)) => (r.why.clone(), r.tries, r.of, r.next_ms), b => panic!("{}", b.is_some()) };
        s.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        s.apply(&retry(1, json!(529), "overloaded"), 1000.0);
        assert_eq!(last(&s), ("Claude is overloaded".into(), 1, Some(11), Some(5000.0)));
        s.apply(&retry(2, json!(500), "server_error"), 6000.0);
        assert_eq!(last(&s), ("Claude failed (HTTP 500)".into(), 2, Some(11), Some(10_000.0)));
        assert!(s.retry_in(7000.0) == Some(3.0) && s.view()["blocks"][1]["of"] == 11);
        // the answer begins, breaks off, and starts over: its half is gone, once
        s.apply(&ev(json!({"type": "message_start"})), 11_000.0);
        assert!(s.retry_in(11_000.0).is_none(), "it answered");
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 11_100.0);
        s.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "half an"}})), 11_200.0);
        let none = json!({"type": "system", "subtype": "api_retry", "attempt": 1, "max_retries": 10, "retry_delay_ms": 0, "error_status": null, "error": "unknown", "no_response": {"waited_ms": 90_000}});
        s.apply(&none, 12_000.0);
        assert!(!s.blocks.iter().any(|b| matches!(b, Block::Text { .. })), "the half went");
        assert_eq!(last(&s).0, "Claude did not answer in 1 min 30 s");
        s.apply(&ev(json!({"type": "message_start"})), 13_000.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 13_100.0);
        s.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "whole"}})), 13_200.0);
        assert_eq!(s.blocks.iter().filter_map(|b| if let Block::Text { text, .. } = b { Some(text.as_str()) } else { None }).collect::<Vec<_>>(), ["whole"]);
        // given up: the block says so in its own words, the result's text is for the opened block
        s.apply(&retry(1, json!(529), "overloaded"), 14_000.0);
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": true, "result": "API Error: 529 {\"type\":\"error\"}"}), 15_000.0);
        let r = s.blocks.iter().rev().find_map(|b| if let Block::Retry(r) = b { Some(r) } else { None }).unwrap();
        assert!(r.gave_up && r.why == "Claude is overloaded" && r.raw.starts_with("API Error: 529"), "{} {}", r.why, r.raw);
        for (e, want) in [(json!({"error": "rate_limit", "error_status": 429}), "Claude is rate limiting this model"), (json!({"error": "authentication_failed", "error_status": 401}), "Claude refused the sign-in (HTTP 401)"),
            (json!({"error": "billing_error", "error_status": 402}), "Claude refused the account's billing (HTTP 402)"), (json!({"error": "unknown", "error_status": null}), "the connection to Claude failed"),
            (json!({"error": "rate_limit", "error_status": 429, "usage_limit": {"rate_limit_type": "five_hour"}}), "your Claude plan's 5-hour limit is reached"), (json!({"error": "made_up", "error_status": 418}), "Claude failed (HTTP 418)")] {
            assert_eq!(claude_retry_words(&e).0, want);
        }
        assert_eq!(retry_words("io: Peer disconnected"), "the connection to the provider broke off");
        assert_eq!(retry_words(crate::engine::CUT_OFF), "the connection to the provider broke off");
    }

    /// Half a minute with no word is said, whatever the user types meanwhile; a command, a compaction and a retry's wait take
    /// their own time.
    #[test]
    fn a_long_silence_is_counted_from_the_last_word() {
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "harness_user", "text": "go"}), 1000.0);
        assert_eq!((s.silent_for(30_000.0), s.silent_for(31_000.0)), (None, Some(30.0)));
        // the window counts for itself, from the same word: said while no answer has begun, never beside a call in flight. By
        // the wall clock before any call has set the epoch, and with one from before the Mac slept
        let quiet = |s: &Session| s.view()["quiet_since"].as_f64();
        let now = |q: Option<f64>| q.is_some_and(|at| (wall_ms() - at).abs() < 5000.0);
        assert!(s.epoch_ms == 0.0 && now(quiet(&s)), "claude has the message and says nothing: {:?}", quiet(&s));
        let mut slept = Session::new("", "medium");
        slept.set_epoch(0.0);
        slept.epoch_ms -= 3_600_000.0;
        slept.apply(&json!({"type": "harness_user", "text": "good morning"}), 1000.0);
        assert!(now(quiet(&slept)), "not an hour of silence: {:?}", quiet(&slept));
        let mut c = Session::new("", "medium");
        c.apply(&json!({"type": "harness_user", "text": "go"}), 1000.0);
        c.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 20_000.0);
        assert!(quiet(&c).is_none() && !c.view()["live"].is_null(), "its answer began: `live` says the rest");
        s.apply(&json!({"type": "harness_user", "text": "and this", "queued": true}), 32_000.0);
        s.apply(&json!({"type": "system", "subtype": "call_waiting", "message": "x"}), 33_000.0);
        assert_eq!(s.silent_for(41_000.0), Some(40.0), "neither what is typed nor a keep-alive is output");
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "bash", "input": {"command": "sleep 99"}}, {"type": "tool_use", "id": "c2", "name": "bash", "input": {"command": "ls"}}]}}), 42_000.0);
        assert!(s.silent_for(99_000.0).is_none() && quiet(&s).is_none(), "a command runs");
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "content": "ok"}]}}), 100_000.0);
        assert!(s.open_calls().iter().map(|t| t.id.as_str()).eq(["c2"]) && s.silent_for(200_000.0).is_none(), "the other still does");
        s.apply(&json!({"type": "result", "subtype": "success", "result": "ok"}), 201_000.0);
        assert!(s.silent_for(999_000.0).is_none() && quiet(&s).is_none(), "nothing runs");
        s.apply(&json!({"type": "system", "subtype": "status", "status": "requesting"}), 1_000_000.0);
        assert!(s.silent_for(1_031_000.0) == Some(31.0) && now(quiet(&s)), "claude goes on by itself and says nothing");
    }

    /// Several questions at once: each answer names its command, an "always" takes those it covers with it, a question claude
    /// takes back goes without a word, and a stop answers all without one line each.
    #[test]
    fn answers_name_what_they_were_about() {
        let mut s = Session::new("", "medium");
        s.cwd = "/repo".into();
        let ask = |s: &mut Session, cmd: &str| s.apply(&json!({"type": "harness_permission", "tool": "Bash", "input": {"command": cmd}}), 1.0);
        let last = |s: &Session| if let Some(Block::Notice { text, .. }) = s.blocks.last() { text.clone() } else { String::new() };
        for c in ["go test", "rm x", "go test", "go test", "ls"] { ask(&mut s, c); }
        s.apply(&json!({"type": "harness_permission_done", "tool": "Bash", "allow": true, "always": true, "also": [2, 3], "mode": "default"}), 2.0);
        assert_eq!(last(&s), "allowed for this session: bash: go test (2 more that waited with it)");
        assert_eq!(s.asked.iter().map(|a| a.1["command"].as_str().unwrap()).collect::<Vec<_>>(), ["rm x", "ls"]);
        s.apply(&json!({"type": "harness_permission_done", "tool": "Bash", "allow": false, "mode": "default"}), 3.0);
        assert_eq!(last(&s), "declined bash: rm x");
        ask(&mut s, "npm publish");
        let n = s.blocks.len();
        s.apply(&json!({"type": "harness_permission_gone", "at": 0}), 4.0);
        s.apply(&json!({"type": "harness_permission_done", "tool": "Bash", "allow": false, "stop": true, "mode": "default"}), 5.0);
        assert!(s.asked.is_empty() && s.blocks.len() == n);
        for (tool, input, want) in [("Edit", json!({"file_path": "/repo/src/a.rs"}), ": src/a.rs"), ("bash", json!({"command": "cd /repo && make\nmake install"}), ": make …"),
            ("ExitPlanMode", json!({"plan": "x"}), ""), ("mcp__x__y", json!({"z": 1}), ""), ("WebFetch", json!({"url": "https://a.dev"}), ": https://a.dev")] {
            assert_eq!(asked_what(tool, &input, "/repo"), want);
        }
    }

    #[test]
    fn a_message_waiting_its_turn_is_queued_until_it_goes() {
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "harness_user", "text": "first"}), 0.0);
        s.apply(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 429: busy, trying again in 8s"}), 1000.0);
        s.apply(&json!({"type": "harness_user", "text": "second", "queued": true}), 2000.0);
        // as a recording from before 0.3.7 says it
        s.apply(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 429: busy · trying again in 8s"}), 9000.0);
        // not a message of the transcript yet, and the retries stay one block (it was split in two by the message: the line
        // twice after esc, design review 14)
        assert_eq!(s.blocks.iter().filter(|b| matches!(b, Block::Prompt(_))).count(), 1);
        assert_eq!(s.blocks.iter().filter(|b| matches!(b, Block::Retry(_))).count(), 1);
        assert_eq!(s.queued, ["second"]);
        let v = s.view();
        let last = v["blocks"].as_array().unwrap().last().unwrap();
        assert!(last["kind"] == "prompt" && last["text"] == "second" && last["queued"] == true, "after what runs, for the window: {last}");
        s.apply(&json!({"type": "result", "subtype": "success", "result": "ok", "duration_ms": 9500}), 9500.0);
        // a hand-off's process ends before the held message starts (live.rs send_held): it stays queued until then
        s.apply(&json!({"type": "harness_process_end"}), 9550.0);
        s.apply(&json!({"type": "harness_held_start", "text": "second"}), 9600.0);
        assert!(s.queued.is_empty() && matches!(s.blocks.last(), Some(Block::Prompt(p)) if p == "second"), "sent: after the reply");
        // a held start names its message: one not drawn as queued (on screen already) leaves the queued one waiting
        s.apply(&json!({"type": "harness_user", "text": "C", "queued": true}), 9650.0);
        s.apply(&json!({"type": "harness_held_start", "text": "A"}), 9660.0);
        assert!(s.queued == ["C"] && matches!(s.blocks.last(), Some(Block::Prompt(p)) if p == "second"));
        // a stop gives a queued one back: said once, not left queued; never in place of a sent message with its words
        s.apply(&json!({"type": "harness_user", "text": "second", "queued": true}), 9700.0);
        s.apply(&json!({"type": "harness_unqueued", "text": "second", "queued": true}), 9800.0);
        assert!(s.queued == ["C"] && matches!(s.blocks.last(), Some(Block::Notice { text, .. }) if text == "not sent, back in the box: second"));
        assert_eq!(s.blocks.iter().filter(|b| matches!(b, Block::Prompt(p) if p == "second")).count(), 1, "the sent one stays");
    }

    #[test]
    fn a_turns_time_leaves_out_the_wait_for_an_answer() {
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "harness_user", "text": "push it"}), 0.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "bash", "input": {"command": "git push"}}]}}), 1000.0);
        s.apply(&json!({"type": "harness_permission", "tool": "bash", "input": {"command": "git push"}}), 1500.0);
        s.apply(&json!({"type": "harness_permission_done", "tool": "bash", "allow": true, "mode": "default"}), 20_500.0);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "pushed", "duration_ms": 21_000}), 21_000.0);
        let Some(Block::Done(d)) = s.blocks.last() else { panic!() };
        assert_eq!(d.secs, 2.0, "21 s less the 19 s the question waited");
        assert_eq!(s.view()["blocks"].as_array().unwrap().last().unwrap()["secs"], 2.0);
        assert_eq!(s.busy(25_000.0), 2_000.0, "the working clock as the Done line, not 21 s");
        // a question between runs (a background agent's, 60 s) is no run's wait: the next run's 8 s stay 8 s
        s.apply(&json!({"type": "harness_permission", "tool": "bash", "input": {"command": "ls"}}), 30_000.0);
        s.apply(&json!({"type": "harness_permission_done", "tool": "bash", "allow": true, "mode": "default"}), 90_000.0);
        s.apply(&json!({"type": "harness_user", "text": "again"}), 100_000.0);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "ok", "duration_ms": 8000}), 108_000.0);
        let Some(Block::Done(d)) = s.blocks.last() else { panic!() };
        assert_eq!(d.secs, 8.0);
        // a stopped run (no result): its question's wait is left out as well
        s.apply(&json!({"type": "harness_user", "text": "push"}), 110_000.0);
        s.apply(&json!({"type": "harness_permission", "tool": "bash", "input": {"command": "git push"}}), 111_000.0);
        assert_eq!(s.working_for(131_000.0), 1_000.0, "the working row stands still while asked");
        s.apply(&json!({"type": "harness_permission_done", "tool": "bash", "allow": false, "mode": "default"}), 131_000.0);
        s.apply(&json!({"type": "harness_notice", "text": "stopped", "error": false}), 132_000.0);
        let Some(Block::Done(d)) = s.blocks.iter().rev().find(|b| matches!(b, Block::Done(_))) else { panic!() };
        assert_eq!(d.secs, 2.0);
    }

    /// Held until the plan has room again: no work of the run, nor of the step it held, and over with a stop or its process.
    #[test]
    fn a_pause_for_the_plan_is_no_work_and_ends_with_a_stop() {
        let mut s = Session::new("", "medium");
        let paused = |s: &mut Session, at: f64| s.apply(&json!({"type": "harness_paused", "window": "week", "until": 1_800_000_000u64}), at);
        s.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "Bash", "input": {"command": "ls"}}]}}), 1000.0);
        paused(&mut s, 1500.0);
        let v = s.view();
        assert!(v["paused"]["window"] == "week" && v["paused"]["until"] == 1_800_000_000u64 && v["paused"]["at"].as_str().is_some_and(|t| t.contains(':')), "{}", v["paused"]);
        assert_eq!(s.working_for(3_601_500.0), 1500.0, "its clock stands still");
        assert!(s.quiet_since().is_none());
        s.apply(&json!({"type": "harness_resumed"}), 3_601_500.0);
        assert!(s.view()["paused"].is_null());
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "content": "a"}]}}), 3_602_000.0);
        let Some(Block::Tool(t)) = s.blocks.last() else { panic!() };
        assert_eq!(t.done_ms.unwrap() - t.started_ms, 1000.0, "the step's own time");
        s.apply(&json!({"type": "result", "subtype": "success", "result": "done", "duration_ms": 3_603_000}), 3_603_000.0);
        let Some(Block::Done(d)) = s.blocks.last() else { panic!() };
        assert_eq!(d.secs, 3.0, "an hour and 3 s less the hour");
        // a message that waits with nothing at work counts nothing, and goes on as one more
        s.apply(&json!({"type": "harness_user", "text": "next", "queued": true}), 3_700_000.0);
        paused(&mut s, 3_700_100.0);
        assert!(s.working_for(3_800_000.0) == 0.0 && matches!(s.activity, Activity::Done | Activity::Ready) && s.queued == ["next"]);
        s.apply(&json!({"type": "harness_resumed"}), 7_300_000.0);
        s.apply(&json!({"type": "harness_held_start", "text": "next"}), 7_300_000.0);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "done", "duration_ms": 2000}), 7_302_000.0);
        let Some(Block::Done(d)) = s.blocks.last() else { panic!() };
        assert_eq!(d.secs, 2.0);
        // stopped while it waited, and closed while it waited (the recording ends there)
        s.apply(&json!({"type": "harness_user", "text": "more"}), 8_000_000.0);
        paused(&mut s, 8_001_000.0);
        s.apply(&json!({"type": "harness_interrupt"}), 8_060_000.0);
        assert!(s.paused.is_none() && s.is_stopping());
        s.apply(&json!({"type": "harness_notice", "text": "stopped", "error": false}), 8_060_000.0);
        let Some(Block::Done(d)) = s.blocks.iter().rev().find(|b| matches!(b, Block::Done(_))) else { panic!() };
        assert_eq!(d.secs, 1.0);
        paused(&mut s, 8_100_000.0);
        s.process_gone();
        assert!(s.paused.is_none());
    }

    #[test]
    fn shows_the_own_loops_provider_events() {
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "system", "subtype": "conversation_moved", "message": "responses_source_unavailable"}), 1.0);
        let Block::Notice { text, .. } = s.blocks.last().unwrap() else { panic!() };
        assert_eq!(text, "conversation moved to another pool, without its reasoning: responses_source_unavailable");
        // a call tried again is said, not hidden behind "waiting for first token": one block for all its tries
        s.apply(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 429: busy, trying again in 30s"}), 1.5);
        s.apply(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 429: busy, trying again in 60s"}), 2000.0);
        let Block::Retry(r) = s.blocks.last().unwrap() else { panic!() };
        assert_eq!((r.why.as_str(), r.raw.as_str(), r.tries, r.next_ms), ("the provider is rate limiting this model", "HTTP 429: busy", 2, Some(62_000.0)));
        assert_eq!(s.retry_in(52_000.0), Some(10.0));
        let n = s.blocks.len();
        s.apply(&json!({"type": "system", "subtype": "hook_response", "message": "x"}), 2.0);
        assert_eq!(s.blocks.len(), n, "other system events stay out of the transcript");
        // the own loop sends whole messages, no content blocks: its text and tool calls are drawn from them, once
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 3.0);
        s.apply(&json!({"type": "reasoning", "text": "Ambiguous; likely run the tests."}), 3.5);
        assert_eq!(s.retry_in(4.0), None, "the call answered: no retry is going on");
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "I'll run the tests."},
            {"type": "tool_use", "id": "c1", "name": "bash", "input": {"command": "cargo test"}}]}}), 4.0);
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "content": "94 passed"}]}}), 5.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 6.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "All 94 pass."}]}}), 7.0);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "All 94 pass.", "num_turns": 2, "total_cost_usd": 0.000187,
            "duration_ms": 33500, "tazuna_paid": true}), 8.0);
        let shown: Vec<String> = s.blocks[n..].iter().map(|b| match b {
            Block::Text { text, .. } => text.clone(),
            Block::Tool(t) => format!("{} {} -> {}", t.name, t.input["command"].as_str().unwrap_or(""), t.result.as_deref().unwrap_or("")),
            Block::Done(d) => format!("done {:.1}s", d.secs),
            Block::Thinking { tokens, .. } => format!("thinking ~{tokens}"),
            _ => "?".into(),
        }).collect();
        assert_eq!(shown, ["thinking ~8", "I'll run the tests.", "bash cargo test -> 94 passed", "All 94 pass.", "done 33.5s"]);
        assert_eq!(crate::ui::cost_str(&s), "$0.00019");
        assert_eq!([0.0, 0.004321, 0.0123, 1.5].map(crate::ui::usd), ["$0", "$0.0043", "$0.01", "$1.50"]);
    }

    #[test]
    fn a_streamed_calls_reasoning_fills_its_own_thinking_row() {
        let mut s = Session::new("", "high");
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        s.apply(&json!({"type": "harness_user", "text": "fix it"}), 0.0);
        s.apply(&ev(json!({"type": "message_start", "tazuna_request_start": true})), 1.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "thinking"}})), 2.0);
        s.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "thinking_delta", "thinking": "Look first."}})), 3.0);
        s.apply(&ev(json!({"type": "content_block_stop"})), 4.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 5.0);
        s.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "I'll look at the folder first."}})), 6.0);
        s.apply(&ev(json!({"type": "content_block_stop"})), 7.0);
        s.apply(&json!({"type": "reasoning", "text": "Look first at the folder, then the tests."}), 8.0);
        let kinds: Vec<String> = s.blocks.iter().map(|b| match b {
            Block::Thinking { text, .. } => format!("thinking {text}"),
            Block::Text { text, .. } => text.clone(),
            _ => String::new(),
        }).filter(|k| !k.is_empty()).collect();
        assert_eq!(kinds, ["thinking Look first at the folder, then the tests.", "I'll look at the folder first."], "one row, before the words");
    }

    #[test]
    fn the_own_loops_reasoning_shows_as_it_streams() {
        // a local model on a model server (the user's Qwen on llama.cpp, 2026-12-08): its row has the words while it
        // thinks, counted at ~4 characters a token, and the whole text after the call is the same row, once
        let mut s = Session::new("", "high");
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        s.apply(&json!({"type": "system", "subtype": "init", "model": "qwen4-local"}), 0.0);
        let think = |t: &str| ev(json!({"type": "content_block_delta", "delta": {"type": "thinking_delta", "thinking": t}}));
        let rows = |s: &Session| s.blocks.iter().filter_map(|b| if let Block::Thinking { text, tokens, live, .. } = b { Some((text.clone(), *tokens, *live)) } else { None }).collect::<Vec<_>>();
        s.apply(&json!({"type": "harness_user", "text": "what is 17*3?"}), 0.0);
        s.apply(&ev(json!({"type": "message_start", "tazuna_request_start": true})), 1.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "thinking"}})), 2.0);
        s.apply(&think("\nThe user asks 17*3. "), 3.0);
        s.apply(&think("That is 51, a quick multiplication."), 4.0);
        assert_eq!(rows(&s), [("\nThe user asks 17*3. That is 51, a quick multiplication.".to_string(), 14, true)], "the words as they come");
        s.apply(&ev(json!({"type": "content_block_stop"})), 5.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 6.0);
        s.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "51"}})), 7.0);
        s.apply(&json!({"type": "reasoning", "text": "\nThe user asks 17*3. That is 51, a quick multiplication."}), 8.0);
        assert_eq!(rows(&s).len(), 1, "one row, not the streamed one and the whole one: {:?}", rows(&s));
        // claude's thinking deltas are a summary it counts by its own estimates: its row is left to them
        let mut c = Session::new("", "medium");
        c.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 0.0);
        c.apply(&json!({"type": "harness_user", "text": "hi"}), 0.0);
        c.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "thinking"}})), 1.0);
        c.apply(&think("Summarising."), 2.0);
        assert_eq!(rows(&c), [(String::new(), 0, true)]);
    }

    /// Each reply's receipt says when it ended: the wall clock as it ends, or, read back, its recording's start plus its time.
    #[test]
    fn a_reply_keeps_when_it_ended() {
        let ended = |s: &Session| s.view()["blocks"].as_array().unwrap().iter().rfind(|b| b["kind"] == "done").map(|b| b["ended_at"].clone());
        let result = json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0.0, "num_turns": 1});
        let mut live = Session::new("", "high");
        live.apply(&json!({"type": "harness_user", "text": "hi"}), 0.0);
        live.apply(&result, 5_000.0);
        let at = ended(&live).unwrap().as_f64().unwrap();
        assert!((at - wall_ms()).abs() < 5_000.0, "{at}");
        let mut read = Session::new("", "high");
        (read.replaying, read.replay_base) = (true, Some(1_796_000_000_000.0));
        read.apply(&json!({"type": "harness_user", "text": "hi"}), 0.0);
        read.apply(&result, 5_000.0);
        read.replaying = false;
        assert_eq!(ended(&read), Some(json!(1_796_000_005_000u64)));
    }

    #[test]
    fn reasoning_written_in_think_tags_streams_as_a_thinking_row() {
        // Gemini 4 Neon on a Devin sign-in (2026-12-09): the reply's text opens with <think>, its steps, </think>, then the
        // answer; the tag may come split across deltas. The reasoning event after the call is the same row, once.
        let mut s = Session::new("", "high");
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let say = |t: &str| ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": t}}));
        s.apply(&json!({"type": "system", "subtype": "init", "model": "gemini-4-neon-xhigh"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "open it"}), 0.0);
        s.apply(&ev(json!({"type": "message_start", "tazuna_request_start": true})), 1.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 2.0);
        s.apply(&say("<thi"), 3.0);
        s.apply(&say("nk>**Fulfilling User Request**\n\nI'm ready to open it."), 4.0);
        let rows = |s: &Session| s.blocks.iter().filter_map(|b| match b {
            Block::Thinking { text, live, .. } => Some(format!("thinking({live}) {text}")),
            Block::Text { text, .. } if !text.is_empty() => Some(text.clone()),
            _ => None,
        }).collect::<Vec<_>>();
        assert_eq!(rows(&s), ["thinking(true) **Fulfilling User Request**\n\nI'm ready to open it."], "no tag on screen while it thinks");
        s.apply(&say("\n\n</think>\n\nOpened it"), 5.0);
        s.apply(&say(" in your browser."), 6.0);
        s.apply(&ev(json!({"type": "content_block_stop"})), 7.0);
        s.apply(&json!({"type": "reasoning", "text": "**Fulfilling User Request**\n\nI'm ready to open it.\n\n"}), 8.0);
        assert_eq!(rows(&s), ["thinking(false) **Fulfilling User Request**\n\nI'm ready to open it.\n\n", "Opened it in your browser."]);
    }

    #[test]
    fn reasoning_that_only_closes_its_think_tag_becomes_a_thinking_row() {
        // a Qwen template's reply: no <think>, the reasoning, then </think> and the answer (the user's local Qwen, 2026-12-08)
        let mut s = Session::new("", "high");
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let text = |t: &str| ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": t}}));
        s.apply(&json!({"type": "system", "subtype": "init", "model": "qwen4-local"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "is testnet patched?"}), 0.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 1.0);
        s.apply(&text("Let me reconsider the whole picture. The cleanest probe is the ladder.</th"), 2.0);
        s.apply(&text("ink>\n\nLet me probe testnet directly."), 3.0);
        s.apply(&text(" 16x means the bug is live."), 4.0);
        let rows: Vec<String> = s.blocks.iter().filter_map(|b| match b {
            Block::Thinking { text, .. } => Some(format!("thinking: {text}")),
            Block::Text { text, .. } => Some(format!("text: {text}")),
            _ => None,
        }).collect();
        assert_eq!(rows, ["thinking: Let me reconsider the whole picture. The cleanest probe is the ladder.",
            "text: Let me probe testnet directly. 16x means the bug is live."]);
        // an answer that opens its own tags is the engine's to split; claude's text is never touched
        let mut c = Session::new("", "medium");
        c.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 0.0);
        c.apply(&json!({"type": "harness_user", "text": "explain </think>"}), 0.0);
        c.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 1.0);
        c.apply(&text("The tag </think> closes a thought."), 2.0);
        assert!(c.blocks.iter().all(|b| !matches!(b, Block::Thinking { .. })));
    }

    #[test]
    fn live_estimates_the_call_in_flight_and_clears_at_its_end() {
        let mut s = Session::new("", "medium");
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let delta = |d: Value| ev(json!({"type": "content_block_delta", "delta": d}));
        assert!(s.view()["live"].is_null(), "nothing runs");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 0.0);
        // claude's message_start says the input
        s.apply(&ev(json!({"type": "message_start", "message": {"usage": {"input_tokens": 2, "cache_creation_input_tokens": 300, "cache_read_input_tokens": 9700, "output_tokens": 16}}})), 1000.0);
        let l = s.view()["live"].clone();
        assert_eq!([&l["first"], &l["out"], &l["in"], &l["cached"], &l["row"]], [&Value::Null, &json!(0), &json!(10002), &json!(9700), &json!(0)]);
        // the input at Opus's list prices (Usage::estimate: 2 x 4 + 300 x 6 + 9,700 x 0.4 per million), its output at 20
        assert!((l["in_cost"].as_f64().unwrap() - 0.005688).abs() < 1e-9 && l["out_m"] == json!(20.0), "{l}");
        let started = l["started"].as_u64().unwrap();
        // claude's thinking by its own estimates: summary text before the first estimate is taken back out, after it not
        // counted; text and tool input at ~4 characters a token
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "thinking"}})), 1500.0);
        s.apply(&delta(json!({"type": "thinking_delta", "thinking": "t".repeat(80)})), 1600.0);
        assert_eq!(s.view()["live"]["out"], json!(20));
        s.apply(&json!({"type": "system", "subtype": "thinking_tokens", "estimated_tokens_delta": 50}), 1700.0);
        s.apply(&delta(json!({"type": "thinking_delta", "thinking": "t".repeat(80)})), 1750.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 1800.0);
        s.apply(&delta(json!({"type": "text_delta", "text": "x".repeat(40)})), 1900.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "tool_use", "id": "t1", "name": "Read"}})), 2000.0);
        s.apply(&delta(json!({"type": "input_json_delta", "partial_json": "y".repeat(20)})), 2100.0);
        let l = s.view()["live"].clone();
        assert_eq!((l["first"].as_u64().unwrap() - started, &l["out"], &l["deltas"]), (600, &json!(65), &json!(4)), "the first token 600 ms in; 50 + 10 + 5");
        // the call's end: its exact numbers in `calls`, on the plan (claude's login), no live call
        s.apply(&ev(json!({"type": "message_delta", "usage": {"input_tokens": 2, "cache_creation_input_tokens": 300, "cache_read_input_tokens": 9700, "output_tokens": 70}})), 2500.0);
        assert!(s.view()["live"].is_null());
        assert_eq!((&s.view()["calls"][0]["out"], &s.view()["calls"][0]["plan"]), (&json!(70), &json!(true)));
        // the next call starts from nothing; with no input in its start (the own loop's) the input is the last context plus its
        // output, cached at its share; a model whose cost would be a rough figure has no prices
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-sonnet-5-5"}), 2600.0);
        s.apply(&ev(json!({"type": "message_start", "tazuna_request_start": true})), 3000.0);
        let l = s.view()["live"].clone();
        assert_eq!([&l["first"], &l["out"], &l["in"], &l["cached"], &l["in_cost"], &l["out_m"]], [&Value::Null, &json!(0), &json!(10072), &json!(9767), &Value::Null, &Value::Null], "{l}");
        // a stopped call ends with the run's result, without message_delta
        s.apply(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "total_cost_usd": 0.01}), 3500.0);
        assert!(s.view()["live"].is_null());

        // the own loop: its prices, no list-price estimate on its call in flight (its charge comes with its end), not on a plan
        let mut o = Session::new("", "medium");
        o.apply(&json!({"type": "system", "subtype": "init", "model": "deepseek-v4.1-flash", "price_per_m": [0.3, 0.03, 1.2]}), 0.0);
        o.apply(&ev(json!({"type": "message_start", "tazuna_request_start": true})), 10.0);
        // refused and tried again 8 s later: no live numbers while it waits, and its time to first token from the try that answers
        o.apply(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 429: slow down, trying again in 8s"}), 20.0);
        assert!(o.view()["live"].is_null(), "waiting to retry");
        o.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 8100.0);
        o.apply(&delta(json!({"type": "text_delta", "text": "x".repeat(400)})), 8300.0);
        let v = o.view();
        let l = &v["live"];
        assert_eq!(l["first"].as_u64().unwrap() - l["started"].as_u64().unwrap(), 280, "from the try at 8,020 ms: {v}");
        assert!(v["calls"][0].get("estimate").is_none() && v["calls"][0].get("plan").is_none() && l["in_cost"] == json!(0.0) && l["out_m"] == json!(1.2), "{v}");
        o.apply(&ev(json!({"type": "message_delta", "usage": {"input_tokens": 900, "output_tokens": 100}, "tazuna_cost": 0.0004})), 9000.0);
        assert_eq!(o.view()["calls"][0]["first_ms"], json!(280.0), "the receipt's time to first token too");

        // a router chat answer streaming beside the agent's call (main.rs chat_turn): its start and result leave the agent's
        // call alone, and each call's end lands on its own row
        let mut a = Session::new("", "medium");
        let chat = |e: Value| json!({"type": "stream_event", "event": e, "tazuna_chat": true});
        a.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 0.0);
        a.apply(&ev(json!({"type": "message_start"})), 100.0);
        a.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 200.0);
        a.apply(&delta(json!({"type": "text_delta", "text": "a".repeat(400)})), 300.0);
        a.apply(&chat(json!({"type": "message_start"})), 400.0);
        a.apply(&chat(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 450.0);
        a.apply(&chat(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "c".repeat(40)}})), 500.0);
        assert_eq!((&a.view()["live"]["out"], &a.view()["live"]["row"]), (&json!(100), &json!(0)), "the agent's call");
        a.apply(&chat(json!({"type": "message_delta", "usage": {"input_tokens": 50, "output_tokens": 12}})), 600.0);
        a.apply(&json!({"type": "result", "subtype": "success", "result": "c", "total_cost_usd": 0.001, "tazuna_chat": true}), 650.0);
        assert_eq!(a.view()["live"]["out"], json!(100), "the chat's result did not end it");
        a.apply(&ev(json!({"type": "message_delta", "usage": {"input_tokens": 3000, "output_tokens": 110}})), 900.0);
        let calls = a.view()["calls"].clone();
        assert_eq!((&calls[0]["out"], &calls[1]["out"]), (&json!(110), &json!(12)), "{calls}");
    }

    #[test]
    fn thinking_counts_up_and_a_notice_mid_stream_does_not_take_the_stream() {
        let mut s = Session::new("", "medium");
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let think = |n: u64| json!({"type": "system", "subtype": "thinking_tokens", "estimated_tokens_delta": n});
        s.apply(&ev(json!({"type": "message_start"})), 1.0);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "thinking"}})), 2.0);
        for n in [50, 100, 150, 100] {
            s.apply(&think(n), 3.0);
        }
        s.apply(&json!({"type": "harness_info", "text": "copied 12 chars"}), 4.0);
        s.apply(&think(150), 5.0);
        s.apply(&ev(json!({"type": "content_block_stop"})), 6.0);
        s.apply(&think(75), 6.5); // claude's last estimate can come after the block's stop
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 7.0);
        s.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "Hel"}})), 8.0);
        s.apply(&json!({"type": "harness_info", "text": "copied 3 chars"}), 9.0);
        s.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "lo"}})), 10.0);
        let thinking = |s: &Session| s.blocks.iter().find_map(|b| if let Block::Thinking { tokens, live, exact, .. } = b { Some((*tokens, *live, *exact)) } else { None });
        assert_eq!(thinking(&s), Some((625, false, false)), "50+100+150+100+150+75, closed by its stop");
        // the call's end brings the exact count
        s.apply(&ev(json!({"type": "message_delta", "usage": {"output_tokens": 700, "output_tokens_details": {"thinking_tokens": 478}}})), 11.0);
        assert_eq!(thinking(&s), Some((478, false, true)));
        let calls = s.view()["calls"].clone();
        assert_eq!((calls[0]["block"].as_u64(), calls[0]["out"].as_u64()), (Some(0), Some(700)), "each call in the view: where it began, its tokens");
        // while live, the count runs from the last total to the new one over a second (eased), not in one jump
        let mut t = Session::new("", "medium");
        t.apply(&ev(json!({"type": "message_start"})), 0.0);
        t.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "thinking"}})), 0.0);
        t.apply(&think(100), 1000.0);
        t.apply(&think(200), 2000.0);
        assert_eq!([2000.0, 2250.0, 2500.0, 3000.0, 4000.0].map(|ms| t.thinking_shown(300, ms)), [100, 187, 250, 300, 300]);
        // a call's timing: from its input being ready (the prompt, a tool's result) to its first streamed token; claude's
        // "requesting" note comes too late to count
        let mut c = Session::new("", "medium");
        c.apply(&json!({"type": "harness_user", "text": "go"}), 600.0);
        c.apply(&json!({"type": "system", "subtype": "status", "status": "requesting"}), 1000.0);
        c.apply(&ev(json!({"type": "message_start"})), 1010.0);
        assert_eq!(c.in_flight(), Some((600.0, None, 0.0)), "waiting for the first token");
        c.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 2000.0);
        c.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "12345678"}})), 2000.0);
        assert_eq!(c.in_flight(), Some((600.0, Some(2000.0), 2.0)), "8 characters: ~2 tokens so far");
        for at in [3000.0, 4000.0, 5000.0, 6900.0] {
            c.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "x".repeat(358)}})), at);
        }
        c.apply(&ev(json!({"type": "message_delta", "usage": {"input_tokens": 10, "output_tokens": 360}})), 7000.0);
        assert_eq!(c.in_flight(), None);
        // the own loop, unstreamed: its message_start goes out with the request, and no token streams
        c.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "x", "content": "ok"}]}}), 7900.0);
        c.apply(&ev(json!({"type": "message_start"})), 8000.0);
        c.apply(&ev(json!({"type": "message_delta", "usage": {"input_tokens": 10, "output_tokens": 100}})), 10100.0);
        assert_eq!(c.calls, [CallTime { ttft_ms: Some(1400.0), gen_ms: 5000.0, out: 360, total_ms: 6400.0 }, CallTime { ttft_ms: None, gen_ms: 0.0, out: 100, total_ms: 2200.0 }]);
        let (first, rate, e2e) = speed(&c.calls);
        assert_eq!((first, rate.map(|r| r.round())), (Some(1400.0), Some(72.0)), "360 tokens over the 5 s after the first; the unstreamed call has no speed");
        assert_eq!(e2e.map(|r| r.round()), Some(53.0), "end to end: all 460 tokens over both calls' 8.6 s, the waits included");
        // a reply claude hands over in one burst: neither its first token's time nor its speed is known
        let mut b = Session::new("", "medium");
        b.model = "claude-opus-5-5".into();
        b.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        b.apply(&ev(json!({"type": "message_start"})), 3900.0);
        b.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "x"}})), 3900.0);
        b.apply(&ev(json!({"type": "message_delta", "usage": {"output_tokens": 380}})), 3957.0);
        assert_eq!(b.calls, [CallTime { ttft_ms: None, gen_ms: 0.0, out: 380, total_ms: 3957.0 }]);
        assert_eq!(speed(&b.calls).1, None);
        // reasoning a provider keeps back: 102 tokens, ~10 of them streamed in 53 ms after 20 s of nothing; no speed, not
        // "1933 tok/s", and handed over in a burst, so no time to first token either
        let mut h = Session::new("", "high");
        h.model = "ernie-5-5-flash-preview".into();
        h.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        h.apply(&ev(json!({"type": "message_start"})), 0.0);
        h.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 20_000.0);
        h.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "x".repeat(40)}})), 20_000.0);
        h.apply(&ev(json!({"type": "message_delta", "usage": {"output_tokens": 102}})), 20_053.0);
        assert_eq!(h.calls, [CallTime { ttft_ms: None, gen_ms: 0.0, out: 102, total_ms: 20_053.0 }]);
        // a reply written out first and replayed (Mortera's Claude, 2026-11-30): 762 tokens 35 s in, paced over 1.9 s
        // (407 tok/s, under the 1,000 of a burst): neither a first token's time nor a speed; a fast provider (800 tokens
        // over 1 s after 0.3 s) is still timed, and so is one piece of a few tokens
        let at = |model: &str, wait: f64, span: f64, out: u64, pieces: u32| {
            let mut r = Session::new("", "high");
            r.model = model.into();
            r.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
            r.apply(&ev(json!({"type": "message_start"})), 0.0);
            r.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), wait);
            for i in 0..pieces {
                let x = if pieces > 1 { wait + span * i as f64 / (pieces - 1) as f64 } else { wait };
                r.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "x".repeat((out * 4 / pieces as u64) as usize)}})), x);
            }
            r.apply(&ev(json!({"type": "message_delta", "usage": {"output_tokens": out}})), wait + span);
            r.calls[0]
        };
        assert_eq!(at("claude-haiku-5-5", 35_440.0, 1_870.0, 762, 40), CallTime { ttft_ms: None, gen_ms: 0.0, out: 762, total_ms: 37_310.0 }, "replayed");
        assert_eq!(at("claude-haiku-5-5", 2_160.0, 0.0, 32, 1), CallTime { ttft_ms: None, gen_ms: 0.0, out: 32, total_ms: 2_160.0 }, "32 tokens in one piece");
        assert_eq!(at("glm-5.3-flash-ultrafast", 300.0, 1_000.0, 800, 40), CallTime { ttft_ms: Some(300.0), gen_ms: 1_000.0, out: 800, total_ms: 1_300.0 }, "fast, timed");
        assert_eq!(at("claude-haiku-5-5", 900.0, 0.0, 3, 1).ttft_ms, Some(900.0), "a word in one piece keeps its first token");
        assert_eq!((speed(&h.calls).0, speed(&h.calls).1), (None, None));
        assert_eq!(speed(&h.calls).2.map(|r| r.round()), Some(5.0), "end to end it is known: 102 tokens over 20 s");
        // kept back without a burst (a few visible tokens over a while): no speed; the wait to the first one stands
        let mut k2 = Session::new("", "high");
        k2.model = "deepseek-v4-1-flash-1017".into();
        k2.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        k2.apply(&ev(json!({"type": "message_start"})), 0.0);
        k2.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "x".repeat(400)}})), 9_000.0);
        k2.apply(&ev(json!({"type": "message_delta", "usage": {"output_tokens": 900}})), 10_200.0);
        assert_eq!(k2.calls, [CallTime { ttft_ms: Some(9_000.0), gen_ms: 0.0, out: 900, total_ms: 10_200.0 }], "750 tok/s on 100 visible tokens: reasoning kept back");
        // two pieces over 0.1 s (Mistral, 2026-11-16: read 960 tok/s): too short to time, whatever the rate
        let mut sh = Session::new("", "high");
        sh.model = "deepseek-v4-1-flash-1017".into();
        sh.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        sh.apply(&ev(json!({"type": "message_start"})), 0.0);
        sh.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "x".repeat(240)}})), 1_000.0);
        sh.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "x".repeat(240)}})), 1_050.0);
        sh.apply(&ev(json!({"type": "message_delta", "usage": {"output_tokens": 120}})), 1_125.0);
        assert_eq!(sh.calls[0].gen_ms, 0.0);
        // reasoning that streams counts as output: the speed is output over the time after the first token
        let mut d = Session::new("", "high");
        d.model = "deepseek-v4.1-flash-1017-fast".into();
        d.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        d.apply(&ev(json!({"type": "message_start"})), 0.0);
        d.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "thinking"}})), 2_400.0);
        for at in [2_400.0, 2_900.0, 3_400.0] {
            d.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "thinking_delta", "thinking": "t".repeat(341)}})), at);
        }
        d.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 4_000.0);
        for at in [4_000.0, 4_500.0] {
            d.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "x".repeat(446)}})), at);
        }
        d.apply(&ev(json!({"type": "message_delta", "usage": {"output_tokens": 451}})), 5_100.0);
        assert_eq!(d.calls, [CallTime { ttft_ms: Some(2_400.0), gen_ms: 2_700.0, out: 451, total_ms: 5_100.0 }]);
        assert_eq!(speed(&d.calls).1.map(|r| r.round()), Some(167.0), "451 tokens over the 2.7 s after the first one, not 88 over 5.1 s");
        // Claude's thinking streams as a summary (a third of its output) while it thinks: timed from the first token
        let mut o = Session::new("", "high");
        o.model = "claude-opus-5-5".into();
        o.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        o.apply(&ev(json!({"type": "message_start"})), 0.0);
        for (at, kind, n) in [(1_500.0, "thinking", 400), (3_000.0, "thinking", 400), (6_000.0, "text", 200), (7_000.0, "text", 100), (8_000.0, "text", 100)] {
            o.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": format!("{kind}_delta"), kind: "x".repeat(n)}})), at);
        }
        o.apply(&ev(json!({"type": "message_delta", "usage": {"output_tokens": 900}})), 8_500.0);
        assert_eq!(o.calls, [CallTime { ttft_ms: Some(1_500.0), gen_ms: 7_000.0, out: 900, total_ms: 8_500.0 }]);
        // too short to time, and a count that is not this call's (8 reported for ~1,500 streamed): no speed
        let mut q = Session::new("", "high");
        q.model = "claude-fable-5-2".into();
        for (out, chars) in [(4u64, 16usize), (8, 6_000)] {
            q.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
            q.apply(&ev(json!({"type": "message_start"})), 0.0);
            q.apply(&ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "x".repeat(chars)}})), 1_000.0);
            q.apply(&ev(json!({"type": "message_delta", "usage": {"output_tokens": out}})), 4_000.0);
        }
        assert_eq!(speed(&q.calls).1, None);
        // the cache's life from what the call wrote, renewed by each call; the last call's cached share
        let mut k = Session::new("", "medium");
        k.apply(&ev(json!({"type": "message_start"})), 0.0);
        k.apply(&ev(json!({"type": "message_delta", "usage": {"input_tokens": 2, "cache_read_input_tokens": 90762, "cache_creation_input_tokens": 1486,
            "iterations": [{"cache_creation": {"ephemeral_5m_input_tokens": 0, "ephemeral_1h_input_tokens": 1486}}]}})), 1000.0);
        assert_eq!((k.cache_ttl_ms, k.cache_left(61_000.0), k.cache_left(4_000_000.0)), (Some(3_600_000.0), Some(3_539_000.0), Some(0.0)), "from the call's start");
        // a rebuild's price: the whole context written again, at twice Opus 5.5's input price for an hour's cache
        let mut r = Session::new("", "medium");
        (r.model, r.context, r.cache_ttl_ms) = ("claude-opus-5-5".into(), 514_000, Some(3_600_000.0));
        let (t, usd) = r.rebuild().unwrap();
        assert!(t == 514_000 && (usd.unwrap() - 4.112).abs() < 0.001, "{usd:?}");
        r.context = 20_000;
        assert!(r.rebuild().is_none(), "too small to mention");
        (r.context, r.price_m) = (514_000, Some((0.02, 0.002, 0.07)));
        assert!(r.rebuild().is_none(), "the own loop's providers keep their cache across an effort change");
        assert_eq!(k.last_call_hit().map(|h| (h * 1000.0).round()), Some(984.0));
        k.apply(&ev(json!({"type": "message_start"})), 5_000_000.0);
        assert_eq!(k.cache_left(5_000_500.0), Some(3_599_500.0), "a call in flight renews it");
        // the window's `cache`: warm until the call's start plus its life on the wall clock, and what a cold one re-reads;
        // none before claude's first call (and on the own loop, whose usage has no 5-minute or 1-hour split)
        assert!(Session::new("", "medium").view()["cache"].is_null());
        let before = wall_ms();
        let mut w = Session::new("", "medium");
        w.model = "claude-opus-5-5".into();
        w.apply(&ev(json!({"type": "message_start"})), 1_000.0);
        w.apply(&ev(json!({"type": "message_delta", "usage": {"input_tokens": 2, "cache_read_input_tokens": 514_000, "cache_creation_input_tokens": 1_998,
            "cache_creation": {"ephemeral_5m_input_tokens": 1_998, "ephemeral_1h_input_tokens": 0}}})), 3_000.0);
        let c = w.view()["cache"].clone();
        let until = c["warm_until"].as_f64().unwrap();
        assert!(c["ttl_ms"] == 300_000.0 && until >= before + 300_000.0 && until <= wall_ms() + 300_000.0, "{c}");
        assert!(c["rebuild"] == 516_000 && (c["rebuild_usd"].as_f64().unwrap() - 2.58).abs() < 0.001, "1.25x Opus's input for a 5-minute cache: {c}");
        // read back from its recordings: the cache counts from when its last call began, not from the replay's "now"
        w.replayed(9_000.0, Some(before - 400_000.0));
        assert!((w.view()["cache"]["warm_until"].as_f64().unwrap() - (before - 100_000.0)).abs() < 2.0, "cold since 100 s");
        w.replayed(9_000.0, None);
        assert!(w.view()["cache"].is_null(), "not known");
        let c = Session::new("", "medium").view();
        assert!(c["cache"].is_null(), "no call yet");
        let text = s.blocks.iter().find_map(|b| if let Block::Text { text, .. } = b { Some(text.clone()) } else { None });
        assert_eq!(text.as_deref(), Some("Hello"), "the text after the notice is not lost");
    }

    /// A claude that takes over in a running conversation (another effort, a folder, a `/build`) counts its cost from $0: each
    /// receipt has its own reply's cost and the total goes on. It stood still, and receipts had none (measured 2026-12-31:
    /// $0.51 shown of $1.01). The own loop's engine goes on over an effort change, and so does its count.
    #[test]
    fn a_restarted_claude_adds_to_what_was_spent() {
        let turn = |s: &mut Session, at: f64, total: f64, anew: bool| {
            s.apply(&json!({"type": "harness_user", "text": "go"}), at);
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), at + 1.0);
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 2, "cache_read_input_tokens": 36_000, "cache_creation_input_tokens": 800, "output_tokens": 500}}}), at + 2.0);
            let mut r = json!({"type": "result", "subtype": "success", "num_turns": 1, "total_cost_usd": total});
            if anew { r["tazuna_anew"] = json!(true) }
            s.apply(&r, at + 3.0);
        };
        let costs = |s: &Session| -> Vec<f64> { s.blocks.iter().filter_map(|b| if let Block::Done(d) = b { Some((d.run_cost.unwrap_or(-1.0) * 100.0).round() / 100.0) } else { None }).collect() };
        let effort = json!({"type": "harness_effort", "effort": "low", "text": "effort: low"});
        // `said`: the result says so; without it, a recording from before that
        for said in [true, false] {
            let mut s = Session::new("", "xhigh");
            s.model = "claude-opus-5-6".into();
            turn(&mut s, 0.0, 0.50, false);
            s.apply(&effort, 10.0);
            turn(&mut s, 20.0, 0.22, said); // less than before it, then more
            turn(&mut s, 30.0, 0.51, false);
            assert_eq!((costs(&s), (s.cost() * 100.0).round()), (vec![0.5, 0.22, 0.29], 101.0), "said: {said}");
            assert!((s.split_cost().1 - 1.01).abs() < 1e-9, "all of it the plan's");
        }
        // a restart no other event tells of (a `/build` in a running chat, the first recording to listen to)
        let mut s = Session::new("", "xhigh");
        s.model = "claude-opus-5-6".into();
        turn(&mut s, 0.0, 0.50, false);
        turn(&mut s, 10.0, 0.70, true);
        assert_eq!((costs(&s), (s.cost() * 100.0).round()), (vec![0.5, 0.7], 120.0));
        let mut o = Session::new("", "high");
        (o.model, o.price_m) = ("deepseek-v4.1-flash".into(), Some((0.02, 0.002, 0.07)));
        turn(&mut o, 0.0, 0.10, false);
        o.apply(&effort, 10.0);
        turn(&mut o, 20.0, 0.30, false);
        assert_eq!((costs(&o), (o.cost() * 100.0).round()), (vec![0.1, 0.2], 30.0), "one engine, one count");
    }

    /// When a paused conversation's cache is kept warm: in the last ten minutes of the hour it was written for, by the wall
    /// clock, twice in a pause; not a small one, a five-minute one, one that is cold, another program's model, nor with the
    /// plan nearly used up.
    #[test]
    fn a_cache_is_kept_warm_in_time_and_twice() {
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let call = |s: &mut Session, at: f64, life: &str| {
            let mut u = json!({"input_tokens": 2, "cache_read_input_tokens": 190_000, "cache_creation_input_tokens": 8_000, "cache_creation": {}});
            u["cache_creation"][life] = json!(8_000);
            s.apply(&ev(json!({"type": "message_start"})), at);
            s.apply(&ev(json!({"type": "message_delta", "usage": u})), at + 1_000.0);
        };
        let hour = "ephemeral_1h_input_tokens";
        let fresh = || {
            let mut s = Session::new("", "medium");
            s.model = "claude-opus-5-6".into();
            call(&mut s, 0.0, hour);
            s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 1.0}), 2_000.0);
            s
        };
        const MIN: f64 = 60_000.0;
        let due = |s: &Session, min: f64| s.warm_due_at(s.epoch_ms + min * MIN);
        let mut s = fresh();
        assert_eq!([0.0, 49.0, 51.0, 58.0, 59.5, 61.0, 600.0].map(|m| due(&s, m)), [false, false, true, true, false, false, false]);
        assert!(!s.warm_due(), "just now");
        // kept: another hour from there; what it cost in the totals and in no reply's receipt
        let warm = |usd: f64| json!({"type": "harness_warm", "kept": true, "usd": usd, "store_usd": 1.58});
        s.apply(&warm(0.04), 51.0 * MIN);
        assert!(!due(&s, 58.0) && due(&s, 102.0) && !due(&s, 112.0));
        assert_eq!(s.cache_left(52.0 * MIN), Some(59.0 * MIN));
        s.apply(&warm(0.04), 102.0 * MIN);
        assert!(!due(&s, 153.0), "twice is enough");
        let notices = |s: &Session| s.blocks.iter().filter_map(|b| if let Block::Notice { text, .. } = b { Some(text.clone()) } else { None }).collect::<Vec<_>>();
        assert_eq!(notices(&s), ["Claude's cache kept warm while you were away: ≈ $0.08 of plan usage, storing it again takes ≈ $1.58"]);
        assert!((s.cost() - 1.08).abs() < 1e-9, "{}", s.cost());
        s.apply(&json!({"type": "harness_user", "text": "back"}), 110.0 * MIN);
        call(&mut s, 110.0 * MIN, hour);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 1.2}), 110.5 * MIN);
        let costs: Vec<f64> = s.blocks.iter().filter_map(|b| if let Block::Done(d) = b { d.run_cost.map(|c| (c * 100.0).round() / 100.0) } else { None }).collect();
        assert_eq!((costs, (s.cost() * 100.0).round()), (vec![1.0, 0.12], 120.0));
        assert!(!due(&s, 153.0) && due(&s, 161.0), "a new pause, from its last call");
        // an API key pays in dollars; one gone all the same is said, one refused is not
        let mut k = fresh();
        k.claude_billed = true;
        k.apply(&warm(0.04), 51.0 * MIN);
        assert!(notices(&k)[0].ends_with("away: $0.04, storing it again takes $1.58"), "{:?}", notices(&k));
        let mut m = fresh();
        m.apply(&json!({"type": "harness_warm", "kept": false, "usd": 1.6, "store_usd": 1.58}), 51.0 * MIN);
        assert!(notices(&m)[0].contains("took $1.60") && m.cache_left(61.0 * MIN) == Some(0.0) && (m.cost() - 2.6).abs() < 1e-9, "{:?}", notices(&m));
        let mut o = fresh();
        o.apply(&json!({"type": "harness_warm", "kept": false, "why": "Unsupported"}), 51.0 * MIN);
        assert!(notices(&o).is_empty() && o.cost() == 1.0);
        // where it is left alone
        let is = |change: fn(&mut Session)| {
            let mut s = fresh();
            change(&mut s);
            due(&s, 51.0)
        };
        assert!(!is(|s| s.context = 99_999) && is(|s| s.context = 100_000), "too small to matter");
        assert!(!is(|s| s.cache_ttl_ms = Some(300_000.0)), "written for five minutes");
        assert!(!is(|s| s.price_m = Some((0.02, 0.002, 0.07))), "the own loop's");
        assert!(!is(|s| s.cold_since = Some(3_000.0)), "cold after /effort");
        assert!(!is(|s| s.call_start = Some(3_000.0)), "a call in flight");
        assert!(!is(|s| s.compacting = Some(3_000.0)));
        assert!(is(|s| s.limits = Some((89.0, 89.0))) && !is(|s| s.limits = Some((90.0, 10.0))) && !is(|s| s.limits = Some((10.0, 95.0))));
        assert!(is(|s| (s.limits, s.limits_reset) = (Some((95.0, 10.0)), Some(unix_now()))), "the five hours are new by then");
        assert!(!is(|s| s.apply(&json!({"type": "system", "subtype": "compact_boundary", "compact_metadata": {"post_tokens": 9_000}}), 3_000.0)), "compacted");
    }

    /// Claude's cache as the window gets it, through what moves it: an effort change and a Claude model change mark it cold
    /// (its life kept) until the next call, a change to the own loop has none; a stopped call renewed it from its start; a
    /// router chat answer's call is not the conversation's; /compact's boundary and /clear set the context; a retry after the
    /// Mac slept keeps it where it was on the wall clock; who pays and whether claude takes /compact.
    #[test]
    fn the_cache_follows_switches_stops_chats_and_compaction() {
        use serde_json::json;
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let delta = |ctx: u64| ev(json!({"type": "message_delta", "usage": {"input_tokens": 2, "cache_read_input_tokens": ctx - 102, "cache_creation_input_tokens": 100,
            "cache_creation": {"ephemeral_5m_input_tokens": 100, "ephemeral_1h_input_tokens": 0}}}));
        let call = |s: &mut Session, at: f64, ctx: u64| { s.apply(&ev(json!({"type": "message_start"})), at); s.apply(&delta(ctx), at + 1_000.0); };
        let until = |s: &Session| s.view()["cache"]["warm_until"].as_f64();
        let mut s = Session::new("", "medium");
        s.model = "claude-opus-5-5".into();
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "session_id": "a", "slash_commands": ["compact", "context"]}), 0.0);
        call(&mut s, 1_000.0, 600_000);
        let warm = until(&s).unwrap();
        assert!(warm > wall_ms() + 290_000.0, "warm after a call");
        assert!(s.view()["cache"]["plan"] == true && s.view()["compact"] == true, "{}", s.view()["cache"]);
        // an effort change keeps it; another model or tools (`cold`) make it cold at once, its life kept, and the next
        // call's end makes it warm again
        s.apply(&json!({"type": "harness_effort", "effort": "high", "text": "effort: high"}), 4_000.0);
        assert!((until(&s).unwrap() - warm).abs() < 2.0, "as warm as before /effort");
        s.apply(&json!({"type": "harness_info", "text": "MCP on: docs (the conversation goes on)", "cold": true}), 5_000.0);
        // (cold since the change itself, where the window's clock is: before now)
        let at = |s: &Session, ms: f64| s.epoch_ms + ms;
        assert!((until(&s).unwrap() - at(&s, 5_000.0)).abs() < 1.0 && s.view()["cache"]["ttl_ms"] == 300_000.0, "cold after a restart with other tools");
        assert_eq!(s.cache_left(6_000.0), Some(0.0));
        s.apply(&ev(json!({"type": "message_start"})), 7_000.0);
        assert!(until(&s).unwrap() > wall_ms() + 290_000.0, "a call in flight renews it");
        s.apply(&delta(600_000), 8_000.0);
        // a Claude model change goes on, its cache written anew: cold; to the own loop: none
        s.apply(&json!({"type": "harness_switch", "model": "claude-sonnet-5-5", "effort": "high", "text": "model: Sonnet 5.5", "goes_on": true}), 9_000.0);
        assert!((until(&s).unwrap() - at(&s, 9_000.0)).abs() < 1.0, "cold after a Claude model change, not gone");
        let mut o = Session::new("", "medium");
        call(&mut o, 1_000.0, 600_000);
        o.apply(&json!({"type": "harness_switch", "model": "deepseek-v4.1-flash", "effort": "high", "text": "model: DeepSeek"}), 9_000.0);
        assert!(o.view()["cache"].is_null(), "the own loop has none");
        // a stopped call (its result first, no message_delta) renewed it from its start
        call(&mut s, 10_000.0, 600_000);
        s.apply(&ev(json!({"type": "message_start"})), 400_000.0);
        s.apply(&json!({"type": "result", "subtype": "success", "num_turns": 1, "total_cost_usd": 0.1}), 401_000.0);
        assert_eq!(s.cache_left(401_000.0), Some(299_000.0), "from the stopped call's start, not the call before it");
        // a router chat answer's call leaves the conversation's context and cache alone (on the wall clock: a call's start
        // sets the clock again)
        let (ctx, was) = (s.context, until(&s).unwrap());
        let chat = |e: Value| json!({"type": "stream_event", "event": e, "tazuna_chat": true});
        s.apply(&chat(json!({"type": "message_start"})), 402_000.0);
        s.apply(&chat(json!({"type": "message_delta", "usage": {"input_tokens": 900, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0,
            "cache_creation": {"ephemeral_5m_input_tokens": 0, "ephemeral_1h_input_tokens": 900}}})), 403_000.0);
        assert!(s.context == ctx && (until(&s).unwrap() - was).abs() < 2.0 && s.cache_ttl_ms == Some(300_000.0), "a chat answer's call");
        // /compact: the context is the summary's; /clear: none
        s.apply(&json!({"type": "system", "subtype": "compact_boundary", "compact_metadata": {"trigger": "manual", "pre_tokens": 600_000, "post_tokens": 36_948}}), 404_000.0);
        assert_eq!(s.context, 36_948);
        s.apply(&json!({"type": "harness_user", "text": "/clear"}), 405_000.0);
        s.apply(&json!({"type": "result", "subtype": "success", "num_turns": 0, "result": "", "total_cost_usd": 0.0}), 405_100.0);
        assert_eq!(s.context, 0, "/clear");
        // a retry after an hour's sleep (the session's clock stood still, the wall's went on): where it was on the wall
        call(&mut s, 406_000.0, 600_000);
        s.epoch_ms -= 3_600_000.0; // as if the wall clock had been an hour behind this clock before the sleep
        let before = until(&s).unwrap();
        s.apply(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 529: overloaded, trying again in 2s"}), 410_000.0);
        assert!((until(&s).unwrap() - before).abs() < 2.0, "{before} moved to {:?}", until(&s));
        // a stopped call after such a restart wrote the cache all the same: warm again
        s.apply(&json!({"type": "harness_info", "text": "MCP off (the conversation goes on)", "cold": true}), 420_000.0);
        assert_eq!(s.cache_left(420_500.0), Some(0.0), "cold after the change");
        s.apply(&ev(json!({"type": "message_start"})), 421_000.0);
        s.apply(&json!({"type": "result", "subtype": "success", "num_turns": 1, "total_cost_usd": 0.1}), 422_000.0);
        assert_eq!(s.cache_left(422_000.0), Some(299_000.0), "the stopped call made it warm");
        // a restart with another prompt or tools (boss mode, MCP, a profile: `cold` on its event)
        s.apply(&json!({"type": "harness_info", "text": "MCP on: docs (the conversation goes on)", "cold": true}), 423_000.0);
        assert_eq!(s.cache_left(423_500.0), Some(0.0), "cold after a restart with other tools");
        // billed elsewhere, and claude without commands (--disable-slash-commands)
        let mut b = Session::new("", "medium");
        b.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "session_id": "b", "apiKeySource": "ANTHROPIC_API_KEY", "slash_commands": []}), 0.0);
        call(&mut b, 1_000.0, 60_000);
        assert!(b.view()["cache"]["plan"] == false && b.view()["compact"] == false, "{}", b.view()["cache"]);
    }

    #[test]
    fn keeps_subagent_messages_under_their_call() {
        use serde_json::json;
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "stream_event", "event": {"type": "content_block_start", "content_block": {"type": "tool_use", "id": "t1", "name": "Task"}}}), 1.0);
        let blocks = s.blocks.len();
        let sub = json!({"type": "assistant", "parent_tool_use_id": "t1", "message": {"content": [{"type": "tool_use", "id": "x", "name": "Read", "input": {"file_path": "src/a.ts"}}]}});
        s.apply(&sub, 2.0);
        s.apply(&json!({"type": "user", "parent_tool_use_id": "t1", "message": {"content": [{"type": "tool_result", "tool_use_id": "x", "content": "..."}]}}), 3.0);
        assert_eq!(s.blocks.len(), blocks, "nothing added to the main transcript");
        let Block::Tool(t) = s.blocks.last().unwrap() else { panic!() };
        assert_eq!(t.sub, Some((1, "Read src/a.ts".to_string())));
    }

    #[test]
    fn counts_cache_misses() {
        let mut s = Session::new("", "medium");
        let u = |cache_write, cache_read| Usage { input: 10, cache_write, cache_read, output: 50 };
        s.turn_usage = vec![u(9000, 0), u(200, 9000), u(100, 9200), u(9500, 0), u(0, 9600)];
        assert_eq!(s.cache_misses(), 1, "only the fourth turn lost the cache");
        assert_eq!(Session::new("", "medium").cache_misses(), 0);
    }

    /// Review 40: only a call that lost the cache is a miss. A call in flight, a stopped one, a side chat's, one after a
    /// compaction or `/clear` are none, and the last finished call's share stays while the next one runs.
    #[test]
    fn a_miss_is_a_lost_cache_and_nothing_else() {
        let mut s = Session::new("", "medium");
        let mut t = 0.0;
        let mut on = |s: &mut Session, e: Value| { t += 10.0; s.apply(&e, t); };
        let start = || json!({"type": "stream_event", "event": {"type": "message_start"}});
        let end = |write: u64, read: u64| json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 2, "cache_creation_input_tokens": write, "cache_read_input_tokens": read, "output_tokens": 9}}});
        for (write, read) in [(9_000, 0), (300, 9_000)] {
            on(&mut s, start());
            on(&mut s, end(write, read));
        }
        let hit = s.last_call_hit();
        assert!(hit.is_some_and(|h| h > 0.96));
        // the next call runs, and is stopped
        on(&mut s, start());
        assert_eq!((s.cache_misses(), s.last_call_hit()), (0, hit), "a call in flight");
        on(&mut s, json!({"type": "harness_interrupt"}));
        on(&mut s, json!({"type": "result", "subtype": "error_during_execution", "total_cost_usd": 0.0}));
        assert_eq!((s.cache_misses(), s.last_call_hit()), (0, hit), "a stopped one");
        // a side chat's call has a cache of its own
        for e in [start(), end(400, 0)] {
            let mut e = e;
            e["tazuna_chat"] = json!(true);
            on(&mut s, e);
        }
        on(&mut s, start());
        on(&mut s, end(200, 9_300));
        assert_eq!(s.cache_misses(), 0, "a chat answer beside it");
        // compacted: the context is smaller by intent; cleared: gone by intent
        for cut in [json!({"type": "system", "subtype": "compact_boundary", "compact_metadata": {"post_tokens": 2_000}}), json!({"type": "result", "subtype": "success", "num_turns": 0, "result": ""})] {
            on(&mut s, json!({"type": "harness_user", "text": "/clear"}));
            on(&mut s, cut);
            for (write, read) in [(2_000, 1_000), (100, 3_000), (6_000, 3_100)] {
                on(&mut s, start());
                on(&mut s, end(write, read));
            }
        }
        assert_eq!(s.cache_misses(), 0, "after a compaction, after /clear");
        // and a real one still counts
        on(&mut s, start());
        on(&mut s, end(9_500, 0));
        assert_eq!(s.cache_misses(), 1);
    }

    /// The own loop: from when on its cache has probably expired, and why a call read next to nothing from it (the user,
    /// 2026-12-30: a /compact 4 h 22 min after the last step read 0 of 243k, and it looked like a fault).
    #[test]
    fn the_own_loops_cold_cache_is_said_and_explained() {
        const H: f64 = 3_600_000.0;
        let price = Some((0.302, 0.0152, 1.511));
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let call = |s: &mut Session, role: Option<&str>, sent: u64, read: u64| {
            let t = s.now_ms;
            s.apply(&ev(json!({"type": "message_start", "tazuna_request_start": true, "tazuna_role": role})), t + 100.0);
            s.apply(&ev(json!({"type": "message_delta", "tazuna_role": role, "tazuna_cost": 0.01, "usage": {"input_tokens": sent - read, "cache_read_input_tokens": read, "output_tokens": 50}})), t + 2_000.0);
        };
        let new = || { let mut s = Session::new("", "high"); (s.model, s.provider, s.price_m) = ("gpt-6.3-astra".into(), Some("Mortera".into()), price); s };
        let ago = |s: &mut Session, ms: f64| { let l = s.last_step.as_mut().unwrap(); l.at = l.at.map(|a| a - ms); };
        let why = |s: &Session| s.call_bill.last().unwrap().lost.map(|l| (l.why, l.all));
        let mut s = new();
        assert!(s.own_cache().is_none() && s.view()["own_cache"].is_null(), "no call yet");
        call(&mut s, None, 120_000, 0);
        assert_eq!(why(&s), None, "the first call has nothing to read back");
        call(&mut s, None, 243_300, 119_000);
        assert_eq!(why(&s), None);
        // the hint: an hour after the last step, with the whole context at the input price
        let v = s.view()["own_cache"].clone();
        assert!((v["cold_from"].as_f64().unwrap() - wall_ms() - H).abs() < 5_000.0 && v["tokens"] == 243_300 && (v["usd"].as_f64().unwrap() - 0.0735).abs() < 0.0001, "{v}");
        assert_eq!(s.cold_now(s.now_ms), None, "still there, as far as anyone knows");
        ago(&mut s, 4.0 * H + 22.0 * 60_000.0);
        assert_eq!(s.cold_now(s.now_ms), Some(Cold { tokens: 243_300, guess: true, usd: Some(243_300.0 / 1e6 * 0.302) }));
        // the case itself: the summary call sends all of it again
        let mut old = vec![];
        s.calls_changed(&mut old);
        call(&mut s, Some("compaction"), 243_300, 0);
        let l = s.call_bill.last().unwrap().lost.unwrap();
        assert_eq!((l.why, l.all, l.said().as_str()), (LostWhy::Pause, true, "nothing cached: 4 h 22 min since the last step, too long for the provider's cache"));
        let row = s.view()["calls"][2].clone();
        assert!(row["role"] == "Compaction" && row["lost"]["why"] == "pause" && (row["lost"]["idle_ms"].as_f64().unwrap() - 15_720_000.0).abs() < 5_000.0, "{row}");
        assert!(s.view()["calls"][1].get("lost").is_none());
        // compacted: what comes next is another context, small or not
        s.apply(&json!({"type": "system", "subtype": "compact_boundary", "compact_metadata": {"post_tokens": 70_000}}), s.now_ms);
        assert!(s.own_cache().is_none(), "the summary was never sent");
        call(&mut s, None, 72_000, 0);
        assert_eq!(why(&s), None, "after a compaction");
        // gone all the same a moment later; a small part of it left after three quarters of an hour
        call(&mut s, None, 74_000, 0);
        assert_eq!(why(&s), Some((LostWhy::Gone, true)));
        assert!(s.call_bill.last().unwrap().lost.unwrap().said().starts_with("nothing cached: the provider no longer had it, "));
        ago(&mut s, 45.0 * 60_000.0);
        call(&mut s, None, 76_000, 9_000);
        assert_eq!(why(&s), Some((LostWhy::Pause, false)));
        assert_eq!(s.call_bill.last().unwrap().lost.unwrap().said(), "little cached: 45 min since the last step, too long for the provider's cache");
        // a stopped call went out too: its provider has the conversation again
        ago(&mut s, 2.0 * H);
        s.apply(&ev(json!({"type": "message_start", "tazuna_request_start": true})), s.now_ms);
        assert!(s.cold_now(s.now_ms).is_none(), "a call in flight");
        s.apply(&json!({"type": "result", "subtype": "error_during_execution", "total_cost_usd": 0.0}), s.now_ms + 10.0);
        assert!(s.own_cache().is_some() && s.cold_now(s.now_ms).is_none(), "a stopped one");
        // a subagent's call is a conversation of its own
        let was = s.last_step.as_ref().unwrap().sent;
        call(&mut s, Some("subagent"), 90_000, 0);
        assert_eq!((why(&s), s.last_step.as_ref().unwrap().sent), (None, was));
        // another model, then another provider for it: nothing known until its first step, and that one says why it paid
        s.apply(&json!({"type": "harness_switch", "model": "deepseek-v4.1-flash", "effort": "high", "provider": "Mortera", "text": "now DeepSeek"}), s.now_ms);
        s.price_m = price;
        assert!(s.own_cache().is_none(), "another model's cache");
        call(&mut s, None, 80_000, 0);
        assert_eq!(why(&s), Some((LostWhy::Model, true)));
        s.apply(&json!({"type": "system", "subtype": "route_switch", "message": "to B", "price_per_m": [0.3, 0.02, 1.0], "provider": "SubRouter"}), s.now_ms);
        assert!(s.own_cache().is_none());
        call(&mut s, None, 82_000, 0);
        assert_eq!(why(&s), Some((LostWhy::Provider, true)));
        // a provider that never gave anything back has lost nothing
        call(&mut s, None, 84_000, 0);
        assert_eq!(why(&s), None);
        // cleared: gone by intent
        s.apply(&json!({"type": "harness_user", "text": "/clear"}), s.now_ms);
        s.apply(&json!({"type": "result", "subtype": "success", "num_turns": 0, "result": "", "total_cost_usd": 0.0}), s.now_ms);
        assert!(s.own_cache().is_none());
        // on a plan: no price; too small, free, a cached token at the full price, no price at all, Claude: nothing to say
        let mut p = new();
        p.plan_route = true;
        call(&mut p, None, 60_000, 0);
        assert!(p.own_cache().is_some_and(|c| c.1 == 60_000 && c.2.is_none()));
        for (sent, price, model) in [(49_000, price, "gpt-6.3-astra"), (90_000, Some((0.0, 0.0, 0.0)), "gpt-6.3-astra"), (90_000, Some((0.3, 0.3, 1.0)), "gpt-6.3-astra"), (90_000, None, "gpt-6.3-astra"), (90_000, None, "claude-opus-5-6")] {
            let mut s = new();
            (s.price_m, s.model) = (price, model.into());
            call(&mut s, None, sent, sent / 2);
            assert!(s.own_cache().is_none(), "{sent} {price:?} {model}");
            ago(&mut s, 5.0 * H);
            call(&mut s, None, sent, 0);
            assert!(why(&s).is_none() && s.view()["own_cache"].is_null(), "{sent} {price:?} {model}");
        }
    }

    /// Read back from its recordings, a pause is the wall clock's: the time between two of them, a night's sleep in one.
    #[test]
    fn a_pause_between_recordings_is_the_wall_clocks() {
        let mut s = Session::new("", "high");
        (s.model, s.provider, s.price_m, s.replaying) = ("gpt-6.3-astra".into(), Some("Mortera".into()), Some((0.3, 0.015, 1.5)), true);
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let mut call = |base: Option<f64>, t: f64, read: u64| {
            s.replay_base = base;
            s.apply(&ev(json!({"type": "message_start", "tazuna_request_start": true})), t);
            s.apply(&ev(json!({"type": "message_delta", "usage": {"input_tokens": 100_000 - read, "cache_read_input_tokens": read, "output_tokens": 50}})), t + 5_000.0);
            (s.call_bill.last().unwrap().lost, s.own_cache().map(|c| c.0))
        };
        assert_eq!(call(Some(1_798_000_000_000.0), 1_000.0, 50_000), (None, Some(1_798_003_606_000.0)));
        // the next process, two hours after that step's end; then one that says no time
        let (l, from) = call(Some(1_798_007_205_000.0), 1_000.0, 0);
        assert_eq!((l.unwrap().why, l.unwrap().idle_ms, from), (LostWhy::Pause, Some(7_200_000.0), Some(1_798_010_811_000.0)));
        let (l, from) = call(None, 20_000.0, 0);
        assert_eq!((l.unwrap().said().as_str(), from), ("nothing cached: the provider no longer had it", None));
        // cut off in the middle of a call: from when that was sent, not from when the next process finds out
        call(Some(1_798_020_000_000.0), 1_000.0, 90_000);
        s.apply(&ev(json!({"type": "message_start", "tazuna_request_start": true})), 60_000.0);
        s.replaying = false;
        s.apply(&json!({"type": "harness_process_end"}), 70_000.0);
        assert_eq!(s.own_cache().map(|c| c.0), Some(1_798_020_060_000.0 + OWN_CACHE_MS));
        assert!(s.cold_now(70_000.0).is_some_and(|c| c.tokens == 100_000), "long ago");
    }

    #[test]
    fn a_pause_in_words() {
        for (secs, want) in [(0.2, "1 s"), (12.4, "12 s"), (59.4, "59 s"), (59.6, "1 min"), (2_520.0, "42 min"), (3_590.0, "1 h"), (15_720.0, "4 h 22 min"), (90_000.0, "25 h"), (259_200.0, "3 days")] {
            assert_eq!(pause_str(secs), want, "{secs}");
        }
    }

    /// Claude's row for a step stands from its first word on; the step itself runs from its whole input.
    #[test]
    fn a_steps_time_leaves_out_the_models_writing() {
        let mut s = Session::new("", "medium");
        let block = |e: Value| json!({"type": "stream_event", "event": e});
        s.apply(&block(json!({"type": "message_start"})), 0.0);
        s.apply(&block(json!({"type": "content_block_start", "content_block": {"type": "tool_use", "id": "c1", "name": "Write"}})), 1_000.0);
        let whole = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "Write", "input": {"file_path": "a.md", "content": "long"}}]}});
        s.apply(&whole, 31_000.0);
        s.apply(&whole, 31_500.0); // the same message again moves nothing
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "content": "ok"}]}}), 32_000.0);
        let Some(Block::Tool(t)) = s.blocks.last() else { panic!() };
        assert_eq!(t.secs(), Some(1.0), "30 s of writing the file are the model's");
    }

    #[test]
    fn replays_recorded_run() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/recordings/caddy-opus-medium.jsonl");
        let mut r = crate::replay::Replay::load(std::path::Path::new(path), false).unwrap();
        let mut s = Session::new(&r.prompt, &r.effort);
        for (t, e) in r.take(usize::MAX) {
            s.apply(e, *t);
        }
        let tools: Vec<&Tool> = s.blocks.iter().filter_map(|b| if let Block::Tool(t) = b { Some(t) } else { None }).collect();
        assert_eq!(tools.len(), 15);
        assert!(tools.iter().all(|t| t.result.is_some() && !t.input.is_null()));
        assert_eq!(s.turns, 16);
        assert_eq!(s.turn_usage.len(), 16);
        assert_eq!(s.turn_usage.iter().map(|u| u.output).sum::<u64>(), s.usage.output);
        assert_eq!(s.context_window, Some(1_000_000));
        assert!(tools.iter().all(|t| t.secs().unwrap() >= 0.0));
        // the user's own server, read once it answered (engine.rs `read_window`): as `init` says it
        s.apply(&json!({"type": "system", "subtype": "context_window", "context_window": 49_152, "context_window_full": 65_536}), 1.0);
        assert_eq!((s.context_window, s.context_window_full), (Some(49_152), Some(65_536)));
        assert!(matches!(s.blocks.last(), Some(Block::Done(d)) if d.ok));
        assert!((s.usage.estimate() - s.exact_cost.unwrap()).abs() / s.exact_cost.unwrap() < 0.1, "estimate within 10%");
    }

    #[test]
    fn cost_splits_into_money_and_plan_and_limits_show_the_session_share() {
        use serde_json::json;
        let mut s = Session::new("", "");
        s.apply(&json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"five_hour": {"utilization": 0.01}, "seven_day": {"utilization": 0.05}}}}), 0.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 2.0}), 1.0); // claude on the plan
        s.apply(&json!({"type": "harness_switch", "model": "deepseek-v4.1-flash-1017", "effort": "high", "text": "model: deepseek"}), 2.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.1, "tazuna_paid": true}), 3.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.3, "tazuna_paid": true}), 4.0); // cumulative
        s.apply(&json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"five_hour": {"utilization": 0.04}, "seven_day": {"utilization": 0.06}}}}), 5.0);
        let (paid, plan) = s.split_cost();
        assert!((paid - 0.3).abs() < 1e-9 && (plan - 2.0).abs() < 1e-9, "{paid} {plan}");
        assert!((s.exact_cost.unwrap() - 2.3).abs() < 1e-9, "the switch closed the first process's cost");
        assert_eq!((s.limits, s.limits_start), (Some((4.0, 6.0)), Some((1.0, 5.0))));
        assert!(!s.estimated);
        // working time: message to result, finished runs plus the one in progress; the user's idle time left out
        let mut w = Session::new("", "");
        w.apply(&json!({"type": "harness_user", "text": "a"}), 60_000.0);
        assert_eq!(w.busy(90_000.0), 30_000.0, "a run in progress counts up");
        w.apply(&json!({"type": "result", "subtype": "success", "duration_ms": 45_000, "total_cost_usd": 0.1}), 105_000.0);
        w.apply(&json!({"type": "harness_user", "text": "b"}), 3_600_000.0);
        w.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.2}), 3_620_000.0);
        assert_eq!(w.busy(7_200_000.0), 65_000.0);
        assert_eq!(crate::ui::clock_str(3_725_000.0), "1:02:05");
        // a stopped turn: claude reports $0 for 21k tokens; they are priced at list rates instead
        let mut s = Session::new("", "");
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 2, "cache_creation_input_tokens": 8067,
            "cache_read_input_tokens": 13295, "output_tokens": 4}}}), 1.0);
        s.apply(&json!({"type": "result", "subtype": "error_during_execution", "total_cost_usd": 0, "terminal_reason": "aborted_streaming"}), 2.0);
        assert!(s.estimated && (s.split_cost().1 - (2.0 * 4.0 + 8067.0 * 6.0 + 13295.0 * 0.4 + 4.0 * 20.0) / 1e6).abs() < 1e-9, "{:?}", s.split_cost());
        assert_eq!(crate::ui::cost_str(&s), "≈$0.05 on Claude plan");
        // the last plan reading of an earlier session, a window past its reset counting from 0
        let base = std::env::temp_dir().join(format!("tazuna-limits-{}", std::process::id()));
        let dir = base.join("sessions");
        std::fs::create_dir_all(&dir).unwrap();
        let now = unix_now();
        let ev = |h5: f64, reset: u64| json!({"t": 5000, "e": {"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {
            "five_hour": {"utilization": h5, "resetsAt": reset}, "seven_day": {"utilization": 0.14, "resetsAt": now + 9999}}}}}).to_string();
        std::fs::write(dir.join(format!("{}-a-1.jsonl", now - 7200)), format!("{{}}\n{}\n", ev(0.5, now + 99))).unwrap();
        std::fs::write(dir.join(format!("{}-b-2.jsonl", now - 600)), format!("{{}}\n{}\n", ev(0.12, now - 1))).unwrap();
        std::fs::write(dir.join(format!("{}-c-3.jsonl", now - 60)), "{}\n").unwrap();
        let (h5, d7, at, _) = last_limits(&dir).unwrap();
        assert_eq!((h5, (d7 * 10.0).round(), at), (0.0, 140.0, now - 600 + 5), "the newest reading; its 5-hour window has reset");
        // the next look reads only what was written to since: the older one is gone, and still known; a conversation that goes on
        // in an old file has a newer reading; a line cut off is not the last word
        let old = |f: &str| std::fs::File::options().write(true).open(dir.join(f)).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
        std::fs::write(dir.join(format!("{}-b-2.jsonl", now - 600)), "{}\n").unwrap();
        for (age, name) in [(7200, "a-1"), (600, "b-2"), (60, "c-3")] {
            old(&format!("{}-{name}.jsonl", now - age));
        }
        assert_eq!(last_limits(&dir).unwrap().2, now - 600 + 5);
        let later = ev(0.4, now + 99).replace(r#""t":5000"#, r#""t":7190000"#); // (by its name: the time now may have a 5000 in it)
        std::fs::write(dir.join(format!("{}-a-1.jsonl", now - 7200)), format!("{later}\n{}", &later[..later.len() / 2])).unwrap();
        let (h5, _, at, reset) = last_limits(&dir).unwrap();
        assert_eq!((h5, at, reset), (40.0, now - 10, Some(now + 99)));
        std::fs::write(base.join("plan-reading.json"), "{\"looked").unwrap();
        assert_eq!(last_limits(&dir).unwrap().2, now - 10, "a damaged note costs a look");
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn only_a_commands_own_tests_count() {
        let ran = |name: &str, cmd: &str| {
            let mut s = Session::new("", "medium");
            s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "x", "name": name, "input": {"command": cmd}}]}}), 1.0);
            s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "x", "content": "# pass 4\n# fail 0"}]}}), 2.0);
            match &s.blocks[0] { Block::Tool(t) => t.tests, _ => panic!() }
        };
        assert_eq!([ran("Bash", "cd /p && npm test"), ran("bash", "cat ci.log"), ran("Bash", "cd /p && tail -5 out.txt"), ran("Read", "")], [Some((4, 0)), None, None, None]);
    }

    /// A key that is not set: the run failed before it began, and the row under it says where a key is added (review 55).
    #[test]
    fn a_run_that_never_began_failed_and_was_not_cut_off() {
        let end = |more: &[serde_json::Value], text: &str| {
            let mut s = Session::new("", "medium");
            s.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
            more.iter().for_each(|e| s.apply(e, 50.0));
            s.apply(&json!({"type": "harness_notice", "text": text, "error": true, "exited": true}), 100.0);
            match s.blocks.last() { Some(Block::Done(d)) => (d.cut, d.need), _ => panic!("no end: the run goes on") }
        };
        assert_eq!(end(&[], &format!("{}OPENAI_API_KEY is not set", crate::engine::NO_KEY)), (false, Some(Need::Key)));
        assert_eq!(end(&[], "claude exited (code 1)"), (false, None));
        let word = json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "I'll look"}]}});
        assert_eq!(end(&[word], "claude exited (code 1)"), (true, None), "after a word it was cut off");
    }

    #[test]
    fn a_failed_turn_says_why() {
        let msg = r#"[provider error: HTTP 403: {"error":{"message":"请求内容未通过安全检查。","type":"content_policy_violation","code":"content_policy_violation"}}]"#;
        assert!(super::failure_reason(msg).starts_with("the provider's content filter refused"));
        assert_eq!(super::failure_reason("[provider error: HTTP 500: boom]"), "the provider failed (HTTP 500: boom)");
    }

    #[test]
    fn a_providers_refusal_reads_in_words_with_its_own_beside_them_and_says_what_helps() {
        let say = |t: &str| super::refusal(t).map(|(w, n)| (w, n.map_or("", Need::name)));
        let is = |t: &str, want: &str, need: &str| assert_eq!(say(t), Some((want.to_string(), need)), "{t}");
        is("[provider error: HTTP 401: Incorrect API key provided: sk-****-key. (invalid_api_key)]", "the provider refused the key (HTTP 401: Incorrect API key provided: sk-****-key.)", "key");
        is("[provider error: HTTP 402: Insufficient Balance (invalid_request_error)]", "the provider account has no balance left (HTTP 402: Insufficient Balance)", "balance");
        is("[provider error: HTTP 429: You exceeded your current quota. (insufficient_quota)]", "the provider account has no balance left (HTTP 429: You exceeded your current quota.)", "balance");
        is("[provider error: HTTP 403: No access. (permission_error)]", "the provider refused this (HTTP 403: No access.)", "");
        is("[provider error: HTTP 404: No endpoints found for x (free).]", "the provider doesn't serve this model, or not to this account (HTTP 404: No endpoints found for x (free).)", "");
        is(r#"[provider error: HTTP 418: {"odd": true}]"#, "the provider refused this (HTTP 418)", "");
        is("[provider error: io: failed to lookup address information: nodename nor servname provided]", "can't reach the provider: check your internet connection", "");
        assert_eq!(say("[your ChatGPT sign-in is over: sign in again]").map(|r| r.1), Some("sign_in"));
        assert_eq!(say("the model stopped mid-word"), None);
        assert!(super::offline("Connection refused (os error 61)") && !super::offline("HTTP 500: boom"));
    }

    #[test]
    fn claudes_refusals_read_in_tazunas_words() {
        let say = |t: &str| super::claude_refusal(t).map(|(w, n)| (w, n.map_or("", Need::name)));
        let is = |t: &str, want: &str, need: &str| assert_eq!(say(t), Some((want.to_string(), need)), "{t}");
        is("Credit balance is too low", "the Anthropic API account claude pays with has no balance left", "");
        is("API Error: Unable to connect to API (ENOTFOUND)", "can't reach Claude: check your internet connection (ENOTFOUND)", "");
        is(r#"API Error: 529 {"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, "Claude is overloaded: try again in a moment", "");
        is(r#"API Error: 500 {"type":"error","error":{"type":"api_error","message":"Internal server error"}}"#, "Claude failed (HTTP 500: Internal server error)", "");
        is("API Error: 502 <html></html>", "Claude failed (HTTP 502)", "");
        is("Not logged in · Please run /login", CLAUDE_NOT_SIGNED_IN, "claude");
        assert_eq!(say("Your organization has disabled API key authentication").map(|r| r.1), Some("claude"));
        assert_eq!(say("You've hit your session limit, resets 3pm"), None, "said well already");
        // a certificate or a proxy is not a missing network
        assert!(say("API Error: Unable to connect to API: self signed certificate").is_none_or(|(w, _)| !w.contains("internet connection")));
    }

    /// The window's view is built from the first block and call that may have changed only (`view_since`). Whatever comes, in
    /// whatever order, what the window puts together from it is the whole view.
    #[test]
    fn a_view_from_its_first_change_adds_up_to_the_whole_view() {
        let mut sent = 0;
        for seed in 1..=24u64 {
            let (mut old, mut blocks, mut rows) = (vec![], Vec::<Value>::new(), Vec::<Value>::new());
            super::random_run(seed, |s, k, roll| {
                if roll(50) == 0 {
                    s.mark_rejected(0);
                }
                if roll(3) != 0 {
                    return;
                }
                let (from, v) = s.view_since(&mut old);
                let (list, calls) = (v["blocks"].as_array().unwrap(), v["calls"].as_array().unwrap());
                let calls_from = v["calls_from"].as_u64().unwrap() as usize;
                assert!(from <= blocks.len() && calls_from <= rows.len(), "seed {seed}, event {k}: a gap");
                blocks.truncate(from);
                blocks.extend(list.iter().cloned());
                rows.truncate(calls_from);
                rows.extend(calls.iter().cloned());
                sent += list.len();
                let whole = s.view();
                assert_eq!(json!(blocks), whole["blocks"], "seed {seed}, after event {k}");
                assert_eq!(json!(rows), whole["calls"], "seed {seed}, after event {k}");
                // (the messages waiting come after the blocks: they are sent again with each)
                blocks.truncate(s.blocks.len());
            });
        }
        assert!(sent > 2_000, "{sent}");
    }

    /// tazuna closed or died while the tests ran: the check read "checking", its spinner turning, whenever the conversation
    /// was opened again (Sign-off, 2026-12-23).
    #[test]
    fn a_check_its_program_ended_with_is_not_running_when_the_conversation_is_opened_again() {
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "harness_user", "text": "fix it"}), 0.0);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "done", "total_cost_usd": 0.1, "duration_ms": 9}), 10.0);
        s.apply(&json!({"type": "harness_verify_start", "cmd": "make test"}), 20.0);
        s.apply(&json!({"type": "harness_process_end"}), 30.0);
        assert_eq!(s.activity, Activity::Done);
        let v = s.view();
        let check = v["blocks"].as_array().unwrap().iter().find(|b| b["kind"] == "verify").unwrap().clone();
        assert_eq!((check["ok"].clone(), check["stopped"].clone(), check["secs"].clone()), (json!(false), json!(true), json!(0.01)), "{check}");
        // opened while another window runs it: still at it there
        s.at_work_elsewhere();
        let open = |s: &Session| s.blocks.iter().filter(|b| matches!(b, Block::Verify(v) if v.ok.is_none() && !v.stopped)).count();
        assert_eq!(open(&s), 1);
        // one stopped before the message that window is at now stays stopped
        s.apply(&json!({"type": "harness_verify_done", "ok": false, "stopped": true, "secs": 1.0}), 40.0);
        s.apply(&json!({"type": "harness_user", "text": "go on"}), 50.0);
        s.at_work_elsewhere();
        assert_eq!(open(&s), 0);
    }

    #[test]
    fn a_failed_turn_carries_what_it_needs_and_the_program_ending_after_it_is_no_second_failure() {
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "harness_user", "text": "hi"}), 0.0);
        s.apply(&json!({"type": "assistant", "error": "authentication_failed", "is_api_error_message": true, "parent_tool_use_id": null,
            "message": {"model": "<synthetic>", "content": [{"type": "text", "text": "Not logged in · Please run /login"}]}}), 10.0);
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": true, "result": "Not logged in · Please run /login", "total_cost_usd": 0, "duration_ms": 42}), 20.0);
        let n = s.blocks.len();
        let last = |s: &Session| s.view()["blocks"].as_array().unwrap().last().unwrap().clone();
        assert_eq!((last(&s)["kind"].clone(), last(&s)["need"].clone()), (json!("done"), json!("claude")));
        s.apply(&json!({"type": "harness_notice", "text": "claude ended (exit code 1)", "error": true, "exited": true}), 30.0);
        assert_eq!(s.blocks.len(), n, "the turn's failure is the news");
        // after a turn that went well its ending is
        s.apply(&json!({"type": "harness_user", "text": "again"}), 40.0);
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "total_cost_usd": 0, "duration_ms": 42}), 50.0);
        assert_eq!(last(&s)["need"], json!(null));
        s.apply(&json!({"type": "harness_notice", "text": "claude ended (exit code 1)", "error": true, "exited": true}), 60.0);
        assert_eq!(last(&s)["kind"], json!("notice"));
    }

    #[test]
    fn a_message_that_could_not_start_says_its_turn_is_over() {
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "harness_user", "text": "keep this draft"}), 0.0);
        s.apply(&json!({"type": "harness_info", "text": "starting claude: program not found", "error": true, "ended": true}), 1.0);
        s.apply(&json!({"type": "harness_info", "text": "hook failed", "error": true}), 2.0);
        let blocks = s.view()["blocks"].clone();
        assert_eq!((blocks[1]["ended"].clone(), blocks[2]["ended"].clone()), (json!(true), json!(null)));
    }

    #[test]
    fn claude_not_signed_in_is_one_error_in_tazunas_words_not_also_the_answer() {
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "harness_user", "text": "what is a haiku?"}), 0.0);
        s.apply(&json!({"type": "assistant", "error": "authentication_failed", "is_api_error_message": true, "parent_tool_use_id": null,
            "message": {"model": "<synthetic>", "content": [{"type": "text", "text": "Not logged in · Please run /login"}]}}), 10.0);
        s.apply(&json!({"type": "result", "subtype": "success", "is_error": true, "result": "Not logged in · Please run /login", "total_cost_usd": 0, "duration_ms": 42}), 20.0);
        let kinds: Vec<String> = s.view()["blocks"].as_array().unwrap().iter().map(|b| b["kind"].as_str().unwrap().to_string()).collect();
        assert_eq!(kinds, ["prompt", "notice", "done"]);
        assert!(matches!(&s.blocks[1], Block::Notice { text, error: true, .. } if text == CLAUDE_NOT_SIGNED_IN));
        assert!(claude_login_error("Login expired · Please run /login") && claude_login_error("Failed to authenticate: OAuth session expired and could not be refreshed"));
        assert!(claude_login_error("Failed to authenticate: this login reached its time limit and cannot be renewed. Run `claude auth login` to sign in again, or use `claude setup-token` and set CLAUDE_CODE_OAUTH_TOKEN for unattended jobs"));
        // a gateway on the own loop saying the same words is not claude: no claude advice
        let mut own = Session::new("", "high");
        own.apply(&json!({"type": "harness_user", "text": "hi"}), 0.0);
        own.apply(&json!({"type": "result", "subtype": "error", "is_error": true, "result": "HTTP 401: OAuth token has expired", "tazuna_paid": true}), 1.0);
        assert!(matches!(&own.blocks[1], Block::Notice { text, .. } if text != CLAUDE_NOT_SIGNED_IN));
        // what Retry sends again, and the failed try gone once it does
        assert_eq!(s.retryable(), Some((0, "what is a haiku?".to_string())));
        s.apply(&json!({"type": "harness_retry"}), 30.0);
        assert!(s.blocks.len() == 1 && s.retryable().is_none() && s.working_for(40.0) == 10.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Five, seven, five."}]}}), 50.0);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "Five, seven, five.", "total_cost_usd": 0.01}), 60.0);
        assert!(s.retryable().is_none(), "answered");
        // text before a step is not the answer: a turn that said what it would do, then failed, is retried
        s.apply(&json!({"type": "harness_user", "text": "check the config"}), 70.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "I'll check the config."}, {"type": "tool_use", "id": "r1", "name": "Read", "input": {"file_path": "a"}}]}}), 71.0);
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "r1", "content": "x"}]}}), 72.0);
        s.apply(&json!({"type": "result", "subtype": "error", "is_error": true, "result": "API Error: 529 overloaded", "total_cost_usd": 0.02}), 73.0);
        assert_eq!(s.retryable().map(|r| r.1), Some("check the config".to_string()));
        // a reply you stopped one sentence in: its part is no answer, Retry asks again (review 17: "nothing to retry")
        let mut part = Session::new("", "high");
        part.apply(&json!({"type": "harness_user", "text": "explain the backoff"}), 0.0);
        part.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "The backoff starts at"}]}}), 1.0);
        part.apply(&json!({"type": "harness_interrupt"}), 2.0);
        part.apply(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "total_cost_usd": 0}), 3.0);
        assert_eq!(part.retryable().map(|r| r.1), Some("explain the backoff".to_string()));
        // a switch after it: its line stays, and the new reply comes under it
        s.apply(&json!({"type": "harness_switch", "model": "mock-coder-7b", "effort": "", "text": "model: Mock Coder 7B: the conversation continues on Mock Coder 7B"}), 74.0);
        s.apply(&json!({"type": "harness_retry"}), 75.0);
        let last: Vec<String> = s.view()["blocks"].as_array().unwrap().iter().rev().take(2).map(|b| b["text"].as_str().unwrap_or_default().to_string()).collect();
        assert_eq!(last, ["── continued on Mock Coder 7B ──", "check the config"]);
    }

    #[test]
    fn a_turns_changes_and_their_undo_come_back_with_the_recording() {
        let events = [json!({"type": "harness_user", "text": "change it"}), json!({"type": "result", "subtype": "success", "result": "done", "total_cost_usd": 0}),
            Change::event("t0", "t1", &[crate::turns::File { path: "NOTES.md".into(), added: Some(3), removed: Some(0), status: 'A', ..Default::default() }]),
            json!({"type": "harness_undone", "after": "t1"})];
        let mut s = Session::new("", "high");
        for e in &events {
            s.apply(e, 0.0);
        }
        let c = &s.changes[0];
        assert_eq!((c.before.as_str(), c.after.as_str(), c.files[0].path.as_str(), c.files[0].status, c.at_block, c.undone), ("t0", "t1", "NOTES.md", 'A', 1, true));
        // redone: the turn's card again
        s.apply(&json!({"type": "harness_redone", "after": "t1"}), 0.0);
        assert!(!s.changes[0].undone);
    }

    #[test]
    fn the_answer_to_the_pass_note_is_split_off_the_reply() {
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "harness_user", "text": "fix it"}), 0.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Looking."}]}}), 1.0);
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "text", "text": crate::engine::GREEN}]}}), 2.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "The diff matches the request.\n\nSummary: fixed it."}]}}), 3.0);
        let blocks = s.view()["blocks"].as_array().unwrap().clone();
        let last = blocks.iter().rev().find(|b| b["kind"] == "text").unwrap();
        assert_eq!((last["check"].as_str(), last["text"].as_str()), (Some("The diff matches the request."), Some("Summary: fixed it.")));
        // a line before a step first ("Let me check the diff."): the check is in the words after it
        let mut two = Session::new("", "high");
        two.apply(&json!({"type": "user", "message": {"content": [{"type": "text", "text": crate::engine::GREEN}]}}), 0.0);
        two.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Let me check the diff."},
            {"type": "tool_use", "id": "d1", "name": "bash", "input": {"command": "git diff"}}]}}), 1.0);
        two.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "d1", "content": "diff"}]}}), 2.0);
        two.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "The diff matches.\n\nSummary: done."}]}}), 3.0);
        let texts: Vec<Value> = two.view()["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "text").cloned().collect();
        assert!(texts[0]["check"].is_null());
        assert_eq!((texts[1]["check"].as_str(), texts[1]["text"].as_str()), (Some("The diff matches."), Some("Summary: done.")));
        // the words before the note, and one paragraph alone after it, stay as they are
        assert!(blocks.iter().find(|b| b["kind"] == "text").unwrap()["check"].is_null());
        let mut one = Session::new("", "high");
        one.apply(&json!({"type": "user", "message": {"content": [{"type": "text", "text": crate::engine::GREEN}]}}), 0.0);
        one.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Done: fixed it."}]}}), 1.0);
        assert!(one.view()["blocks"][0]["check"].is_null());
    }

    #[test]
    fn a_step_runs_from_the_users_answer() {
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "bash", "input": {"command": "ls -la"}}]}}), 1000.0);
        s.apply(&json!({"type": "harness_permission", "tool": "bash", "input": {"command": "ls -la"}}), 1010.0);
        s.apply(&json!({"type": "harness_permission_done", "tool": "bash", "allow": true, "mode": "default"}), 8000.0);
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "content": "ok"}]}}), 8700.0);
        let Block::Tool(t) = &s.blocks[0] else { panic!() };
        assert_eq!(t.secs(), Some(0.7), "the 7 s of waiting for Allow are not the step's");
        // a page's question comes in the middle of its step: 1 s before it and 2 s after it, not the 60 s of the wait, given an
        // answer or taken back (the user signed in)
        for (at, done) in [(100_000.0, json!({"type": "harness_permission_done", "tool": crate::browse::TOOL, "allow": true, "mode": "default"})), (200_000.0, json!({"type": "harness_permission_gone", "at": 0}))] {
            let mut s = Session::new("", "high");
            s.apply(&json!({"type": "harness_user", "text": "sign in"}), at);
            s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "b1", "name": "browser", "input": {"do": "login"}}]}}), at);
            s.apply(&json!({"type": "harness_permission", "tool": crate::browse::TOOL, "input": {"url": "a.example"}}), at + 1000.0);
            s.apply(&done, at + 61_000.0);
            s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "b1", "content": "ok"}]}}), at + 63_000.0);
            assert_eq!(s.blocks.iter().find_map(|b| if let Block::Tool(t) = b { t.secs() } else { None }), Some(3.0), "{done}");
        }
        // a question from inside a subagent: its call is not on this screen, and the subagent's own step keeps its time
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Task", "input": {"prompt": "look"}}]}}), 10_000.0);
        s.apply(&json!({"type": "harness_permission", "tool": "Bash", "input": {"command": "rm x"}}), 20_000.0);
        s.apply(&json!({"type": "harness_permission_done", "tool": "Bash", "allow": true, "mode": "default"}), 190_000.0);
        let Some(Block::Tool(t)) = s.blocks.iter().rev().find(|b| matches!(b, Block::Tool(x) if x.id == "t1")) else { panic!() };
        assert_eq!(t.started_ms, 10_000.0);
    }

    /// The window counted a running step from when it drew it: 40 minutes were 1 s again once the conversation was left and
    /// opened (the user, 2027-01-01).
    #[test]
    fn a_running_step_says_since_when() {
        let mut s = Session::new("", "high");
        s.epoch_ms = 1_000_000.0;
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "bash", "input": {"command": "ls -la"}}]}}), 1000.0);
        assert_eq!(s.view()["blocks"][0]["since"], 1_001_000);
        s.apply(&json!({"type": "harness_permission", "tool": "bash", "input": {"command": "ls -la"}}), 1010.0);
        s.apply(&json!({"type": "harness_permission_done", "tool": "bash", "allow": true, "mode": "default"}), 8000.0);
        assert_eq!(s.view()["blocks"][0]["since"], 1_008_000, "from the user's answer");
        // (a terminal that opens it from another computer only now)
        let mut there = Session::new("", "");
        there.take_view(&s.view(), &[], &mut Default::default(), 5000.0);
        let Block::Tool(t) = &there.blocks[0] else { panic!() };
        assert!((there.epoch_ms + t.started_ms - 1_008_000.0).abs() < 1.0, "{}", t.started_ms);
        s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "content": "ok"}]}}), 8700.0);
        assert!(s.view()["blocks"][0].get("since").is_none(), "done: its `secs`");
    }

    #[test]
    fn a_model_picked_before_the_first_message_is_the_one_the_route_line_names() {
        let mut s = Session::new("", "");
        s.apply(&json!({"type": "harness_route", "lane": "small", "model": "claude-sonnet-5-5", "effort": "medium", "reason": "tiny repo, 5 tracked files",
            "profile": "lean", "escalate": "claude-opus-5-5 high"}), 0.0);
        assert!(matches!(&s.blocks[0], Block::Notice { text, .. } if text.ends_with(", escalates to Opus 5.5 high if tests fail")));
        s.apply(&json!({"type": "harness_switch", "model": "mock-coder-7b", "effort": "", "text": "model: Mock Coder 7B from here on"}), 1.0);
        let Block::Notice { text, .. } = &s.blocks[0] else { panic!() };
        assert_eq!(crate::ui::lane_notice(text).as_deref(), Some("started on Mock Coder 7B, lean profile (tiny repo, 5 tracked files)"), "{text}");
        // a switch that carries the conversation: a line where it continues, in the window
        s.apply(&json!({"type": "harness_switch", "model": "claude-opus-5-5", "effort": "high", "text": "model: Opus 5.5 (high): the conversation continues on Opus 5.5"}), 2.0);
        assert_eq!(s.view()["blocks"][2]["text"], "── continued on Opus 5.5 ──");
    }

    #[test]
    fn a_running_own_loop_turn_costs_its_models_prices() {
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "deepseek-v4.1-flash-1017", "price_per_m": [0.15, 0.003, 0.6]}), 0.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 10000, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 90000, "output_tokens": 2000}}}), 10.0);
        assert!((s.cost() - 0.00297).abs() < 1e-6, "{} not at Claude's prices", s.cost());
        let mut c = Session::new("", "medium");
        c.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 0.0);
        assert!(c.price_m.is_none(), "claude sessions keep the list prices until claude reports the cost");
    }

    #[test]
    fn a_turn_keeps_how_it_was_paid_through_a_model_switch() {
        // a call as the own loop sends it (`charged`: what it says the call cost) or as claude does (None)
        let call = |s: &mut Session, t: f64, fresh: u64, cached: u64, out: u64, charged: Option<f64>| {
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), t);
            let mut d = json!({"type": "message_delta", "usage": {"input_tokens": fresh, "cache_creation_input_tokens": 0, "cache_read_input_tokens": cached, "output_tokens": out}});
            if let Some(c) = charged {
                d["tazuna_cost"] = json!(c);
            }
            s.apply(&json!({"type": "stream_event", "event": d}), t + 1.0);
        };
        let mut s = Session::new("", "high");
        // two calls on a provider's model, a billed result; then /model to Opus on the plan and one more turn. The own
        // loop's figures are not what the price list gives for the tokens: the first is the provider's own (`usage.cost`),
        // the second has a cache write's surcharge in it. The rows are those figures, and they add up to the run.
        s.apply(&json!({"type": "system", "subtype": "init", "model": "deepseek-v4.1-flash-1017", "price_per_m": [0.15, 0.003, 0.6], "provider": "SubRouter"}), 0.0);
        call(&mut s, 1.0, 10_000, 0, 500, Some(0.0021));
        call(&mut s, 3.0, 1_000, 10_000, 2_000, Some(0.00141));
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0021 + 0.00141, "tazuna_paid": true}), 5.0);
        let v = s.view();
        let cheap: Vec<f64> = v["calls"].as_array().unwrap().iter().map(|c| c["cost"].as_f64().unwrap()).collect();
        assert_eq!(cheap, [0.0021, 0.00141]);
        assert!((cheap[0] - s.estimate(&Usage { input: 10_000, cache_write: 0, cache_read: 0, output: 500 })).abs() > 1e-6, "not the list price of its tokens");
        let run = v["blocks"].as_array().unwrap().last().unwrap()["run_cost"].as_f64().unwrap();
        assert!((cheap.iter().sum::<f64>() - run).abs() < 1e-12 && v["calls"][0].get("estimate").is_none(), "{cheap:?} against {run}");
        s.apply(&json!({"type": "harness_switch", "model": "claude-opus-5-5", "effort": "medium", "text": "now Opus"}), 6.0);
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 7.0);
        call(&mut s, 8.0, 2_000, 11_000, 300, None);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.02}), 10.0);
        let v = s.view();
        let done: Vec<&Value> = v["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "done").collect();
        assert_eq!((&done[0]["model"], &done[0]["plan"], &done[0]["provider"], &done[0]["price_m"]), (&json!("deepseek-v4.1-flash-1017"), &json!(false), &json!("SubRouter"), &json!([0.15, 0.003, 0.6])));
        assert_eq!((&done[1]["model"], &done[1]["plan"], &done[1]["provider"], &done[1]["price_m"]), (&json!("claude-opus-5-5"), &json!(true), &Value::Null, &json!([4.0, 0.4, 20.0])));
        // the earlier calls cost what they cost then, each under its own model: not Opus's rates after the switch
        let calls = v["calls"].as_array().unwrap();
        assert_eq!(calls.iter().take(2).map(|c| c["cost"].as_f64().unwrap()).collect::<Vec<_>>(), cheap);
        assert_eq!((&calls[0]["model"], &calls[0]["provider"], &calls[2]["model"], &calls[2]["role"], &calls[2]["provider"]),
            (&json!("deepseek-v4.1-flash-1017"), &json!("SubRouter"), &json!("claude-opus-5-5"), &Value::Null, &Value::Null));
        // claude's own call: an estimate at list prices, and it says so (its exact total comes with the result)
        assert!((calls[2]["cost"].as_f64().unwrap() - Usage { input: 2_000, cache_write: 0, cache_read: 11_000, output: 300 }.estimate()).abs() < 1e-12);
        assert_eq!(calls[2]["estimate"], json!(true));
        // a route switch inside the own loop before any call used anything (the first route refused it): the run is the
        // new route's alone
        let mut r = Session::new("", "high");
        r.apply(&json!({"type": "system", "subtype": "init", "model": "glm-5.3", "price_per_m": [1.0, 0.1, 2.0], "provider": "SubRouter"}), 0.0);
        r.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 0.5);
        r.apply(&json!({"type": "system", "subtype": "route_switch", "message": "now https://openrouter.ai/api/v1: HTTP 503", "price_per_m": [2.0, 0.2, 4.0], "provider": "OpenRouter"}), 1.0);
        call(&mut r, 2.0, 1_000_000, 0, 0, Some(2.0));
        r.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 2.0, "tazuna_paid": true}), 4.0);
        let v = r.view();
        let done = v["blocks"].as_array().unwrap().iter().rfind(|b| b["kind"] == "done").unwrap();
        assert_eq!((&done["provider"], &done["price_m"], done.get("providers"), v["calls"][1]["cost"].as_f64()), (&json!("OpenRouter"), &json!([2.0, 0.2, 4.0]), None, Some(2.0)));
        // the route changes after a call was paid: two providers in one run. Nobody stands for the whole of it, no one
        // price list either: both are named in order, and each call keeps its own
        let mut m = Session::new("", "high");
        m.apply(&json!({"type": "system", "subtype": "init", "model": "glm-5.3", "price_per_m": [1.0, 0.1, 2.0], "provider": "SubRouter"}), 0.0);
        call(&mut m, 1.0, 1_000_000, 0, 0, Some(1.0));
        m.apply(&json!({"type": "system", "subtype": "route_switch", "message": "now https://openrouter.ai/api/v1: HTTP 503", "price_per_m": [2.0, 0.2, 4.0], "provider": "OpenRouter"}), 3.0);
        call(&mut m, 4.0, 1_000_000, 0, 0, Some(2.0));
        m.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 3.0, "tazuna_paid": true}), 6.0);
        // the next run stays on the second route: one provider again
        m.apply(&json!({"type": "harness_user", "text": "more"}), 7.0);
        call(&mut m, 8.0, 500_000, 0, 0, Some(1.0));
        m.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 4.0, "tazuna_paid": true}), 9.0);
        let v = m.view();
        let done: Vec<&Value> = v["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "done").collect();
        assert_eq!((&done[0]["provider"], &done[0]["price_m"], &done[0]["providers"], &done[0]["plan"]), (&Value::Null, &Value::Null, &json!(["SubRouter", "OpenRouter"]), &json!(false)));
        assert_eq!((&v["calls"][0]["provider"], &v["calls"][1]["provider"]), (&json!("SubRouter"), &json!("OpenRouter")));
        assert_eq!((&done[1]["provider"], done[1].get("providers")), (&json!("OpenRouter"), None));
    }

    #[test]
    fn a_claude_run_on_an_api_key_is_paid_not_on_the_plan() {
        // claude's init names where its key comes from: "none" is the subscription's login
        let run = |source: Value| {
            let mut s = Session::new("", "medium");
            s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "apiKeySource": source}), 0.0);
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 0.5);
            s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.4}), 1.0);
            let v = s.view();
            let d = v["blocks"].as_array().unwrap().last().unwrap().clone();
            (d["plan"].clone(), d["provider"].clone(), d["price_m"].clone(), v["calls"][0]["provider"].clone())
        };
        assert_eq!(run(json!("ANTHROPIC_API_KEY")), (json!(false), json!("Anthropic API"), json!([4.0, 0.4, 20.0]), json!("Anthropic API")));
        assert_eq!(run(json!("none")), (json!(true), Value::Null, json!([4.0, 0.4, 20.0]), Value::Null));
        assert_eq!(run(Value::Null).0, json!(true), "a recording whose init does not say");
    }

    #[test]
    fn a_runs_subagent_calls_are_counted_for_its_receipt() {
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "look"}), 1.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 2.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Agent", "input": {"description": "explore"}}]}}), 3.0);
        // the subagent: two model calls, the first in two parts (one message id)
        for (id, name) in [("m1", "Read"), ("m1", "Grep"), ("m2", "Read")] {
            s.apply(&json!({"type": "assistant", "parent_tool_use_id": "t1", "message": {"id": id, "content": [{"type": "tool_use", "id": "x", "name": name, "input": {"path": "a"}}]}}), 4.0);
        }
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.4}), 9.0);
        s.apply(&json!({"type": "harness_user", "text": "thanks"}), 10.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.5}), 11.0);
        let v = s.view();
        let done: Vec<&Value> = v["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "done").collect();
        assert_eq!((&done[0]["sub_calls"], done[1].get("sub_calls"), v["calls"].as_array().unwrap().len()), (&json!(2), None, 1));
    }

    /// A send the app refused: its notice says so in the view (`rejected`), an error before it does not.
    #[test]
    fn a_refused_sends_notice_is_marked_in_the_view() {
        let mut s = Session::new("", "");
        s.apply(&json!({"type": "harness_info", "text": "the model's process exited", "error": true}), 0.0);
        let from = s.blocks.len();
        s.apply(&json!({"type": "harness_user", "text": "hi"}), 1.0);
        s.apply(&json!({"type": "harness_info", "text": crate::models::CLAUDE_MISSING, "error": true, "ended": true}), 2.0);
        s.mark_rejected(from);
        let v = s.view();
        let notices: Vec<&Value> = v["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "notice").collect();
        assert_eq!(notices.iter().map(|b| b.get("rejected").cloned()).collect::<Vec<_>>(), [None, Some(json!(true))], "{notices:?}");
        assert_eq!((notices[1]["error"].as_bool(), notices[1]["ended"].as_bool()), (Some(true), Some(true)), "the other fields as they were");
        // a mode picked just before the send says so first: only the refusal's own notice is marked
        let mut s = Session::new("", "");
        s.apply(&json!({"type": "harness_user", "text": "a"}), 0.0);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "ok", "total_cost_usd": 0.0}), 1.0);
        let from = s.blocks.len();
        s.apply(&json!({"type": "harness_info", "text": "mode: ask"}), 2.0);
        s.apply(&json!({"type": "harness_info", "text": "refused", "error": true, "ended": true}), 3.0);
        s.mark_rejected(from);
        let marked = |s: &Session| s.view()["blocks"].as_array().unwrap().iter().filter(|b| b["rejected"] == true).map(|b| b["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(marked(&s), ["refused"]);
        // blocks before it go (a retry of the message before it): the mark stays on its notice
        s.apply(&json!({"type": "harness_retry"}), 4.0);
        assert_eq!(marked(&s), ["refused"], "{:?}", s.rejected);
        // and goes with it (/rewind)
        let n = s.blocks.len() - 1;
        s.truncate(n);
        assert!(marked(&s).is_empty() && s.rejected.is_empty());
    }

    /// A queued message the stop gave back to the box says so in its place, and the blocks after it keep theirs.
    #[test]
    fn a_queued_message_given_back_says_so_in_its_place() {
        let mut s = Session::new("", "");
        s.apply(&json!({"type": "harness_user", "text": "slow one"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "a follow up\nwith a second line"}), 1.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Thinking slowly."}]}}), 2.0);
        let n = s.blocks.len();
        s.apply(&json!({"type": "harness_unqueued", "text": "a follow up\nwith a second line"}), 3.0);
        assert_eq!(s.blocks.len(), n);
        assert!(s.blocks.iter().any(|b| matches!(b, Block::Notice { text, .. } if text == "not sent, back in the box: a follow up…")));
        assert!(!s.blocks.iter().any(|b| matches!(b, Block::Prompt(p) if p.starts_with("a follow up"))) && s.last_prompt == "slow one");
    }

    #[test]
    fn working_counts_the_tests_a_fix_round_a_queued_message_and_stops_with_the_run() {
        let call = |s: &mut Session, t: f64| s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), t);
        let result = |s: &mut Session, t: f64| s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.1}), t);
        let mut s = Session::new("", "");
        s.apply(&json!({"type": "harness_user", "text": "a"}), 10_000.0);
        call(&mut s, 10_500.0);
        assert_eq!(s.working_for(15_000.0), 5_000.0);
        result(&mut s, 20_000.0);
        assert_eq!((s.working_for(20_050.0), s.busy(20_050.0)), (0.0, 10_000.0));
        // the tests after the result count from their start ("Working 0 s" stood through a verification), and add to
        // the work done; so does the round that fixes them
        s.apply(&json!({"type": "harness_verify_start", "cmd": "cargo test", "round": 1}), 20_100.0);
        assert_eq!((s.working_for(24_000.0), s.busy(24_000.0)), (3_900.0, 13_900.0));
        s.apply(&json!({"type": "harness_verify_done", "ok": false, "secs": 6.0, "output": "", "final": false}), 26_100.0);
        assert_eq!((s.working_for(26_150.0), s.busy(26_150.0)), (0.0, 16_000.0));
        s.apply(&json!({"type": "harness_verify_feedback", "round": 1, "max": 2}), 26_200.0);
        call(&mut s, 26_300.0);
        assert_eq!(s.working_for(30_000.0), 3_800.0);
        result(&mut s, 31_000.0);
        assert_eq!(s.busy(40_000.0), 20_800.0);
        // the next message, an hour on: its own count
        s.apply(&json!({"type": "harness_user", "text": "b"}), 3_600_000.0);
        assert_eq!(s.working_for(3_602_000.0), 2_000.0);
        // a second message queued while the first runs: the first's result ends that count, the queued one's call starts
        // its own (it stood at 0 s)
        s.apply(&json!({"type": "harness_user", "text": "c"}), 3_603_000.0);
        assert_eq!(s.working_for(3_604_000.0), 4_000.0);
        result(&mut s, 3_605_000.0);
        call(&mut s, 3_605_100.0);
        assert_eq!(s.working_for(3_610_000.0), 4_900.0);
        // a hard stop (no result): the run ends there, and the next message counts from itself, not from the killed one
        s.apply(&json!({"type": "harness_notice", "text": "stopped, send a message to continue", "error": false}), 3_611_000.0);
        let worked = s.busy(3_611_000.0);
        assert_eq!((s.working_for(3_700_000.0), s.busy(3_700_000.0)), (0.0, worked), "nothing runs after the stop");
        s.apply(&json!({"type": "harness_user", "text": "d"}), 3_900_000.0);
        assert_eq!(s.working_for(3_903_000.0), 3_000.0);
        // the process gone mid-run: the same
        s.apply(&json!({"type": "harness_notice", "text": "claude exited (code 1)", "error": true}), 3_904_000.0);
        assert_eq!((s.working_for(3_950_000.0), s.busy(3_950_000.0)), (0.0, worked + 4_000.0));
    }

    #[test]
    fn an_old_recording_says_nothing_it_does_not_hold() {
        // no init event (a result alone): no billing fields at all, and a call without its model
        let mut s = Session::new("", "low");
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 0.5);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.01}), 1.0);
        let v = s.view();
        let done = v["blocks"].as_array().unwrap().last().unwrap().as_object().unwrap();
        assert!(!["model", "plan", "provider", "price_m"].iter().any(|k| done.contains_key(*k)), "{done:?}");
        assert!(v["calls"][0].get("model").is_none());
        // the own loop before 0.1.193: its init names the model and its prices, not who was paid: nobody is named
        let mut o = Session::new("", "high");
        o.apply(&json!({"type": "system", "subtype": "init", "model": "deepseek-v4.1-flash-1017", "price_per_m": [0.15, 0.003, 0.6]}), 0.0);
        o.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.01}), 1.0);
        let v = o.view();
        let done = v["blocks"].as_array().unwrap().last().unwrap();
        assert_eq!((&done["plan"], &done["provider"], &done["price_m"]), (&json!(false), &Value::Null, &json!([0.15, 0.003, 0.6])));
        // a Claude model the core has no list prices for: on the plan, no prices, and its calls without a model (their
        // cost is a rough figure)
        let mut c = Session::new("", "medium");
        c.apply(&json!({"type": "system", "subtype": "init", "model": "claude-sonnet-5-5"}), 0.0);
        c.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 0.5);
        c.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.01}), 1.0);
        let v = c.view();
        let done = v["blocks"].as_array().unwrap().last().unwrap();
        assert_eq!((&done["plan"], &done["price_m"], v["calls"][0].get("model")), (&json!(true), &Value::Null, None));
    }

    /// While a turn runs its cost is an estimate, at the prices of the model that runs: a Haiku turn read $0.64 at Opus's
    /// rates and $0.02 when it ended (2026-12-29).
    #[test]
    fn a_running_turn_costs_what_its_own_model_does() {
        use serde_json::json;
        let running = |model: &str| {
            let mut s = Session::new("", "");
            s.apply(&json!({"type": "system", "subtype": "init", "model": model}), 0.0);
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 10, "cache_creation_input_tokens": 8000, "cache_read_input_tokens": 20_000, "output_tokens": 1000}}}), 1.0);
            s.cost()
        };
        let at = |i: f64, read: f64, out: f64| (10.0 * i + 8000.0 * i * 1.5 + 20_000.0 * read + 1000.0 * out) / 1e6;
        for (model, want) in [("claude-opus-5-6", at(4.0, 0.2, 20.0)), ("claude-sonnet-5-6", at(2.0, 0.1, 10.0)), ("claude-haiku-5-5", at(0.1, 0.01, 0.5)), ("claude-fable-5-2", at(8.0, 0.2, 40.0))] {
            assert!((running(model) - want).abs() < 1e-9, "{model}: {} instead of {want}", running(model));
        }
        let unknown = Usage { input: 10, cache_write: 8000, cache_read: 20_000, output: 1000 }.estimate();
        assert!((running("claude-unknown-9") - unknown).abs() < 1e-9, "a model without a price here: the rough figure as before");
    }

    #[test]
    fn cost_adds_up_across_restarted_processes() {
        use serde_json::json;
        let mut s = Session::new("", "low");
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.01}), 1.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.03}), 2.0); // same process: cumulative
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 2.5);
        s.apply(&json!({"type": "harness_notice", "text": "stopped"}), 3.0);
        assert!(s.in_flight().is_none(), "a killed call stops its clock");
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.005}), 4.0); // resumed process restarts at $0
        assert!((s.cost() - 0.035).abs() < 1e-9, "{}", s.cost());
        // under each answer its own share, not the total so far: $0.01, $0.02, $0.005 (design review 6); the stopped run in
        // between ends on its own
        let own: Vec<f64> = s.blocks.iter().filter_map(|b| if let Block::Done(d) = b { d.run_cost } else { None }).collect();
        assert_eq!(own.len(), 4);
        assert!((own[0] - 0.01).abs() < 1e-9 && (own[1] - 0.02).abs() < 1e-9 && own[2] == 0.0 && (own[3] - 0.005).abs() < 1e-9, "{own:?}");
        assert!(matches!(&s.blocks[3], Block::Done(d) if !d.stopped), "a notice that is no stop of the user's: not `stopped`");
        assert!(s.view()["calls"][0]["cost"].is_null(), "the call cut off: its cost is not known");
        // `/resume` replays: each recording's process starts again at $0; a slash command (no tokens) kept claude's
        // figure for its process alone: $55.63 on screen, then $17.98 after /mcp (2026-11-06)
        let mut r = Session::new("", "low");
        r.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 32.5}), 1.0);
        r.apply(&json!({"type": "harness_process_end"}), 2.0);
        r.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 18.0}), 3.0);
        r.apply(&json!({"type": "result", "subtype": "success", "num_turns": 0, "total_cost_usd": 18.0}), 4.0);
        assert!((r.cost() - 50.5).abs() < 1e-9, "{}", r.cost());
        assert!(!r.blocks.iter().any(|b| matches!(b, Block::Notice { .. })), "the end of a process shows nothing");
    }

    /// A model call as the own loop sends it: `charged` what it says the call cost.
    fn paid_call(s: &mut Session, t: f64, fresh: u64, cached: u64, out: u64, charged: f64) {
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), t);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "tazuna_cost": charged,
            "usage": {"input_tokens": fresh, "cache_creation_input_tokens": 0, "cache_read_input_tokens": cached, "output_tokens": out}}}), t + 1.0);
    }

    fn dones(v: &Value) -> Vec<(usize, Value)> {
        v["blocks"].as_array().unwrap().iter().enumerate().filter(|(_, b)| b["kind"] == "done").map(|(i, b)| (i, b.clone())).collect()
    }

    #[test]
    fn a_hard_stop_closes_its_run_into_its_own_receipt() {
        // two calls on SubRouter ($1.00, $0.10) and a third cut off, esc twice (the process killed: no result), a new message
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "glm-5.3", "price_per_m": [1.0, 0.1, 2.0], "provider": "SubRouter"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "a"}), 1.0);
        paid_call(&mut s, 2.0, 1000, 0, 10, 1.0);
        paid_call(&mut s, 4.0, 1000, 0, 10, 0.1);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 6.0);
        s.apply(&json!({"type": "harness_interrupt"}), 7.0);
        s.apply(&json!({"type": "harness_notice", "text": "stopped, send a message to continue", "error": false}), 8.0);
        assert!((s.cost() - 1.1).abs() < 1e-9, "the stopped run's spend stays in the conversation's total: {}", s.cost());
        s.apply(&json!({"type": "harness_user", "text": "b"}), 10.0);
        paid_call(&mut s, 11.0, 1000, 0, 10, 0.1);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.1, "tazuna_paid": true}), 13.0);
        assert!((s.cost() - 1.2).abs() < 1e-9, "it fell to $0.10: {}", s.cost());
        let v = s.view();
        let d = dones(&v);
        assert_eq!(d.len(), 2, "the stopped run has a receipt of its own");
        assert_eq!((&d[0].1["stopped"], &d[0].1["ok"], &d[0].1["provider"], &d[0].1["plan"], d[0].1.get("estimate")), (&json!(true), &json!(false), &json!("SubRouter"), &json!(false), None));
        assert!((d[0].1["run_cost"].as_f64().unwrap() - 1.1).abs() < 1e-9 && (d[1].1["run_cost"].as_f64().unwrap() - 0.1).abs() < 1e-9, "{:?}", d);
        // the next answer's receipt lists its own call alone (it listed $1.00, $0.10, $0.10 under "Paid to SubRouter $0.10")
        let calls = v["calls"].as_array().unwrap();
        // a call goes to the first done block from where it began (`block`: the blocks there were then)
        let under = |lo: usize, hi: usize| calls.iter().filter(|c| (lo..=hi).contains(&(c["block"].as_u64().unwrap() as usize))).map(|c| c["cost"].clone()).collect::<Vec<_>>();
        assert_eq!(under(0, d[0].0), [json!(1.0), json!(0.1), Value::Null], "the call cut off: its cost is not known");
        assert_eq!(under(d[0].0 + 1, d[1].0), [json!(0.1)]);
        // a stop and then /model: the old calls stay under their own payer
        let mut m = Session::new("", "high");
        m.apply(&json!({"type": "system", "subtype": "init", "model": "glm-5.3", "price_per_m": [1.0, 0.1, 2.0], "provider": "SubRouter"}), 0.0);
        m.apply(&json!({"type": "harness_user", "text": "a"}), 1.0);
        paid_call(&mut m, 2.0, 1000, 0, 10, 1.0);
        m.apply(&json!({"type": "harness_notice", "text": "stopped, send a message to continue", "error": false}), 4.0);
        m.apply(&json!({"type": "harness_switch", "model": "claude-opus-5-5", "effort": "high", "text": "model: Opus"}), 5.0);
        m.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "apiKeySource": "none"}), 6.0);
        m.apply(&json!({"type": "harness_user", "text": "b"}), 7.0);
        m.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 8.0);
        m.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.3}), 9.0);
        let d = dones(&m.view());
        assert_eq!((&d[0].1["provider"], &d[1].1["plan"]), (&json!("SubRouter"), &json!(true)));
        assert!((m.cost() - 1.3).abs() < 1e-9 && (m.split_cost().0 - 1.0).abs() < 1e-9, "{:?}", m.split_cost());
        // a crash mid-run on claude: its calls at list prices, said to be an estimate, and the error is no stop of the user's
        let mut c = Session::new("", "medium");
        c.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "apiKeySource": "none"}), 0.0);
        c.apply(&json!({"type": "harness_user", "text": "a"}), 1.0);
        c.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 2.0);
        c.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 1000, "output_tokens": 100}}}), 3.0);
        c.apply(&json!({"type": "harness_notice", "text": "claude exited (code 1)", "error": true}), 4.0);
        let d = dones(&c.view());
        assert_eq!((&d[0].1["stopped"], &d[0].1["estimate"], &d[0].1["plan"]), (&json!(false), &json!(true), &json!(true)));
        assert!((d[0].1["run_cost"].as_f64().unwrap() - 0.006).abs() < 1e-9 && (c.cost() - 0.006).abs() < 1e-9);
        // a restart while nothing runs closes no run
        c.apply(&json!({"type": "harness_notice", "text": "── new conversation ──", "error": false}), 5.0);
        assert_eq!(dones(&c.view()).len(), 1);
    }

    #[test]
    fn a_turn_after_clear_is_its_own() {
        // claude counts from $0 again after /clear: the next turn's receipt is its own tokens and cost, not the
        // conversation's ("$0 … The same without the cache $4.14")
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "apiKeySource": "none"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "a"}), 1.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 2.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 500_000, "cache_read_input_tokens": 9_000_000, "output_tokens": 20_000}}}), 3.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 4.0}), 4.0);
        s.apply(&json!({"type": "harness_user", "text": "/clear"}), 5.0);
        s.apply(&json!({"type": "result", "subtype": "success", "num_turns": 0, "total_cost_usd": 0.0}), 6.0);
        s.apply(&json!({"type": "harness_user", "text": "hi"}), 7.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 8.0);
        s.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 2_000, "cache_read_input_tokens": 0, "output_tokens": 50}}}), 9.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.01}), 10.0);
        let d: Vec<&Block> = s.blocks.iter().filter(|b| matches!(b, Block::Done(_))).collect();
        let [Block::Done(_), Block::Done(clear), Block::Done(hi)] = d[..] else { panic!() };
        assert_eq!((clear.run_cost, clear.run_usage.total_in()), (Some(0.0), 0));
        assert_eq!((hi.run_usage.input, hi.run_usage.cache_read, hi.run_usage.output), (2_000, 0, 50));
        assert!((hi.run_cost.unwrap() - 0.01).abs() < 1e-9, "{:?}", hi.run_cost);
        assert!((s.cost() - 4.01).abs() < 1e-9, "what was reported before the clear stays: {}", s.cost());
    }

    /// The window says "Stopping…" from the user's stop until the run ends, by its result or a hard stop's notice; a stop
    /// with nothing running says nothing (a stop of 8.7 s looked like clicks that did nothing, 2026-12-12).
    #[test]
    fn the_view_says_stopping_until_the_run_ends() {
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-4-6"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "a"}), 1.0);
        assert_eq!(s.view()["stopping"], false);
        s.apply(&json!({"type": "harness_interrupt"}), 2.0);
        assert_eq!(s.view()["stopping"], true);
        s.apply(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "total_cost_usd": 0.0}), 3.0);
        assert_eq!(s.view()["stopping"], false, "ended by its result");
        s.apply(&json!({"type": "harness_user", "text": "b"}), 4.0);
        s.apply(&json!({"type": "harness_interrupt"}), 5.0);
        assert_eq!(s.view()["stopping"], true);
        s.apply(&json!({"type": "harness_notice", "text": "stopped, send a message to continue", "error": false}), 6.0);
        assert_eq!(s.view()["stopping"], false, "ended by the hard stop");
        s.apply(&json!({"type": "harness_interrupt"}), 7.0);
        assert_eq!(s.view()["stopping"], false, "nothing runs");
    }

    #[test]
    fn a_stopped_turn_says_its_cost_is_an_estimate_or_not_known() {
        // claude reports $0 for a stopped turn: tazuna's figure at list prices is "about", and on a model without list
        // prices in the core no amount is claimed (it was Opus's rates, shown as "Paid to Anthropic API $0.18")
        let stopped = |model: &str| {
            let mut s = Session::new("", "medium");
            s.apply(&json!({"type": "system", "subtype": "init", "model": model, "apiKeySource": "ANTHROPIC_API_KEY"}), 0.0);
            s.apply(&json!({"type": "harness_user", "text": "a"}), 1.0);
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 2.0);
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 20_000, "output_tokens": 5_000}}}), 3.0);
            s.apply(&json!({"type": "harness_interrupt"}), 4.0);
            s.apply(&json!({"type": "result", "subtype": "error_during_execution", "total_cost_usd": 0.0}), 5.0);
            let v = s.view();
            (dones(&v)[0].1.clone(), s.cost())
        };
        let (opus, total) = stopped("claude-opus-5-5");
        assert_eq!((&opus["estimate"], &opus["provider"], &opus["stopped"]), (&json!(true), &json!("Anthropic API"), &json!(true)));
        assert!((opus["run_cost"].as_f64().unwrap() - 0.18).abs() < 1e-9 && (total - 0.18).abs() < 1e-9);
        let (sonnet, total) = stopped("claude-sonnet-5-5");
        assert_eq!((&sonnet["estimate"], &sonnet["run_cost"], &sonnet["price_m"]), (&json!(true), &Value::Null, &Value::Null));
        assert_eq!(total, 0.0, "nor in the total");
        // a turn that ended as reported says nothing of the kind
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.1}), 1.0);
        assert!(dones(&s.view())[0].1.get("estimate").is_none());
    }

    #[test]
    fn bedrock_vertex_or_a_gateway_is_not_the_plan() {
        // claude says apiKeySource "none" there too: tazuna writes what it saw set into the init (live.rs)
        let run = |env: Value| {
            let mut s = Session::new("", "medium");
            s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "apiKeySource": "none", "tazuna_env": env}), 0.0);
            s.apply(&json!({"type": "stream_event", "event": {"type": "message_start"}}), 0.5);
            s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.4}), 1.0);
            let d = dones(&s.view())[0].1.clone();
            (d["plan"].clone(), d["provider"].clone(), crate::ui::cost_str(&s))
        };
        assert_eq!(run(json!(["CLAUDE_CODE_USE_BEDROCK"])), (json!(false), json!("Bedrock"), "$0.40".to_string()));
        assert_eq!(run(json!(["CLAUDE_CODE_USE_VERTEX"])), (json!(false), json!("Vertex"), "$0.40".to_string()));
        assert_eq!(run(json!(["ANTHROPIC_BASE_URL"])), (json!(false), Value::Null, "$0.40".to_string()), "a gateway: billed, the payer not known");
        assert_eq!(run(json!([])), (json!(true), Value::Null, "$0.40 on Claude plan".to_string()));
    }

    #[test]
    fn a_plan_routes_run_is_plan_money_at_its_reference_price() {
        // Mistral Vibe's DeepSeek read "$0" on every call and "Paid to Mistral Vibe $0" (the user, 2026-11-25): its calls at
        // Mistral's API price, on the receipt as Claude plan runs are (plan, nothing paid), the header naming the plan
        let vibe = |s: &mut Session, price: Value| {
            s.apply(&json!({"type": "system", "subtype": "init", "model": "deepseek-v4-1-flash-1017", "price_per_m": price, "provider": "Mistral Vibe", "plan": true}), 0.0);
            s.apply(&json!({"type": "harness_user", "text": "fix it"}), 1.0);
        };
        let mut s = Session::new("", "high");
        vibe(&mut s, json!([0.3, 0.007, 1.2]));
        paid_call(&mut s, 2.0, 100_000, 900_000, 10_000, 0.0483);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0483, "tazuna_paid": true}), 4.0);
        let v = s.view();
        let d = dones(&v)[0].1.clone();
        assert_eq!((&d["plan"], &d["provider"], &d["price_m"], &d["run_cost"], &v["calls"][0]["cost"]),
            (&json!(true), &json!("Mistral Vibe"), &json!([0.3, 0.007, 1.2]), &json!(0.0483), &json!(0.0483)));
        assert_eq!((s.split_cost(), crate::ui::cost_str(&s)), ((0.0, 0.0483), "$0.05 on Mistral Vibe plan".to_string()));
        // a plan's catalog that lists no price: the plan, no money (no $0 at API prices, no price list)
        let mut z = Session::new("", "high");
        vibe(&mut z, json!([0, 0, 0]));
        paid_call(&mut z, 2.0, 1_000, 0, 100, 0.0);
        z.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0, "tazuna_paid": true}), 4.0);
        let d = dones(&z.view())[0].1.clone();
        assert_eq!((&d["plan"], &d["price_m"], crate::ui::cost_str(&z)), (&json!(true), &Value::Null, "on Mistral Vibe plan".to_string()));
        // then claude on its plan in the same session: two plans, "on plans"
        s.apply(&json!({"type": "harness_switch", "model": "claude-opus-5-5", "effort": "medium", "text": "now Opus"}), 5.0);
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 5.5);
        paid_call(&mut s, 6.0, 1_000, 0, 100, 0.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.5}), 8.0);
        assert_eq!(crate::ui::cost_str(&s), "$0.55 on plans");
        // a rewind that cuts the Vibe reply keeps its money, and the plan it is on
        let mut r = Session::new("", "high");
        vibe(&mut r, json!([0.3, 0.007, 1.2]));
        paid_call(&mut r, 2.0, 100_000, 900_000, 10_000, 0.0483);
        r.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0483, "tazuna_paid": true}), 4.0);
        r.truncate(0);
        assert_eq!((r.plans.clone(), crate::ui::cost_str(&r)), (vec![("Mistral Vibe".to_string(), false)], "$0.05 on Mistral Vibe plan".to_string()));
        // Devin (engine.rs: its calls at its catalog's price): a priced model is plan money at that price; a free one (a
        // promotion) is no plan money, its receipt "$0" (it read the plan without a price)
        let devin = |price: Value, plan: bool, charged: f64| {
            let mut s = Session::new("", "high");
            s.apply(&json!({"type": "system", "subtype": "init", "model": "swe-2-1", "price_per_m": price, "provider": "Devin", "plan": plan}), 0.0);
            s.apply(&json!({"type": "harness_user", "text": "fix it"}), 1.0);
            paid_call(&mut s, 2.0, 10_000, 90_000, 1_000, charged);
            s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": charged, "tazuna_paid": true}), 4.0);
            let d = dones(&s.view())[0].1.clone();
            (d["run_cost"].clone(), d["estimate"].clone(), d["plan"].clone(), crate::ui::cost_str(&s))
        };
        assert_eq!(devin(json!([4.0, 0.2, 20.0]), true, 0.078), (json!(0.078), Value::Null, json!(true), "$0.08 on Devin plan".to_string()));
        // a free promotion model shows "free" in the header instead of "≈$0"
        assert_eq!(devin(json!([0, 0, 0]), false, 0.0), (json!(0.0), Value::Null, json!(false), "free".to_string()));
        // an unpriced plan before its first result: the plan, not "≈$0"
        let mut k = Session::new("", "high");
        k.apply(&json!({"type": "system", "subtype": "init", "model": "kimi-k3", "price_per_m": [0, 0, 0], "provider": "Kimi Code", "plan": true}), 0.0);
        paid_call(&mut k, 1.0, 1_000, 0, 100, 0.0);
        assert_eq!(crate::ui::cost_str(&k), "on Kimi Code plan");
    }

    #[test]
    fn a_route_switch_off_a_plan_is_billed() {
        // the engine leaves no fallback across a plan's key, and a route_switch clears the plan: its calls are paid
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "m", "price_per_m": [0.3, 0.007, 1.2], "provider": "Mistral Vibe", "plan": true}), 0.0);
        s.apply(&json!({"type": "system", "subtype": "route_switch", "message": "now https://openrouter.ai/api/v1: HTTP 503", "price_per_m": [2.0, 0.2, 4.0], "provider": "OpenRouter"}), 1.0);
        paid_call(&mut s, 2.0, 1_000_000, 0, 0, 2.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 2.0, "tazuna_paid": true}), 4.0);
        let d = dones(&s.view())[0].1.clone();
        assert_eq!((&d["plan"], &d["provider"], s.split_cost(), crate::ui::cost_str(&s)), (&json!(false), &json!("OpenRouter"), (2.0, 0.0), "$2.00".to_string()));
    }

    #[test]
    fn a_chat_answer_carries_the_sessions_billing() {
        // a session on a `claude-…` id through SubRouter (the own loop); the router answers a question as a chat, whose
        // process's init main.rs drops: it is paid to SubRouter, and its cost is its own beside the session's process
        let mut s = Session::new("", "high");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "price_per_m": [5.0, 0.5, 25.0], "provider": "SubRouter"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "fix it"}), 1.0);
        paid_call(&mut s, 2.0, 100_000, 0, 1_000, 1.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 1.0, "tazuna_paid": true}), 4.0);
        s.apply(&json!({"type": "harness_user", "text": "what is a monad"}), 5.0);
        paid_call(&mut s, 6.0, 2_000, 0, 400, 0.02);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.02, "tazuna_chat": true}), 8.0);
        // the session's process goes on: its next result is cumulative ($1.30 = $1.00 + $0.30)
        s.apply(&json!({"type": "harness_user", "text": "and the tests"}), 9.0);
        paid_call(&mut s, 10.0, 30_000, 0, 500, 0.3);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 1.3, "tazuna_paid": true}), 12.0);
        let d = dones(&s.view());
        assert_eq!((&d[1].1["plan"], &d[1].1["provider"], d[1].1.get("estimate")), (&json!(false), &json!("SubRouter"), None), "it said: not billed");
        let own: Vec<f64> = d.iter().map(|(_, b)| b["run_cost"].as_f64().unwrap()).collect();
        assert!((own[1] - 0.02).abs() < 1e-9 && (own[2] - 0.3).abs() < 1e-9 && (s.cost() - 1.32).abs() < 1e-9, "{own:?} {}", s.cost());
    }

    /// Pictures made on the way (make.rs): a card on the call that asked for them, one of the user's own without a reply, and what
    /// they cost in the conversation's sum, but in no reply's that did not ask for them.
    #[test]
    fn made_pictures_stand_on_their_call_and_the_users_own_are_no_reply() {
        let file = |n: u64| json!({"path": format!("/m/{n}.png")});
        let card = |id: &str, call: &str, state: &str, files: Vec<Value>, own: bool| json!({"id": id, "call": call, "title": "T", "by": "M", "via": "X", "state": state, "want": 2, "takes": [{"said": "First", "files": files, "cost": 0.02}], "own": own});
        let made = |s: &Session| s.view()["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "tool").map(|b| b["made"].clone()).collect::<Vec<_>>();
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "two logos"}), 1.0);
        let call = |id: &str, p: &str| json!({"type": "tool_use", "id": id, "name": crate::make::TOOL, "input": {"prompt": p}});
        s.apply(&json!({"type": "assistant", "message": {"content": [call("t1", "a fox"), call("t2", "an owl")]}}), 2.0);
        // each on the call with its words, whichever came first
        s.apply(&json!({"type": "harness_made", "made": card("m2", "an owl", "making", vec![], false)}), 3.0);
        s.apply(&json!({"type": "harness_made", "made": card("m1", "a fox", "making", vec![], false)}), 3.0);
        s.apply(&json!({"type": "harness_made", "made": card("m2", "an owl", "done", vec![file(1)], false)}), 4.0);
        let m = made(&s);
        assert!(m[0]["id"] == "m1" && m[0]["state"] == "making" && m[1]["id"] == "m2" && m[1]["state"] == "done", "{m:?}");
        // one that is not here (another conversation's, come late) is not put on what happens to be open
        s.apply(&json!({"type": "harness_made", "made": card("m9", "x", "done", vec![file(9)], false)}), 4.0);
        s.apply(&json!({"type": "harness_made", "made": card("m8", "x", "making", vec![], true)}), 4.0);
        assert_eq!(s.made.len(), 2);
        s.apply(&json!({"type": "harness_heard", "cost": 0.02, "model": "m", "via": "X"}), 5.0);
        for id in ["t1", "t2"] { s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "ok"}]}}), 6.0); }
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.1}), 7.0);
        // the user's own: its words, its card, an end that is no reply's
        s.apply(&json!({"type": "harness_make", "text": "/image a cat", "made": card("made-7", "a cat", "making", vec![], true)}), 8.0);
        let v = s.view();
        let b = &v["blocks"].as_array().unwrap()[v["blocks"].as_array().unwrap().len() - 3..];
        assert!(b[0]["kind"] == "prompt" && b[0]["text"] == "/image a cat" && b[1]["id"] == "made-7" && b[1]["running"] == false && b[1]["made"]["state"] == "making" && b[2]["kind"] == "done" && b[2]["made"] == true, "{b:?}");
        // a reply runs meanwhile; what the pictures cost is not its own
        s.apply(&json!({"type": "harness_user", "text": "go on"}), 9.0);
        s.apply(&json!({"type": "harness_made", "made": card("made-7", "a cat", "done", vec![file(2), file(3)], true)}), 10.0);
        s.apply(&json!({"type": "harness_heard", "cost": 0.5, "model": "m", "via": "X", "own": true}), 10.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.3}), 11.0);
        let d: Vec<Value> = s.view()["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "done").cloned().collect();
        let own: Vec<f64> = d.iter().map(|b| (b["run_cost"].as_f64().unwrap_or(0.0) * 100.0).round() / 100.0).collect();
        assert!(own == [0.12, 0.0, 0.2] && (s.cost() - 0.82).abs() < 1e-9 && d[2].get("heard").is_none(), "{own:?} {}", s.cost());
        assert!(matches!(s.blocks.iter().find(|b| matches!(b, Block::Tool(t) if t.id == "made-7")), Some(Block::Tool(t)) if t.result.as_deref() == Some("/m/2.png\n/m/3.png\n$0.02 by M through X")), "for the terminal, which draws none");
        // only what changed goes to the window, a card far up too
        s.view_since(&mut vec![]);
        s.apply(&json!({"type": "harness_made", "made": card("m1", "a fox", "done", vec![file(4)], false)}), 12.0);
        let (from, v) = s.view_since(&mut vec![]);
        assert!(from <= 1 && v["blocks"].to_string().contains("/m/4.png"), "{from}");
        // as another tazuna gets it, and opened again after it was closed in the middle
        let mut there = Session::new("", "medium");
        let mut came = back::Came::default();
        there.take_view(&s.view(), &[], &mut came, 12.0);
        there.take_view(&s.view(), &[], &mut came, 13.0);
        assert_eq!((made(&there), there.made.len()), (made(&s), 3));
        assert_eq!(there.blocks.iter().filter(|b| matches!(b, Block::Done(d) if d.made)).count(), 1);
        s.apply(&json!({"type": "harness_make", "text": "/image a dog", "made": card("made-8", "a dog", "making", vec![], true)}), 13.0);
        s.replayed(14.0, None);
        assert!(made(&s)[3]["state"] == "failed" && made(&s)[3]["why"] == "tazuna was closed before it came." && made(&s)[1]["state"] == "done");
        // a subagent's call is not on this screen: its card stands on the call it works in
        s.apply(&json!({"type": "harness_user", "text": "ask someone"}), 15.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a1", "name": "Agent", "input": {}}]}}), 16.0);
        s.apply(&json!({"type": "harness_made", "made": card("m5", "y", "making", vec![], false)}), 17.0);
        assert_eq!(s.made.last().unwrap().0, "a1");
    }

    /// A `/build`: the plan with who works on each step, and what helpers on other models cost: in the turn's sum and the
    /// chat's, split by who is paid.
    #[test]
    fn a_plan_names_its_helpers_and_their_cost_is_in_the_sums() {
        let mut s = Session::new("", "high");
        let mut t = 0.0;
        let mut on = |s: &mut Session, e: Value| { t += 1000.0; s.apply(&e, t) };
        let plan = |st: [&str; 2]| json!({"type": "harness_plan", "steps": [{"text": "the base", "status": st[0]}, {"text": "tests", "status": st[1]}]});
        let sub = |id: &str, title: &str| json!({"type": "system", "subtype": "task_started", "task_type": "local_agent", "task_id": id, "tool_use_id": id, "description": title, "subagent_type": "worker"});
        on(&mut s, json!({"type": "system", "subtype": "init", "model": "claude-opus-5-6"}));
        on(&mut s, json!({"type": "harness_user", "text": "/build it"}));
        assert_eq!(s.view()["planning"], false, "a command of the project's own by that name has no plan");
        on(&mut s, json!({"type": "harness_team", "on": true}));
        assert_eq!(s.view()["planning"], true, "it reads first");
        on(&mut s, plan(["doing", "todo"]));
        assert_eq!(s.view()["planning"], false);
        on(&mut s, sub("helper-1", "2: tests"));
        on(&mut s, plan(["done", "doing"]));
        let v = s.view();
        assert_eq!(v["plan"], json!([{"text": "the base", "status": "done", "by": null, "secs": 2.0}, {"text": "tests", "status": "doing", "by": "helper-1", "secs": null}]));
        for (via, cost, on_plan) in [("SubRouter", json!(0.02), false), ("SubRouter", json!(0.03), false), ("Claude", json!(0.5), true), ("Mortera", json!(0), false), ("Mortera", json!(null), false)] {
            on(&mut s, json!({"type": "harness_helped", "cost": cost, "plan": on_plan, "model": "m", "via": via, "id": "helper-1"}));
        }
        on(&mut s, json!({"type": "result", "subtype": "success", "total_cost_usd": 2.0}));
        let (paid, plan_part) = s.split_cost();
        assert!((s.cost() - 2.55).abs() < 1e-9 && (paid - 0.05).abs() < 1e-9 && (plan_part - 2.5).abs() < 1e-9, "{} {paid} {plan_part}", s.cost());
        let d = dones(&s.view())[0].1.clone();
        assert!((d["run_cost"].as_f64().unwrap() - 2.55).abs() < 1e-9);
        assert_eq!(d["helped"], json!([["SubRouter", 0.05, false], ["Claude", 0.5, true]]), "a free one is not named");
        // one that says it after the turn's end (it was stopped): still that turn's, and not the next one's
        on(&mut s, json!({"type": "harness_helped", "cost": 0.1, "plan": false, "model": "m", "via": "SubRouter", "id": "helper-1"}));
        let d = dones(&s.view())[0].1.clone();
        assert!((d["run_cost"].as_f64().unwrap() - 2.65).abs() < 1e-9 && (d["helped"][0][1].as_f64().unwrap() - 0.15).abs() < 1e-9 && (s.cost() - 2.65).abs() < 1e-9, "{d}");
        // the next message: its receipt starts anew; an unfinished plan stays, a finished one goes
        on(&mut s, json!({"type": "harness_user", "text": "go on"}));
        assert!(s.plan.len() == 2 && !s.planning());
        on(&mut s, plan(["done", "done"]));
        on(&mut s, json!({"type": "result", "subtype": "success", "total_cost_usd": 2.1}));
        let next = dones(&s.view())[1].1.clone();
        assert!(next["helped"].as_array().is_none_or(Vec::is_empty) && (next["run_cost"].as_f64().unwrap() - 0.1).abs() < 1e-9 && (s.cost() - 2.75).abs() < 1e-9, "{next}");
        on(&mut s, json!({"type": "harness_user", "text": "/build more"}));
        assert!(s.view()["plan"].as_array().unwrap().is_empty() && s.planning());
        // a plan of its own: the first one's helper worked on another step two
        on(&mut s, plan(["todo", "todo"]));
        assert_eq!(s.view()["plan"][1]["by"], Value::Null);
        s.truncate(0);
        assert!(s.plan.is_empty(), "gone back to before it");
        // one that ends without a plan (stopped, or a small job) waits for none
        on(&mut s, json!({"type": "harness_user", "text": "/build a little"}));
        assert!(s.planning());
        on(&mut s, json!({"type": "result", "subtype": "success", "total_cost_usd": 2.2}));
        assert!(!s.planning());
    }

    #[test]
    fn a_background_subagents_later_calls_count_in_the_next_turn() {
        // a subagent that goes on after its turn ended: its count on the first turn is fixed there, the calls after count in
        // the turn whose total they are in (claude's next result)
        let sub = |s: &mut Session, id: &str, t: f64| s.apply(&json!({"type": "assistant", "parent_tool_use_id": "t1", "message": {"id": id, "content": [{"type": "text", "text": "…"}]}}), t);
        let mut s = Session::new("", "medium");
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "look around in the background"}), 1.0);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Agent", "input": {"run_in_background": true}}]}}), 2.0);
        sub(&mut s, "m1", 3.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.4}), 4.0);
        sub(&mut s, "m2", 5.0);
        sub(&mut s, "m3", 6.0);
        let first = |s: &Session| dones(&s.view())[0].1["sub_calls"].clone();
        assert_eq!(first(&s), json!(1), "it kept growing after the turn ended");
        s.apply(&json!({"type": "harness_user", "text": "thanks"}), 7.0);
        s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.6}), 8.0);
        assert_eq!((first(&s), &dones(&s.view())[1].1["sub_calls"]), (json!(1), &json!(2)));
    }

    #[test]
    fn working_starts_at_a_hand_over_a_review_and_a_held_message() {
        let result = |s: &mut Session, t: f64| s.apply(&json!({"type": "result", "subtype": "success", "total_cost_usd": 0.1}), t);
        let mut s = Session::new("", "");
        s.apply(&json!({"type": "harness_user", "text": "a"}), 1_000.0);
        result(&mut s, 2_000.0);
        // the cascade hands the task over to the stronger model: work, before that model's first call
        s.apply(&json!({"type": "harness_escalate", "model": "claude-opus-5-5", "effort": "high"}), 3_000.0);
        assert_eq!(s.working_for(5_000.0), 2_000.0, "Working 0 s");
        result(&mut s, 6_000.0);
        // a self-review round
        s.apply(&json!({"type": "harness_review"}), 7_000.0);
        assert_eq!(s.working_for(8_000.0), 1_000.0);
        result(&mut s, 9_000.0);
        // a message sent during the tests waits for them, then starts
        s.apply(&json!({"type": "harness_verify_start", "cmd": "cargo test", "round": 1}), 10_000.0);
        s.apply(&json!({"type": "harness_user", "text": "b"}), 11_000.0);
        s.apply(&json!({"type": "harness_verify_done", "ok": true, "secs": 2.0, "output": "", "final": true}), 12_000.0);
        assert_eq!(s.working_for(12_500.0), 0.0);
        s.apply(&json!({"type": "harness_held_start"}), 13_000.0);
        assert_eq!(s.working_for(14_000.0), 1_000.0);
    }

    /// A recording a model of its own provider listened to (hear.rs): in the answer's cost, the conversation's and what was
    /// paid for, on a plan too, before the process says a figure and after.
    #[test]
    fn what_a_listener_cost_is_the_answers_too() {
        let mut s = Session::new("claude-opus-5-5", "high");
        let mut t = 0.0;
        let mut on = |s: &mut Session, e: Value| { t += 1_000.0; s.apply(&e, t) };
        let result = |c: f64| json!({"type": "result", "subtype": "success", "total_cost_usd": c, "duration_ms": 2_000});
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let runs = |s: &Session| s.blocks.iter().filter_map(|b| if let Block::Done(d) = b { d.run_cost } else { None }).collect::<Vec<_>>();
        for (n, c, want) in [(0.02, 0.10, 0.12), (0.005, 0.15, 0.055)] {
            on(&mut s, json!({"type": "harness_user", "text": "how does it sound?"}));
            on(&mut s, json!({"type": "harness_heard", "cost": n, "model": "m", "via": "X"}));
            on(&mut s, result(c));
            assert!(near(*runs(&s).last().unwrap(), want), "{:?}", runs(&s));
        }
        assert!(near(s.exact_cost.unwrap(), 0.175) && near(s.split_cost().0, 0.025), "{:?} {:?}", s.exact_cost, s.split_cost());
        // each reply says its own, by who was paid, and one two were paid on says both
        for (n, via) in [(0.001, "X"), (0.002, "Y"), (0.004, "X")] {
            on(&mut s, json!({"type": "harness_heard", "cost": n, "model": "m", "via": via}));
        }
        on(&mut s, json!({"type": "harness_heard", "cost": null, "via": "Z"}));
        on(&mut s, json!({"type": "harness_heard", "cost": 0.0, "via": "Z", "what": "see"}));
        on(&mut s, result(0.15));
        on(&mut s, result(0.15));
        assert!(near(s.exact_cost.unwrap(), 0.182), "one that was free adds nothing: {:?}", s.exact_cost);
        let v = s.view();
        let heard: Vec<&Value> = v["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "done").map(|b| &b["heard"]).collect();
        assert_eq!(heard, [&json!([["X", 0.02]]), &json!([["X", 0.005]]), &json!([["X", 0.005], ["Y", 0.002]]), &json!(null)]);
        // what it was for, where that was no listening
        for (n, what) in [(0.001, "see"), (0.002, "see"), (0.004, "make")] { on(&mut s, json!({"type": "harness_heard", "cost": n, "model": "m", "via": "X", "what": what})); }
        on(&mut s, result(0.15));
        assert_eq!(s.view()["blocks"].as_array().unwrap().last().unwrap()["heard"], json!([["X", 0.003, "see"], ["X", 0.004, "make"]]));
        let v = s.view();
        // and in a conversation taken from its view (another computer's, one gone back in)
        let (mut there, mut calls) = (Session::new("", ""), vec![]);
        let (from, mut v2) = s.view_since(&mut calls);
        v2["from"] = json!(from);
        there.take_view(&v2, &[], &mut Default::default(), t);
        assert_eq!(there.view()["blocks"], v["blocks"]);
    }

    /// SubRouter's account books a run's calls after it has ended (engine.rs): it says "at least" until its figure comes, and
    /// that goes to its receipt, the sum under its checks and the conversation's total, whatever has begun since.
    #[test]
    fn a_figure_that_comes_after_the_run_goes_where_it_belongs() {
        let mut s = Session::new("", "");
        let mut t = 0.0;
        let mut on = |s: &mut Session, e: Value| { t += 1_000.0; s.apply(&e, t) };
        let result = |c: f64, of: Option<&str>| json!({"type": "result", "subtype": "success", "total_cost_usd": c, "duration_ms": 2_000, "tazuna_paid": true, "tazuna_basis": of.map(|_| "at_least"), "tazuna_settling": of});
        let settled = |of: &str, add: f64, basis: &str| json!({"type": "system", "subtype": "cost_settled", "of": of, "add": add, "tazuna_basis": basis});
        let check = |ok: bool| json!({"type": "harness_verify_done", "cmd": "cargo test", "ok": ok, "secs": 1.5, "output": "", "final": ok});
        let done = |s: &Session| s.blocks.iter().filter_map(|b| if let Block::Done(d) = b { Some((d.run_cost.unwrap(), d.basis)) } else { None }).collect::<Vec<_>>();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        on(&mut s, json!({"type": "harness_user", "text": "fix it"}));
        on(&mut s, result(0.01, Some("1-1")));
        assert!(s.is_floor() && done(&s) == [(0.01, Basis::AtLeast)]);
        let start = |n: u64| json!({"type": "harness_verify_start", "cmd": "cargo test", "round": n});
        on(&mut s, start(1));
        on(&mut s, check(false));
        on(&mut s, result(0.03, Some("1-2")));
        on(&mut s, start(2));
        on(&mut s, check(true));
        let whole = |s: &Session| s.blocks.iter().rev().find_map(|b| if let Block::Verify(v) = b { v.whole.clone() } else { None }).map(|w| (w.cost.unwrap(), w.basis)).unwrap();
        assert_eq!(whole(&s), (0.03, Basis::AtLeast));
        // the next message is at work; one that nobody waits for is no one's
        on(&mut s, json!({"type": "harness_user", "text": "and b"}));
        on(&mut s, settled("9-9", 5.0, "balance"));
        on(&mut s, settled("1-1", 0.04, "balance"));
        assert!(s.is_floor() && near(whole(&s).0, 0.07) && whole(&s).1 == Basis::AtLeast, "the second round's is still to come");
        on(&mut s, settled("1-2", 0.0, "balance"));
        assert!(!s.is_floor() && s.estimated && whole(&s).1 == Basis::Balance);
        assert!(near(s.exact_cost.unwrap(), 0.07) && near(s.split_cost().0, 0.07), "{:?}", s.exact_cost);
        // the process counts on from its own figure: the next answer costs what it adds to that
        on(&mut s, result(0.05, Some("1-3")));
        let d = done(&s);
        assert!(near(d[0].0, 0.05) && d[0].1 == Basis::Balance && near(d[1].0, 0.02) && near(d[2].0, 0.02) && near(s.exact_cost.unwrap(), 0.09), "{d:?}");
        // the next message went out before all of one was booked: alone it is a floor, together they are not
        on(&mut s, json!({"type": "harness_user", "text": "and c"}));
        on(&mut s, result(0.07, Some("1-4")));
        on(&mut s, settled("1-3", 0.0, "rest_next"));
        assert!(s.is_floor(), "the last one's is to come");
        on(&mut s, settled("1-4", 0.02, "balance"));
        let last = |s: &Session, n: usize| Basis::of_sum(s.blocks.iter().filter_map(|b| if let Block::Done(d) = b { Some(d) } else { None }).skip(2).take(n));
        assert!(!s.is_floor() && s.estimated && last(&s, 1) == Basis::AtLeast && last(&s, 2) == Basis::Balance);
        // the account never said it: a floor for good
        on(&mut s, result(0.09, Some("1-5")));
        on(&mut s, settled("1-5", 0.01, "at_least"));
        let d = done(&s);
        assert!(s.is_floor() && near(d[4].0, 0.03) && d[4].1 == Basis::AtLeast && last(&s, 9) == Basis::AtLeast);
        assert_eq!(s.view()["blocks"].as_array().unwrap().iter().rfind(|b| b["kind"] == "done").unwrap()["basis"], "at_least");
        assert_eq!(s.activity, Activity::Done, "it is no work");
    }

    /// S1: a message whose checks failed once, was fixed and passed: the last check carries what both rounds came to, its
    /// commands' files too, with git's lines where git showed no change in them before.
    #[test]
    fn the_last_check_says_what_all_rounds_came_to() {
        let mut s = Session::new("", "");
        let mut t = 0.0;
        let mut on = |s: &mut Session, e: Value| { t += 1_000.0; s.apply(&e, t) };
        let result = |c: f64, basis: Option<&str>| json!({"type": "result", "subtype": "success", "total_cost_usd": c, "duration_ms": 2_000, "tazuna_basis": basis});
        let check = |ok: bool, last: bool| json!({"type": "harness_verify_done", "cmd": "cargo test", "ok": ok, "secs": 1.5, "output": if ok { "" } else { "FAILED" }, "final": last});
        let start = |n: u64| json!({"type": "harness_verify_start", "cmd": "cargo test", "round": n});
        let whole = |s: &Session| s.blocks.iter().rev().find_map(|b| if let Block::Verify(v) = b { Some(v.whole.clone()) } else { None }).flatten();
        on(&mut s, json!({"type": "harness_user", "text": "fix it"}));
        on(&mut s, result(0.01, None));
        on(&mut s, start(1));
        on(&mut s, check(false, false));
        assert!(s.checks_fail() && whole(&s).is_none(), "a fix round is under way");
        on(&mut s, json!({"type": "harness_verify_feedback", "round": 1, "max": 2}));
        on(&mut s, result(0.03, Some("at_least")));
        on(&mut s, start(2));
        on(&mut s, check(true, true));
        assert!(!s.checks_fail());
        on(&mut s, json!({"type": "harness_files", "files": [["src/a.rs", true], ["notes.md", false]]}));
        let w = whole(&s).expect("the last check's");
        assert_eq!((w.fixes, w.basis, w.files.len()), (1, Basis::AtLeast, 2));
        assert!((w.cost.unwrap() - 0.04).abs() < 1e-9 || (w.cost.unwrap() - 0.03).abs() < 1e-9, "{:?}", w.cost);
        assert!(w.files.iter().all(|f| f.uncounted), "no lines before git said them");
        // git's own count: for the file that had no change before the run only
        assert!(s.count_files(&[("src/a.rs", 4, 1), ("notes.md", 90, 2), ("other.rs", 5, 5)]));
        let w = whole(&s).unwrap();
        assert_eq!(w.files.iter().map(|f| (f.path.as_str(), f.added, f.removed, f.uncounted)).collect::<Vec<_>>(), [("src/a.rs", 4, 1, false), ("notes.md", 0, 0, true)]);
        assert!(!s.count_files(&[("src/a.rs", 4, 1)]), "nothing new");
        let v = s.view();
        let last = v["blocks"].as_array().unwrap().iter().rfind(|b| b["kind"] == "verify").unwrap().clone();
        assert_eq!((last["whole"]["fixes"].as_u64(), last["whole"]["basis"].as_str()), (Some(1), Some("at_least")), "{last}");
        // a message with one round has no sum, and its files stand on its answer's line
        on(&mut s, json!({"type": "harness_user", "text": "and b"}));
        on(&mut s, result(0.05, None));
        on(&mut s, start(1));
        on(&mut s, check(true, true));
        on(&mut s, json!({"type": "harness_files", "files": [["src/b.rs", true]]}));
        assert!(whole(&s).is_none());
        assert!(matches!(s.blocks.iter().rev().find(|b| matches!(b, Block::Done(_))), Some(Block::Done(d)) if d.changes[0].path == "src/b.rs"));
        // a stopped check is no failure
        on(&mut s, json!({"type": "harness_user", "text": "c"}));
        on(&mut s, result(0.06, None));
        on(&mut s, start(1));
        on(&mut s, json!({"type": "harness_verify_cancel"}));
        on(&mut s, json!({"type": "harness_verify_done", "cmd": "cargo test", "ok": false, "stopped": true, "secs": 0.4, "output": "", "final": true}));
        assert!(!s.checks_fail() && s.view()["blocks"].as_array().unwrap().iter().rfind(|b| b["kind"] == "verify").unwrap()["stopped"] == true);
    }

    #[test]
    fn a_chats_hand_off_never_shows_and_its_cost_joins_the_agents_answer() {
        // a chat-profile session on the own loop: the chat streams [[agent]], the agent answers in a process of its own
        let ev = |e: Value| json!({"type": "stream_event", "event": e});
        let delta = |t: &str| ev(json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": t}}));
        let shown = |s: &Session| s.view()["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "text").map(|b| b["text"].as_str().unwrap().to_string()).collect::<String>();
        let mut s = Session::new("", "high");
        s.profile = "chat".into();
        s.apply(&json!({"type": "system", "subtype": "init", "model": "glm-5.3", "price_per_m": [1.0, 0.1, 2.0], "provider": "SubRouter"}), 0.0);
        s.apply(&json!({"type": "harness_user", "text": "weather in Berlin now?"}), 1.0);
        paid_call(&mut s, 2.0, 1000, 0, 5, 0.001);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 3.5);
        for (i, part) in ["\n[", "[age", "nt]", "]"].into_iter().enumerate() {
            s.apply(&delta(part), 4.0 + i as f64);
            assert_eq!(shown(&s), "", "the marker never flashes ({part:?})");
        }
        s.apply(&ev(json!({"type": "content_block_stop"})), 8.0);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "[[agent]]", "total_cost_usd": 0.001, "tazuna_paid": true}), 9.0);
        s.apply(&json!({"type": "harness_handoff", "text": crate::live::HANDOFF_NEEDS}), 10.0);
        // the chat's reply and its receipt are gone; the line stands over what the agent does next
        assert!(!s.blocks.iter().any(|b| matches!(b, Block::Done(_) | Block::Text { .. })));
        assert!(matches!(s.blocks.last(), Some(Block::Notice { text, error: false, .. }) if text == crate::live::HANDOFF_NEEDS));
        assert!(s.working_for(11.0) > 0.0 && s.activity == Activity::Waiting, "at work from the hand-off on");
        paid_call(&mut s, 12.0, 3000, 0, 50, 0.02);
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "12 °C and rain."}]}}), 13.5);
        s.apply(&json!({"type": "result", "subtype": "success", "result": "12 °C and rain.", "total_cost_usd": 0.02, "tazuna_paid": true}), 14.0);
        assert_eq!(shown(&s), "12 °C and rain.");
        let d = dones(&s.view());
        assert_eq!(d.len(), 1, "one answer");
        assert!((d[0].1["run_cost"].as_f64().unwrap() - 0.021).abs() < 1e-9 && (s.cost() - 0.021).abs() < 1e-9, "the chat's call in it: {} {}", d[0].1["run_cost"], s.cost());
        // the chat again, in a new process: its count starts over and adds to the total
        s.apply(&json!({"type": "harness_process_end"}), 15.0);
        s.apply(&json!({"type": "harness_user", "text": "and is [1] a list?"}), 16.0);
        paid_call(&mut s, 17.0, 1000, 0, 5, 0.001);
        s.apply(&ev(json!({"type": "content_block_start", "content_block": {"type": "text"}})), 18.5);
        s.apply(&delta("["), 19.0);
        assert_eq!(shown(&s), "12 °C and rain.", "held while it may still become the marker");
        s.apply(&delta("1] is a list."), 20.0);
        assert_eq!(shown(&s), "12 °C and rain.[1] is a list.", "an ordinary reply shows once it is clear");
        s.apply(&json!({"type": "result", "subtype": "success", "result": "[1] is a list.", "total_cost_usd": 0.001, "tazuna_paid": true}), 21.0);
        assert!((s.cost() - 0.022).abs() < 1e-9 && dones(&s.view()).iter().all(|(_, b)| b.get("estimate").is_none()), "{}", s.cost());
        // sent to the agent (/agent, "send to agent"): no chat reply came, nothing goes
        s.apply(&json!({"type": "harness_user", "text": "how full is my disk?"}), 22.0);
        s.apply(&json!({"type": "harness_handoff", "text": crate::live::HANDOFF_SENT}), 22.5);
        assert_eq!(dones(&s.view()).len(), 2);
        assert!(matches!(&s.blocks[s.blocks.len() - 2], Block::Prompt(p) if p.starts_with("how full")));
    }

    /// Two router chats that overlap: the second hands its question over after the first's answer came in under it. Only the
    /// second's reply goes (its [[agent]], receipt and "answered as a chat" line), not the first's answer.
    #[test]
    fn a_hand_off_takes_away_only_its_own_chats_reply() {
        let mut s = Session::new("", "high");
        for q in ["capital of France?", "weather in Berlin now?"] {
            s.apply(&json!({"type": "harness_user", "text": q}), 1.0);
            s.apply(&json!({"type": "harness_info", "text": "answered as a chat: not about this project"}), 1.5);
        }
        for a in ["Paris.", "[[agent]]"] {
            s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": a}]}}), 2.0);
            s.apply(&json!({"type": "result", "subtype": "success", "result": a, "total_cost_usd": 0.001, "tazuna_chat": true}), 3.0);
        }
        s.apply(&json!({"type": "harness_handoff", "text": crate::live::HANDOFF_NEEDS, "q": "weather in Berlin now?"}), 4.0);
        let texts: Vec<&str> = s.blocks.iter().filter_map(|b| if let Block::Text { text, .. } = b { Some(text.as_str()) } else { None }).collect();
        assert_eq!(texts, ["Paris."], "the first chat's answer stays");
        assert_eq!(s.blocks.iter().filter(|b| matches!(b, Block::Done(_))).count(), 1);
        assert_eq!(s.blocks.iter().filter(|b| matches!(b, Block::Notice { text, .. } if text.starts_with("answered as a chat"))).count(), 1);
        assert!(matches!(s.blocks.last(), Some(Block::Notice { text, .. }) if text == crate::live::HANDOFF_NEEDS));
    }

    #[test]
    fn only_a_chats_reply_hides_the_marker() {
        let text = |s: &Session| s.view()["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "text").map(|b| b["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let reply = |s: &mut Session, q: &str, line: Option<&str>, a: &str| {
            s.apply(&json!({"type": "harness_user", "text": q}), 1.0);
            if let Some(l) = line {
                s.apply(&json!({"type": "harness_info", "text": l}), 1.5);
            }
            s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": a}]}}), 2.0);
        };
        // a coding agent's answer that starts with the marker is an answer (it was blanked)
        let mut s = Session::new("", "high");
        reply(&mut s, "what does [[agent]] do in tazuna?", None, "[[agent]] is the chat's hand-off marker.");
        assert_eq!(text(&s), ["[[agent]] is the chat's hand-off marker."]);
        // a router chat answer's hand-off never shows, nor does the coding answer before it go
        reply(&mut s, "weather in Berlin now?", Some("answered as a chat: not about this project"), "[[agent]]");
        assert_eq!(text(&s), ["[[agent]] is the chat's hand-off marker.", ""]);
        // a chat-profile session's reply, and the agent's answer in its place under the hand-off's line
        let mut s = Session::new("", "high");
        s.profile = "chat".into();
        reply(&mut s, "weather in Berlin now?", None, "[[agent]]");
        assert_eq!(text(&s), [""]);
        reply(&mut s, "and this one?", Some(crate::live::HANDOFF_SENT), "[[agent]] is a marker; here is the answer.");
        assert_eq!(text(&s), ["", "[[agent]] is a marker; here is the answer."]);
    }

    #[test]
    fn claude_created_worktree_shows_on_successful_entry() {
        let path = "/w/app/.claude/worktrees/qa-wt";
        let message = format!("Created worktree at “{path}” on branch “worktree-qa-wt”. The session is now working in the worktree. Use ExitWorktree to leave mid-session, or exit the session to be prompted.");
        let structured = json!({ "worktreePath": path, "worktreeBranch": "worktree-qa-wt", "message": message });
        for (text, result) in [(message.as_str(), structured.clone()), (message.as_str(), Value::Null), ("Worktree created.", structured)] {
            let mut s = Session::new("", "high");
            s.apply(&json!({"type": "assistant", "message": {"content": [
                {"type": "tool_use", "id": "toolu_qa_EnterWorktree", "name": "EnterWorktree", "input": {"name": "qa-wt"}}
            ]}}), 1.0);
            assert!(s.view()["worktree_isolated"].is_null());
            s.apply(&json!({"type": "user", "message": {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": "toolu_qa_EnterWorktree", "content": text}
            ]}, "tool_use_result": result}), 2.0);
            assert_eq!(s.view()["worktree_isolated"]["path"], path);
        }
    }

    #[test]
    fn claude_keeping_the_session_in_a_worktree_shows_until_it_leaves() {
        let mut s = Session::new("", "high");
        let call = |s: &mut Session, id: &str, name: &str, input: Value, result: &str, error: bool| {
            s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}}), 1.0);
            s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": result, "is_error": error}]}}), 2.0);
        };
        let wt = |s: &Session| s.view()["worktree_isolated"]["path"].as_str().map(String::from);
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "session_id": "a", "cwd": "/w/app"}), 0.0);
        assert_eq!(wt(&s), None);
        // a file that quotes the words is no refusal
        call(&mut s, "r", "Read", json!({"file_path": "x.rs"}), "This session is isolated in the worktree /nowhere, but…", false);
        assert_eq!(wt(&s), None);
        call(&mut s, "b", "Bash", json!({"command": "git -C ../infra status"}), "This session is isolated in the worktree /w/my wt, but this command names git in a form too complex to verify that it stays inside the worktree. Refusing to run it.", true);
        assert_eq!(wt(&s).as_deref(), Some("/w/my wt"), "the path with its space");
        call(&mut s, "e", "Edit", json!({}), "<tool_use_error>This session is isolated in the worktree /w/other. Edit the worktree copy of this file instead of the shared-checkout path.</tool_use_error>", true);
        assert_eq!(wt(&s).as_deref(), Some("/w/other"));
        call(&mut s, "x", "ExitWorktree", json!({"action": "keep"}), "Exited the worktree; back in /w/app.", false);
        assert_eq!(wt(&s), None, "ExitWorktree left it");
        call(&mut s, "n", "EnterWorktree", json!({"path": "/w/wt"}), "Entered worktree at “/w/wt” on branch “fix”. The session is now working in the worktree.", false);
        assert_eq!(wt(&s).as_deref(), Some("/w/wt"));
        // the next turn's init in the worktree keeps it; one back in another folder has left it
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "session_id": "a", "cwd": "/w/wt"}), 3.0);
        assert_eq!(wt(&s).as_deref(), Some("/w/wt"));
        s.apply(&json!({"type": "system", "subtype": "init", "model": "claude-opus-5-5", "session_id": "a", "cwd": "/w/app"}), 4.0);
        assert_eq!(wt(&s), None);
        // ~/.claude.json as live.rs read it: a path sets it, null clears it, nothing read leaves it as it was
        s.apply(&json!({"type": "system", "subtype": "init", "session_id": "a", "cwd": "/w/app", "tazuna_worktree": "/w/wt2"}), 5.0);
        assert_eq!(wt(&s).as_deref(), Some("/w/wt2"));
        s.apply(&json!({"type": "system", "subtype": "init", "session_id": "a", "cwd": "/w/app"}), 6.0);
        assert_eq!(wt(&s).as_deref(), Some("/w/wt2"));
        s.apply(&json!({"type": "system", "subtype": "init", "session_id": "a", "cwd": "/w/app", "tazuna_worktree": null}), 7.0);
        assert_eq!(wt(&s), None);
        // the added folders, as the core keeps them, with the line
        s.apply(&json!({"type": "harness_dirs", "dirs": ["/w/infra"], "text": "folder added: /w/infra"}), 8.0);
        assert_eq!(s.view()["add_dirs"], json!(["/w/infra"]));
        assert!(matches!(s.blocks.last(), Some(Block::Notice { text, .. }) if text == "folder added: /w/infra"));
    }
}
