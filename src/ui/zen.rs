//! Zen: a centered, borderless column. Tool runs fold into one line; numbers stay in one quiet row.

use super::*;
use ratatui::layout::{Constraint, Layout};

pub(super) const OPTS: Opts = Opts { group_tools: true, durations: false };
pub(super) const MAX_WIDTH: u16 = 92;

pub fn draw(f: &mut Frame, s: &Session, v: &View, th: &Theme) -> Areas {
    let full = f.area();
    let w = full.width.saturating_sub(4).min(MAX_WIDTH);
    let col = Rect { x: full.x + (full.width - w) / 2, width: w, ..full };

    // one quiet row: the model, the cost, the session's cache share (protected first so secondary accounts never evict
    // it), then the active provider's own quota/balance (not hardcoded Claude + SubRouter when running on Devin/Qwen;
    // review 24, C4). A narrow row puts the account info on the second line cleanly.
    let gap = || Span::raw("   ");
    let (model, effort) = header_model(s, v);
    let mut right = vec![Span::styled(model, st(th.dim))];
    if !effort.is_empty() {
        right.push(Span::styled(format!(" {effort}"), st(th.faint)));
    }
    // (no cost where there is no model to cost anything)
    if !no_model(v) {
        let cost_text = cost_str(s);
        right.extend([gap(), Span::styled(cost_text.clone(), st(if cost_text == "free" { th.ok } else { th.ink2 }))]);
    }
    // prioritize this session's cache share before provider quotas so background balances never evict it
    let u = &s.usage;
    if u.cache_read > 0 {
        let pct_str = pct_tenths(u.cache_read, u.total_in());
        let cached = [gap(), Span::styled(format!("{pct_str}% cached"), st(th.dim))];
        if Line::from([right.clone(), cached.to_vec()].concat()).width() + "tazuna".len() + 4 <= w as usize {
            right.extend(cached);
        }
    }
    let mut extra: Vec<Span> = active_account_spans(s, th);
    let one_row = Line::from([right.clone(), vec![gap()], extra.clone()].concat()).width() + "tazuna".len() + 4 <= w as usize;
    if one_row && !extra.is_empty() {
        right.push(gap());
        right.append(&mut extra);
    }
    if !v.live {
        let [top, under, metadata, _, body, footer] = Layout::vertical([
            Constraint::Length(1), Constraint::Length(u16::from(!one_row && !extra.is_empty())),
            Constraint::Length(1), Constraint::Length(1), Constraint::Min(3), Constraint::Length(2),
        ]).areas(col);
        split_row(f, top, Line::from(Span::styled("tazuna", st(th.faint).add_modifier(Modifier::ITALIC))), Line::from(right), None);
        if !one_row && !extra.is_empty() { split_row(f, under, Line::default(), Line::from(extra), None); }
        draw_replay_metadata(f, metadata, v, th);
        let (last_block, trows, top_line, scroll) = render_transcript(f, body, transcript_rows(s, v, th, &OPTS, body.width as usize), v.scroll, std::ptr::from_ref(s).addr(), th);
        draw_replay_footer(f, footer, v, th);
        return Areas { pulse: top, last_block, transcript: body, rows: trows, top_line, scroll, ..Default::default() };
    }
    // the message box under the rule: the status on its right, and on its left the question, the draft on as many rows
    // as it takes (six at most, then it scrolls) with the `@` and `/` completions under it, or the placeholder. It was one
    // row that showed the end of a draft and no completions (design review 11).
    let (glyph, label, color) = activity(s, v, th);
    // while a reply runs: the key that stops it. Its state, time and step are at the transcript's end, right above; said here
    // too, there were two spinners a few rows apart, and "✓ done" under "✓ Done" (review 55). Scrolled up, that end is out of
    // sight and the state is here. A question, what keeps tazuna from running and work in the background are said always.
    let busy = working(s, v);
    let above = v.scroll == 0 && v.asking.is_none() && (busy || s.paused.is_some() || s.retry_in(v.clock_ms).is_some() || (matches!(s.activity, Activity::Ready | Activity::Done) && v.bg_running == 0 && glyph != "!"));
    // nothing can run yet: in a narrow column the command alone (at 40 columns the sentence left no room for the prompt)
    let label = match &v.cant_run { Some(why) if col.width < 60 && glyph == "!" => why.status(true).to_string(), _ => label };
    let state = if above { String::new() } else { format!("{glyph} {}", if busy && s.waiting_note.is_none() { "working" } else { &label }).trim_start().to_string() };
    let hint = if busy || s.paused.is_some() { esc_hint(v) } else { "" };
    let said = vec![Span::styled(state.clone(), st(color)), Span::styled(if state.is_empty() { hint.trim_start() } else { hint }, st(th.faint))];
    let typing = v.live && !v.input.is_empty() && v.asking.is_none();
    // a note for a moment ("copied 12 chars", the design ctrl-t switched to); while typing it is the row under the draft
    // (and under a question it stands in for the answers' keys, composer_rows_in)
    let note = if typing || (v.asking.is_some() && v.input.is_empty()) { String::new() } else { v.toast.as_ref().map_or(String::new(), |(t, _)| format!("{t}   ")) };
    // a question in a narrow column has the row to itself (its "?" says who is waited for): beside "needs you" the
    // answers were cut to "a al" at 40 columns
    let alone = v.asking.is_some() && col.width < 60;
    // the text starts one column left of the column, so the prompt's `›` (after a space, as composer_rows draws it) stands
    // on the column's edge with or without a draft
    let shift = u16::from(col.x > full.x);
    let rest = [said, vec![
        Span::styled(if v.live { String::new() } else { format!("   {}", play_str(v, "paused")) }, st(th.faint)),
        Span::styled(if v.live { "" } else { "   tab   e   q" }, st(th.faint)),
    ]].concat();
    // the permission mode as a word in its colour, always, auto too (design review 13: auto showed nothing, beside a question
    // nothing but full did). Where it would leave a draft under 30 columns (9 at 60 columns), full says just "full".
    let room = |pill: &[Span]| ((col.width + shift) as usize).saturating_sub(note.width() + Line::from(pill.to_vec()).width() + Line::from(rest.clone()).width() + 4);
    let mut pill = if v.live { mode_pill(&v.mode, th, false) } else { vec![] };
    if typing && room(&pill) < 30 {
        pill = mode_pill(&v.mode, th, true);
    }
    if v.live && Line::from(rest.clone()).width() > 0 {
        pill.push(Span::raw("  "));
    }
    pill.splice(0..0, vim_pill(v, th));
    let status = Line::from(if alone { vec![] } else { [vec![Span::styled(note, st(th.ok))], pill, rest].concat() });
    // in narrow windows while typing, put status on its own row under the draft so upper lines use the full column
    let status_below = typing && !alone && (col.width + shift) < status.width() as u16 + 34;
    let text_w = if alone || status_below { col.width + shift } else { (col.width + shift).saturating_sub(status.width() as u16 + 2) };
    // as many rows of the draft as leave the header, three rows of transcript and the completions' row on screen
    let fixed = 8 + u16::from(!(one_row || extra.is_empty())) + u16::from(status_below);
    let rows = if typing || v.asking.is_some() {
        composer_rows_in(v, th, "›", "", text_w, (col.height.saturating_sub(fixed) as usize).clamp(1, 6))
    } else {
        // empty Zen composer shows its cursor and the cold cache's warning too
        let mut sp = vec![Span::styled(" › ", st(th.accent)), empty_cursor(v, th)];
        let mut extras = vec![];
        if let Some(said) = cold_said(v.cold, true, (text_w as usize).saturating_sub(4)) {
            extras.push(Span::styled(said, st(th.warn)));
        }
        let used = 4 + Line::from(extras.clone()).width();
        let ph = placeholder(s);
        let ph = placeholder_fit(&ph, (text_w as usize).saturating_sub(used));
        if !ph.is_empty() {
            sp.push(Span::styled(ph.to_string(), st(th.faint).add_modifier(Modifier::ITALIC)));
        }
        sp.extend(extras);
        vec![Line::from(sp)]
    };
    let [top, under, air, body, _, rule, input, status_row] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(if one_row || extra.is_empty() { 0 } else { 1 }),
        Constraint::Length(1), // air under the header: the transcript's first line touched it
        Constraint::Min(3),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(rows.len() as u16),
        Constraint::Length(u16::from(status_below)),
    ])
    .areas(col);
    let text = Rect { x: input.x - shift, width: text_w, ..input };
    split_row(f, top, Line::from([vec![Span::styled("tazuna", st(th.faint).add_modifier(Modifier::ITALIC))], on_computer(s, th)].concat()), Line::from(right), None);
    if !one_row && !extra.is_empty() {
        split_row(f, under, Line::default(), Line::from(extra), None);
    }

    let (last_block, trows, top_line, scroll) = render_transcript(f, body, transcript_rows(s, v, th, &OPTS, body.width as usize), v.scroll, std::ptr::from_ref(s).addr(), th);
    let above = above_note(top_line);
    if !above.is_empty() {
        f.render_widget(Paragraph::new(Span::styled(above, st(th.faint))).alignment(ratatui::layout::Alignment::Center), air);
    }

    f.render_widget(Paragraph::new(Span::styled("─".repeat(rule.width as usize), st(th.border))), rule);
    // the rows of a long draft that are not on screen, on the rule over it
    let more = if typing { box_more((rule.width as usize).saturating_sub(4)) } else { String::new() };
    if !more.is_empty() {
        let w = more.width() as u16;
        f.render_widget(Paragraph::new(Span::styled(more, st(th.faint))), Rect { x: rule.right() - w - 2, width: w, ..rule });
    }
    f.render_widget(Paragraph::new(rows), text);
    let status_area = if status_below { status_row } else { Rect { y: input.bottom().saturating_sub(1), height: 1, ..input } };
    split_row(f, status_area, Line::default(), status, None);

    Areas { pulse: top, last_block, transcript: body, rows: trows, links: vec![], files: None, top_line, scroll, composer: typing.then_some(text), ..Default::default() }
}
