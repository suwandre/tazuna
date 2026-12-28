//! Another of the user's computers asks to see the conversations here (far/term.rs), over whatever the terminal shows: its
//! user stands in front of this one now. What the window has as its dialog, with the same words.

use super::*;

const THIS: &str = if cfg!(target_os = "macos") { "this Mac" } else { "this computer" };

pub struct AsksHere {
    pub name: String,
    pub number: String,
    /// which question of the host's it is, and since when it is on screen
    pub ask: serde_json::Value,
    pub since: std::time::Instant,
}

pub(super) fn draw(f: &mut Frame, p: &AsksHere, th: &Theme, band: Rect) -> Opened {
    let width = band.width.saturating_sub(4) as usize;
    let text = |t: &str, style: Style| wrap_words(t, width).into_iter().map(|l| Line::from(Span::styled(l, style))).collect::<Vec<_>>();
    let n = plain(&p.name);
    let mut lines = text(&format!("Does {n} show this number?"), st(th.text).add_modifier(Modifier::BOLD));
    lines.extend([Line::from(""), Line::from(Span::styled(plain(&p.number), st(th.accent).add_modifier(Modifier::BOLD))), Line::from("")]);
    lines.extend(text(&format!("Allowed, it reads every chat here, answers it and starts new ones, which work on {THIS}. The chats stay here."), st(th.dim)));
    // (what matters more comes first: a short screen shows the top)
    if band.height as usize >= lines.len() + 5 {
        lines.push(Line::from(""));
        lines.extend(text("If it shows another number, somebody is in between: say no. You can take it back at any time under /resume.", st(th.faint)));
    }
    let area = overlay_area(band, lines.len(), false);
    let inner = overlay(f, th, area, "Another computer", "", if width < 46 { "y yes   r only read   n no" } else { "y read and answer   r only read   n does not" });
    f.render_widget(Paragraph::new(lines), Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner });
    Opened { frame: area, hits: vec![] }
}
