//! A run of steps, folded (zen): a row for each thing it did, by its own name. The files it read, each command and how it
//! went, each file it changed with its lines, the first change shown. Until 0.17 it was one line that counted tools ("⌁ ran 4
//! tools   edit ×3  bash ×1   13 lines ▸"): it named no file and no command, and every change was behind ctrl-o (review 55).
//! A click opens what a row stands for where it stands; ctrl-o opens every step of the conversation.

use super::*;

/// The columns of a row's verb: what it names starts under the last one's, all through the conversation.
const VERB: usize = 8;
/// Where the names start: the mark, the verb, a space after each.
pub(super) const NAME: usize = 2 + VERB + 1;
/// Commands, files and agents of one run with a row of their own; the others share one ("… 9 more commands ▸").
const COMMANDS: usize = 3;
const FILES: usize = 4;
/// Thinking shorter than this says nothing on its own (`Thought ~17 tokens` stood before nearly every step).
const THOUGHT: u64 = 1_000;

#[derive(Clone, Copy, PartialEq)]
enum Kind { Read, Searched, Web, Fetched, Recalled, Heard, Seen, Made, File, Ran, Asked, Planned, Used, Declined, Stopped, More(&'static str) }

/// One row: its place among the others, and the calls it stands for (their blocks).
struct Did<'a> {
    at: usize,
    kind: Kind,
    /// What its calls share: the file, the command.
    key: String,
    failed: bool,
    calls: Vec<(usize, &'a Tool)>,
}

impl Did<'_> {
    /// What a click on it opens: its one call, or itself with its calls under it.
    fn owner(&self) -> usize {
        match &self.calls[..] {
            [one] => one.0,
            all => RUN_ROW + all[0].0,
        }
    }
    fn open(&self, v: &View) -> bool {
        v.open.contains(&self.owner()) || self.calls.iter().any(|c| v.open.contains(&c.0))
    }
}

/// A run's calls by their state.
#[derive(Default)]
struct Run<'a> {
    did: Vec<Did<'a>>,
    /// At work, and how many wait behind it.
    now: Vec<(usize, &'a Tool)>,
    later: usize,
    /// The one a question is about.
    asks: Option<(usize, &'a Tool)>,
    /// What it thought: tokens, whether counted exactly, and the first block of it.
    thought: Option<(u64, bool, usize)>,
}

fn kind(t: &Tool, s: &Session) -> (Kind, String) {
    match short_name(&t.name) {
        "read" => (Kind::Read, String::new()),
        "edit" | "write" | "NotebookEdit" => (Kind::File, rel(s, tool_arg(t, "path"))),
        "bash" => (Kind::Ran, run_key(t, &s.cwd)),
        "Grep" | "Glob" | "search" => (Kind::Searched, String::new()),
        "WebSearch" => (Kind::Web, String::new()),
        "fetch" | "WebFetch" => (Kind::Fetched, String::new()),
        "earlier" => (Kind::Recalled, String::new()),
        "hear" => (Kind::Heard, String::new()),
        "see" => (Kind::Seen, String::new()),
        "make" => (Kind::Made, String::new()),
        "Agent" | "Task" | "agent" | "helper" => (Kind::Asked, t.id.clone()),
        "TodoWrite" | "plan" => (Kind::Planned, String::new()),
        _ => (Kind::Used, String::new()),
    }
}

/// The run of `blocks` (the first is the conversation's block `base`), sorted into its rows.
fn sorted<'a>(base: usize, blocks: &'a [Block], s: &Session, v: &View) -> Run<'a> {
    let mut run = Run::default();
    for (k, b) in blocks.iter().enumerate().map(|(k, b)| (base + k, b)) {
        let t = match b {
            Block::Tool(t) => t,
            Block::Thinking { tokens, exact, live: false, .. } => {
                let (n, sure, first) = run.thought.unwrap_or((0, true, k));
                run.thought = Some((n + tokens, sure && *exact, first));
                continue;
            }
            _ => continue,
        };
        if asked(t, s, v) {
            run.asks = Some((k, t));
        } else if behind(t, s, v) {
            run.later += 1;
        } else if t.open() {
            run.now.push((k, t));
        } else {
            // (the user's own no and tazuna's apart: the row's word is the key)
            let (kind, key) = if let Some(no) = t.no() { (Kind::Declined, no.to_string()) } else if t.stopped() { (Kind::Stopped, String::new()) } else { kind(t, s) };
            // claude's look for a tool of its own says nothing of the work
            if short_name(&t.name) == "ToolSearch" && !t.error {
                continue;
            }
            // a failed step a later one of the same kind put right is not told as a failure (review 16: `python` not found,
            // then `python3` passed, and the turn read "1 failed"): a command's row says how its last run went, a file's
            // that it was changed, any other failure has a row of its own unless the same was tried again and worked
            let own = t.error && matches!(kind, Kind::Read | Kind::Searched | Kind::Web | Kind::Fetched | Kind::Recalled | Kind::Heard | Kind::Seen | Kind::Made | Kind::Used)
                && !blocks[k - base + 1..].iter().any(|l| matches!(l, Block::Tool(l) if !l.error && l.result.is_some() && l.name == t.name && named(l, s) == named(t, s)));
            match run.did.iter_mut().find(|d| d.kind == kind && d.key == key && (d.failed == own || matches!(kind, Kind::Ran | Kind::File | Kind::Asked))) {
                Some(d) => {
                    d.calls.push((k, t));
                    match kind {
                        // the command where it last ran: "edited …", then "npm test ×2  4 pass"
                        Kind::Ran => (d.at, d.failed) = (k, t.failed()),
                        Kind::File => d.failed &= t.error,
                        _ => {}
                    }
                }
                None => run.did.push(Did { at: k, kind, key, failed: match kind { Kind::Ran => t.failed(), Kind::File | Kind::Asked => t.error, _ => own }, calls: vec![(k, t)] }),
            }
        }
    }
    fold(&mut run.did, Kind::Ran, COMMANDS, "commands");
    fold(&mut run.did, Kind::File, FILES, "files");
    fold(&mut run.did, Kind::Asked, FILES, "agents");
    run.did.sort_by_key(|d| d.at);
    run
}

/// Of more than `most` rows of one kind, the ones that say most keep theirs: the tests, what failed, the last, what ran
/// again; the rest share one, where the last of them stood.
fn fold(did: &mut Vec<Did<'_>>, kind: Kind, most: usize, what: &'static str) {
    let mut mine: Vec<usize> = (0..did.len()).filter(|i| did[*i].kind == kind).collect();
    if mine.len() <= most {
        return;
    }
    let last = mine.iter().copied().max_by_key(|i| did[*i].at);
    if kind == Kind::Ran {
        // (stable: among equals the first ones)
        mine.sort_by_key(|i| {
            let d = &did[*i];
            if d.calls.iter().any(|c| c.1.tests.is_some()) { 0 } else if d.failed { 1 } else if Some(*i) == last { 2 } else if d.calls.len() > 1 { 3 } else { 4 }
        });
    }
    let mut rest: Vec<usize> = mine.split_off(most);
    // (one left over takes no more room than the row that says so)
    if rest.len() == 1 {
        return;
    }
    rest.sort_unstable_by(|a, b| b.cmp(a));
    let mut left: Vec<Did<'_>> = rest.into_iter().map(|i| did.remove(i)).collect();
    let at = left.iter().map(|d| d.at).max().unwrap_or(0);
    let failed = left.iter().any(|d| d.failed);
    let key = left.iter().filter(|d| d.failed).count().to_string();
    let mut calls: Vec<_> = left.iter_mut().flat_map(|d| std::mem::take(&mut d.calls)).collect();
    calls.sort_by_key(|c| c.0);
    did.push(Did { at, kind: Kind::More(what), key, failed, calls });
}

/// What a call is about, by its own name: a path from the project's folder, a pattern, a page.
fn named(t: &Tool, s: &Session) -> String {
    let quoted = |k: &str| format!("“{}”", tool_arg(t, k).split_whitespace().collect::<Vec<_>>().join(" "));
    match short_name(&t.name) {
        "read" | "edit" | "write" | "NotebookEdit" => rel(s, tool_arg(t, "path")),
        "Grep" | "Glob" => match rel(s, tool_arg(t, "path")) {
            at if at.is_empty() || at == s.cwd => quoted("pattern"),
            at => format!("{} in {at}", quoted("pattern")),
        },
        "WebSearch" | "search" if !tool_arg(t, "query").is_empty() => quoted("query"),
        "Skill" => format!("the {} skill", tool_summary(t, s)),
        "agent" | "helper" => crate::team::plain(tool_arg(t, "description")).to_string(),
        "bash" | "fetch" | "WebFetch" | "earlier" | "browser" | "hear" | "see" | "make" | "Agent" | "Task" => tool_summary(t, s),
        // an MCP server's tool: the server's name and its own
        n => n.strip_prefix("mcp__").unwrap_or(n).replacen("__", " ", 1),
    }
}

/// A command as its row says it: its first line without the way into the project's folder, and how many follow. `short`:
/// nor what only trims its output ("npm test 2>&1 | tail -20"), unless that hides how it went: then the row says no more
/// than what is known ("✓ ran cargo test" stood for one that did not build, review 55).
fn command(t: &Tool, s: &Session, short: bool) -> String {
    let mut said = tool_summary(t, s).replace('\t', " ");
    if short && !said.contains(" … +") {
        said = said.replace(" 2>&1", "");
        if let Some((head, tail)) = said.rsplit_once(" | ") && !t.unclear() && matches!(tail.split(' ').next(), Some("tail" | "head")) && !head.trim().is_empty() {
            said = head.trim_end().to_string();
        }
    }
    if s.cwd.len() < 2 {
        return said;
    }
    // (macOS gives /tmp as /private/tmp in one place and not in the other)
    said.replace(&format!("{}/", s.cwd), "").replace(&format!("{}/", s.cwd.trim_start_matches("/private")), "")
}

/// A path in `room` columns: the file's name stays, the folders before it go ("…/routes/orders/summary.ts").
fn short_end(p: &str, room: usize) -> String {
    if p.width() <= room {
        return p.to_string();
    }
    let mut from = p.len();
    for (i, _) in p.char_indices().rev() {
        if p[i..].width() + 1 > room {
            break;
        }
        from = i;
    }
    // at a folder's start where there is one, unless that leaves the name alone cut
    let cut = p[from..].find(['/', '\\']).map_or(from, |j| from + j);
    format!("…{}", &p[cut..])
}

/// As many of `names` as fit in `room` columns, and how many do not.
fn fit(names: &[String], room: usize) -> (Vec<String>, usize) {
    let n = names.len();
    let more = |left: usize| if left == 0 { 0 } else { format!("  +{left} more").len() };
    let mut upto = 0;
    let mut wide = 0;
    let mut best = 0;
    for (i, x) in names.iter().enumerate() {
        wide += x.width() + if i > 0 { 2 } else { 0 };
        upto = i + 1;
        if wide + more(n - upto) <= room {
            best = upto;
        } else if wide > room {
            break;
        }
    }
    let _ = upto;
    if best == 0 {
        return (names.first().map(|x| short_end(x, room.saturating_sub(more(n - 1)).max(8))).into_iter().collect(), n.saturating_sub(1));
    }
    (names[..best].to_vec(), n - best)
}

/// How long something took, once that is worth a word: from a second on.
fn time(secs: f64) -> Option<String> {
    (secs >= 1.0).then(|| if secs < 10.0 { tenths(secs) } else { wait_str(secs.floor()) })
}

fn counts(added: u64, removed: u64, th: &Theme) -> Vec<Span<'static>> {
    let mut out = vec![];
    if added > 0 || removed == 0 {
        out.push(Span::styled(format!("  +{added}"), st(th.ok)));
    }
    if removed > 0 {
        out.push(Span::styled(format!("{}−{removed}", if out.is_empty() { "  " } else { " " }), st(th.err)));
    }
    out
}

/// "4 pass", "1 failed, 3 pass": what a command's tests came to.
pub(super) fn tests(n: (u64, u64), th: &Theme) -> Vec<Span<'static>> {
    match n {
        (passed, 0) => vec![Span::styled(format!("  {passed} pass"), st(th.ok))],
        (0, failed) => vec![Span::styled(format!("  {failed} failed"), st(th.err))],
        (passed, failed) => vec![Span::styled(format!("  {failed} failed"), st(th.err)), Span::styled(format!(", {passed} pass"), st(th.dim))],
    }
}

/// How a command's last run went, how often it ran and for how long.
fn result(d: &Did<'_>, th: &Theme) -> Vec<Span<'static>> {
    let (n, t) = (d.calls.len(), d.calls[d.calls.len() - 1].1);
    let mut out = vec![];
    if n > 1 {
        out.push(Span::styled(format!("  ×{n}"), st(th.dim)));
    }
    let said = t.result.as_deref().unwrap_or_default();
    match t.tests {
        Some(x) if !t.error || x.1 > 0 => out.extend(tests(x, th)),
        _ if t.failed() => {
            let how = match crate::session::exit_line(said) {
                Some(l) if l.starts_with("[exit ") => format!("exit {}", l.trim_start_matches("[exit ").trim_end_matches(']')),
                Some(_) => "timed out".to_string(),
                // claude's own words for them
                None => said.trim_start().strip_prefix("Exit code ").and_then(|r| r.split_whitespace().next()).filter(|c| c.bytes().all(|b| b.is_ascii_digit())).map_or_else(
                    || if said.contains("timed out") { "timed out".into() } else { "failed".into() }, |c| format!("exit {c}")),
            };
            out.push(Span::styled(format!("  {how}"), st(th.err)));
        }
        _ => {}
    }
    if let Some(took) = time(d.calls.iter().filter_map(|c| c.1.secs()).sum()) {
        out.push(Span::styled(format!("  {took}"), st(th.faint)));
    }
    out
}

/// The lines a file's edits added and removed, and what a write left in it.
fn changed<'a>(calls: impl IntoIterator<Item = &'a Tool>) -> (Option<usize>, u64, u64) {
    let (mut wrote, mut added, mut removed) = (None, 0, 0);
    for t in calls.into_iter().filter(|t| !t.error) {
        for (old, new) in t.replaced().unwrap_or_default() {
            if short_name(&t.name) == "edit" {
                let (a, r) = change_counts(old, new);
                (added, removed) = (added + a, removed + r);
            } else {
                (wrote, added, removed) = (Some(new.lines().count()), 0, 0);
            }
        }
    }
    (wrote, added, removed)
}

/// The same for the files one row stands for, each by its own calls: a write starts its own file's count anew, not the
/// others' ("12 more files +0" for 197 lines added in them, review 55).
fn changed_in_all(d: &Did<'_>, s: &Session) -> (usize, u64, u64) {
    let mut files: Vec<(String, Vec<&Tool>)> = vec![];
    for (_, t) in &d.calls {
        let name = kind(t, s).1;
        match files.iter_mut().find(|f| f.0 == name) {
            Some(f) => f.1.push(t),
            None => files.push((name, vec![t])),
        }
    }
    files.into_iter().map(|f| changed(f.1)).fold((0, 0, 0), |a, (wrote, more, less)| (a.0 + wrote.unwrap_or(0), a.1 + more, a.2 + less))
}

/// The first change of a file's edits under its row: two lines gone and two come at most, their words marked, then how many
/// lines more there are.
fn peek(d: &Did<'_>, th: &Theme, width: usize) -> Vec<Prefixed> {
    let Some((old, new, at)) = d.calls.iter().map(|c| c.1).filter(|t| !t.error && short_name(&t.name) == "edit")
        .find_map(|t| t.replaced()?.into_iter().find(|(o, n)| o != n).map(|(o, n)| (o, n, t.at.as_ref().map(|a| a.0)))) else { return vec![] };
    let tabs = |l: &str| l.replace('\t', "    ");
    let (o, n): (Vec<String>, Vec<String>) = (old.lines().map(tabs).collect(), new.lines().map(tabs).collect());
    let (or, nr): (Vec<&str>, Vec<&str>) = (o.iter().map(String::as_str).collect(), n.iter().map(String::as_str).collect());
    let all = line_diff(&or, &nr);
    let (gone, came) = all.iter().position(|x| x.0.is_none() || x.1.is_none()).map_or((vec![], vec![]), |k| change_at(&all, k));
    let less = gone.len().min(4 - came.len().min(2));
    let more = came.len().min(4 - less);
    let rows: Vec<(char, usize, &str, Option<(usize, usize)>)> = gone.iter().take(less).enumerate().map(|(j, &a)| ('-', a, or[a], came.get(j).and_then(|&b| changed_span(or[a], nr[b]))))
        .chain(came.iter().take(more).enumerate().map(|(j, &b)| ('+', b, nr[b], gone.get(j).and_then(|&a| changed_span(nr[b], or[a]))))).collect();
    // deep code starts at its fourth column at most: here is what changed, not how deep it stands
    let deep = rows.iter().filter(|r| !r.2.trim().is_empty()).map(|r| r.2.len() - r.2.trim_start_matches(' ').len()).min().unwrap_or(0).saturating_sub(4);
    let w = at.map_or(0, |a| (a + rows.iter().map(|r| r.1).max().unwrap_or(0)).to_string().len());
    let mut out: Vec<Prefixed> = vec![];
    for (sign, k, text, mark) in rows {
        let fg = if sign == '-' { th.err } else { th.ok };
        let on = |s: Style| s.bg(lerp(th.bg, fg, 0.16));
        let number = at.map_or(String::new(), |a| format!("{:>w$} ", a + k));
        let head = format!(" {number}{sign} ");
        let room = width.saturating_sub(2 + head.width()).max(8);
        let (body, skip): (Vec<char>, usize) = if text.trim().is_empty() { (vec![], 0) } else { (text.chars().skip(deep).collect(), deep) };
        let shown: Vec<char> = if body.len() > room { body[..room - 1].iter().copied().chain(['…']).collect() } else { body };
        let (x, y) = mark.map_or((shown.len(), shown.len()), |(x, y)| (x.saturating_sub(skip).min(shown.len()), y.saturating_sub(skip).min(shown.len())));
        let part = |r: std::ops::Range<usize>| shown[r].iter().collect::<String>();
        let mut spans = vec![Span::raw("  "), Span::styled(head, on(st(fg))), Span::styled(part(0..x), on(st(fg))),
            Span::styled(part(x..y), st(fg).bg(lerp(th.bg, fg, 0.38))), Span::styled(part(y..shown.len()), on(st(fg)))];
        let used: usize = spans.iter().map(|s| s.content.width()).sum();
        spans.push(Span::styled(" ".repeat(width.saturating_sub(used)), on(Style::new())));
        spans.retain(|s| !s.content.is_empty());
        out.push((Line::from(spans), vec![]));
    }
    let (_, added, removed) = changed(d.calls.iter().map(|c| c.1));
    let left = (added + removed).saturating_sub((less + more) as u64);
    if left > 0 && !out.is_empty() {
        out.push((Line::from(vec![Span::raw("   "), Span::styled(whole(&format!("… {left} more changed line{}", if left == 1 { "" } else { "s" })), st(th.faint)), Span::styled(FOLD_SHUT, st(th.faint))]), vec![]));
    }
    out
}

/// A row: its mark and verb, what it names cut to the room its result leaves, the result, and a fold mark.
fn row(mark: (&'static str, Color), verb: &str, what: Vec<Span<'static>>, said: Vec<Span<'static>>, fold: &'static str, th: &Theme) -> Prefixed {
    let mut spans = vec![Span::styled(format!("{} ", mark.0), st(mark.1)), Span::styled(format!("{verb:<VERB$} "), st(th.dim))];
    spans.extend(what);
    spans.extend(said.into_iter().map(|s| { let whole = whole(&s.content); Span::styled(whole, s.style) }));
    if !fold.is_empty() {
        spans.push(Span::styled(fold, st(th.faint)));
    }
    (Line::from(spans), vec![Span::raw(" ".repeat(NAME))])
}

/// The row of `d`, whole when it is open.
fn head(d: &Did<'_>, s: &Session, th: &Theme, width: usize, open: bool, shown: bool) -> Prefixed {
    let (good, bad, quiet) = (("✓", th.ok), ("✗", th.err), ("⌁", th.faint));
    let t = d.calls[d.calls.len() - 1].1;
    let wide = |said: &[Span<'static>]| said.iter().map(|s| s.content.width()).sum::<usize>();
    let text = |x: String| vec![Span::styled(x, st(th.text))];
    // what a click opens is said where something is hidden that one would look for: a change, a failure, the rest
    let fold = if open { FOLD_OPEN } else if d.failed || matches!(d.kind, Kind::More(_)) || d.kind == Kind::File && !shown { FOLD_SHUT } else { "" };
    let room = |said: &[Span<'static>]| if open { usize::MAX / 4 } else { width.saturating_sub(NAME + wide(said) + fold.width()).max(12) };
    match d.kind {
        Kind::Ran => {
            let said = result(d, th);
            let what = text(ellipsis(&command(t, s, !open), room(&said)));
            row(if d.failed { bad } else if t.unclear() { quiet } else { good }, "ran", what, said, fold, th)
        }
        Kind::File => {
            let (wrote, added, removed) = changed(d.calls.iter().map(|c| c.1));
            let mut said = vec![];
            if let Some(n) = wrote {
                said.push(Span::styled(format!("  {}", lines_n(n)), st(th.dim)));
            }
            if d.failed {
                said.push(Span::styled("  not changed", st(th.err)));
            } else if wrote.is_none() || added + removed > 0 {
                // (a line changed twice counts twice here, and once at the end of the reply: "×2" says why they differ)
                let n = d.calls.iter().filter(|c| !c.1.error).count();
                if n > 1 && wrote.is_none() {
                    said.push(Span::styled(format!("  ×{n}"), st(th.dim)));
                }
                said.extend(counts(added, removed, th));
            }
            let what = text(short_end(&d.key, room(&said)));
            row(if d.failed { bad } else { good }, if d.failed { "edit" } else if wrote.is_some() { "wrote" } else { "edited" }, what, said, fold, th)
        }
        Kind::Asked => {
            let mut said = vec![];
            if let Some((n, _)) = &t.sub {
                said.push(Span::styled(format!("  {}", steps_n(*n)), st(th.dim)));
            }
            if t.error {
                said.push(Span::styled("  failed", st(th.err)));
            }
            if let Some(took) = t.secs().and_then(time) {
                said.push(Span::styled(format!("  {took}"), st(th.faint)));
            }
            let what = text(ellipsis(&named(t, s), room(&said)));
            row(if t.error { bad } else { good }, "asked", what, said, fold, th)
        }
        Kind::Planned => {
            // `/build`'s own plan (team.rs): what this call changed of it; the list itself stands under the conversation
            if t.input["todos"].is_null() {
                return row(quiet, "planned", text(ellipsis(&plain(&super::plan_said(&t.input)), room(&[]))), vec![], fold, th);
            }
            let all = t.input["todos"].as_array().map_or(0, Vec::len);
            let done = t.input["todos"].as_array().into_iter().flatten().filter(|x| x["status"] == "completed").count();
            row(quiet, "planned", text(steps_n(all)), vec![Span::styled(format!("  {done} done"), st(th.dim))], fold, th)
        }
        Kind::More(what) => {
            let mut said = vec![];
            if d.key != "0" {
                said.push(Span::styled(format!("  {} {}", d.key, if what == "files" { "not changed" } else { "failed" }), st(th.err)));
            }
            if what == "files" {
                let (wrote, added, removed) = changed_in_all(d, s);
                if added + removed > 0 {
                    said.extend(counts(added, removed, th));
                }
                if wrote > 0 {
                    said.push(Span::styled(format!("  {} written", lines_n(wrote)), st(th.dim)));
                }
            }
            let n = { let mut keys: Vec<String> = d.calls.iter().map(|c| kind(c.1, s).1).collect(); keys.sort_unstable(); keys.dedup(); keys.len() };
            let mut spans = vec![Span::styled(format!("  … {n} more {what}"), st(th.faint))];
            spans.extend(said);
            spans.push(Span::styled(fold, st(th.faint)));
            (Line::from(spans), vec![Span::raw(" ".repeat(NAME))])
        }
        // everything named beside each other: files read, patterns, pages, tools
        k => {
            let mut names: Vec<String> = vec![];
            for (_, t) in &d.calls {
                let n = match k {
                    Kind::Declined | Kind::Stopped if short_name(&t.name) == "bash" => command(t, s, true),
                    Kind::Declined | Kind::Stopped => format!("{} {}", short_name(&t.name), tool_summary(t, s)),
                    _ => named(t, s),
                };
                if !names.contains(&n) {
                    names.push(n);
                }
            }
            let (mark, verb) = match k {
                Kind::Declined => (("■", th.dim), d.key.as_str()),
                Kind::Stopped => (("■", th.dim), "stopped"),
                Kind::Read => (quiet, "read"),
                Kind::Fetched => (quiet, "fetched"),
                Kind::Recalled => (quiet, "recalled"),
                Kind::Heard => (quiet, "heard"),
                Kind::Seen => (quiet, "seen"),
                // (the user's own go on after their row: it says how it stands)
                Kind::Made => match d.calls.last().and_then(|c| s.made.iter().find(|m| m.0 == c.1.id)).map(|m| (m.1["state"].as_str().unwrap_or_default(), m.1["takes"].to_string().contains("\"path\""))) {
                    Some(("making" | "asks", _)) => (quiet, "making"),
                    Some(("failed", false)) => (bad, "not made"),
                    Some(("stopped", false)) => (("■", th.dim), "stopped"),
                    _ => (quiet, "made"),
                },
                Kind::Used => (quiet, "used"),
                _ => (quiet, "searched"),
            };
            let said: Vec<Span<'static>> = if d.failed { vec![Span::styled("  failed", st(th.err))] } else if k == Kind::Web { vec![Span::styled("  on the web", st(th.dim))] } else { vec![] };
            let (names, left) = if open { (names, 0) } else {
                let r = room(&said);
                // one alone says as much of itself as there is room for
                if names.len() == 1 && k != Kind::Read { (vec![ellipsis(&names[0], r)], 0) } else { fit(&names, r) }
            };
            let mut what = text(names.join("  "));
            if left > 0 {
                what.push(Span::styled(format!("  +{left} more"), st(th.faint)));
            }
            row(if d.failed { bad } else { mark }, verb, what, said, fold, th)
        }
    }
}

/// What a call at work does, as its row's verb.
fn doing_now(t: &Tool) -> &'static str {
    match short_name(&t.name) {
        "read" => "reading",
        "edit" | "NotebookEdit" => "editing",
        "write" => "writing",
        "bash" => "running",
        "Grep" | "Glob" | "search" | "WebSearch" | "ToolSearch" => "searching",
        "fetch" | "WebFetch" => "fetching",
        "earlier" => "recalling",
        "hear" => "hearing",
        "see" => "looking at",
        "make" => "making",
        "Agent" | "Task" | "agent" | "helper" => "asking",
        "TodoWrite" | "plan" => "planning",
        _ => "using",
    }
}

/// The rows of the run of `blocks` (the first is the conversation's block `base`), each with what a click on it opens
/// (`Did::owner`). None at all where it only thought a little: ctrl-o has it.
#[allow(clippy::too_many_arguments)]
pub(super) fn rows(base: usize, blocks: &[Block], s: &Session, v: &View, th: &Theme, o: &Opts, kept: &Whole, width: usize) -> Vec<(Prefixed, usize)> {
    let run = sorted(base, blocks, s, v);
    let mut out: Vec<(Prefixed, usize)> = vec![];
    if let Some((n, sure, k)) = run.thought.filter(|t| t.0 >= THOUGHT) {
        let open = v.open.contains(&k);
        let has = matches!(&blocks[k - base], Block::Thinking { text, .. } if !text.trim().is_empty());
        out.push((row(("⌁", th.faint), "thought", vec![Span::styled(format!("{}{} tokens", if sure { "" } else { "~" }, human(n)), st(th.dim))], vec![], if open { FOLD_OPEN } else if has { FOLD_SHUT } else { "" }, th), k));
        if open && has {
            out.extend(block_lines(&blocks[k - base], k, s, v, th, o, true, width, kept).into_iter().skip(1).map(|r| (r, k)));
        }
    }
    // the first file changed shows its first change
    let first = run.did.iter().filter(|d| d.kind == Kind::File && !d.failed).min_by_key(|d| d.calls[0].0).map(|d| d.calls[0].0);
    for d in &run.did {
        let (owner, open) = (d.owner(), d.open(v));
        let shown = if open || first != Some(d.calls[0].0) || d.kind != Kind::File { vec![] } else { peek(d, th, width) };
        out.push((head(d, s, th, width, open, !shown.is_empty()), owner));
        out.extend(shown.into_iter().map(|r| (r, owner)));
        if !open {
            continue;
        }
        if let [(k, t)] = d.calls[..] {
            // where it stands: its row is the call's own
            out.extend(tool_rows(true, t, s, v, th, o, true, true, width).into_iter().map(|r| (r, k)));
            continue;
        }
        for (k, t) in &d.calls {
            let own = v.open.contains(k);
            for (mut l, mut cont) in tool_lines(t, s, v, th, o, own, own, width.saturating_sub(2)) {
                l.spans.insert(0, Span::raw("  "));
                cont.insert(0, Span::raw("  "));
                out.push(((l, cont), *k));
            }
        }
    }
    for (i, (k, t)) in run.now.iter().take(COMMANDS).enumerate() {
        let last = i + 1 == run.now.len().min(COMMANDS);
        let (more, mut said) = (run.now.len().saturating_sub(COMMANDS), vec![]);
        if let Some((n, _)) = &t.sub {
            said.push(Span::styled(format!("  {}", steps_n(*n)), st(th.dim)));
        }
        if last && more > 0 {
            said.push(Span::styled(format!("  and {more} more"), st(th.faint)));
        }
        if last && run.later > 0 {
            said.push(Span::styled(format!("  then {} more", run.later), st(th.faint)));
        }
        let room = width.saturating_sub(NAME + 1 + said.iter().map(|s| s.content.width()).sum::<usize>()).max(12);
        let what = match if t.input.is_null() { "…".into() } else if short_name(&t.name) == "bash" { command(t, s, true) } else { named(t, s) } {
            x if matches!(short_name(&t.name), "read" | "edit" | "write") => short_end(&x, room),
            x => ellipsis(&x, room),
        };
        // (a call the plan's pause holds has not begun; a subagent has, and waits itself)
        let verb = if s.paused.is_some() && !matches!(short_name(&t.name), "Agent" | "Task" | "agent" | "helper") { "next" } else { doing_now(t) };
        out.push((row(spin_of(s, v, th), verb, vec![Span::styled(what, st(th.text))], said, "", th), *k));
        // an agent's own step at the moment, in its place under its row
        if let Some((_, step)) = t.sub.as_ref().filter(|x| !x.1.is_empty()) {
            out.push(((Line::from(vec![Span::raw(" ".repeat(NAME)), Span::styled(ellipsis(step, width.saturating_sub(NAME)), st(th.faint))]), vec![]), *k));
        }
    }
    // a plan to approve is the text above the question, a question to the user is the question itself: their call's raw JSON
    // says neither again
    if let Some((k, t)) = run.asks.filter(|(_, t)| !matches!(t.name.as_str(), "ExitPlanMode" | "AskUserQuestion")) {
        out.extend(question(t, s, v, th, o, width).into_iter().map(|r| (r, k)));
    }
    out
}

/// What a question is about, whole, in the columns of the rows above it: the command, the edit's diff, the file's content.
pub(super) fn question(t: &Tool, s: &Session, v: &View, th: &Theme, o: &Opts, width: usize) -> Vec<Prefixed> {
    let safe = |l: &str| crate::session::shown(&l.replace('\t', "    "), usize::MAX);
    let (verb, what) = match short_name(&t.name) {
        "bash" => ("run", command_lines(t, s).first().map_or(String::new(), |l| safe(l))),
        n @ ("read" | "write" | "edit") => (match n { "read" => "read", "edit" => "edit", _ => "write" }, tool_summary(t, s)),
        "Grep" | "Glob" => ("search", tool_summary(t, s)),
        // (one at work: the question is about a call of its own, which stands under this conversation)
        "Agent" | "Task" | "agent" | "helper" => ("ask", tool_summary(t, s)),
        n => (if matches!(n, "fetch" | "WebFetch") { "fetch" } else { "use" }, safe(&t.input["url"].as_str().map_or_else(|| format!("{} {}", named(t, s), t.input), String::from))),
    };
    let mut out = vec![row(("?", th.warn), verb, vec![Span::styled(what, st(th.text))], vec![Span::styled("  waits for your answer", st(th.faint))], "", th)];
    out.extend(tool_rows(true, t, s, v, th, o, false, false, width));
    out
}

/// The calls the row owned by `RUN_ROW + i` stands for; none when there is no such row.
pub(super) fn calls_of(i: usize, s: &Session, v: &View) -> Vec<usize> {
    let base = (0..i).rev().take_while(|k| foldable(&s.blocks[*k])).last().unwrap_or(i);
    let run = sorted(base, &s.blocks[base..run_end(&s.blocks, i)], s, v);
    run.did.iter().find(|d| d.owner() == RUN_ROW + i).map_or(vec![], |d| d.calls.iter().map(|c| c.0).collect())
}

/// Whether each of these files has a row of its own in the run that ended at block `i`: what a command wrote (`sed -i`) is
/// named nowhere but in the run's last line.
pub(super) fn on_rows(files: &[crate::session::FileChange], s: &Session, i: usize) -> bool {
    let shown: Vec<String> = s.blocks[..i].iter().rev().take_while(|b| !matches!(b, Block::Prompt(_)))
        .filter_map(|b| if let Block::Tool(t) = b { Some(t).filter(|t| !t.error && matches!(short_name(&t.name), "edit" | "write" | "NotebookEdit")) } else { None }).map(|t| named(t, s)).collect();
    // (git says a path from the repository's root, a row from the folder the conversation is in)
    let ends = |a: &str, b: &str| a.strip_suffix(b).is_some_and(|r| r.is_empty() || r.ends_with('/'));
    files.iter().all(|f| shown.iter().any(|n| ends(n, &f.path) || ends(&f.path, n)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// A conversation in /p with these calls: name, input, its result ("" for none yet; "!" before one that failed).
    fn with(calls: &[(&str, Value, &str)]) -> Session {
        let mut s = Session::new("claude-opus-5-6", "low");
        s.cwd = "/p".into();
        s.apply(&json!({"type": "harness_user", "text": "go"}), 0.0);
        for (i, (name, input, out)) in calls.iter().enumerate() {
            let (id, at) = (format!("c{i}"), 1_000.0 * i as f64);
            s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}}), at);
            if !out.is_empty() {
                s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "is_error": out.starts_with('!'), "content": out.trim_start_matches('!')}]}}), at + 400.0);
            }
        }
        s
    }
    fn view() -> View {
        crate::view(Design::Zen, true, 1.0)
    }
    /// Its folded rows as text, the message's own left out.
    fn drawn(s: &Session, v: &View, width: usize) -> Vec<String> {
        let t = transcript(s, v, Design::Zen.theme(), &zen::OPTS, width).0;
        assert!(t.iter().all(|l| l.width() <= width), "a row past {width}: {t:#?}");
        t.iter().map(|l| l.to_string().trim_end().to_string()).filter(|l| !l.is_empty() && !l.starts_with(BAR) && !l.contains("Working")).collect()
    }
    fn bash(c: &str) -> Value {
        json!({"command": c})
    }
    fn edit(path: &str, old: &str, new: &str) -> Value {
        json!({"file_path": path, "old_string": old, "new_string": new})
    }

    #[test]
    fn a_folded_run_names_its_files_its_commands_and_what_changed() {
        let s = with(&[
            ("Read", json!({"file_path": "/p/src/retry.mjs"}), "1→a"),
            ("Bash", bash("cd /p && npm test 2>&1 | tail -20"), "# pass 3\n# fail 1"),
            ("Read", json!({"file_path": "/p/tests/retry.test.mjs"}), "1→a"),
            ("Edit", edit("/p/src/retry.mjs", "a\n        await wait(n);\nb", "a\n        await sleep(n);\nb"), "ok"),
            ("Edit", edit("/p/src/retry.mjs", "x", "y\nz"), "ok"),
            ("Write", json!({"file_path": "/p/NOTES.md", "content": "one\ntwo\n"}), "ok"),
            ("Bash", bash("cat /p/src/retry.mjs"), "a"),
            ("Bash", bash("npm test"), "# pass 4\n# fail 0"),
        ]);
        assert_eq!(drawn(&s, &view(), 80), [
            "⌁ read     src/retry.mjs  tests/retry.test.mjs",
            "✓ edited   src/retry.mjs  ×2  +3 −2",
            "   -     await wait(n);",
            "   +     await sleep(n);",
            "   … 3 more changed lines  ▸",
            "✓ wrote    NOTES.md  2 lines  ▸",
            "✓ ran      cat src/retry.mjs",
            "✓ ran      npm test  ×2  4 pass",
        ]);
        // narrow: what is named gives way, its result stays
        let narrow = drawn(&s, &view(), 36);
        assert!(narrow[0].starts_with("⌁ read     src/retry.mjs") && narrow[0].ends_with("+1 more") && narrow.iter().any(|l| l.ends_with("4 pass")), "{narrow:#?}");
    }

    /// An edit's text holds lines it left as they were, also between two changes: they count as neither gone nor come, and
    /// stand once, as context, where the edit is opened.
    #[test]
    fn a_line_an_edit_kept_is_no_change() {
        let (old, new) = ("import a;\nlet n = 0;\n\nawait wait(5);\nassert(1);\nend", "import b;\nlet n = 0;\n\nawait sleep(5);\nassert(2);\nend");
        let s = with(&[("Edit", edit("/p/t.mjs", old, new), "ok")]);
        assert_eq!(drawn(&s, &view(), 80), ["✓ edited   t.mjs  +3 −3", "   - import a;", "   + import b;", "   … 4 more changed lines  ▸"]);
        let open = |s: &Session| drawn(s, &View { expand_all: true, ..view() }, 80).into_iter().filter_map(|l| l.trim_start().strip_prefix(BAR.trim_end()).map(str::to_string)).collect::<Vec<_>>();
        assert_eq!(open(&s), [" - import a;", " + import b;", "   let n = 0;", "", " - await wait(5);", " - assert(1);", " + await sleep(5);", " + assert(2);", "   end"].map(|l| l.trim_end().to_string()));
        // a long stretch between two changes folds as it does at the ends: three lines, a fold mark, three lines
        let kept = |n: usize| (0..n).map(|i| format!("k{i}\n")).collect::<String>();
        for (n, lines) in [(7, "k0 k1 k2 k3 k4 k5 k6"), (8, "k0 k1 k2 k5 k6 k7"), (12, "k0 k1 k2 k9 k10 k11")] {
            let s = with(&[("Edit", edit("/p/t.mjs", &format!("a\n{}b", kept(n)), &format!("A\n{}B", kept(n))), "ok")]);
            assert_eq!(open(&s).iter().map(|l| l.trim()).filter(|l| l.starts_with('k')).collect::<Vec<_>>().join(" "), lines);
            let folds = drawn(&s, &View { expand_all: true, ..view() }, 80).iter().filter(|l| l.trim() == "⋯").count();
            assert_eq!(folds, usize::from(n > 7), "{n}");
        }
    }

    #[test]
    fn a_folded_run_says_what_failed_was_stopped_or_declined() {
        let no = "!The user declined this. Ask what they want instead, or try another way.";
        let s = with(&[
            ("Read", json!({"file_path": "/p/nope.txt"}), "!File does not exist."),
            ("Read", json!({"file_path": "/p/a.txt"}), "!File does not exist."),
            ("Read", json!({"file_path": "/p/a.txt"}), "x"),
            ("Bash", bash("python run.py"), "!Exit code 127\npython: command not found"),
            ("Bash", bash("python3 run.py"), "done"),
            ("Bash", bash("make lint"), "bad\n[exit 2]"),
            ("Bash", bash("npm test | tail -5"), "Tests:       1 failed, 3 passed, 4 total"),
            ("Edit", edit("/p/b.rs", "x", "y"), "!String to replace not found in file."),
            ("Bash", bash("npm publish"), no),
            ("Edit", edit("/p/c.rs", "x", "y"), no),
            // stopped by the user in claude's words, and refused for them: neither failed
            ("Bash", bash("npm run long"), "!The user doesn't want to proceed with this tool use. The tool use was rejected (eg. if it was a file edit, the new_string was NOT written to the file). STOP what you are doing and wait for the user to tell you how to proceed."),
            ("Bash", bash("rm -rf build"), "!tazuna's reviewer refused this: it deletes files. Do it another way, or ask the user."),
        ]);
        assert_eq!(drawn(&s, &view(), 80), [
            "✗ read     nope.txt  failed  ▸",
            "⌁ read     a.txt",
            "✓ ran      python3 run.py  ×2",
            "✗ ran      make lint  exit 2  ▸",
            "✗ ran      npm test  1 failed, 3 pass  ▸",
            "✗ edit     b.rs  not changed  ▸",
            "■ declined npm publish  edit c.rs",
            "■ stopped  npm run long",
            "■ refused  rm -rf build",
        ]);
        assert_eq!(cockpit::tool_tally(&s).iter().map(|t| t.2).collect::<Vec<_>>(), [2, 3, 1], "failed reads, commands and edits");
        // a pipe hides how these went: each says what is known of it
        let one = |c: &str, out: &str| drawn(&with(&[("Bash", bash(c), out)]), &view(), 80).remove(0);
        assert_eq!(one("cargo test 2>&1 | tail -20", "error[E0425]: cannot find value\nerror: could not compile `p` (lib) due to 1 previous error"), "✗ ran      cargo test  failed  ▸");
        assert_eq!(one("make docs 2>&1 | tail -5", "written"), "⌁ ran      make docs | tail -5");
        assert_eq!(one("npm run build 2>&1 | tail -3", "✓ built in 1.20s"), "✓ ran      npm run build");
        assert_eq!(one("npm test 2>&1 | tail -3", "# pass 4\n# fail 0"), "✓ ran      npm test  4 pass");
        // opened: the reviewer's reason stands under it, claude's sentence to the model does not
        let open = |c: &str, out: &str| { let mut v = view(); v.expand_all = true; drawn(&with(&[("Bash", bash(c), out)]), &v, 120).join("\n") };
        assert!(open("rm -rf build", "!tazuna's reviewer refused this: it deletes files. Do it another way, or ask the user.").contains("it deletes files"));
        let cut = open("npm run long", "!The user doesn't want to proceed with this tool use. The tool use was rejected");
        assert!(cut.contains("stopped") && !cut.contains("rejected"), "{cut}");
    }

    /// One write reset the count of all the files its row stood for: "12 more files +0" (review 55).
    #[test]
    fn a_row_of_files_counts_each_by_its_own() {
        let write = |p: &str, text: &str| ("Write", json!({"file_path": p, "content": text}), "ok");
        let one = |p: &str| ("Edit", edit(p, "x", "y\nz"), "ok");
        let first = [one("/p/a"), one("/p/b"), one("/p/c"), one("/p/d")];
        let more = |rest: Vec<(&'static str, Value, &'static str)>| {
            let s = with(&[first.to_vec(), rest].concat());
            drawn(&s, &view(), 90).into_iter().find(|r| r.contains("more files")).unwrap()
        };
        assert_eq!(more(vec![one("/p/e"), one("/p/f"), write("/p/g", "1\n2\n3\n")]), "  … 3 more files  +4 −2  3 lines written  ▸");
        // a write starts its own file's count anew
        assert_eq!(more(vec![one("/p/e"), one("/p/f"), write("/p/f", "1\n")]), "  … 2 more files  +2 −1  1 line written  ▸");
        assert_eq!(more(vec![write("/p/e", "1\n"), write("/p/f", "2\n")]), "  … 2 more files  2 lines written  ▸");
        assert_eq!(more(vec![one("/p/e"), one("/p/g"), ("Edit", edit("/p/f", "x", "y"), "!String to replace not found in file.")]), "  … 3 more files  1 not changed  +4 −2  ▸");
    }

    #[test]
    fn a_long_run_keeps_the_rows_that_say_most() {
        let mut calls: Vec<(&str, Value, &str)> = (0..9).map(|i| ("Bash", bash(&format!("look {i}")), "x")).collect();
        calls[2].2 = "no\n[exit 1]";
        calls[4] = ("Bash", bash("cargo test"), "test result: ok. 7 passed; 0 failed; 0 ignored\ntest result: ok. 2 passed; 0 failed; 0 ignored");
        calls.extend((0..6).map(|i| ("Edit", edit(["/p/a", "/p/b", "/p/c", "/p/d", "/p/e", "/p/f"][i], "x", "y"), "ok")));
        let s = with(&calls);
        let rows = drawn(&s, &view(), 80);
        assert_eq!(rows.iter().filter(|r| !r.starts_with("  ")).map(String::as_str).collect::<Vec<_>>(), [
            "✗ ran      look 2  exit 1  ▸", "✓ ran      cargo test  9 pass", "✓ ran      look 8",
            "✓ edited   a  +1 −1", "✓ edited   b  +1 −1  ▸", "✓ edited   c  +1 −1  ▸", "✓ edited   d  +1 −1  ▸"], "{rows:#?}");
        assert!(rows.contains(&"  … 6 more commands  ▸".to_string()) && rows.contains(&"  … 2 more files  +2 −2  ▸".to_string()), "{rows:#?}");
        // the rest, opened: a row for each, in the order they ran
        let t = transcript(&s, &view(), Design::Zen.theme(), &zen::OPTS, 80);
        let more = t.0.iter().position(|l| l.to_string().contains("more commands")).unwrap();
        let mut v = view();
        toggle(&s, &mut v, t.2[more].unwrap());
        let open = drawn(&s, &v, 80);
        let looks: Vec<&str> = open.iter().filter(|l| l.contains("✓ bash")).map(|l| l.trim().trim_start_matches("✓ bash   ").split("   ").next().unwrap()).collect();
        assert_eq!(looks, ["look 0", "look 1", "look 3", "look 5", "look 6", "look 7"], "{open:#?}");
        toggle(&s, &mut v, t.2[more].unwrap());
        assert_eq!(drawn(&s, &v, 80), rows);
    }

    #[test]
    fn little_thoughts_say_nothing_and_a_run_at_work_says_what_it_does() {
        let mut s = with(&[("Bash", bash("ls"), "x"), ("Agent", json!({"subagent_type": "explorer", "description": "find usages", "prompt": "p"}), ""), ("Read", json!({"file_path": "/p/a.rs"}), "")]);
        assert_eq!(drawn(&s, &view(), 80), ["✓ ran      ls", "⠋ asking   explorer: find usages", "⠋ reading  a.rs"]);
        s.blocks.push(Block::Thinking { tokens: 700, live: false, exact: false, text: String::new() });
        assert_eq!(drawn(&s, &view(), 80).len(), 3);
        s.blocks.push(Block::Thinking { tokens: 700, live: false, exact: false, text: "why".into() });
        assert_eq!(drawn(&s, &view(), 80)[0], "⌁ thought  ~1.4k tokens");
        // alone and short: nothing, and no gap for it
        let mut s = Session::new("", "low");
        s.blocks.push(Block::Prompt("go".into()));
        for b in [Block::Thinking { tokens: 40, live: false, exact: true, text: "hm".into() }, Block::Text { text: "Yes.".into(), live: false }] {
            s.blocks.push(b);
        }
        let rows: Vec<String> = transcript(&s, &View { live: false, ..view() }, Design::Zen.theme(), &zen::OPTS, 60).0.iter().map(|l| l.to_string().trim_end().to_string()).collect();
        assert_eq!(rows, ["▎ go", "", "Yes."]);
        // the router's own line at the start is no part of the conversation; ctrl-o has it
        s.blocks.insert(0, Block::Notice { text: "lane default: opus-5-6 low, lean profile (8 tracked files)".into(), error: false, ended: false });
        let rows = |v: &View| transcript(&s, v, Design::Zen.theme(), &zen::OPTS, 60).0.iter().map(|l| l.to_string().trim_end().to_string()).collect::<Vec<_>>();
        assert_eq!(rows(&View { live: false, ..view() })[0], "▎ go");
        assert!(rows(&View { live: false, expand_all: true, ..view() })[0].contains("started on Opus 5.6"));
    }

    #[test]
    fn the_end_of_a_reply_adds_up_its_files_and_tests() {
        let mut s = with(&[
            ("Edit", edit("/p/a.rs", "x", "y\nz"), "ok"), ("Edit", edit("/p/b.rs", "x", "y"), "ok"), ("Bash", bash("cargo test"), "test result: ok. 12 passed; 0 failed; 0 ignored")]);
        let end = |s: &mut Session| s.apply(&json!({"type": "result", "subtype": "success", "duration_ms": 7_600, "total_cost_usd": 0.31}), 9_000.0);
        end(&mut s);
        let last = |s: &Session, v: &View| drawn(s, v, 90).into_iter().find(|l| l.starts_with("✓ Done")).unwrap();
        let line = last(&s, &view());
        assert!(line.contains("   2 files +3 −2   12 tests pass   ") && line.contains("$0.31") && line.ends_with('▸'), "{line}");
        let mut v = view();
        v.open.insert(s.blocks.len() - 1);
        let open = drawn(&s, &v, 90);
        assert!(open.contains(&"  a.rs +2 −1".to_string()) && open.contains(&"  b.rs +1 −1".to_string()), "{open:#?}");
        // what a command changed has no row that names it: the last line does, without a count where the lines are not known
        let mut s = with(&[("Bash", bash("sed -i s/x/y/ a.rs b.rs"), "ok"), ("Edit", edit("/p/a.rs", "x", "y"), "ok")]);
        end(&mut s);
        s.apply(&json!({"type": "harness_files", "files": [["a.rs", true], ["b.rs", false]]}), 9_100.0);
        let line = last(&s, &view());
        assert!(line.contains("   a.rs +1 −1  b.rs   ") && !line.contains("2 files"), "{line}");
        // tests that ran before the last change say nothing of what is there now
        let mut s = with(&[("Bash", bash("cargo test"), "test result: ok. 12 passed; 0 failed; 0 ignored"), ("Edit", edit("/p/a.rs", "x", "y"), "ok")]);
        end(&mut s);
        let line = last(&s, &view());
        assert!(!line.contains("tests") && line.contains("a.rs +1 −1"), "{line}");
    }

    #[test]
    fn long_names_keep_their_end() {
        assert_eq!(short_end("src/routes/orders/summary.ts", 40), "src/routes/orders/summary.ts");
        assert_eq!(short_end("src/routes/orders/summary.ts", 20), "…/orders/summary.ts");
        assert_eq!(short_end("averyveryverylongname.ts", 10), "…ngname.ts");
        let names: Vec<String> = ["a.rs", "b.rs", "c.rs", "d.rs"].map(String::from).to_vec();
        assert_eq!(fit(&names, 80), (names.clone(), 0));
        assert_eq!(fit(&names, 22).0.len() + fit(&names, 22).1, 4);
        assert_eq!(fit(&names, 1).1, 3);
    }
}
