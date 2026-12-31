//! A web page as the text an agent reads (`fetch`, mcp.rs): its main part without scripts, styles and tags, code samples
//! as they were written, headings, list items and table cells marked the way Markdown marks them. Links are their words
//! only. Checked against 599 real pages (2026-12-31, CHANGELOG 0.32.0).
//!
//! Every step goes through the page once: it comes from anyone, and must not be able to keep tazuna busy.

/// The page's readable text.
pub(crate) fn text(html: &str) -> String {
    // ASCII lowercase keeps every byte where it was, so positions found in it slice the page safely (to_lowercase can
    // change a character's length and made slicing panic: security review, 2026-11-05)
    let page = Page { html, lower: &html.to_ascii_lowercase() };
    // its own content, when it says so: menus and sidebars ate the first part of the budget (Wikipedia)
    if let Some(main) = page.between("main").or_else(|| page.role_main()) {
        return page.text_in(main, &["nav"]).unwrap_or_else(|| page.text_in(main, &[]).unwrap_or_default());
    }
    let whole = (0, html.len());
    let all = page.text_in(whole, &["nav", "footer"]).or_else(|| page.text_in(whole, &[])).unwrap_or_default();
    // (Forgejo has an <article> in a dialog, and the repository nowhere near it)
    page.between("article").and_then(|a| page.text_in(a, &["nav"])).filter(|t| t.len() * 2 > all.len()).unwrap_or(all)
}

struct Page<'a> {
    html: &'a str,
    lower: &'a str,
}

impl Page<'_> {
    /// From the first `<name>` to the last `</name>`.
    fn between(&self, name: &str) -> Option<(usize, usize)> {
        let open = format!("<{name}");
        let named = |a: &usize| self.lower[a + open.len()..].starts_with(|c: char| c == '>' || c.is_ascii_whitespace());
        let a = self.lower.match_indices(&open).map(|(a, _)| a).find(named)?;
        let b = self.lower.rfind(&format!("</{name}>"))?;
        (b > a).then_some((a, b))
    }

    /// What is in the element with role="main" (Sphinx: the documentation of Python and of much written in it).
    fn role_main(&self) -> Option<(usize, usize)> {
        let at = self.lower.find("role=\"main\"")?;
        let tag = tag_at(self.lower, self.lower[..at].rfind('<')?).filter(|t| t.end > at)?;
        Some((tag.end, matching(self.lower, tag.end, tag.name)?))
    }

    /// The parts that React sends after the page they belong in (`<div hidden id="S:1">`, for `<template id="B:1">` or
    /// "P:1" in it): where each one's content is, by its number. On OpenAI's price page it was nearly all of it.
    fn late_parts(&self) -> std::collections::HashMap<&str, (usize, usize)> {
        let mut parts = std::collections::HashMap::new();
        let mut done = 0;
        for (at, _) in self.lower.match_indices(" id=\"s:") {
            // (they stand side by side, never one in the other)
            if at < done {
                continue;
            }
            let Some(open) = self.lower.as_bytes()[at.saturating_sub(100)..at].iter().rposition(|b| *b == b'<').map(|n| at.saturating_sub(100) + n) else { continue };
            let Some(tag) = tag_at(self.lower, open).filter(|t| t.end > at) else { continue };
            let id = self.lower[at + 7..].split('"').next().unwrap_or_default();
            match matching(self.lower, tag.end, tag.name) {
                Some(end) => {
                    parts.insert(id, (tag.end, end));
                    done = end;
                }
                None => break,
            }
        }
        parts
    }

    /// The text from one place to another, without the elements in `skip`. None: that is next to nothing.
    fn text_in(&self, (mut i, mut end): (usize, usize), skip: &[&str]) -> Option<String> {
        let (html, lower) = (self.html, self.lower);
        let mut late = self.late_parts();
        let mut back = Vec::new();
        let mut w = Writer::default();
        let (mut whole, mut math_from, mut menus_from) = (true, 0, 0);
        loop {
            let Some(n) = lower[i..end].find('<') else {
                w.text(&html[i..end]);
                match back.pop() {
                    Some(b) => (i, end) = b,
                    None => break,
                }
                continue;
            };
            w.text(&html[i..i + n]);
            i += n;
            let Some(tag) = tag_at(lower, i) else {
                w.text("<");
                i += 1;
                continue;
            };
            let inside = &lower[i..tag.end];
            let start = i;
            i = tag.end.min(end);
            if !tag.closes {
                // what nobody reads as text goes with all that is in it
                if matches!(tag.name, "script" | "style" | "noscript" | "svg" | "title" | "select" | "iframe") {
                    i = after(lower, i, tag.name).min(end);
                    continue;
                }
                if tag.name == "template" && let Some(part) = attribute(inside, inside, "id").and_then(|id| late.remove(id.strip_prefix("b:").or(id.strip_prefix("p:"))?)) {
                    back.push((i, end));
                    (i, end) = part;
                    continue;
                }
                // a formula as its TeX source where the page has that: its parts one by one say something else (x² was "x 2")
                if tag.name == "math" && i >= math_from {
                    let to = after(lower, i, "math").min(end);
                    if let Some(s) = attribute(&html[start..tag.end], inside, "alttext").or_else(|| annotation(&html[i..to], &lower[i..to])) {
                        w.text(" ");
                        w.text(s);
                        w.text(" ");
                        i = to;
                        continue;
                    }
                    math_from = to;
                }
                // menus (one with a code sample in it is none: how to use a model, at Hugging Face); an icon, a line
                // number, a formula's second copy; the same page in another language (Wikipedia has up to 300)
                let menu = i >= menus_from && (skip.contains(&tag.name) || !skip.is_empty() && inside.contains("role=\"navigation\""));
                if whole && (menu || matches!(tag.name, "span" | "a" | "i") && (inside.contains("aria-hidden=\"true\"") || inside.contains(" hreflang="))) {
                    match matching(lower, i, tag.name).filter(|to| *to <= end) {
                        Some(to) if menu && lower[i..to].contains("<pre") => menus_from = to,
                        Some(to) => {
                            i = to;
                            continue;
                        }
                        None => whole = false,
                    }
                }
            }
            w.tag(tag.name, tag.closes, inside);
        }
        let text = w.done();
        (text.len() >= 200 || skip.is_empty()).then_some(text)
    }
}

struct Tag<'a> {
    name: &'a str,
    closes: bool,
    end: usize,
}

/// The tag that starts at `i`, comments and declarations too (their name is empty). None: a "<" that is only a sign.
fn tag_at(lower: &str, i: usize) -> Option<Tag<'_>> {
    let rest = &lower[i + 1..];
    let to = |mark: &str| lower[i..].find(mark).map_or(lower.len(), |n| i + n + mark.len());
    if rest.starts_with("!--") {
        return Some(Tag { name: "", closes: false, end: to("-->") });
    }
    if rest.starts_with(['!', '?']) {
        return Some(Tag { name: "", closes: false, end: to(">") });
    }
    let closes = rest.starts_with('/');
    let start = i + 1 + closes as usize;
    let len = lower[start..].find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | ':'))).unwrap_or(lower.len() - start);
    let name = &lower[start..start + len];
    if !name.starts_with(|c: char| c.is_ascii_lowercase()) {
        return None;
    }
    // to its ">", but not to one inside a value (class="[&>svg]:size-4" left half a tag in the text)
    let b = lower.as_bytes();
    let (mut at, mut value) = (start + len, false);
    while at < b.len() && b[at] != b'>' {
        match b[at] {
            q @ (b'"' | b'\'') if value => {
                at += 1;
                while at < b.len() && b[at] != q {
                    at += 1;
                }
                value = false;
            }
            b'=' => value = true,
            c => value = value && c.is_ascii_whitespace(),
        }
        at += 1;
    }
    Some(Tag { name, closes, end: (at + 1).min(b.len()) })
}

/// Behind the next closing `name`.
fn after(lower: &str, i: usize, name: &str) -> usize {
    let Some(a) = lower[i..].find(&format!("</{name}")) else { return lower.len() };
    lower[i + a..].find('>').map_or(lower.len(), |g| i + a + g + 1)
}

/// Behind the closing tag that belongs to a `name` opened just before `i`.
fn matching(lower: &str, mut i: usize, name: &str) -> Option<usize> {
    let mut open = 1;
    while let Some(n) = lower[i..].find('<') {
        i += n;
        match tag_at(lower, i) {
            Some(t) => {
                if t.name == name {
                    open = if t.closes { open - 1 } else { open + 1 };
                }
                i = t.end;
            }
            None => i += 1,
        }
        if open == 0 {
            return Some(i);
        }
    }
    None
}

/// An attribute's value as the page has it; `lower` is the same tag in lowercase.
fn attribute<'a>(tag: &'a str, lower: &str, name: &str) -> Option<&'a str> {
    let a = lower.find(&format!(" {name}="))? + name.len() + 2;
    let quote = lower[a..].chars().next()?;
    if matches!(quote, '"' | '\'') {
        let v = &tag[a + 1..];
        return v.find(quote).map(|e| &v[..e]);
    }
    let v = &tag[a..];
    Some(&v[..v.find(|c: char| c.is_ascii_whitespace() || c == '>').unwrap_or(v.len())])
}

/// A formula's TeX source (KaTeX and others keep it beside the drawn one).
fn annotation<'a>(html: &'a str, lower: &str) -> Option<&'a str> {
    let a = lower.find("application/x-tex")?;
    let a = a + lower[a..].find('>')? + 1;
    lower[a..].find('<').map(|e| &html[a..a + e])
}

#[derive(Default)]
struct Writer {
    out: String,
    line: String,
    /// "## ", "- " or "3. ", for the next line that has text
    mark: String,
    /// the lists that are open, an ordered one with its next number
    lists: Vec<Option<u32>>,
    /// a space is due before the next character
    space: bool,
    /// an inline element just ended
    closed: bool,
    /// how many <code> and the like are open
    code: usize,
    /// where the code sample that is open starts in `out`
    pre: Option<usize>,
}

impl Writer {
    fn text(&mut self, raw: &str) {
        for c in unescape(raw) {
            match c {
                '\u{200b}' | '\u{feff}' | '\u{ad}' | '\u{2060}' | '\u{2061}'..='\u{2064}' | '\u{200e}' | '\u{200f}' | '\r' => {}
                '\n' if self.pre.is_some() => self.code_line(),
                c if self.pre.is_some() => self.line.push(if c == '\u{a0}' { ' ' } else { c }),
                c if c.is_whitespace() => self.space = true,
                c => {
                    if self.line.is_empty() {
                        self.line.push_str(&std::mem::take(&mut self.mark));
                    } else if self.space {
                        self.line.push(' ');
                    }
                    self.line.push(c);
                    (self.space, self.closed) = (false, false);
                }
            }
        }
    }

    fn tag(&mut self, name: &str, closes: bool, inside: &str) {
        match name {
            "" | "wbr" => {}
            "pre" => {
                self.newline();
                match (self.pre.take(), closes) {
                    (None, false) => self.pre = Some(self.out.len()),
                    (Some(at), true) => self.code_done(at),
                    (open, _) => self.pre = open,
                }
            }
            "br" if self.pre.is_some() => self.code_line(),
            "p" | "div" | "br" | "hr" | "dl" | "dt" | "dd" | "tr" | "table" | "thead" | "tbody" | "section" | "article" | "aside" | "header" | "footer" | "nav" | "main"
            | "blockquote" | "figure" | "figcaption" | "form" | "fieldset" | "details" | "summary" | "address" | "body" | "option" | "caption" => self.newline(),
            "ul" | "ol" => {
                self.newline();
                match closes {
                    true => drop(self.lists.pop()),
                    false => self.lists.push((name == "ol").then(|| attribute(inside, inside, "start").and_then(|n| n.parse().ok()).unwrap_or(1))),
                }
            }
            "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.newline();
                self.mark = match name {
                    _ if closes => String::new(),
                    "li" => match self.lists.last_mut() {
                        Some(Some(n)) => {
                            *n = n.saturating_add(1);
                            format!("{}. ", *n - 1)
                        }
                        _ => "- ".into(),
                    },
                    "h1" => "# ".into(),
                    "h2" => "## ".into(),
                    "h3" => "### ".into(),
                    _ => "#### ".into(),
                };
            }
            "td" | "th" if self.pre.is_none() => {
                if !closes && !self.line.is_empty() {
                    self.line.push_str(" |");
                    self.space = true;
                }
            }
            "img" => self.space = true,
            "code" | "kbd" | "samp" | "tt" | "var" => {
                self.gap(closes);
                self.code = if closes { self.code.saturating_sub(1) } else { self.code + 1 };
            }
            // 10<sup>6</sup> is not 106
            "sup" | "sub" if !closes => {
                if self.pre.is_none() && !self.space && self.line.ends_with(|c: char| c.is_alphanumeric() || c == ')') {
                    self.line.push(if name == "sup" { '^' } else { '_' });
                }
            }
            _ => self.gap(closes),
        }
    }

    /// Two inline elements in a row with nothing between them (two buttons, two labels) are two words; anywhere else a tag
    /// is no space ("print ( 'x' )" was what an agent read of highlighted code).
    fn gap(&mut self, closes: bool) {
        if self.pre.is_none() && self.code == 0 {
            self.space |= self.closed && !closes;
            self.closed = closes;
        }
    }

    fn newline(&mut self) {
        if self.pre.is_some() {
            // (some highlighters give every line of code a <div> of its own)
            if !self.line.trim().is_empty() {
                self.code_line();
            }
            return;
        }
        let line = self.line.trim_end_matches(['¶', ' ']);
        if !line.is_empty() {
            self.out.push_str(line);
            self.out.push('\n');
        }
        self.line.clear();
        (self.space, self.closed) = (false, false);
    }

    fn code_line(&mut self) {
        self.out.push_str(self.line.trim_end());
        self.out.push('\n');
        self.line.clear();
    }

    /// The sample that started at `at` ends: more than one line of it gets a fence, a column of line numbers goes.
    fn code_done(&mut self, at: usize) {
        if !self.line.trim().is_empty() {
            self.code_line();
        }
        self.line.clear();
        let body = self.out.split_off(at);
        let body = body.trim_end().trim_start_matches('\n');
        if body.contains('\n') && body.lines().all(|l| l.trim().bytes().all(|b| b.is_ascii_digit())) {
            return;
        }
        match body.contains('\n') {
            true => self.out.push_str(&format!("```\n{body}\n```\n")),
            false if body.is_empty() => {}
            false => self.out.push_str(&format!("{}\n", body.trim())),
        }
    }

    fn done(mut self) -> String {
        match self.pre.take() {
            Some(at) => self.code_done(at),
            None => self.newline(),
        }
        self.out.truncate(self.out.trim_end().len());
        self.out
    }
}

/// The characters of `raw`, with `&amp;` and the like as what they stand for.
pub(crate) fn unescape(raw: &str) -> impl Iterator<Item = char> {
    let mut rest = raw;
    std::iter::from_fn(move || {
        let c = rest.chars().next()?;
        if c == '&' && let Some((e, len)) = entity(&rest[1..]) {
            rest = &rest[1 + len..];
            return Some(e);
        }
        rest = &rest[c.len_utf8()..];
        Some(c)
    })
}

/// The character that "amp;…" or "#x27;…" names, and how many bytes that took.
fn entity(s: &str) -> Option<(char, usize)> {
    let end = s.bytes().take(12).position(|b| b == b';')?;
    let name = s.get(..end)?;
    let c = match name.strip_prefix('#') {
        Some(n) => {
            let n = n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
            match u8::try_from(n) {
                Ok(b) => windows_1252(b),
                Err(_) => char::from_u32(n)?,
            }
        }
        None => match LATIN_1.split(' ').position(|l| l == name) {
            Some(i) => char::from_u32(0xa0 + i as u32)?,
            None => NAMED.iter().find(|(n, _)| *n == name)?.1,
        },
    };
    Some((c, end + 1))
}

/// The names of the characters from U+00A0 to U+00FF, in that order.
const LATIN_1: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest \
Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig \
agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";

const NAMED: &[(&str, char)] = &[
    ("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\''), ("hellip", '…'), ("mdash", '—'), ("ndash", '–'), ("lsquo", '‘'), ("rsquo", '’'), ("sbquo", '‚'),
    ("ldquo", '“'), ("rdquo", '”'), ("bdquo", '„'), ("lsaquo", '‹'), ("rsaquo", '›'), ("bull", '•'), ("trade", '™'), ("euro", '€'), ("minus", '−'), ("larr", '←'), ("rarr", '→'),
    ("uarr", '↑'), ("darr", '↓'), ("harr", '↔'), ("rArr", '⇒'), ("hArr", '⇔'), ("le", '≤'), ("ge", '≥'), ("ne", '≠'), ("asymp", '≈'), ("infin", '∞'), ("sum", '∑'), ("ensp", ' '), ("emsp", ' '),
    ("thinsp", ' '), ("zwnj", '\u{200c}'), ("zwj", '\u{200d}'), ("lrm", '\u{200e}'), ("rlm", '\u{200f}'), ("lbrace", '{'), ("rbrace", '}'), ("lbrack", '['), ("rbrack", ']'), ("lsqb", '['),
    ("rsqb", ']'), ("lpar", '('), ("rpar", ')'), ("num", '#'), ("comma", ','), ("period", '.'), ("colon", ':'), ("equals", '='), ("sol", '/'), ("bsol", '\\'), ("lowbar", '_'), ("grave", '`'),
    ("ast", '*'), ("vert", '|'), ("dollar", '$'), ("percnt", '%'), ("excl", '!'), ("quest", '?'), ("commat", '@'), ("plus", '+'), ("Tab", '\t'), ("NewLine", '\n'),
];

fn windows_1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    if (0x80..0xa0).contains(&b) { HIGH[b as usize - 0x80] } else { b as char }
}

/// A page's bytes as text. Old pages are in Windows-1252 or Latin-1 and often do not say so (the German law pages: "stream
/// did not contain valid UTF-8" was all an agent got of them).
pub(crate) fn decode(bytes: Vec<u8>, kind: &str) -> String {
    let bytes = match String::from_utf8(bytes) {
        Ok(s) => return s,
        Err(e) => e.into_bytes(),
    };
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_ascii_lowercase();
    let named = [kind, &head].iter().find_map(|s| s.split_once("charset=")).map_or("", |(_, c)| c.trim_start_matches(['"', '\'', ' ']));
    let western = ["", "iso-8859-1", "iso-8859-15", "latin", "windows-1252", "cp1252", "us-ascii"];
    let name = named.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).next().unwrap_or_default();
    if western.contains(&name) { bytes.iter().map(|b| windows_1252(*b)).collect() } else { String::from_utf8_lossy(&bytes).into_owned() }
}

/// Where a page sends its reader on to by itself (`<meta http-equiv="refresh" content="0; url=...">`), as old addresses of
/// documentation do.
pub(crate) fn refresh(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut i = 0;
    while let Some(n) = lower[i..].find('<') {
        i += n;
        let Some(t) = tag_at(&lower, i) else {
            i += 1;
            continue;
        };
        let (tag, low) = (&html[i..t.end], &lower[i..t.end]);
        i = if matches!(t.name, "script" | "style" | "noscript") && !t.closes { after(&lower, t.end, t.name) } else { t.end };
        if t.name == "body" {
            return None;
        }
        if t.name == "meta" && attribute(low, low, "http-equiv") == Some("refresh") {
            let content: String = unescape(attribute(tag, low, "content")?).collect();
            let (wait, to) = content.split_once([';', ','])?;
            let to = to.trim();
            let to = if to.get(..3).is_some_and(|u| u.eq_ignore_ascii_case("url")) { to[3..].trim_start().strip_prefix('=')?.trim() } else { to };
            let to = to.trim_matches(['"', '\'']);
            return (wait.trim().parse::<f32>().is_ok_and(|s| s <= 10.0) && !to.is_empty()).then(|| to.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_as_its_text() {
        let html = "<html><head><title>T</title><style>body{x}</style><script>var a=1;</script></head><body><h1>BTC &amp; ETH</h1><p>Up  3%</p><div>Vol <b>2.1B</b>.</div></body></html>";
        assert_eq!(text(html), "# BTC & ETH\nUp 3%\nVol 2.1B.");
        assert_eq!(text("<nav>Menu</nav><main><p>Price 76k</p></main><footer>x</footer>"), "Price 76k", "only the main content");
        assert_eq!(text("<main-menu>Menu</main-menu><p>a</p><main class=x>b</main>"), "b", "and no element that is only named like it");
        // a character whose lowercase is longer (İ) before the tags did not move the cut into the middle of a character
        assert_eq!(text("İİİ<main><p>ok</p></main>"), "ok");
        assert_eq!(text("<p>ä</p><div>İstanbul ✓</div>"), "ä\nİstanbul ✓");
        assert_eq!(text("<ul><li><p>one</p></li><li></li><li>two<ul><li>three</li></ul></li></ul><h2><div>Head<a href=#x>¶</a></div></h2>after"), "- one\n- two\n- three\n## Head\nafter");
        assert_eq!(text("<table><tr><th>Model</th><th>In</th></tr><tr><td>Opus</td><td></td><td>$5</td></tr></table>"), "Model | In\nOpus | | $5");
        assert_eq!(text("<ol start=\"3\"><li>c</li><li>d<ul><li>x</li></ul></li><li>e</li></ol>"), "3. c\n4. d\n- x\n5. e");
    }

    #[test]
    fn the_part_of_a_page_that_is_read() {
        let long = "word ".repeat(60);
        let long = long.trim();
        assert_eq!(text(&format!("<nav>Menu</nav><p>{long}</p><article>Dialog</article><footer>Imprint</footer>")), format!("{long}\nDialog"), "an article that is not the page's own");
        assert_eq!(text(&format!("<div>Menu</div><article><p>{long}</p></article><div>More</div>")), long);
        assert_eq!(text(&format!("<main><nav>On this page</nav><p>{long}</p></main>")), long);
        assert_eq!(text("<main><nav>All there is</nav></main>"), "All there is");
        assert_eq!(text(&format!("<main><nav>Use it: <pre>pip install x</pre></nav><p>{long}</p></main>")), format!("Use it:\npip install x\n{long}"));
        assert_eq!(text(&format!("<div role=\"navigation\">index</div><div class=body role=\"main\"><div><p>{long}</p></div></div><div>Sidebar</div>")), long);
        assert_eq!(text(&format!("<main><ul><li><a hreflang=de href=/de>Deutsch</a></li></ul><div role=\"navigation\">up <div>next</div></div><p>{long}</p></main>")), long);
        // what React sends later goes where it belongs, each part once
        let late = "<main><h1>Prices</h1><template id=\"B:0\"></template><p>End</p></main><div hidden id=\"S:0\"><p>Luna</p><template id=\"P:1\"></template><template id=\"P:1\"></template></div><div hidden id=\"S:1\">$1 <div>in</div></div><script>$RC(\"B:0\",\"S:0\")</script>";
        assert_eq!(text(late), "# Prices\nLuna\n$1\nin\nEnd");
    }

    #[test]
    fn a_tag_is_no_space_and_ends_where_it_ends() {
        assert_eq!(text("<p>The <code><span>foo</span><span>.</span><span>bar</span>()</code>, <em>not</em>.</p>"), "The foo.bar(), not.");
        assert_eq!(text("<button>Yes</button><button>No</button> <span>A</span><span>B</span>"), "Yes No A B");
        assert_eq!(text("<div class=\"[&>svg]:size-4\" data-x='a>b'>in</div>"), "in", "a > inside a value");
        assert_eq!(text("<!-- <p>old</p> --><p>new, 1 < 2 and 3 <4</p>"), "new, 1 < 2 and 3 <4");
        assert_eq!(text("<p>10<sup>6</sup> H<sub>2</sub>O</p>"), "10^6 H_2O");
        assert_eq!(text("<p>it&#x27;s &#8220;1&nbsp;&rarr;&#160;2&#148; &uuml;&szlig; &amp;lt; &unknown; a&b;</p>"), "it's “1 → 2” üß &lt; &unknown; a&b;");
        assert_eq!(text("<p>so <math alttext=\"x^{2}\"><mi>x</mi><mn>2</mn></math>: <span class=katex><math><semantics><mi>y</mi><annotation encoding=\"application/x-tex\">\\sqrt{y}</annotation></semantics></math><span aria-hidden=\"true\"><span>y</span></span></span>.</p>"), "so x^{2} : \\sqrt{y} .");
        assert_eq!(text("<p>a <span aria-hidden=\"true\">never closed <b>b</b></p>"), "a never closed b");
    }

    #[test]
    fn code_stays_as_it_was_written() {
        let python = "<pre><code><span class=k>async</span> <span>def</span> <span>main</span><span>():</span>\n    <span>print</span><span>(</span><span>'a &lt; b'</span><span>)</span>\n\n\t<b>x</b>\n</code></pre><p>Then.</p>";
        assert_eq!(text(python), "```\nasync def main():\n    print('a < b')\n\n\tx\n```\nThen.");
        assert_eq!(text("<pre><div>fn a() {</div><div>  b()</div><div>}</div></pre>"), "```\nfn a() {\n  b()\n}\n```", "one <div> a line");
        assert_eq!(text("<pre>a {<br>  b<br>}</pre>"), "```\na {\n  b\n}\n```");
        assert_eq!(text("Run <pre>\nnpm i</pre> now"), "Run\nnpm i\nnow", "one line needs no fence");
        assert_eq!(text("<table><tr><td><pre>1\n2</pre></td><td><pre>x\ny</pre></td></tr></table>"), "```\nx\ny\n```", "no line numbers");
        assert_eq!(text("<pre></pre>a<pre>never\n closed"), "a\n```\nnever\n closed\n```");
    }

    #[test]
    fn a_page_in_an_old_encoding_is_read() {
        assert_eq!(decode("für § 5".into(), ""), "für § 5");
        assert_eq!(decode(b"f\xfcr \xa7 5 \x80".to_vec(), "text/html"), "für § 5 €");
        assert_eq!(decode(b"<meta charset=\"ISO-8859-1\">\xe4".to_vec(), "text/html"), "<meta charset=\"ISO-8859-1\">ä");
        assert_eq!(decode(b"\x82\xa0".to_vec(), "text/html; charset=Shift_JIS"), "\u{fffd}\u{fffd}", "not guessed");
        assert_eq!(decode("aä".as_bytes()[..2].to_vec(), "text/html; charset=utf-8"), "a\u{fffd}", "cut in the middle of a character");
    }

    #[test]
    fn a_page_that_sends_on() {
        assert_eq!(refresh("<head><meta http-equiv=\"refresh\" content=\"0; url=./2025/en/\"></head>").as_deref(), Some("./2025/en/"));
        assert_eq!(refresh("<META content='1;URL=\"https://a.dev/?a=1&amp;b=2\"' HTTP-EQUIV=Refresh>").as_deref(), Some("https://a.dev/?a=1&b=2"));
        for none in ["<meta http-equiv=refresh content=5>", "<meta http-equiv=refresh content='300; url=/'>", "<noscript><meta http-equiv=refresh content='0; url=/nojs'></noscript>", "<body><meta http-equiv=refresh content='0; url=/x'>", "<meta name=a>"] {
            assert_eq!(refresh(none), None, "{none}");
        }
    }

    /// A page made to be slow: every one of these took a pass over the rest of the page for each of its parts.
    #[test]
    fn no_page_keeps_it_busy() {
        let start = std::time::Instant::now();
        for part in ["<", "<a", "<a href=\"", "<!--", "</", "<span aria-hidden=\"true\">", "<math>", "<pre>", "<svg", "&", "<main", "<sup>", "<td>", "<nav>", "<ol><li>", "<template id=\"b:1\">", "<div id=\"s:1\">", "<p id=\"s:1\"></p><template id=\"p:1\">", "<main><article>x</article>", " id=\"s:"] {
            let page = part.repeat((1 << 20) / part.len());
            let _ = (text(&page), refresh(&page));
        }
        for (open, close) in [("<nav>", "</nav>"), ("<math>", "</math>"), ("<span aria-hidden=\"true\">", "</span>"), ("<nav><pre>", "</pre></nav>"), ("<div id=\"s:1\">", "</div>"), ("<template id=\"b:1\"><div id=\"s:1\">", "</div></template>")] {
            let n = (1 << 20) / (open.len() + close.len());
            let _ = text(&format!("{}<pre>x</pre>{}", open.repeat(n), close.repeat(n)));
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "{:?}", start.elapsed());
    }

    /// Every saved page in $TAZUNA_PAGES (*.html) as its text beside it (*.txt): how a change here is compared over many
    /// real pages (`cargo test over_saved_pages -- --ignored`).
    #[test]
    #[ignore]
    fn over_saved_pages() {
        let start = std::time::Instant::now();
        let mut n = 0;
        for f in std::fs::read_dir(std::env::var("TAZUNA_PAGES").unwrap()).unwrap().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "html")) {
            let page = decode(std::fs::read(&f).unwrap(), "");
            std::fs::write(f.with_extension("txt"), text(&page)).unwrap();
            n += 1;
        }
        println!("{n} pages in {:?}", start.elapsed());
    }
}
