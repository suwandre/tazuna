//! The second way to a web page (2026-12-31): Firecrawl's hosted API reads what `fetch` (mcp.rs) cannot, a site that turns
//! programs away, a page that is empty without a browser, a PDF, and searches when Exa does not answer (mcpc.rs
//! `web_search`). Free without a key up to a daily limit, so it works for anyone; a key the user saved in tazuna lifts that.
//! Only the page's address or the search's words leave this computer, and no address that looks like it lets its holder in
//! (`may_send`). On until switched off (Settings, /firecrawl off).
use serde_json::{Value, json};
use std::{cell::Cell, path::PathBuf, sync::Mutex, time::{Duration, Instant}};

const API: &str = "https://api.firecrawl.dev/v2";
/// A saved key's name in keys.json. Not taken from the environment, as Exa's is: a FIRECRAWL_API_KEY there is a project's
/// own, and its pages are paid for.
const KEY: &str = "FIRECRAWL_API_KEY";
/// How long Firecrawl may take for a page, and how long tazuna waits for its answer.
const PAGE_MS: u64 = 30_000;
const WAIT: Duration = Duration::from_secs(35);
/// A copy of the page it has may be this old. Its default is two days, too old for a price or the news.
const FRESH_MS: u64 = 600_000;
/// Pages of a PDF, each counted as one: more than `fetch` shows of nearly any.
const PDF_PAGES: u64 = 15;
/// Not asked again for this long once it said its limit is reached; an account's limit counts by the minute (ten pages on
/// the free plan, met by 3 of 67 pages read in a row, 2026-12-31).
const PAUSE: Duration = Duration::from_secs(600);
const PAUSE_KEY: Duration = Duration::from_secs(60);
/// Until when.
static PAUSED: Mutex<Option<Instant>> = Mutex::new(None);

/// Where the switch is kept (Settings: "Read blocked pages through Firecrawl", /firecrawl, the app-server's `firecrawl` op):
/// "off", "on", or missing: on, but the user was not told of it yet (`told`).
#[cfg(not(test))]
pub fn file() -> Option<PathBuf> {
    crate::platform::home().map(|h| h.join(".config/tazuna/firecrawl"))
}

/// Tests keep out of the user's own.
#[cfg(test)]
pub fn file() -> Option<PathBuf> {
    crate::labels::dir().ok().map(|d| d.join("firecrawl"))
}

/// Whether it is switched on. TAZUNA_FIRECRAWL (0 or 1) goes before the switch.
pub fn on() -> bool {
    on_in(std::env::var("TAZUNA_FIRECRAWL").ok().as_deref(), file().and_then(|f| std::fs::read_to_string(f).ok()).as_deref())
}

fn on_in(env: Option<&str>, file: Option<&str>) -> bool {
    !matches!(env.or(file).map(str::trim), Some("0" | "off"))
}

/// The question that tells the user, once ever, before the first address or search goes out (the user, 2026-12-31): on by
/// default, it would else start to be sent things without a word. engine.rs `tell_firecrawl` asks it, live.rs keeps the
/// answer in `file`. Its name as a tool, and what it says.
pub const TOOL: &str = "firecrawl";
pub const PAGE_TITLE: &str = "tazuna can't read this page, so Firecrawl will";
pub const SEARCH_TITLE: &str = "Exa doesn't answer, so Firecrawl will search";
pub const TEXT: &str = "Firecrawl is an outside service. It gets the address of a page tazuna can't read, or the words of a search, never your code or conversation. You are told this once.";
/// The two answers.
pub const YES: &str = "OK";
pub const NO: &str = "Turn off";

thread_local! {
    /// The user said yes to this agent: it holds even where the file could not be written.
    static SAID_YES: Cell<bool> = const { Cell::new(false) };
    /// The last page or search here would have gone to Firecrawl, had the user been told.
    static WANTED: Cell<bool> = const { Cell::new(false) };
}

fn told() -> bool {
    SAID_YES.get() || told_in(std::env::var("TAZUNA_FIRECRAWL").ok().as_deref(), file().and_then(|f| std::fs::read_to_string(f).ok()).as_deref())
}

fn told_in(env: Option<&str>, file: Option<&str>) -> bool {
    env.is_some() || matches!(file.map(str::trim), Some("on" | "off"))
}

/// What the user answered, where they did: in another conversation, say, while this one's question was on its way.
pub fn answered() -> Option<bool> {
    told().then(on)
}

pub fn said_yes() {
    SAID_YES.set(true);
}

/// Whether the last page or search waits for the user to be told.
pub fn wanted() -> bool {
    WANTED.get()
}

/// The same, asked for once.
pub fn take_wanted() -> bool {
    WANTED.take()
}

/// Whether what `may` go to it goes: not before the user was told.
fn goes(may: bool) -> bool {
    let told = may && told();
    WANTED.set(may && !told);
    told
}

/// Whether it may be asked now. Never where a proxy stands between this computer and the web: what a company's (or a
/// benchmark's) proxy blocks stays blocked, and its refusal looks like the site's.
fn ready() -> bool {
    on() && std::env::var_os("TAZUNA_NO_WEB").is_none() && ureq::Proxy::try_from_env().is_none()
        && PAUSED.lock().unwrap_or_else(|e| e.into_inner()).is_none_or(|t| Instant::now() > t)
}

/// Places where an address opens nothing without an account, so Firecrawl would only see a sign-in, and learn a ticket's or
/// a document's name.
const ACCOUNTS_ONLY: [&str; 7] = ["atlassian.net", "sharepoint.com", "slack.com", "docs.google.com", "drive.google.com", "onedrive.live.com", "1drv.ms"];

/// Words in a parameter's name that say its value is for its holder alone.
const PRIVATE_NAMES: [&str; 17] = ["key", "apikey", "sig", "auth", "pwd", "pass", "session", "sid", "code", "jwt", "otp", "invite", "access", "email", "user", "sas", "hash"];

/// Whether a page's address may go to Firecrawl: nothing in it that looks like a secret, a private link or an account's own.
/// Said no too often rather than too seldom: the page then stays unread, as before.
pub fn may_send(url: &str) -> bool {
    let Some((_, rest)) = url.split_once("://") else { return false };
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    // (a login in the address, "name:password@": what stood before the first ":" was taken for the site, 2026-12-31)
    if rest[..cut].contains('@') {
        return false;
    }
    let (host, path) = (rest[..cut].split(':').next().unwrap_or_default().trim_end_matches('.').to_ascii_lowercase(), &rest[cut..]);
    if ACCOUNTS_ONLY.iter().any(|a| host == *a || host.ends_with(&format!(".{a}"))) {
        return false;
    }
    // (percent signs undone where they hide a sign this looks for)
    let path = ["%40", "%3D", "%3d", "%26", "%2F", "%2f", "%3F", "%3f", "%3A", "%3a"].iter().zip(["@", "=", "=", "&", "/", "/", "?", "?", ":", ":"]).fold(path.to_string(), |p, (a, b)| p.replace(a, b));
    // somebody@example.com, not medium.com/@somebody
    if path.as_bytes().windows(2).any(|w| w[1] == b'@' && w[0].is_ascii_alphanumeric()) {
        return false;
    }
    path.split(['/', '?', '&', '#', ';', ',', ':']).all(|part| {
        let (name, value) = part.split_once('=').map_or(("", part), |(n, v)| (n, v));
        let name = name.to_ascii_lowercase();
        let named = ["token", "secret", "passw", "signature", "credential", "api_key", "api-key"].iter().any(|w| name.contains(w)) || name.split(['-', '_', '.', '[', ']']).any(|w| PRIVATE_NAMES.contains(&w));
        !(named || value.split('=').any(looks_random))
    })
}

/// A run of letters and digits no person wrote: a key, a shared document's ID, a UUID.
fn looks_random(s: &str) -> bool {
    let uuid = s.len() >= 36 && s.is_char_boundary(36) && s[..36].split('-').map(str::len).eq([8, 4, 4, 4, 12]) && s[..36].chars().all(|c| c == '-' || c.is_ascii_hexdigit());
    uuid || s.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
        let digits = w.chars().filter(char::is_ascii_digit).count();
        w.len() >= 20 && digits >= 2 && w.len() - digits >= 2
    })
}

/// A page Firecrawl read: its title, and its text in markdown without the links' addresses, as `fetch` gives a page.
#[derive(Debug, PartialEq)]
pub struct Page {
    pub title: Option<String>,
    pub text: String,
}

/// The page at `url`. None: it was not asked (off, a private address, its limit, the user not told yet: `wanted`). Err: why it has nothing, in a few words.
pub fn page(url: &str) -> Option<Result<Page, String>> {
    goes(ready() && may_send(url)).then(|| page_at(API, crate::models::saved_key(KEY), url))
}

fn page_at(api: &str, key: Option<String>, url: &str) -> Result<Page, String> {
    let v = ask(api, "scrape", key, &json!({"url": url, "formats": ["markdown"], "onlyMainContent": true, "timeout": PAGE_MS, "maxAge": FRESH_MS, "storeInCache": false,
        "parsers": [{"type": "pdf", "maxPages": PDF_PAGES}]}))?;
    let meta = &v["data"]["metadata"];
    if let Some(s) = meta["statusCode"].as_u64().filter(|s| *s >= 400) {
        return Err(format!("the site answered it with HTTP {s} too"));
    }
    let text = without_links(v["data"]["markdown"].as_str().unwrap_or_default());
    if text.trim().is_empty() {
        return Err("it found no text there either".into());
    }
    // (several titles on a page come as a list)
    let title = meta["title"].as_str().or_else(|| meta["title"][0].as_str()).map(String::from);
    Ok(Page { title, text })
}

/// A web search, its hits in the words `search_hits` (mcpc.rs) reads. None: not asked. Err: why there is no answer.
pub fn search(query: &str, hits: usize) -> Option<Result<String, String>> {
    goes(ready()).then(|| search_at(API, crate::models::saved_key(KEY), query, hits))
}

fn search_at(api: &str, key: Option<String>, query: &str, hits: usize) -> Result<String, String> {
    let v = ask(api, "search", key, &json!({"query": query, "limit": hits, "timeout": 10_000}))?;
    let one = |s: &Value| s.as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(v["data"]["web"].as_array().into_iter().flatten().map(|h| format!("Title: {}\nURL: {}\nHighlights:\n{}", one(&h["title"]), one(&h["url"]), one(&h["description"]))).collect::<Vec<_>>().join("\n---\n"))
}

/// One request; at its limit it is left alone for a while (`PAUSE`).
fn ask(api: &str, what: &str, key: Option<String>, body: &Value) -> Result<Value, String> {
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(WAIT)).max_redirects(0).http_status_as_error(false).build().into();
    let mut r = http.post(format!("{api}/{what}")).header("Content-Type", "application/json");
    if let Some(k) = &key {
        r = r.header("Authorization", format!("Bearer {k}"));
    }
    let mut r = r.send(body.to_string()).map_err(|e| if matches!(e, ureq::Error::Timeout(_)) { "it did not answer in time".to_string() } else { "it could not be reached".into() })?;
    let status = r.status().as_u16();
    let v: Value = r.body_mut().with_config().limit(20 << 20).read_to_string().ok().and_then(|t: String| serde_json::from_str(&t).ok()).unwrap_or_default();
    match status {
        200..300 if v["success"] == true => Ok(v),
        402 | 429 => {
            let (pause, why) = match (key, status) {
                (None, _) => (PAUSE, "its free daily limit is reached"),
                (_, 429) => (PAUSE_KEY, "the saved key's limit for one minute is reached"),
                _ => (PAUSE, "the saved key's credits are used up"),
            };
            *PAUSED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + pause);
            Err(why.into())
        }
        401 => Err("it refused the saved key".into()),
        _ => Err(format!("it could not read it ({})", v["error"].as_str().map_or(format!("HTTP {status}"), |e| e.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect()))),
    }
}

/// Markdown without pictures and without the addresses of links ("[Docs](https://...)" is "Docs"): on many pages they are
/// most of the text, and `fetch` gives none for a page it reads itself. Code stays as it is.
fn without_links(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut fence = false;
    for line in md.lines() {
        let mark = line.trim_start().starts_with("```");
        fence ^= mark;
        let before = out.len();
        if fence || mark { out.push_str(line) } else { line_without_links(line, &mut out) }
        // (a line that was a picture alone goes, an empty one between paragraphs stays)
        if out[before..].trim().is_empty() && (!line.trim().is_empty() || out.ends_with("\n\n")) {
            out.truncate(before);
        } else {
            out.push('\n');
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// One line, read once from start to end whatever is in it (a page may be made to be slow, or nested to no end).
fn line_without_links(line: &str, out: &mut String) {
    let b = line.as_bytes();
    // where each bracket shuts (0: nowhere, or it is not one: escaped, or in code)
    let mut shuts = vec![0; b.len()];
    let (mut square, mut round) = (vec![], vec![]);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'`' => i = line[i + 1..].find('`').map_or(i, |e| i + 1 + e),
            b'[' => square.push(i),
            b'(' => round.push(i),
            b']' => if let Some(from) = square.pop() { shuts[from] = i },
            b')' => if let Some(from) = round.pop() { shuts[from] = i },
            _ => {}
        }
        i += 1;
    }
    let link = |from: usize| Some(shuts[from]).filter(|s| *s > 0 && b.get(s + 1) == Some(&b'(') && shuts[s + 1] > 0).map(|s| (s, shuts[s + 1] + 1));
    // the ends of the links whose words are being written: from there on after their address
    let mut open: Vec<(usize, usize)> = vec![];
    let (mut i, mut from) = (0, 0);
    while i < b.len() {
        let picture = b[i] == b'!' && b.get(i + 1) == Some(&b'[');
        let next = if let Some((_, end)) = open.pop_if(|o| o.0 == i) {
            end
        } else if picture && let Some((_, end)) = link(i + 1) {
            end
        } else if b[i] == b'[' && let Some(l) = link(i) {
            open.push(l);
            i + 1
        } else {
            i += 1;
            continue;
        };
        out.push_str(&line[from..i]);
        (i, from) = (next, next);
    }
    out.push_str(&line[from..]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn on_until_switched_off() {
        assert!(on_in(None, None) && on_in(None, Some("on")) && on_in(Some("1"), Some("off")));
        assert!(!on_in(None, Some("off\n")) && !on_in(Some("0"), None) && !on_in(Some("off"), Some("on")));
    }

    #[test]
    fn nothing_goes_out_before_the_user_was_told() {
        assert_eq!([None, Some("on"), Some("off\n"), Some("")].map(|f| told_in(None, f)), [false, true, true, false]);
        assert!(told_in(Some("1"), None) && on_in(None, None) && on_in(None, Some("on")), "on by default all the same");
        // (what may not go there is no reason to ask)
        assert!(!goes(false) && !wanted());
        WANTED.set(true);
        assert!(wanted() && take_wanted() && !wanted(), "asked about once");
        // the terminal cuts its question at these
        assert!([PAGE_TITLE, SEARCH_TITLE, TEXT].iter().all(|t| !t.contains(": ") && !t.contains('(') && !t.contains(')')));
    }

    #[test]
    fn an_address_that_lets_its_holder_in_is_never_sent() {
        for u in ["https://example.com/", "https://www.npmjs.com/package/react", "https://arxiv.org/pdf/1706.03762", "https://stackoverflow.com/questions/11227809/why-is-processing-a-sorted-array-faster-than-processing-an-unsorted-array",
            "https://x.com/someone/status/2100000000000000001", "https://medium.com/@someone/a-post-about-rust-in-2026", "https://shop.example/search?q=red+shoes&page=2&keyword=boots", "https://example.com/a_very_long_page_name_of_the_year_2026.html"] {
            assert!(may_send(u), "{u}");
        }
        for u in ["https://ana:hunter2@example.com/x", "https://ana@example.com/", "https://ana:pw@acme.atlassian.net/x", "https://acme.atlassian.net./browse/T-1", "https://example.com/reset?token=abc", "https://example.com/x?a=1&X-Amz-Signature=9f", "https://example.com/x?api_key=1", "https://example.com/cb?code=4", "https://example.com/x#access_token=9", "https://example.com/x?sig=1",
            "https://example.com/share/1BxiMVs0XRA5nFMdKvBdBZjgmUUqptlbs74OgvE2upms", "https://example.com/d/3f2a9c1e-7b64-4d0a-9e21-5c8f0b7a6d13", "https://example.com/v?x=ZXlKaGJHY2lPaUpJVXpJ1NiJ9", "https://example.com/?next=%2Freset%3Ftoken%3Dabc",
            "https://example.com/unsubscribe/ana@example.org", "https://example.com/u?to=ana%40example.org", "https://acme.atlassian.net/browse/T-123", "https://docs.google.com/document/d/x", "https://slack.com/x", "not an address"] {
            assert!(!may_send(u), "{u} must stay here");
        }
        // a name that only ends like one of those, or holds more than one byte a letter
        assert!(may_send("https://notslack.com/x") && may_send("https://example.com/wörter/日本語のとても長いページの名前です2026"));
    }

    #[test]
    fn a_page_comes_without_its_links_addresses() {
        let md = "# Docs [Link to heading](https://a.dev/#docs)\n\n[![logo](https://a.dev/l.svg)](https://a.dev)\n\nSee [the *guide*](https://a.dev/g_(1) \"t\") and ![x](y.png)more.\n\n```rust\nlet a = v[0](x);\n```\nCall `f[0](x)` or a[1] (one), \\[not\\](a link), ä [b";
        assert_eq!(without_links(md), "# Docs Link to heading\n\nSee the *guide* and more.\n\n```rust\nlet a = v[0](x);\n```\nCall `f[0](x)` or a[1] (one), \\[not\\](a link), ä [b");
        // brackets without an end, and links in links to no end, take no longer than other text and do not overflow the stack
        let t = Instant::now();
        let n = 100_000;
        assert_eq!(without_links(&"[".repeat(n)).len(), n);
        assert_eq!(without_links(&"[a](".repeat(n)).len(), 4 * n);
        assert_eq!(without_links(&("[".repeat(n) + "x" + &"](a)".repeat(n))), "x");
        assert_eq!(without_links(&"`".repeat(n + 1)).len(), n + 1);
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    }

    /// A stand-in for the API that gives `replies` in turn and hands back what it was sent.
    fn stand_in(replies: Vec<(u16, Value)>) -> (String, std::thread::JoinHandle<Vec<(String, Value)>>) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let api = format!("http://{}", server.local_addr().unwrap());
        (api, std::thread::spawn(move || replies.into_iter().map(|(status, reply)| {
            let (mut c, _) = server.accept().unwrap();
            let (mut buf, mut b) = (vec![], [0u8; 4096]);
            let sent = loop {
                let k = c.read(&mut b).unwrap();
                buf.extend_from_slice(&b[..k]);
                let t = String::from_utf8_lossy(&buf).to_string();
                if let Some((h, body)) = t.split_once("\r\n\r\n") && let Ok(v) = serde_json::from_str(body) {
                    break (h.to_lowercase(), v);
                }
                assert!(k > 0, "cut off: {t}");
            };
            let reply = reply.to_string();
            c.write_all(format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).as_bytes()).unwrap();
            sent
        }).collect()))
    }

    /// The real thing, by hand: `cargo test -- --ignored --nocapture the_real_firecrawl`. Two of a day's free requests.
    #[test]
    #[ignore = "asks Firecrawl"]
    fn the_real_firecrawl() {
        let p = page_at(API, None, "https://www.npmjs.com/package/react").unwrap();
        assert!(p.text.contains("React is a JavaScript library") && !p.text.contains("]("), "{}", p.text);
        let hits = search_at(API, None, "ratatui 0.30 release notes", 5).unwrap();
        println!("{hits}");
        assert!(hits.matches("\nURL: https://").count() == 5 && hits.contains("ratatui"), "{hits}");
    }

    /// Everything that speaks to the stand-in, in one test: `PAUSED` is the process's.
    #[test]
    fn what_it_is_asked_and_what_it_answers() {
        let read = |meta: Value, md: &str| json!({"success": true, "data": {"markdown": md, "metadata": meta}});
        let (api, t) = stand_in(vec![
            (200, read(json!({"title": "React", "statusCode": 200}), "[React](https://react.dev) is a library")),
            (200, read(json!({"title": ["One", "Two"]}), "text")),
            (200, read(json!({"statusCode": 404}), "Not found")),
            (200, read(json!({"statusCode": 200}), "![only a picture](x.png)")),
            (403, json!({"success": false, "error": "we do not support\nthis site"})),
            (401, json!({"success": false, "error": "Unauthorized"})),
            (200, json!({"success": true, "data": {"web": [{"url": "https://a.dev/", "title": "A", "description": "first\n---\nline"}, {"url": "https://b.dev/", "title": "B"}]}})),
            (200, json!({"success": true, "data": {}})),
            (429, json!({"success": false, "error": "Rate limit exceeded"})),
            (429, json!({"success": false, "error": "Rate limit exceeded"})),
            (402, json!({"success": false, "error": "Insufficient credits"})),
        ]);
        let page = |key: Option<&str>| page_at(&api, key.map(String::from), "https://a.dev/x");
        assert_eq!(page(None), Ok(Page { title: Some("React".into()), text: "React is a library".into() }));
        assert_eq!(page(Some("fc-1")).unwrap().title.as_deref(), Some("One"));
        assert_eq!(page(None).unwrap_err(), "the site answered it with HTTP 404 too");
        assert_eq!(page(None).unwrap_err(), "it found no text there either");
        assert_eq!(page(None).unwrap_err(), "it could not read it (we do not support this site)");
        assert_eq!(page(Some("fc-1")).unwrap_err(), "it refused the saved key");
        assert_eq!(search_at(&api, None, "q", 5).unwrap(), "Title: A\nURL: https://a.dev/\nHighlights:\nfirst --- line\n---\nTitle: B\nURL: https://b.dev/\nHighlights:\n");
        assert_eq!(search_at(&api, None, "q", 5).unwrap(), "", "no hits is an answer");
        assert!(PAUSED.lock().unwrap().is_none());
        assert_eq!(page(None).unwrap_err(), "its free daily limit is reached");
        assert!(PAUSED.lock().unwrap().is_some() && !ready(), "left alone for a while");
        let minutes = || PAUSED.lock().unwrap().unwrap().duration_since(Instant::now()).as_secs().div_ceil(60);
        assert_eq!((minutes(), page(Some("fc-1")).unwrap_err(), minutes()), (10, "the saved key's limit for one minute is reached".into(), 1));
        assert_eq!((page(Some("fc-1")).unwrap_err(), minutes()), ("the saved key's credits are used up".into(), 10));
        *PAUSED.lock().unwrap() = None;
        let sent = t.join().unwrap();
        assert_eq!(sent[0].1, json!({"url": "https://a.dev/x", "formats": ["markdown"], "onlyMainContent": true, "timeout": 30_000, "maxAge": 600_000, "storeInCache": false, "parsers": [{"type": "pdf", "maxPages": 15}]}));
        assert!(sent[0].0.starts_with("post /scrape ") && !sent[0].0.contains("authorization"), "no key, none sent: {}", sent[0].0);
        assert!(sent[1].0.contains("authorization: bearer fc-1"));
        assert_eq!((sent[6].0.starts_with("post /search "), &sent[6].1), (true, &json!({"query": "q", "limit": 5, "timeout": 10_000})));
        // nobody there
        assert_eq!(page_at("http://127.0.0.1:9", None, "https://a.dev/").unwrap_err(), "it could not be reached");
    }
}
