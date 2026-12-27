//! `/sync`: what all of the user's computers used, together (src/sync.rs). First a code, and the web app opened with it; after
//! that what each computer used. What the window has in Settings > Sync, with the same words.

use super::*;
use serde_json::Value;

const THIS: &str = if cfg!(target_os = "macos") { "this Mac" } else { "this computer" };

#[derive(Default)]
pub struct SyncPanel {
    /// how it stands, as sync.rs said it last; Null: it was asked
    pub st: Value,
    /// a second `u` unlinks this computer
    sure: bool,
    /// with nothing linked, the code comes without another key: once
    begun: bool,
    error: String,
}

#[derive(Debug, PartialEq)]
pub enum Act {
    Stay,
    Say(&'static str),
    Open(String),
    Copy(String),
    Close,
}

/// "$1,204", "$12.10".
fn money(v: f64) -> String {
    if v < 99.995 {
        return format!("${v:.2}");
    }
    let n = format!("{:.0}", v);
    let groups: Vec<&str> = (0..n.len()).filter(|i| *i == 0 || (n.len() - i).is_multiple_of(3)).map(|i| &n[i..n.len().min(i + if i == 0 { (n.len() - 1) % 3 + 1 } else { 3 })]).collect();
    format!("${}", groups.join(","))
}

impl SyncPanel {
    /// What sync.rs says, now or because something changed.
    pub fn hear(&mut self, v: &Value) -> Act {
        self.error = v["error"].as_str().unwrap_or_default().into();
        // (linking that ended on an error says no more than that)
        if self.error.is_empty() || v["computers"].is_array() || self.st.is_null() {
            self.st = v.clone();
        } else {
            self.st["code"] = Value::Null;
            self.st["asks"] = Value::Null;
        }
        if !std::mem::replace(&mut self.begun, true) && v["on"] == false && v["code"].is_null() && self.error.is_empty() {
            return Act::Say("link");
        }
        Act::Stay
    }

    pub fn key(&mut self, k: ratatui::crossterm::event::KeyCode) -> Act {
        use ratatui::crossterm::event::KeyCode::*;
        let sure = std::mem::take(&mut self.sure);
        let link = |st: &Value| st["code"]["link"].as_str().map(String::from);
        match k {
            Esc | Char('q') if sure => Act::Stay,
            Esc | Char('q') => Act::Close,
            // (enter does nothing here: it is what a hand presses without reading)
            Char('y') if self.st["asks"].is_object() && self.st["asks"]["same"] != true => Act::Say("yes"),
            Char('n') if self.st["asks"].is_object() => Act::Say("no"),
            _ if self.st["asks"].is_object() || self.st.is_null() => Act::Stay,
            Enter | Char(' ') => match (self.st["on"] == true, link(&self.st)) {
                (true, _) => self.st["page"].as_str().map_or(Act::Stay, |p| Act::Open(p.into())),
                (_, Some(l)) => Act::Open(l),
                // (the code is too old, or never came)
                _ => Act::Say("link"),
            },
            Char('c') => link(&self.st).map_or(Act::Stay, Act::Copy),
            Char('s') if self.st["on"] == true => Act::Say("send"),
            Char('u') if self.st["on"] == true && sure => Act::Say("unlink"),
            Char('u') if self.st["on"] == true => {
                self.sure = true;
                Act::Stay
            }
            _ => Act::Stay,
        }
    }
}

fn ago(ms: u64, now: u64) -> String {
    match now.saturating_sub(ms / 1000) / 60 { 0 => "just now".into(), m @ 1..60 => format!("{m}m ago"), m @ 60..1440 => format!("{}h ago", m / 60), m => format!("{}d ago", m / 1440) }
}

pub(super) fn draw(f: &mut Frame, p: &SyncPanel, th: &Theme, band: Rect, now: u64) -> Opened {
    let width = band.width.saturating_sub(4) as usize;
    let (bold, note, plain) = (st(th.text).add_modifier(Modifier::BOLD), st(th.dim), st(th.text));
    let text = |t: &str, style: Style| wrap_words(t, width).into_iter().map(|l| Line::from(Span::styled(l, style))).collect::<Vec<_>>();
    let site = p.st["site"].as_str().unwrap_or("the web app");
    let big = |t: &str| Line::from(Span::styled(t.to_string(), st(th.accent).add_modifier(Modifier::BOLD)));
    let mut lines: Vec<Line> = vec![];
    let mut keys: &[&str] = &["esc closes"];
    if p.st.is_null() {
        lines = text("One moment", note);
    } else if let Some(n) = p.st["asks"]["number"].as_str() {
        lines.extend(text(&format!("{} wants to link {THIS}. Does it show this number?", p.st["asks"]["name"].as_str().unwrap_or("A browser")), bold));
        lines.extend([Line::from(""), big(n), Line::from("")]);
        if p.st["asks"]["same"] == true {
            lines.extend(text("Now say so in the browser too.", plain));
            keys = &["n it is different   esc stops it"];
        } else {
            lines.extend(text("The same number there: press y here, and say so in the browser too. Another one, or no browser of yours that asks: press n.", note));
            keys = &["y it is the same   n it is not   esc stops it", "y the same   n not   esc stops"];
        }
    } else if p.st["on"] == true {
        let all = p.st["computers"].as_array().map_or(&[][..], |a| a);
        let sum = |k: &str| all.iter().filter_map(|c| c[k].as_f64()).sum::<f64>();
        lines.extend(text(&format!("In the last 30 days your plans covered {} and you paid {}", money(sum("plan")), money(sum("paid"))), bold));
        lines.push(Line::from(""));
        let rows: Vec<[String; 4]> = all.iter().map(|c| {
            let seen = if c["gone"].is_u64() { "unlinked".into() } else if c["here"] == true { THIS.into() } else { c["seen"].as_u64().map_or("nothing yet".into(), |s| ago(s, now)) };
            [c["name"].as_str().unwrap_or_default().into(), seen, money(c["plan"].as_f64().unwrap_or(0.0)), money(c["paid"].as_f64().unwrap_or(0.0))]
        }).collect();
        let head = [String::new(), String::new(), "covered".into(), "paid".to_string()];
        let wide = |i: usize| rows.iter().chain([&head]).map(|r| r[i].width()).max().unwrap_or(0);
        let (b, c, d) = (wide(1), wide(2), wide(3));
        // (a narrow frame has no room for when it was heard)
        let when = width >= 16 + b + c + d + 6;
        let a = wide(0).min(width.saturating_sub(c + d + 4 + if when { b + 2 } else { 0 })).max(8);
        let row = |r: &[String; 4]| {
            let name = ellipsis(&r[0], a);
            let seen = if when { format!("  {}{}", r[1], " ".repeat(b - r[1].width())) } else { String::new() };
            (format!("{name}{}", " ".repeat(a - name.width())), format!("{seen}  {:>c$}  {:>d$}", r[2], r[3]))
        };
        lines.push(Line::from(Span::styled(row(&head).0 + &row(&head).1, note)));
        lines.extend(rows.iter().map(|r| { let (n, rest) = row(r); Line::from(vec![Span::styled(n, plain), Span::styled(rest, note)]) }));
        lines.push(Line::from(""));
        lines.extend(if p.sure {
            text(&format!("Press u again to unlink {THIS}. It sends no more and forgets the others' numbers. Its own stay on {site} until you delete them there."), st(th.warn))
        } else {
            let sent = p.st["sent"].as_u64().filter(|s| *s > 0).map_or("Nothing was sent yet.".into(), |s| format!("Sent {} to {site}, sealed. A plan's runs at API prices.", ago(s * 1000, now)));
            text(&sent, note)
        });
        if let Some(t) = p.st["trouble"].as_str().filter(|_| p.error.is_empty()) {
            lines.extend(text(&format!("The last try did not get through: {t}. It is tried again by itself."), st(th.warn)));
        }
        keys = if p.sure { &["u unlinks it   esc keeps it"] } else { &["enter opens your page   s sends now   u unlinks this one   esc closes", "enter opens it   u unlinks   esc closes", "enter opens it   esc closes"] };
    } else {
        if let Some(why) = p.st["ended"].as_str().filter(|w| !w.is_empty()) {
            lines.extend(text(why, st(th.warn)));
            lines.push(Line::from(""));
        }
        lines.extend(text("What all your computers used, in one place", bold));
        lines.extend(text(&format!("Cost, tokens, model and hour, sealed on {THIS} before they leave. Never what you asked, nor in which folder."), note));
        lines.push(Line::from(""));
        if let Some(c) = p.st["code"]["code"].as_str() {
            if p.st["closed"] == true {
                lines.extend(text("New accounts are not open to everyone yet. You need one, or an invitation.", st(th.warn)));
            }
            lines.extend(text(&format!("Press enter: {site} opens here, and asks for your passkey."), plain));
            lines.push(Line::from(""));
            lines.extend(text(&format!("Signed in on another computer or phone already? Choose Link a computer there, and type"), note));
            lines.push(big(&format!("{} {}", c.get(..4).unwrap_or(c), c.get(4..).unwrap_or_default())));
            keys = &["enter opens the page   c copies the link   esc closes", "enter opens it   c copies   esc closes"];
        } else if p.error.is_empty() {
            lines.extend(text("One moment", note));
        } else {
            keys = &["enter tries again   esc closes"];
        }
    }
    if !p.error.is_empty() {
        lines.push(Line::from(""));
        lines.extend(text(&p.error, st(th.warn)));
    }
    let full = Rect { y: f.area().y, height: f.area().height, ..band };
    let area = overlay_area(if lines.len() + 2 > band.height as usize { full } else { band }, lines.len(), false);
    let inner = overlay(f, th, area, "Sync", "", keys.iter().find(|k| k.len() <= width).unwrap_or(&keys[keys.len() - 1]));
    f.render_widget(Paragraph::new(lines), Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner });
    Opened { frame: area, hits: vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyCode::*};

    fn screen(p: &SyncPanel, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| drop(draw(f, p, &DARK, Rect { x: 2, y: 2, width: w - 4, height: h - 5 }, 100_000))).unwrap();
        let b = t.backend().buffer();
        (0..h).map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>().trim_end().to_string() + "\n").collect()
    }

    fn linked() -> Value {
        json!({"type": "sync", "on": true, "site": "app.tazuna.fyi", "page": "https://app.tazuna.fyi/", "sent": 99_880, "trouble": null, "computers": [
            {"id": "a", "name": "MacBook Pro", "here": true, "seen": 99_880_000, "gone": null, "plan": 1204.4, "paid": 12.1, "runs": 40},
            {"id": "b", "name": "Workshop PC with a rather long name", "here": false, "seen": 96_000_000, "gone": null, "plan": 310.2, "paid": 0.0, "runs": 9}]})
    }

    #[test]
    fn sums_are_written_as_people_do() {
        assert_eq!([0.0, 12.1, 99.99, 99.996, 1204.4, 12_345.6, 1_234_567.0].map(money), ["$0.00", "$12.10", "$99.99", "$100", "$1,204", "$12,346", "$1,234,567"]);
    }

    #[test]
    fn with_nothing_linked_the_code_comes_at_once_and_only_once() {
        let mut p = SyncPanel::default();
        assert!(screen(&p, 80, 24).contains("One moment"));
        let off = json!({"type": "sync", "on": false, "site": "app.tazuna.fyi", "ended": ""});
        assert_eq!((p.hear(&off), p.hear(&off)), (Act::Say("link"), Act::Stay));
        let link = "https://app.tazuna.fyi/#link/K7QF2M9X";
        p.hear(&json!({"type": "sync", "on": false, "site": "app.tazuna.fyi", "code": {"code": "K7QF2M9X", "link": link}}));
        for (w, h) in [(80, 24), (40, 24)] {
            let s = screen(&p, w, h);
            assert!(s.contains("K7QF 2M9X") && s.contains("Press enter") && s.contains("esc closes"), "{s}");
        }
        assert_eq!((p.key(Enter), p.key(Char('c')), p.key(Char('u'))), (Act::Open(link.into()), Act::Copy(link.into()), Act::Stay));
        // nobody is sent to a door that is shut without a word
        assert!(!screen(&p, 80, 24).contains("not open"));
        p.hear(&json!({"type": "sync", "on": false, "site": "app.tazuna.fyi", "closed": true, "code": {"code": "K7QF2M9X", "link": link}}));
        for (w, h) in [(80, 24), (40, 24)] {
            let s = screen(&p, w, h);
            assert!(s.contains("New accounts are not open") && s.contains("K7QF 2M9X") && s.contains("esc closes"), "{s}");
        }
        // its number: only a y says yes to it
        p.hear(&json!({"type": "sync", "on": false, "site": "app.tazuna.fyi", "code": {"code": "K7QF2M9X", "link": link}, "asks": {"number": "471 920", "name": "Safari on macOS"}}));
        let s = screen(&p, 80, 24);
        assert!(s.contains("Safari on macOS wants to link") && s.contains("471 920"), "{s}");
        assert!(s.contains("y it is the same"), "{s}");
        assert_eq!([Enter, Char(' '), Char('y'), Char('n'), Esc].map(|k| p.key(k)), [Act::Stay, Act::Stay, Act::Say("yes"), Act::Say("no"), Act::Close]);
        p.hear(&json!({"type": "sync", "on": false, "site": "app.tazuna.fyi", "code": {"code": "K7QF2M9X", "link": link}, "asks": {"number": "471 920", "name": "Safari on macOS", "same": true}}));
        assert!(screen(&p, 40, 24).contains("Now say so in the browser too"));
        assert_eq!((p.key(Char('y')), p.key(Char('n'))), (Act::Stay, Act::Say("no")));
        // it ended: enter shows a new code
        p.hear(&json!({"type": "sync", "on": false, "site": "app.tazuna.fyi", "error": "The code is ten minutes old, and no longer good."}));
        let s = screen(&p, 80, 24);
        assert!(s.contains("ten minutes old") && !s.contains("K7QF") && s.contains("enter tries again"), "{s}");
        assert_eq!(p.key(Enter), Act::Say("link"));
    }

    #[test]
    fn linked_it_shows_each_computer_and_unlinks_on_the_second_u() {
        let mut p = SyncPanel::default();
        assert_eq!(p.hear(&linked()), Act::Stay);
        let s = screen(&p, 80, 24);
        assert!(s.contains("your plans covered $1,515 and you paid $12.10"), "{s}");
        assert!(s.contains("MacBook Pro") && s.contains("$1,204  $12.10") && s.contains("1h ago") && s.contains("Sent 2m ago to app.tazuna.fyi"), "{s}");
        let small = screen(&p, 40, 24);
        assert!(small.contains("$1,204  $12.10") && small.contains("Workshop") && small.contains("esc closes"), "{small}");
        assert_eq!((p.key(Char('u')), p.key(Esc), p.key(Char('u')), p.key(Char('u'))), (Act::Stay, Act::Stay, Act::Stay, Act::Say("unlink")));
        assert_eq!((p.key(Enter), p.key(Esc)), (Act::Open("https://app.tazuna.fyi/".into()), Act::Close));
        // it did not work: how it stands stays there, with why
        let mut v = linked();
        v["error"] = json!("It is still linked: app.tazuna.fyi cannot be reached");
        p.hear(&v);
        assert!(screen(&p, 80, 24).contains("still linked"));
    }

    #[test]
    fn an_unlinked_one_says_so() {
        let mut p = SyncPanel::default();
        p.hear(&json!({"type": "sync", "on": false, "site": "app.tazuna.fyi", "ended": "This computer was unlinked at app.tazuna.fyi."}));
        assert!(screen(&p, 80, 24).contains("was unlinked at app.tazuna.fyi"));
    }
}
