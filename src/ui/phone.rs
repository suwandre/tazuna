//! `/phone`: this computer's conversations on a phone (src/phone.rs), set up from the terminal: a picture to scan, the number
//! that both screens show, and the phones there are. What the window has in Settings > Phone, with the same words.

use super::*;
use serde_json::{Value, json};

/// Beside a code that leads through Tailscale: without it the phone's browser only says that it cannot open the page.
const TAIL_TOO: &str = "Your phone needs Tailscale switched on, or the page does not open.";
/// What Tailscale needs before a first phone can come (tail.rs `step`, from 1): the same words as in the window.
const STEPS: [(&str, &str); 3] = [("Install it here and on your phone:", "tailscale.com/download"), ("Sign in on both, with the same account.", ""),
    ("Switch on MagicDNS and HTTPS Certificates, under DNS in its admin console. That lists this computer's name publicly.", "console.tailscale.com/admin/dns")];
const THIS: &str = if cfg!(target_os = "macos") { "this Mac" } else { "this computer" };

#[derive(Default)]
pub struct PhonePanel {
    /// how things stand, as the phone host said it last (host.rs `settings_view`); Null: it was asked
    pub st: Value,
    pub sel: usize,
    /// the phone that a second `d` removes
    sure: Option<String>,
    error: String,
    /// with no phone yet, the code comes without another key: once
    begun: bool,
}

#[derive(Clone, PartialEq, Debug)]
enum Row {
    Phone(usize),
    Connect,
    Way,
    Closed,
    Awake,
}

/// What a key means to the phone host, or to the terminal.
#[derive(Debug, PartialEq)]
pub enum Act {
    Stay,
    Say(Value),
    Copy(String),
    Close,
}

impl PhonePanel {
    fn phones(&self) -> &[Value] {
        self.st["phones"].as_array().map_or(&[], |a| a)
    }

    fn rows(&self) -> Vec<Row> {
        let n = self.phones().len();
        (0..n).map(Row::Phone).chain([Row::Connect]).chain(if self.st["on"] == true { vec![Row::Way, Row::Closed, Row::Awake] } else { vec![] }).collect()
    }

    /// What the host says, now or because something changed.
    pub fn hear(&mut self, v: &Value) -> Act {
        if let Some(e) = v["error"].as_str() {
            self.error = e.into();
            return Act::Stay;
        }
        if !v["phones"].is_array() {
            return Act::Stay;
        }
        let had = self.phones().len();
        self.error.clear();
        self.st = v.clone();
        let n = self.phones().len();
        if self.begun && n > had {
            self.sel = n - 1; // the one that was just allowed
        }
        self.sel = self.sel.min(self.rows().len() - 1);
        if !std::mem::replace(&mut self.begun, true) && n == 0 && self.st["code"].is_null() && self.st["asks"].is_null() {
            return Act::Say(json!({"do": "pair"}));
        }
        Act::Stay
    }

    fn other_way(&self) -> Value {
        json!({"do": "way", "way": if self.st["way"] == "tailscale" { "relay" } else { "tailscale" }})
    }

    /// Whether there is more than one way: a relay is set.
    fn ways(&self) -> bool {
        self.st["relay"] == true
    }

    /// Asked once, after a phone was allowed.
    fn offers(&self) -> bool {
        self.st["offer"] == true && self.st["code"].is_null()
    }

    pub fn click(&mut self, i: usize) -> bool {
        self.sure = None;
        std::mem::replace(&mut self.sel, i) == i
    }

    pub fn key(&mut self, k: ratatui::crossterm::event::KeyCode) -> Act {
        use ratatui::crossterm::event::KeyCode::*;
        if let Some(phone) = self.st["asks"]["id"].as_u64() {
            return match k {
                Char('y') => Act::Say(json!({"do": "allow", "phone": phone, "yes": true})),
                Char('n') | Esc => Act::Say(json!({"do": "allow", "phone": phone, "yes": false})),
                _ => Act::Stay,
            };
        }
        if self.offers() {
            return match k {
                Char('y') => Act::Say(json!({"do": "closed", "on": true})),
                Char('n') | Esc => Act::Say(json!({"do": "offer_no"})),
                _ => Act::Stay,
            };
        }
        if self.st["code"].is_object() {
            return match k {
                Char('c') => self.st["code"]["link"].as_str().map_or(Act::Stay, |l| Act::Copy(l.into())),
                // (here too: the first phone may be one that is to come through Tailscale alone)
                Char('t') if self.ways() => Act::Say(self.other_way()),
                Esc | Char('q') if self.phones().is_empty() => Act::Close,
                Esc | Char('q') => Act::Say(json!({"do": "pair_stop"})),
                _ => Act::Stay,
            };
        }
        let (rows, sure) = (self.rows(), self.sure.take());
        let on = rows.get(self.sel).cloned();
        let phone = |i: usize| (self.phones()[i]["id"].as_str().unwrap_or_default().to_string(), &self.phones()[i]);
        match k {
            Up | Char('k') => self.sel = self.sel.saturating_sub(1),
            Down | Char('j') => self.sel = (self.sel + 1).min(rows.len() - 1),
            Home => self.sel = 0,
            End => self.sel = rows.len() - 1,
            Esc | Char('q') => return if sure.is_some() { Act::Stay } else { Act::Close },
            Char('d') | Delete => if let Some(Row::Phone(i)) = on {
                let (id, _) = phone(i);
                if sure.as_ref() == Some(&id) {
                    return Act::Say(json!({"do": "remove", "phone": id}));
                }
                self.sure = Some(id);
            },
            Enter | Char(' ') => return match on {
                Some(Row::Phone(i)) => {
                    let (id, p) = phone(i);
                    Act::Say(json!({"do": "may", "phone": id, "may": if p["may"] == "read" { "write" } else { "read" }}))
                }
                Some(Row::Connect) if !self.st.is_null() => Act::Say(json!({"do": "pair"})),
                Some(Row::Way) if self.ways() => Act::Say(self.other_way()),
                Some(Row::Closed) => Act::Say(json!({"do": "closed", "on": self.st["closed"] != true})),
                Some(Row::Awake) => Act::Say(json!({"do": "awake", "on": self.st["awake"] != true})),
                _ => Act::Stay,
            },
            _ => {}
        }
        Act::Stay
    }

    /// A row's name, what it stands at, and what it means.
    fn said(&self, r: &Row, now: u64, narrow: bool) -> (String, String, String) {
        let switch = |k: &str| if self.st[k] == true { "on" } else { "off" }.to_string();
        match r {
            Row::Phone(i) => {
                let p = &self.phones()[*i];
                let ago = now.saturating_sub(p["seen"].as_u64().unwrap_or(0)) / 60;
                let at = match ago { _ if p["here"] == true => "connected".into(), 0 => "just now".into(), 1..60 => format!("{ago}m ago"), 60..1440 => format!("{}h ago", ago / 60), _ => format!("{}d ago", ago / 1440) };
                let name = p["name"].as_str().unwrap_or_default().to_string();
                let note = if self.sure.as_deref() == p["id"].as_str() { format!("Press d again to remove {name}. It is cut off at once, and has to be connected again to come back.") }
                    else if p["may"] == "read" { "It reads your conversations here, and cannot write in them or answer a question.".into() }
                    else { "It reads your conversations here, writes in them and answers their questions.".into() };
                // (a narrow frame has no room for that key)
                let note = if narrow && self.sure.is_none() { format!("{note} Enter changes that.") } else { note };
                (name, if narrow { at } else { format!("{at}   {}", if p["may"] == "read" { "only reads" } else { "reads and writes" }) }, note)
            }
            Row::Connect => (if self.phones().is_empty() { "Connect a phone" } else if narrow { "Connect another" } else { "Connect another phone" }.into(), String::new(), if self.ways() { "iPhone or Android. There is nothing to install from a store." } else { "iPhone or Android, through Tailscale: a free app for both." }.into()),
            Row::Way => {
                let tail = self.st["way"] == "tailscale";
                let mut note = self.st["about"].as_str().unwrap_or_default().to_string();
                let still: Vec<&str> = self.st["still"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                if !still.is_empty() {
                    note += &format!(" Not heard of this yet: {}. {} stays open until then.", still.join(", "), if tail { "The relay" } else { "The way through Tailscale" });
                }
                ("Goes through".into(), if tail { "Tailscale" } else { "relay" }.into(), note)
            }
            Row::Closed => (if narrow { "Reachable if closed" } else { "Reachable while tazuna is closed" }.into(), switch("closed"), "A small part of tazuna keeps running, for your phone alone.".into()),
            Row::Awake => (if narrow { "Awake if plugged in".into() } else { format!("Keep {THIS} awake while plugged in") }, switch("awake"), if cfg!(target_os = "macos") { "Asleep, it cannot be reached. With its lid closed a Mac sleeps all the same." } else { "Asleep, it cannot be reached." }.into()),
        }
    }
}

/// The picture to scan, two of its fields in each cell: dark on light in both themes, as some cameras read no other. (By
/// the 256 colours, which every terminal has.)
fn picture(link: &str) -> Vec<Line<'static>> {
    let Ok(q) = qrcodegen::QrCode::encode_text(link, qrcodegen::QrCodeEcc::Low) else { return vec![] };
    let ink = |x: i32, y: i32| Color::Indexed(if q.get_module(x, y) { 16 } else { 231 });
    (-2..q.size() + 2).step_by(2).map(|y| Line::from((-2..q.size() + 2).map(|x| Span::styled("▀", Style::new().fg(ink(x, y)).bg(ink(x, y + 1)))).collect::<Vec<_>>())).collect()
}

/// The panel in `band`, or where the picture needs them in all the rows of the screen.
pub(super) fn draw(f: &mut Frame, p: &PhonePanel, th: &Theme, band: Rect, now: u64) -> Opened {
    let width = band.width.saturating_sub(4) as usize;
    let text = |t: &str, w: usize, style: Style| wrap_words(t, w).into_iter().map(|l| Line::from(Span::styled(l, style))).collect::<Vec<_>>();
    let full = Rect { y: f.area().y, height: f.area().height, ..band };
    let (bold, note) = (st(th.text).add_modifier(Modifier::BOLD), st(th.dim));
    let place = |rows: usize| overlay_area(if rows + 2 > band.height as usize { full } else { band }, rows, false);
    let inside = |r: Rect| Rect { x: r.x + 1, width: r.width.saturating_sub(2), ..r };
    let mut foot: Vec<Line> = [&p.error, p.st["off"].as_str().unwrap_or_default()].iter().filter(|t| !t.is_empty()).flat_map(|t| text(t, width, st(th.warn))).collect();
    let asks = &p.st["asks"];
    if asks.is_object() {
        let mut lines = text(&format!("Does {} show this number?", asks["name"].as_str().unwrap_or_default()), width, bold);
        lines.extend([Line::from(""), Line::from(Span::styled(asks["number"].as_str().unwrap_or_default().to_string(), st(th.accent).add_modifier(Modifier::BOLD))), Line::from("")]);
        lines.extend(text("If it shows another one, somebody is in between: say no. Allowed, it can read your conversations here and write in them until you remove it.", width, note));
        lines.append(&mut foot);
        let area = place(lines.len());
        let inner = overlay(f, th, area, "Phone", "", "y allows it   n does not");
        f.render_widget(Paragraph::new(lines), inside(inner));
        return Opened { frame: area, hits: vec![] };
    }
    if p.offers() {
        let name = p.phones().last().and_then(|d| d["name"].as_str()).unwrap_or("Your phone");
        let mut lines = text(&format!("{name} is connected"), width, bold);
        lines.push(Line::from(""));
        lines.extend(text(&format!("Should it reach {THIS} while tazuna is closed too?"), width, st(th.text)));
        lines.extend(text("A small part of tazuna keeps running then, for your phone alone.", width, note));
        lines.append(&mut foot);
        let area = place(lines.len());
        let inner = overlay(f, th, area, "Phone", "", if width < 50 { "y yes   n no" } else { "y yes   n only while tazuna is open" });
        f.render_widget(Paragraph::new(lines), inside(inner));
        return Opened { frame: area, hits: vec![] };
    }
    let code = &p.st["code"];
    if code.is_object() {
        let step = p.st["step"].as_u64().map(|n| n as usize);
        let (link, off) = (code["link"].as_str().unwrap_or_default(), p.st["off"].as_str().unwrap_or_default());
        let pic = if link.is_empty() { vec![] } else { picture(link) };
        let (pw, ph) = (pic.first().map_or(0, |l| l.width()), pic.len());
        let words = |w: usize, scan: bool| {
            if let Some(now) = step.filter(|_| link.is_empty()) {
                let mut l = text("First, set up Tailscale", w, bold);
                l.extend(text(&format!("A free app: your phone and {THIS} in one private network. The code comes by itself after that."), w, note));
                l.push(Line::from(""));
                for (i, (say, at)) in STEPS.iter().enumerate() {
                    let (mark, style) = if i + 1 < now { ("✓".to_string(), note) } else { ((i + 1).to_string(), if i + 1 == now { st(th.text) } else { note }) };
                    let lead = Span::styled(format!("{mark}  "), if i + 1 < now { st(th.ok) } else if i + 1 == now { st(th.accent).add_modifier(Modifier::BOLD) } else { note });
                    // (its address with the step in hand alone; one longer than the panel goes on below, whole)
                    let at: Vec<char> = if i + 1 == now { at.chars().collect() } else { vec![] };
                    let say = if at.is_empty() { say.trim_end_matches(':') } else { say };
                    let said = wrap_words(say, w.saturating_sub(3)).into_iter().map(|t| Span::styled(t, style)).chain(at.chunks(w.saturating_sub(3).max(10)).map(|c| Span::styled(c.iter().collect::<String>(), st(th.accent))));
                    l.extend(said.enumerate().map(|(n, s)| Line::from(vec![if n == 0 { lead.clone() } else { Span::raw("   ") }, s])));
                }
                if !p.error.is_empty() {
                    l.push(Line::from(""));
                    l.extend(text(&p.error, w, st(th.warn)));
                }
                return l;
            }
            let mut l = text(if scan { "Scan this with your phone's camera" } else if !off.is_empty() { "There is no code yet" } else if link.is_empty() { "One moment" } else { "Open this on your phone" }, w, bold);
            if !scan && !link.is_empty() {
                l.extend(link.chars().collect::<Vec<_>>().chunks(w.max(10)).map(|c| Line::from(Span::styled(c.iter().collect::<String>(), st(th.accent)))));
            }
            let about = if link.is_empty() { code["wait"].as_str().filter(|_| off.is_empty()).unwrap_or_default() } else { "It works once, for 10 minutes, while this is open. Then both show a number, to compare." };
            if !about.is_empty() {
                l.extend(text(about, w, note));
            }
            if !link.is_empty() && p.st["way"] == "tailscale" {
                l.extend(text(TAIL_TOO, w, st(th.warn)));
            }
            if let Some(site) = (!link.contains("&w=")).then(|| link.split("//").nth(1).and_then(|s| s.split('/').next())).flatten() {
                let c = code["code"].as_str().unwrap_or_default();
                l.push(Line::from(""));
                l.extend(text("If your phone asks for a code:", w, note));
                l.extend([Line::from(Span::styled(format!("{} {}", c.get(..4).unwrap_or(c), c.get(4..).unwrap_or_default()), bold)), Line::from(Span::styled(ellipsis(site, w), note))]);
            }
            for t in [&p.error, off].iter().filter(|t| !t.is_empty()) {
                l.push(Line::from(""));
                l.extend(text(t, w, st(th.warn)));
            }
            l
        };
        let rows = full.height.saturating_sub(2) as usize;
        // beside the picture, under it, or without it where it does not fit whole: half a picture scans as nothing
        let (beside, under) = (ph > 0 && ph <= rows && width >= pw + 3 + 26, ph > 0 && width >= pw && ph + 1 + words(width, true).len() <= rows);
        let w = if beside { width - pw - 3 } else { width };
        let mut lines = words(w, beside || under);
        if !beside && !under && ph > 0 && !link.contains("&w=") {
            lines.push(Line::from(""));
            lines.extend(text(&format!("A window of {} by {} has room for a picture to scan.", (pw + 8).max(48), ph + 2), w, note));
        }
        let area = place(if beside { ph.max(lines.len()) } else if under { ph + 1 + lines.len() } else { lines.len() });
        let (tail, esc) = (p.st["way"] == "tailscale", if p.phones().is_empty() { "esc closes" } else { "esc goes back" });
        let copy = |t: &str| if link.is_empty() { String::new() } else { format!("{t}   ") };
        let way = |t: String| if p.ways() { format!("{t}   ") } else { String::new() };
        let keys = [format!("{}{}{esc}", copy("c copies the link"), way(format!("t goes through {}", if tail { "the relay" } else { "Tailscale" }))), format!("{}{}{esc}", copy("c copies"), way(format!("t {}", if tail { "relay" } else { "Tailscale" })))];
        let inner = inside(overlay(f, th, area, "Phone", "", keys.iter().find(|k| k.len() <= width).unwrap_or(&keys[1])));
        if beside || under {
            f.render_widget(Paragraph::new(pic), Rect { width: (pw as u16).min(inner.width), height: (ph as u16).min(inner.height), ..inner });
        }
        let (dx, dy) = if beside { (pw as u16 + 3, 0) } else if under { (0, ph as u16 + 1) } else { (0, 0) };
        f.render_widget(Paragraph::new(lines), Rect { x: inner.x + dx, y: inner.y + dy, width: inner.width.saturating_sub(dx), height: inner.height.saturating_sub(dy) });
        return Opened { frame: area, hits: vec![] };
    }
    let rows = p.rows();
    let narrow = band.width < 64;
    let said: Vec<_> = rows.iter().map(|r| p.said(r, now, narrow)).collect();
    // what the row in hand means, under the rows: as many lines for each, so that nothing moves with the arrows
    let notes = said.iter().map(|s| wrap_words(&s.2, width).len()).max().unwrap_or(0);
    let gap = |r: &Row| *r == Row::Way && rows.len() > 1;
    let tall = rows.len() + rows.iter().filter(|r| gap(r)).count();
    let area = place(if p.st.is_null() { 1 } else { tall + 1 + notes + foot.len() });
    let keys = match rows.get(p.sel) {
        Some(Row::Phone(_)) if p.sure.is_some() => "d removes it   esc keeps it",
        Some(Row::Phone(_)) if narrow => "d removes   esc closes",
        Some(Row::Phone(_)) => "enter changes what it may do   d removes it   esc closes",
        Some(Row::Connect) => "enter shows the code   esc closes",
        Some(Row::Way) if !p.ways() => "esc closes",
        _ => "enter changes it   esc closes",
    };
    let inner = overlay(f, th, area, "Phone", "", if p.st.is_null() { "esc closes" } else { keys });
    if p.st.is_null() {
        f.render_widget(Paragraph::new(if foot.is_empty() { text("One moment", width, note) } else { foot }), inside(inner));
        return Opened { frame: area, hits: vec![] };
    }
    let (mut lines, mut hits) = (vec![], vec![]);
    let gutter = if narrow { 2 } else { 3 };
    let at = said.iter().map(|s| s.0.width()).max().unwrap_or(0).min((inner.width as usize).saturating_sub(3 + gutter + said.iter().map(|s| s.1.width()).max().unwrap_or(0)).max(8));
    for (i, (r, (name, value, _))) in rows.iter().zip(&said).enumerate() {
        if gap(r) {
            lines.push(Line::from(""));
        }
        hits.push((Rect::new(inner.x, inner.y + lines.len() as u16, inner.width, 1).intersection(inner), Hit::Row(i)));
        let on = i == p.sel;
        let name = ellipsis(name, at);
        let row = format!("{} {name}{}{value}", if on { "›" } else { " " }, " ".repeat(if value.is_empty() { 0 } else { at + gutter - name.width() }));
        let row = ellipsis(&row, inner.width as usize);
        let fill = " ".repeat((inner.width as usize).saturating_sub(row.width()));
        lines.push(if on { Line::from(Span::styled(format!("{row}{fill}"), picked(th))) } else {
            let (a, b) = row.split_at(row.char_indices().nth(at + 2 + gutter).map_or(row.len(), |c| c.0));
            Line::from(vec![Span::styled(a.to_string(), st(th.text)), Span::styled(b.to_string(), note)])
        });
    }
    lines.push(Line::from(""));
    f.render_widget(Paragraph::new(lines), inner);
    let mut under = text(said.get(p.sel).map_or("", |s| &s.2), width, if p.sure.is_some() { st(th.warn) } else { note });
    under.resize(notes, Line::from(""));
    under.append(&mut foot);
    let y = tall as u16 + 1;
    f.render_widget(Paragraph::new(under), inside(Rect { y: inner.y + y.min(inner.height), height: inner.height.saturating_sub(y), ..inner }));
    Opened { frame: area, hits }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyCode::*};

    fn on(more: Value) -> PhonePanel {
        let mut p = PhonePanel::default();
        let mut v = json!({"type": "phone", "on": true, "phones": [{"id": "a", "name": "iPhone", "seen": 1000, "may": "write", "here": true}, {"id": "b", "name": "Pixel", "seen": 1000, "may": "read"}],
            "way": "relay", "relay": true, "closed": false, "awake": true, "asks": null, "code": null, "still": [], "off": null, "about": "tazuna's relay, from any network."});
        more.as_object().unwrap().iter().for_each(|(k, x)| v[k.as_str()] = x.clone());
        assert_eq!(p.hear(&v), Act::Stay);
        p
    }

    fn screen(p: &PhonePanel, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        // (the band as `draw_over` has it: under the header, over the message box)
        t.draw(|f| drop(draw(f, p, &DARK, Rect { x: 2, y: 2, width: w - 4, height: h - 5 }, 8200))).unwrap();
        let b = t.backend().buffer();
        (0..h).map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>().trim_end().to_string() + "\n").collect()
    }

    #[test]
    fn with_no_phone_the_code_comes_at_once_and_only_once() {
        let mut p = PhonePanel::default();
        assert!(screen(&p, 80, 24).contains("One moment"));
        let none = json!({"type": "phone", "on": false, "phones": []});
        assert_eq!(p.hear(&none), Act::Say(json!({"do": "pair"})));
        // the code ran out, or was a wrong one: not a new one by itself
        assert_eq!(p.hear(&json!({"type": "phone", "on": true, "phones": [], "asks": null, "code": null})), Act::Stay);
        assert_eq!(p.key(Enter), Act::Say(json!({"do": "pair"})));
        p.hear(&json!({"type": "phone", "error": "no home folder"}));
        assert!(screen(&p, 80, 24).contains("no home folder"));
        assert_eq!(p.key(Esc), Act::Close);
    }

    #[test]
    fn a_phone_is_let_in_by_y_alone() {
        let mut p = on(json!({"asks": {"id": 7, "name": "iPhone 2", "number": "471 928"}}));
        let s = screen(&p, 80, 24);
        assert!(s.contains("Does iPhone 2 show this number?") && s.contains("471 928") && s.contains("y allows it"), "{s}");
        for k in [Enter, Char(' '), Char('d'), Char('q'), Up] {
            assert_eq!(p.key(k), Act::Stay, "{k:?}");
        }
        assert_eq!(p.key(Char('y')), Act::Say(json!({"do": "allow", "phone": 7, "yes": true})));
        assert_eq!(p.key(Esc), Act::Say(json!({"do": "allow", "phone": 7, "yes": false})));
    }

    #[test]
    fn what_tailscale_needs_is_shown_step_by_step() {
        let flat = |s: &str| s.replace(['│', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        let mut p = on(json!({"way": "tailscale", "relay": false, "step": 2, "off": "Tailscale is not connected on this computer.", "code": {"code": "ABCDEF23", "link": null, "wait": "x", "secs": 600}}));
        for (w, h) in [(100, 40), (80, 24), (40, 24)] {
            let s = flat(&screen(&p, w, h));
            assert!(s.contains("First, set up Tailscale") && s.contains("✓ Install it here") && s.contains("2 Sign in on both") && s.contains("3 Switch on") && s.contains("esc goes back"), "{w}x{h}\n{}", screen(&p, w, h));
            assert!(!s.contains("There is no code yet") && !s.contains("t goes") && !s.contains("tailscale.com") && !s.contains("phone:"), "{s}");
        }
        p.st["step"] = json!(3);
        assert!(screen(&p, 40, 24).replace(['│', '\n', ' '], "").contains("console.tailscale.com/admin/dns"), "{}", screen(&p, 40, 24));
        assert_eq!(p.key(Char('t')), Act::Stay, "there is no other way");
        p.st["step"] = json!(1);
        assert!(flat(&screen(&p, 80, 24)).contains("1 Install it here and on your phone: tailscale.com/download"));
        let mut p = on(json!({"way": "tailscale", "relay": false}));
        p.sel = 3;
        assert_eq!(p.key(Enter), Act::Stay);
        assert!(!screen(&p, 100, 30).contains("enter changes it"));
    }

    #[test]
    fn once_allowed_it_asks_whether_it_stays_reachable() {
        let mut p = on(json!({"offer": true}));
        for (w, h) in [(100, 40), (80, 24), (40, 24)] {
            let s = screen(&p, w, h);
            assert!(s.contains("Pixel is connected") && s.contains("y yes") && s.contains("closed"), "{w}x{h}\n{s}");
        }
        assert_eq!((p.key(Enter), p.key(Char('q'))), (Act::Stay, Act::Stay));
        assert_eq!(p.key(Char('n')), Act::Say(json!({"do": "offer_no"})));
        assert_eq!(p.key(Char('y')), Act::Say(json!({"do": "closed", "on": true})));
        p.hear(&json!({"type": "phone", "on": true, "offer": false, "phones": [{"id": "a", "name": "iPhone"}], "asks": null, "code": null}));
        assert!(screen(&p, 100, 30).contains("Connect another phone"));
    }

    #[test]
    fn each_row_does_what_it_says() {
        let mut p = on(json!({}));
        assert_eq!(p.key(Enter), Act::Say(json!({"do": "may", "phone": "a", "may": "read"})));
        p.key(Down);
        assert_eq!(p.key(Enter), Act::Say(json!({"do": "may", "phone": "b", "may": "write"})));
        assert_eq!((p.key(Char('d')), p.key(Down), p.key(Up)), (Act::Stay, Act::Stay, Act::Stay));
        assert_eq!(p.key(Char('d')), Act::Stay, "another key between them: asked again");
        assert!(screen(&p, 100, 30).contains("Press d again to remove Pixel"));
        assert_eq!(p.key(Char('d')), Act::Say(json!({"do": "remove", "phone": "b"})));
        let mut does = |n: usize| { p.sel = n; p.key(Enter) };
        assert_eq!(does(2), Act::Say(json!({"do": "pair"})));
        assert_eq!(does(3), Act::Say(json!({"do": "way", "way": "tailscale"})));
        assert_eq!(does(4), Act::Say(json!({"do": "closed", "on": true})));
        assert_eq!(does(5), Act::Say(json!({"do": "awake", "on": false})));
        assert_eq!((p.key(Down), p.key(Char('d'))), (Act::Stay, Act::Stay), "no phone's row");
        let s = screen(&p, 100, 30);
        assert!(s.contains("connected   reads and writes") && s.contains("2h ago   only reads"), "{s}");
        p.st["still"] = json!(["Pixel"]);
        p.sel = 3;
        assert!(screen(&p, 100, 30).replace(['│', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" ").contains("Not heard of this yet: Pixel."));
    }

    #[test]
    fn half_a_picture_is_never_shown() {
        let link = "https://tazuna-relay.example-name.workers.dev/#c=tTpJgGBshGLa0VhUMf7p_g&r=Qx3bJgGBshGLa0VhUMf7p1";
        let p = on(json!({"code": {"code": "ABCDEF23", "link": link, "secs": 600}}));
        for (w, h, whole) in [(100, 40, true), (80, 24, true), (80, 23, true), (80, 22, false), (60, 40, true), (40, 24, false), (30, 20, false)] {
            let s = screen(&p, w, h);
            assert_eq!(s.matches('▀').count(), if whole { 41 * 21 } else { 0 }, "{w}x{h}\n{s}");
            assert!(s.contains("ABCD EF23") && s.contains("esc goes back"), "{w}x{h}\n{s}");
        }
        let small = screen(&p, 40, 24).replace(['│', '\n', ' '], "");
        assert!(small.contains(link), "the link stands there whole: {small}");
        assert!(screen(&p, 100, 40).contains("t goes through Tailscale") && screen(&p, 60, 40).contains("t Tailscale"), "{}", screen(&p, 60, 40));
        let mut p = p;
        assert_eq!(p.key(Char('t')), Act::Say(json!({"do": "way", "way": "tailscale"})));
        assert!(!screen(&p, 100, 40).contains("needs Tailscale switched on"));
        p.st["way"] = json!("tailscale");
        assert!(screen(&p, 100, 40).contains("t goes through the relay"));
        for (w, h) in [(100, 40), (80, 24), (60, 40), (40, 24)] {
            let s = screen(&p, w, h).replace(['│', '\n', '▀', '▄', '█'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(s.contains("needs Tailscale switched on") && s.contains("esc goes back"), "{w}x{h}\n{s}");
        }
        // the way is changed: until a phone can come, why there is nothing to scan
        let (mut p2, st) = (on(json!({})), p.st.clone());
        p2.st = st;
        (p2.st["code"]["link"], p2.st["code"]["wait"], p2.st["off"]) = (Value::Null, json!("Tailscale gets a certificate."), json!(""));
        let s = screen(&p2, 80, 24);
        assert!(s.contains("One moment") && s.contains("gets a certificate") && !s.contains("works once") && !s.contains("c copies"), "{s}");
        p2.st["off"] = json!("Tailscale is not connected on this computer.");
        let s = screen(&p2, 80, 24);
        assert!(s.contains("There is no code yet") && s.contains("is not connected") && !s.contains("gets a certificate") && s.contains("t goes through the relay"), "{s}");
        assert_eq!(p.key(Char('t')), Act::Say(json!({"do": "way", "way": "relay"})));
        assert_eq!((p.key(Char('c')), p.key(Enter), p.key(Esc)), (Act::Copy(link.into()), Act::Stay, Act::Say(json!({"do": "pair_stop"}))));
    }
}
