//! Cockpit: transcript plus a live instrument panel (context, cache, tokens per turn, cost, tools, files).

use super::*;
use crate::session::Block;
use ratatui::{
    layout::{Constraint, Layout, Margin},
    widgets::{Block as Panel, BorderType, Sparkline, SparklineBar, Wrap},
};

pub(super) const OPTS: Opts = Opts { group_tools: false, durations: true };
const READING_WIDTH: u16 = 88;

/// The rail's columns: 38, and up to 56 of what a wide terminal leaves beside the reading column (it stood empty, while
/// long tool names and paths were cut).
fn rail_width(body: u16) -> u16 {
    body.saturating_sub(READING_WIDTH + 4).clamp(38, 56)
}

fn panel<'a>(title: &'a str, th: &Theme) -> Panel<'a> {
    Panel::bordered().border_type(BorderType::Rounded).border_style(st(th.border))
        .title(Line::from(vec![Span::raw(" "), Span::styled(title, st(th.dim).add_modifier(Modifier::BOLD)), Span::raw(" ")]))
}

/// The mouse is over `r`.
fn under_mouse(v: &View, r: Rect) -> bool {
    v.mouse.is_some_and(|(x, y)| r.contains(ratatui::layout::Position::new(x, y)))
}

pub fn draw(f: &mut Frame, s: &Session, v: &View, th: &Theme) -> Areas {
    let ch = if v.live { composer_height(v, f.area().width) } else { 2 };
    let [header, metadata, body, composer] = Layout::vertical([Constraint::Length(1), Constraint::Length(u16::from(!v.live)), Constraint::Min(3), Constraint::Length(ch)]).areas(f.area());
    if !v.live { draw_replay_metadata(f, metadata, v, th); }
    let (glyph, label, color) = activity(s, v, th);

    // warm-ink wordmark badge matching Desktop's Mark palette (zero generic CJK kanji inline)
    let left = Line::from([mark(th), on_computer(s, th)].concat());
    // a terminal under 110 columns (80x24, macOS Terminal's own size) has no room for the instrument column: the
    // transcript gets the width and the header the cost (until 0.1.180 the column took half of 80 and answers wrapped at 38)
    // A wide but short terminal (split pane, long draft) cannot show a useful rail.
    // Fall back to the full-width transcript rather than clipping the instruments.
    let narrow = body.width < 110 || body.height < 22;
    // full never asks: its pill in the header too, which every width and state shows (the box's hides while typing)
    let full = if v.live && v.mode == "full" { [mode_pill("full", th, false), vec![Span::raw("   ")]].concat() } else { vec![] };
    let status_at = full.len();
    let label = match &v.cant_run { Some(why) if header.width < 60 && glyph == "!" => why.status(true).to_string(), _ => label };
    // The working row can be scrolled away. Keep the effect of Escape beside the
    // status in both layouts, without displacing the model on narrow terminals.
    let esc = if working(s, v) && v.asking.is_none() { esc_hint(v) } else { "" };
    let esc = if header.width >= 80 { esc } else { "" };
    // On a wide desk the session already shows the live state. Use that space in
    // the header for the shortcut only; narrow layouts still need both.
    let status = if narrow || !v.live || v.asking.is_some() { format!("{glyph} {label}{esc}").trim_start().to_string() } else { esc.trim().to_string() };
    let (model, effort) = header_model(s, v);
    let mut right = [full, vec![
        Span::styled(status, if narrow || !v.live || v.asking.is_some() { st(color) } else { st(th.dim) }),
        Span::styled("   ", st(th.faint)),
        Span::styled(model, st(th.text)),
        Span::styled(if effort.is_empty() { " ".into() } else { format!("  {effort} ") }, st(th.dim)),
    ]].concat();
    // after the status (behind the full pill where it shows); before it, it read "≈$0● working" from 0.1.209 to 0.1.212
    if narrow && !no_model(v) {
        right.splice(status_at + 1..status_at + 1, [Span::styled("   ", st(th.faint)), Span::styled(cost_str(s), st(th.ink2))]);
    }
    split_row(f, header, left, Line::from(right), Some(th.surface));

    let [main, side] = Layout::horizontal([Constraint::Min(40), Constraint::Length(if narrow { 0 } else { rail_width(body.width) })]).areas(body);
    let frame = panel("transcript", th);
    let mut inner = frame.inner(main).inner(Margin { horizontal: 1, vertical: 0 });
    // Direction A: keep the full transcript frame and instruments, but give wide prose a bounded reading measure.
    // Use this same rect for wrapping, selection and hit targets. The rail-hidden narrow layout keeps all its room.
    if !narrow && inner.width > READING_WIDTH {
        inner.x += (inner.width - READING_WIDTH) / 2;
        inner.width = READING_WIDTH;
    }
    f.render_widget(frame, main);
    let lines = transcript_rows(s, v, th, &OPTS, inner.width as usize);
    // a question that waits is pinned over the stream while its step is out of the stream's view, until it is answered
    // (design review 14, D10): every call is a row of its own here, and the calls after the one asked about scrolled its
    // step out of the panel. In view, the step and the box at the bottom say it already. Zen folds those calls into one
    // line with the asked call under it, so its step stays at the live end. Not where it would leave the stream under
    // three rows.
    // (its first row, where the question is: an edit's diff under it can be in view while the question is not)
    let hidden = |i: usize| {
        let (start, h, _) = transcript_window(lines.len(), inner.height, v.scroll);
        lines.find(0..lines.len(), |o| o == Some(i)).is_some_and(|k| k < start || k >= start + h)
    };
    let mut pinned = None;
    if let Some(q) = v.asking.as_ref().filter(|_| inner.height >= PIN_ROWS + 3 && s.asked_call().is_some_and(hidden)) {
        let [pin, rest] = Layout::vertical([Constraint::Length(PIN_ROWS), Constraint::Min(3)]).areas(inner);
        let b = Panel::bordered().border_type(BorderType::Rounded).border_style(st(th.warn));
        f.render_widget(Paragraph::new(pin_rows(q, v, th, pin.width.saturating_sub(2))).block(b), pin);
        (inner, pinned) = (rest, Some(pin));
    }
    let (last_block, trows, top_line, scroll) = render_transcript(f, inner, lines, v.scroll, std::ptr::from_ref(s).addr(), th);
    // what is above, on the transcript box's top edge, at its right (above_note)
    let above = above_note(top_line);
    if !above.is_empty() && main.width > 40 {
        let label = format!(" {above} ");
        let w = (label.chars().count() as u16).min(main.width.saturating_sub(16));
        f.render_widget(Paragraph::new(Span::styled(label, st(th.faint))), Rect { x: main.right().saturating_sub(w + 2), y: main.y, width: w, height: 1 });
    }
    if narrow {
        if !v.live {
            draw_replay_footer(f, composer, v, th);
            return Areas { pulse: header, last_block, transcript: inner, rows: trows, top_line, scroll, pin: pinned, ..Default::default() };
        }
        let mut b = Panel::bordered().border_type(BorderType::Rounded).border_style(st(if v.asking.is_some() { th.warn } else { th.border }));
        // the mode under a draft too: under 110 columns there is no session panel to say it, and the placeholder's pill goes
        // while typing (design review 13)
        if !v.input.is_empty() || v.asking.is_some() {
            b = b.title_bottom(Line::from([mode_pill(&v.mode, th, v.mode == "full"), vec![Span::raw(" ")]].concat()).right_aligned());
        }
        let hint = composer_rows(v, th, "›", &placeholder(s), composer.width.saturating_sub(2));
        let b = box_edges(b, v, th, composer.width);
        f.render_widget(Paragraph::new(hint).block(b), composer);
        return Areas { pulse: header, last_block, transcript: inner, rows: trows, top_line, scroll, composer: Some(composer.inner(Margin { horizontal: 1, vertical: 1 })), pin: pinned, ..Default::default() };
    }

    let rail = draw_rail(f, side, s, v, th, (glyph, &label, color));

    if v.live {
        let b = Panel::bordered().border_type(BorderType::Rounded).border_style(st(if v.asking.is_some() { th.warn } else { th.border }));
        let hint = composer_rows(v, th, "›", &placeholder(s), composer.width.saturating_sub(2));
        let b = box_edges(b, v, th, composer.width);
        f.render_widget(Paragraph::new(hint).block(b), composer);
    } else {
        draw_replay_footer(f, composer, v, th);
    }

    Areas { last_block, transcript: inner, rows: trows, top_line, scroll, composer: v.live.then_some(composer.inner(Margin { horizontal: 1, vertical: 1 })), pin: pinned, ..rail }
}

/// The rail's parts that give way when its rows are short, in `GIVES`' words.
const CONTEXT: usize = 0;
const CHART: usize = 1;
const CAPTION: usize = 2;
const PACE: usize = 3;
const TOOLS: usize = 4;
const FILES: usize = 5;

/// What gives way first, and to how many rows: the long lists (both to eight, then to six, before either goes further), then the chart, then the rest of the lists. A list that is cut
/// says how much is missing. The boxes were squeezed as the layout came out: at 26 rows "cache read" and the tokens sent
/// went while a cache write stayed, and 6 of 10 tools were missing without a word (review 40).
const GIVES: [(usize, usize); 15] = [(FILES, 8), (TOOLS, 8), (FILES, 6), (TOOLS, 6), (TOOLS, 5), (FILES, 4), (CHART, 2), (CAPTION, 0), (TOOLS, 3), (FILES, 2), (CHART, 0), (TOOLS, 2), (FILES, 1), (PACE, 1), (CONTEXT, 3)];

/// `want` rows cut to `room`, by `GIVES`.
fn give_way(mut want: [usize; 6], room: usize) -> [usize; 6] {
    for (part, least) in GIVES {
        let over = want.iter().sum::<usize>().saturating_sub(room);
        want[part] -= over.min(want[part].saturating_sub(least));
    }
    want
}

/// The instruments beside the transcript: one column, a rule over each part. A part shows once it has something to say, and
/// those above it stay where they are: the session and what it costs, then the context, the tokens, the tools and the files.
/// Until then a line says what comes (seven boxes of zeros stood here: "no model calls yet", "none yet", "0 0%").
fn draw_rail(f: &mut Frame, side: Rect, s: &Session, v: &View, th: &Theme, (glyph, label, color): (&str, &str, Color)) -> Areas {
    let w = side.width.saturating_sub(4) as usize;
    let calls = !s.turn_usage.is_empty();
    let plain_line = |t: String, c: Color| Line::from(Span::styled(t, st(c)));
    let mut areas = Areas::default();
    // a replay's rail opens nothing
    let opens = |name: &str, how: &str| if v.live { format!("{name}   {how}") } else { name.to_string() };

    // the session
    let play = if v.paused { "paused".to_string() } else { format!("{:.1}×", v.speed) };
    let mark = if glyph.is_empty() { String::new() } else { format!("{glyph} ") };
    let busy = s.busy(v.clock_ms);
    let session = vec![
        Line::from(vec![Span::styled(mark.clone(), st(color)), Span::styled(ellipsis(label, w.saturating_sub(mark.width())), st(color).add_modifier(Modifier::BOLD))]),
        // elapsed: the whole session, the user's own time too; working: message to last token, summed
        plain_line([Some(format!("elapsed {}", long_clock(v.clock_ms - v.since_ms + s.earlier_ms))), (busy > 0.0).then(|| format!("working {}", long_clock(busy)))].into_iter().flatten().collect::<Vec<_>>().join("  "), th.text),
        // model calls, as the row under an answer counts them ("turn 5" after one message, design review 11)
        plain_line([(s.turns > 0).then(|| format!("calls {}", s.turns)), Some(if v.live { format!("{}  {}", if s.profile.is_empty() { "lean" } else { &s.profile }, s.mode) } else { format!("replay {play}") })].into_iter().flatten().collect::<Vec<_>>().join("  "), th.text),
    ];
    let cost = cost_lines(s, th, w);
    let context = context_lines(s, v, th, w);
    let tools = tool_tally(s);
    let files = file_lines(v, th, w);

    // the rows each part gets: a rule over all but the first, whose title is the frame's
    let rows = side.height.saturating_sub(2) as usize;
    let rules = 1 + 2 * usize::from(calls) + usize::from(!tools.is_empty()) + usize::from(!files.is_empty());
    let want = [context.len(), if calls { 3 } else { 0 }, usize::from(calls), if calls { 2 } else { 0 }, tools.len(), files.len()];
    let got = give_way(want, rows.saturating_sub(session.len() + cost.len() + rules + usize::from(calls)));

    f.render_widget(Panel::bordered().border_type(BorderType::Rounded).border_style(st(th.border)), side);
    let mut y = side.y;
    // a part's rule and rows: (all of it, its rows inside), nothing past the frame
    let mut part = |f: &mut Frame, title: &str, n: usize, hot: bool, gauge: Option<(f64, Color)>| {
        let n = (n as u16).min((side.bottom().saturating_sub(2)).saturating_sub(y));
        let all = Rect::new(side.x, y, side.width, n + 1);
        rule(f, all, title, hot && under_mouse(v, all), gauge, y == side.y, th);
        y += n + 1;
        (all, Rect::new(side.x + 2, all.y + 1, w as u16, n))
    };
    let (_, at) = part(f, "session", session.len(), false, None);
    f.render_widget(Paragraph::new(session), at);
    let (all, at) = part(f, &opens("cost", "/usage"), cost.len(), true, None);
    areas.cost = Some(all);
    f.render_widget(Paragraph::new(cost), at);

    if calls {
        // how full the model's window is, on the rule itself: as the model reports it, none until claude's first result or
        // on the own loop without one (the window stood at "1% of 200k" for a local model, review 12)
        let full = s.context_window.filter(|w| *w > 0 && s.context > 0).map(|w| s.context as f64 / w as f64);
        let title = full.map_or("context".to_string(), |x| format!("context {}", if x < 0.005 { "<1%".into() } else { format!("{:.0}%", x * 100.0) }));
        let (_, at) = part(f, &title, got[CONTEXT], false, full.map(|x| (x, if x >= 0.85 { th.warn } else { th.accent })));
        f.render_widget(Paragraph::new(context), at);

        let (all, at) = part(f, &opens("tokens", "click"), 1 + got[CHART] + got[CAPTION] + got[PACE], true, None);
        areas.tokens = Some(all);
        areas.bars = draw_tokens(f, at, s, v, th, got[CHART] as u16, got[CAPTION] as u16);
    }

    if !tools.is_empty() {
        let (all, at) = part(f, &opens("tools", "click"), got[TOOLS], false, None);
        areas.pulse = all;
        areas.tool_rows = draw_tools(f, at, all, &tools, v, th);
    }

    if !files.is_empty() {
        let (all, at) = part(f, &opens("files", "click"), got[FILES], true, None);
        areas.files = Some(all);
        f.render_widget(Paragraph::new(cut_files(files, at.height as usize, th)), at);
    }

    // what the empty column is for, until something is in it
    if !calls && tools.is_empty() && areas.files.is_none() {
        let at = Rect::new(side.x + 2, (y + 2).min(side.bottom()), w as u16, 2.min(side.bottom().saturating_sub(y + 3)));
        f.render_widget(Paragraph::new(Span::styled("Context, tokens, tools and files show here once there are any.", st(th.faint))).wrap(Wrap { trim: true }), at);
    }
    areas
}

/// The rule over a part of the rail, its title in it: the frame's own top row for the first. One that opens something on a
/// click takes the accent colour under the mouse, so it reads as clickable (a user saw no change over "tools" or "tokens",
/// 2026-11-05). A `gauge` fills the rule from the title on: a heavy line, so it reads without colour too.
fn rule(f: &mut Frame, part: Rect, title: &str, hot: bool, gauge: Option<(f64, Color)>, first: bool, th: &Theme) {
    let (line, name) = if hot { (th.accent, th.accent) } else { (th.border, th.dim) };
    let title = format!(" {title} ");
    let rest = (part.width as usize).saturating_sub(2 + title.width());
    let filled = gauge.map_or(0, |(x, _)| ((x.clamp(0.0, 1.0) * rest as f64).round() as usize).max(1).min(rest));
    let (l, r) = if first { ("╭", "╮") } else { ("├", "┤") };
    f.render_widget(Paragraph::new(Line::from(vec![Span::styled(l, st(line)), Span::styled(title, st(name).add_modifier(Modifier::BOLD)),
        Span::styled("━".repeat(filled), st(gauge.map_or(line, |g| g.1))), Span::styled("─".repeat(rest - filled), st(line)), Span::styled(r, st(line))])), Rect { height: 1, ..part });
}

/// A clock in the rail: with seconds up to 100 hours, then "123h 51m" (two of them share 34 columns).
fn long_clock(ms: f64) -> String {
    let secs = (ms.max(0.0) / 1000.0) as u64;
    if secs < 360_000 { clock_str(ms) } else { format!("{}h {:02}m", secs / 3600, secs / 60 % 60) }
}

/// The first of `ways` to say it that fits `w` whole, else the last: a number cut at the edge read as another one ("last
/// 100%" as "last 1", an average of 1.8 minutes as "1.8").
fn that_fits(ways: Vec<Line<'static>>, w: usize) -> Line<'static> {
    let at = ways.iter().position(|l| l.width() <= w).unwrap_or(ways.len() - 1);
    ways.into_iter().nth(at).unwrap_or_default()
}

/// What the session cost, per call where that fits, then the account in use, then another only when it needs you, each on a
/// line of its own (on one line the sidebar cut a balance to "$8", 2026-11-02); every account a click away (/usage).
fn cost_lines(s: &Session, th: &Theme, w: usize) -> Vec<Line<'static>> {
    let text = cost_str(s);
    let money = |t: &str| Span::styled(t.to_string(), st(if text == "free" { th.ok } else { th.text }).add_modifier(Modifier::BOLD));
    let priced = text != "free" && !text.starts_with("on ");
    let mut lines = if s.turns == 0 && priced && s.cost() == 0.0 {
        vec![Line::from(Span::styled("no spend yet", st(th.faint)))]
    } else {
        // every call the total paid for, subagents' too
        let each = Span::styled(format!("   {}/call", usd(s.cost() / s.paid_calls().max(1) as f64)), st(th.dim));
        let whole = Line::from(money(&text));
        match text.split_once(" + ") {
            // money and plan on a line each where one does not hold both
            Some((paid, plan)) if whole.width() > w => vec![Line::from(money(&format!("{paid} +"))), Line::from(money(&ellipsis(plan, w)))],
            _ if priced && s.turns > 0 => vec![that_fits(vec![Line::from(vec![money(&text), each]), Line::from(money(&ellipsis(&text, w)))], w)],
            _ => vec![Line::from(money(&ellipsis(&text, w)))],
        }
    };
    let (own, other) = account_rows(s, th);
    lines.extend([own, other].into_iter().filter(|l| l.width() > 0));
    lines
}

/// The context's size and what the prompt cache did with it. Its rows are there from the first call on, so nothing below moves
/// when the call's count comes.
fn context_lines(s: &Session, v: &View, th: &Theme, w: usize) -> Vec<Line<'static>> {
    if s.turn_usage.is_empty() {
        return vec![];
    }
    let row = |name: &str, rest: Vec<Span<'static>>| Line::from([vec![Span::styled(format!("{name:<12}"), st(th.text))], rest].concat());
    let said = |t: String| Span::styled(t, st(th.text));
    let size = match (s.context, s.context_window) {
        (0, _) => Line::from(Span::styled("counted when the first call ends", st(th.faint))),
        (n, Some(all)) => Line::from(vec![said(human(n)), Span::styled(format!(" of {}", human(all).replace(".00M", "M").replace(".0k", "k")), st(th.dim))]),
        (n, None) => Line::from(vec![said(human(n)), Span::styled(" tokens", st(th.dim))]),
    };
    // of everything sent, the share read back from the cache (a tenth of the price on claude), and the last call's (what Claude
    // Code's cache meters show: one call after a short exchange reads ~99%, the whole session less, since every call writes
    // what is new once)
    let (read, misses) = (s.usage.cache_read, s.cache_misses());
    let pct = pct_tenths(read, s.usage.total_in());
    let last = s.last_call_hit().map_or(String::new(), |h| format!("   last {:.0}%", h * 100.0));
    let read_row = |pct: String| row("cache read", vec![said(format!("{} {pct}%{last}", human(read)))]);
    let whole = pct.split('.').next().unwrap_or_default().to_string();
    let miss = match misses { 1 => "1 miss".to_string(), n => format!("{n} misses") };
    let miss = Span::styled(if misses == 0 { String::new() } else { format!("   {miss}") }, st(th.warn));
    let mut rows = vec![size,
        if read > 0 { that_fits(vec![read_row(pct), read_row(whole)], w) } else if s.last_call_hit().is_some() { row("cache read", vec![Span::styled("nothing yet", st(th.dim))]) } else { Line::default() },
        // what went into the cache: written once at a premium, it is most of what a turn adds; a provider that writes it
        // unasked says nothing of it
        if s.usage.cache_write > 0 { row("cache write", vec![said(human(s.usage.cache_write)), miss]) }
        else if read > 0 { row("cache miss", vec![if misses == 0 { Span::styled("none", st(th.dim)) } else { Span::styled(format!("{misses} of {} calls", s.turns), st(th.warn)) }]) }
        else { Line::default() }];
    // how long the cache stays warm: after that the next call writes the whole context again
    if let Some((left, ttl)) = s.cache_left(v.clock_ms).zip(s.cache_ttl_ms) {
        let life = if ttl >= 3_600_000.0 { "1h" } else { "5m" };
        // expired: what the next message costs, before it is sent (Session::rebuild), the cache's life in the label: beside a
        // count (50k and more) "cold (5m), re-reads" never fits ("expired (5m) · next re-reads 120.0k" ran past the panel's
        // edge until 2026-11-29)
        let (name, text, color) = match (left > 0.0, s.rebuild()) {
            (true, _) => ("cache life".to_string(), format!("{} of {life}", clock_str(left)), th.dim),
            (false, Some((t, _))) => (format!("cache ({life})"), format!("cold, re-reads {}", human(t)), th.warn),
            (false, None) => ("cache life".to_string(), format!("expired ({life})"), th.warn),
        };
        rows.push(row(&name, vec![Span::styled(text, st(color))]));
    } else if let Some(c) = s.cold_now(v.clock_ms) {
        rows.push(row("cache", vec![Span::styled(format!("probably cold, {}", human(c.tokens)), st(th.warn))]));
    } else if s.price_m.is_none() && s.model.starts_with("claude-") {
        rows.push(Line::default());
    }
    rows
}

/// The tokens sent and written, a bar for each call's output and how fast they came. The bars' place and the first one's call.
fn draw_tokens(f: &mut Frame, a: Rect, s: &Session, v: &View, th: &Theme, chart: u16, caption: u16) -> Option<(Rect, usize)> {
    let [sent, chart, caption, pace] = Layout::vertical([Constraint::Length(1), Constraint::Length(chart), Constraint::Length(caption), Constraint::Min(0)]).areas(a);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            // sent: every call's whole input added up (each call sends the conversation again), not the context's size
            Span::styled("↑ ", st(th.faint)),
            Span::styled(human(s.usage.total_in()), st(th.text)),
            Span::styled(" sent  ↓ ", st(th.faint)),
            Span::styled(human(s.usage.output), st(th.text)),
            Span::styled(" out", st(th.faint)),
        ])),
        sent,
    );
    let data: Vec<u64> = s.turn_usage.iter().map(|u| u.output).collect();
    // a y axis beside the bars: the tallest bar's value on top, 0 at the bottom (a user could not read the bare bars), as wide
    // as its numbers ("12.3k" touched the bars)
    let label_of = |n: usize| data[data.len().saturating_sub(n)..].iter().copied().max().unwrap_or(0);
    let side = (human(label_of(chart.width as usize)).width() as u16).max(4) + 1;
    let [axis, spark] = Layout::horizontal([Constraint::Length(side), Constraint::Min(1)]).areas(chart);
    let first = data.len().saturating_sub(spark.width as usize);
    let top = label_of(spark.width as usize);
    // one bar per model call, the newest on the right; the mouse over a bar names that call, a click lists them all
    let said = match v.hover_call.filter(|i| *i < data.len()) {
        Some(i) => {
            let c = s.call_time(i);
            let first = c.and_then(|c| c.ttft_ms).map(|ms| (super::tenths(ms / 1000.0), " first"));
            let rate = c.filter(|c| c.gen_ms > 0.0).map(|c| (format!("{:.0}", c.out as f64 / c.gen_ms * 1000.0), " t/s"));
            // whole at every width: closer together, then without the wait (the list a click opens has it all)
            let said = |gap: &'static str, facts: Vec<Option<(String, &'static str)>>| Line::from([Span::styled(format!("#{} ", i + 1), st(th.faint)), Span::styled(human(data[i]), st(th.text)), Span::styled(" out", st(th.faint))].into_iter()
                .chain(facts.into_iter().flatten().flat_map(|(n, what)| [Span::raw(gap), Span::styled(n, st(th.text)), Span::styled(what, st(th.faint))])).collect::<Vec<_>>());
            that_fits(vec![said("   ", vec![first.clone(), rate.clone()]), said("  ", vec![first, rate.clone()]), said("   ", vec![rate])], a.width as usize)
        }
        None => Line::from(Span::styled(if data.len() == 1 { "out per call   #1".to_string() } else { format!("out per call   #{}–{}", first + 1, data.len()) }, st(th.faint))),
    };
    let mut ylab = vec![Line::from(Span::styled(format!("{:>1$}", human(top), side as usize - 1), st(th.faint)))];
    ylab.extend((1..axis.height.saturating_sub(1)).map(|_| Line::default()));
    if axis.height > 1 {
        ylab.push(Line::from(Span::styled(format!("{:>1$}", "0", side as usize - 1), st(th.faint))));
    }
    f.render_widget(Paragraph::new(ylab), axis);
    // the call in flight, live: the wait for its first token, then how fast it writes (≈: its output is estimated until it
    // ends); between calls the last one's exact figures
    let secs = |ms: f64| super::tenths(ms / 1000.0);
    let pace_line = match (s.in_flight(), s.calls.last()) {
        (Some((start, None, _)), _) => vec![Line::from(vec![Span::styled("waiting for first token   ", st(th.faint)), Span::styled(secs(v.clock_ms - start), st(th.text))])],
        (Some((start, Some(first), est)), _) => {
            let rate = if v.clock_ms - first > 500.0 { format!("≈{:.0}", est / (v.clock_ms - first) * 1000.0) } else { "…".into() };
            vec![Line::from(vec![Span::styled(rate, st(th.text)), Span::styled(" t/s   ", st(th.faint)), Span::styled(secs(first - start), st(th.text)), Span::styled(" to first token", st(th.faint))])]
        }
        // between calls the session's figures, as the run's summary line has them: the last call's alone (743 tok/s beside
        // the summary's 788, a user asking which was right, 2026-11-12) are one click away, on the chart above
        (None, Some(_)) => {
            let (ttft, tps, e2e) = crate::session::speed(&s.calls);
            let mut l = vec![];
            if let Some(r) = tps {
                l.extend([Span::styled(format!("{r:.0}"), st(th.text)), Span::styled(" t/s writing", st(th.faint))]);
            }
            if let Some(e) = e2e {
                l.extend([Span::styled(if l.is_empty() { "" } else { "   " }, st(th.faint)), Span::styled(format!("{e:.0}"), st(th.text)),
                    Span::styled(if tps.is_some() { " end to end" } else { " t/s end to end" }, st(th.faint))]);
            }
            // the wait on a row of its own: after the speeds it broke inside "to first token" in a wide rail
            let wait = ttft.map(|t| Line::from(vec![Span::styled(secs(t), st(th.text)), Span::styled(" to first token", st(th.faint))]));
            (!l.is_empty()).then(|| Line::from(l)).into_iter().chain(wait).collect()
        }
        (None, None) => vec![],
    };
    // where the caption gave way, the call under the mouse is named on the row below the bars all the same
    let instead = caption.height == 0 && v.hover_call.is_some_and(|i| i < data.len());
    f.render_widget(Paragraph::new(if instead { vec![said.clone()] } else { pace_line }), pace);
    f.render_widget(Paragraph::new(said), caption);
    let bars = data[first..].iter().enumerate().map(|(k, &n)| {
        let b = SparklineBar::from(n);
        if v.hover_call == Some(first + k) { b.style(Some(st(th.text))) } else { b }
    });
    f.render_widget(Sparkline::default().data(bars).max(top.max(1)).style(st(th.dim)), spark);
    (spark.height > 0).then_some((spark, first))
}

/// Each tool's calls, how they went, their time in all and a call (a user asked for both: 14 Agent calls at 1842 s said little
/// alone), under the heads on the rule `part` begins with. Where the rows don't hold them all, the ones called most, in their
/// usual order, and how many are left out. The rows and the tool on each, for a click.
fn draw_tools(f: &mut Frame, a: Rect, part: Rect, tools: &[(String, usize, usize, f64, usize)], v: &View, th: &Theme) -> Vec<(Rect, String)> {
    let room = a.height as usize;
    let mut shown: Vec<usize> = (0..tools.len()).collect();
    if tools.len() > room {
        shown.sort_by_key(|i| std::cmp::Reverse(tools[*i].1));
        shown.truncate(room.saturating_sub(1));
        shown.sort_unstable();
    }
    let names = tool_names(tools);
    let calls = shown.iter().map(|i| tools[*i].1.to_string().len() + 1).max().unwrap_or(2);
    // ticked once every call has run: a call still running, or waiting for a yes, showed "✓" already
    let went = |i: usize| match (tools[i].2, tools[i].4) {
        (e @ 1.., _) => (format!("✗{e}"), th.err),
        (0, 1..) => ("…".into(), th.faint),
        (0, 0) => ("✓".into(), th.ok),
    };
    let marks = shown.iter().map(|i| went(*i).0.width()).max().unwrap_or(1);
    // name, ×calls, how they went, 6 columns each for the times ("59.9 s", "<0.1 s", "120.0h")
    let nw = (a.width as usize).saturating_sub(calls + marks + 12 + 4);
    let mut at = vec![];
    let mut rows = vec![];
    for (k, &i) in shown.iter().enumerate() {
        let (name, n, _, secs, open) = &tools[i];
        let row = Rect::new(a.x, a.y + k as u16, a.width, 1);
        let (mark, color) = went(i);
        rows.push(Line::from(vec![
            Span::styled(format!("{} ", pad(&names[i], nw)), st(th.ink2).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{:>calls$} ", format!("×{n}")), st(th.text)),
            Span::styled(format!("{} ", pad(&mark, marks)), st(color)),
            Span::styled(format!("{:>6} ", dur(*secs)), st(th.faint)),
            Span::styled(format!("{:>6}", dur(secs / (n - open).max(1) as f64)), st(th.dim)),
        ]).style(if under_mouse(v, row) { Style::new().bg(th.surface) } else { Style::new() }));
        at.push((row, name.clone()));
    }
    if shown.len() < tools.len() {
        let left: usize = tools.iter().map(|t| t.1).sum::<usize>() - shown.iter().map(|i| tools[*i].1).sum::<usize>();
        // a click on this row lists every tool (no name: `main::every_tool`)
        let row = Rect::new(a.x, a.y + shown.len() as u16, a.width, 1);
        let hot = under_mouse(v, row);
        rows.push(Line::from(Span::styled(ellipsis(&format!("+{} more   {left} call{}", tools.len() - shown.len(), if left == 1 { "" } else { "s" }), a.width as usize), st(if hot { th.text } else { th.faint })))
            .style(if hot { Style::new().bg(th.surface) } else { Style::new() }));
        at.push((row, String::new()));
    }
    f.render_widget(Paragraph::new(rows), a);
    // the rule in the accent colour with a row under the mouse, and the times' heads over their columns
    if at.iter().any(|(r, _)| under_mouse(v, *r)) {
        rule(f, part, "tools   click", true, None, false, th);
    }
    if a.height > 0 {
        for (head, right) in [(" total ", a.right() - 6), (" avg ", a.right() + 1)] {
            f.render_widget(Paragraph::new(Span::styled(head, st(th.faint))), Rect::new(right - head.len() as u16, part.y, head.len() as u16, 1));
        }
    }
    at
}

/// The tools' names as the rail says them: an MCP server's tool by its own name ("mcp__github__" alone filled the column, the
/// same for each of its tools), by its end where two servers have one of that name.
pub fn tool_names(tools: &[(String, usize, usize, f64, usize)]) -> Vec<String> {
    let own = |n: &str| n.strip_prefix("mcp__").and_then(|r| r.split_once("__")).map_or(n.to_string(), |(_, t)| t.to_string());
    tools.iter().map(|t| {
        let name = own(&t.0);
        if tools.iter().filter(|o| own(&o.0) == name).count() > 1 { t.0.strip_prefix("mcp__").unwrap_or(&t.0).replacen("__", " ", 1) } else { name }
    }).collect()
}

/// `t` in exactly `w` columns: its end left out ("…") where it is longer.
fn pad(t: &str, w: usize) -> String {
    let t = ellipsis(t, w);
    let gap = w.saturating_sub(t.width());
    t + &" ".repeat(gap)
}

/// The files this conversation changed (git, and its edit tools): a total, then each with its counts, the generated ones
/// (caches, build output) a count at the end, so real edited files are never buried behind .pyc (review 24, C3). A click here
/// (or /diff) opens all of them with their diffs.
fn file_lines(v: &View, th: &Theme, w: usize) -> Vec<Line<'static>> {
    if v.changed.is_empty() {
        return vec![];
    }
    let real: Vec<&Changed> = v.changed.iter().filter(|c| !is_generated(&c.path)).collect();
    let generated = if real.is_empty() { 0 } else { v.changed.len() - real.len() };
    let listed: Vec<&Changed> = if real.is_empty() { v.changed.iter().collect() } else { real };
    // the counts git has: nothing for a zero
    let counts = |add: u64, del: u64| [(add, '+', th.ok), (del, '−', th.err)].into_iter().filter(|c| c.0 > 0).map(|(n, sign, c)| Span::styled(format!(" {sign}{n}"), st(c))).collect::<Vec<_>>();
    let (add, del) = listed.iter().fold((0, 0), |(x, y), c| (x + c.added, y + c.removed));
    let mut rows = vec![Line::from([vec![Span::styled(files_n(listed.len()), st(th.text))], counts(add, del)].concat())];
    rows.extend(listed.iter().map(|c| {
        let n = counts(c.added, c.removed);
        let path = fit_path(&super::plain(&c.path), w.saturating_sub(n.iter().map(|s| s.content.width()).sum()));
        Line::from([vec![Span::styled(path, st(th.dim))], n].concat())
    }));
    if generated > 0 {
        rows.push(Line::from(Span::styled(format!("+{generated} generated"), st(th.faint))));
    }
    rows
}

/// The files' rows in `room`: the total stays, at least one name beside it where two rows are left, and how many are out.
fn cut_files(mut rows: Vec<Line<'static>>, room: usize, th: &Theme) -> Vec<Line<'static>> {
    if rows.len() > room {
        let keep = if room <= 2 { room } else { room - 1 };
        let out = rows.len() - keep;
        rows.truncate(keep);
        if room > 2 {
            rows.push(Line::from(Span::styled(format!("+{out} more"), st(th.faint))));
        }
    }
    rows
}

/// The pinned question's height: its two rows in a box.
const PIN_ROWS: u16 = 4;

/// A waiting question as the pin draws it: what asks with the call beside it (cut to the row; the box at the bottom has it
/// whole, with its reason), and the answers under it as that box names them; with a draft in the box, where every key
/// types, what that box says beside them.
fn pin_rows(q: &str, v: &View, th: &Theme, width: u16) -> Vec<Line<'static>> {
    let rows = asking_rows(q, th, width, v.confirm && v.input.is_empty(), false, (0, ""));
    let keys = if v.input.is_empty() { rows[rows.len() - 1].clone() } else { Line::from(Span::styled("   answer with an empty box", st(th.faint))) };
    let mut head = rows[0].clone();
    let call = asking_parts(q, width).2.iter().map(|l| l.trim_start()).collect::<Vec<_>>().join(" ");
    let more = if v.ask_more > 0 { format!("   {} more waiting", v.ask_more) } else { String::new() };
    let room = (width as usize).saturating_sub(head.width() + 2 + more.width());
    head.spans.push(Span::styled(format!("  {}", ellipsis(&call, room)), st(th.text)));
    head.spans.push(Span::styled(more, st(th.faint)));
    vec![head, keys]
}

/// (tool, calls, failures, total seconds, calls without a result yet), in first-use order.
pub fn tool_tally(s: &Session) -> Vec<(String, usize, usize, f64, usize)> {
    let mut out: Vec<(String, usize, usize, f64, usize)> = Vec::new();
    for b in &s.blocks {
        let Block::Tool(t) = b else { continue };
        let n = super::plain(short_name(&t.name));
        let i = match out.iter().position(|r| r.0 == n) {
            Some(i) => i,
            None => {
                out.push((n, 0, 0, 0.0, 0));
                out.len() - 1
            }
        };
        out[i].1 += 1;
        // a call the user said no to, or stopped, is no failure
        out[i].2 += t.failed() as usize;
        out[i].3 += t.secs().unwrap_or(0.0);
        out[i].4 += t.result.is_none() as usize;
    }
    out
}

/// A duration in its own unit: "7.1 s" ("<0.1 s", not "0.0s"), "30.7m", "1.2h".
pub fn dur(secs: f64) -> String {
    if secs < 60.0 { super::tenths(secs) } else if secs < 3600.0 { format!("{:.1}m", secs / 60.0) } else { format!("{:.1}h", secs / 3600.0) }
}

/// Shortens a path from the left so the file name stays visible.
pub(super) fn fit_path(p: &str, width: usize) -> String {
    if width == 0 { return String::new(); }
    if p.width() <= width { return p.to_string(); }
    let mut start = p.len();
    let mut used = 1;
    for (i, cluster) in p.grapheme_indices(true).rev() {
        used += cluster.width();
        if used > width { break; }
        start = i;
    }
    format!("…{}", &p[start..])
}

/// On the message box's edges: the rows of a long draft it doesn't show, and vim's mode.
fn box_edges<'a>(b: Panel<'a>, v: &View, th: &Theme, width: u16) -> Panel<'a> {
    let more = box_more((width as usize).saturating_sub(6));
    let b = if more.is_empty() { b } else { b.title_top(Line::from(vec![Span::styled(more, st(th.faint)), Span::styled("─", st(th.border))]).right_aligned()) };
    if v.vim.is_empty() { b } else { b.title_bottom(Line::from([vec![Span::styled("─", st(th.border))], vim_pill(v, th)].concat())) }
}
