//! What another of the user's computers may open of this one as a page: the files of a conversation's folder, and what
//! answers a browser on a port here. (How it shows them there: near.rs.) Each request comes as a stream of its own
//! (tunnel.rs) and is answered as a small web server answers; nothing listens here for it.
//!
//! Files are read, never written. Which ones: everything in the conversation's folder but what is hidden (`.env`, `.git`).
//! A page that lies elsewhere, in no hidden folder, brings what a page is made of beside it to who may work here, and only
//! what it names to who may only read, or where that is the home folder itself. The folder comes back with every request,
//! sealed with a word only this computer knows, for that computer alone, so nothing is kept here of what is open there.

use super::{files::{elsewhere, unescaped}, tunnel::Stream, ws};
use crate::{mcpc::b64url, platform};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::net::{Shutdown, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// How much of a folder is shown (`all` in what is sealed): all but what is hidden, what a page is made of, or of that only
/// what the page names.
const WHOLE: &str = "whole";
const PARTS: &str = "parts";
const NAMED: &str = "named";

fn seal(secret: &[u8], root: &Value) -> String {
    b64url(ring::hmac::sign(&ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret), format!("page {root}").as_bytes()).as_ref())
}

/// Who asks: a computer by its name in the account, and whether it may do more than read.
#[derive(Clone)]
pub struct By {
    pub pc: String,
    pub writes: bool,
}

impl By {
    /// What was sealed for this computer, and for no more than it still may.
    fn has(&self, secret: &[u8], v: &Value) -> Result<()> {
        let root = &v["root"];
        ensure!(v["seal"] == seal(secret, root) && root["pc"] == self.pc.as_str() && (self.writes || root["more"] == false), "Open the page again.");
        Ok(())
    }
}

/// The page `file` as a conversation in `dir` names it: what is sealed for it, its folder and its path below that. `shown`:
/// that conversation shows this very file. (Who may do more than read can have the agent read whatever it likes here.)
pub fn page(secret: &[u8], by: &By, dir: &Path, file: &str, shown: bool) -> Result<Value> {
    let plain = file.trim().strip_prefix("file://").unwrap_or(file.trim());
    let plain = if plain.as_bytes().get(2) == Some(&b':') && plain.starts_with('/') { &plain[1..] } else { plain };
    // (`report.html?x=1#two` is that file, unless one is called so)
    let cut = plain.find(['?', '#']).unwrap_or(plain.len());
    let found = [(plain, ""), plain.split_at(cut)].into_iter().flat_map(|(p, after)| [(p.to_string(), after), (unescaped(p), after)]).find_map(|(p, after)| {
        let below = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\"));
        // (before anything is looked at: to look is to sign in there, on Windows)
        if elsewhere(below.unwrap_or(&p)) {
            return None;
        }
        let at = match below { Some(rest) => platform::home()?.join(rest), None => dir.join(&p) };
        at.is_file().then_some((at, after))
    });
    let (at, after) = found.with_context(|| format!("There is no {} there.", crate::session::shown(plain, 120)))?;
    let at = platform::plain_path(at.canonicalize()?);
    let home = platform::home().and_then(|h| h.canonicalize().ok()).map(platform::plain_path);
    // (the home folder, or one it is in)
    let wide = |d: &Path| d.parent().is_none() || home.as_ref().is_some_and(|h| h.starts_with(d));
    let dir = platform::plain_path(dir.canonicalize().unwrap_or_else(|_| dir.into()));
    const HIDDEN: &str = "Hidden files are not shown on other computers.";
    let (root, all) = if at.starts_with(&dir) && !wide(&dir) {
        (dir, WHOLE)
    } else {
        ensure!(by.writes || shown, "Only pages from the chat's own folder, or that the chat shows.");
        ensure!(!home.as_ref().and_then(|h| at.strip_prefix(h).ok()).unwrap_or(&at).components().any(|c| dotted(&c)), HIDDEN);
        ensure!(matches!(kind(&at), Some("text/html" | "application/xhtml+xml" | "image/svg+xml" | "application/pdf")), "That is not a page.");
        let d = at.parent().context("no folder")?.to_path_buf();
        let all = if by.writes && !wide(&d) { PARTS } else { NAMED };
        (d, all)
    };
    let rel = at.strip_prefix(&root)?;
    ensure!(!hidden(rel), HIDDEN);
    let path = rel.components().map(|c| escaped(&c.as_os_str().to_string_lossy())).collect::<Vec<_>>().join("/");
    let sealed = json!({"dir": root.to_string_lossy(), "all": all, "page": if all == NAMED { json!(path) } else { Value::Null }, "pc": by.pc, "more": all != WHOLE && by.writes});
    Ok(json!({"root": sealed, "seal": seal(secret, &sealed), "path": format!("/{path}{after}")}))
}

/// A file's name as an address has it.
fn escaped(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~!$&'()*+,;=:@".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Whether something of `rel` begins with a dot, or leads out of its folder.
fn hidden(rel: &Path) -> bool {
    rel.components().any(|c| !matches!(c, Component::Normal(_)) || dotted(&c))
}

fn dotted(c: &Component) -> bool {
    matches!(c, Component::Normal(n) if n.to_string_lossy().starts_with('.'))
}

/// What a page is made of, by its name's ending. Anything else is only shown as text, to who opens it by itself.
fn kind(p: &Path) -> Option<&'static str> {
    Some(match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html",
        "xhtml" => "application/xhtml+xml",
        "css" => "text/css",
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" => "text/javascript",
        "json" | "map" | "geojson" | "topojson" | "webmanifest" | "gltf" => "application/json",
        "txt" | "md" | "csv" | "tsv" | "log" | "glsl" | "vert" | "frag" | "wgsl" | "obj" | "mtl" => "text/plain",
        "xml" => "application/xml",
        "vtt" => "text/vtt",
        "svg" => "image/svg+xml",
        "png" | "apng" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        "glb" | "bin" | "ktx2" | "hdr" | "data" => "application/octet-stream",
        _ => return None,
    })
}

/// What is sent back: a file from a byte on, or some words.
struct Answer {
    code: &'static str,
    kind: String,
    head: String,
    from: Option<(File, u64)>,
    text: String,
    len: u64,
}

fn words(code: &'static str, title: &str, text: &str) -> Answer {
    let text = page_of(title, text);
    Answer { code, kind: "text/html; charset=utf-8".into(), head: "Cache-Control: no-store\r\n".into(), from: None, len: text.len() as u64, text }
}

/// A page with a few words, where there is no other.
pub fn page_of(title: &str, text: &str) -> String {
    let plain = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;");
    format!("<!doctype html><meta charset=\"utf-8\"><meta name=\"color-scheme\" content=\"light dark\"><title>{0}</title><style>body{{font:14px/1.6 system-ui,sans-serif;max-width:26rem;margin:22vh auto 0;padding:0 1.5rem}}\
        h1{{font-size:15px;font-weight:600;margin:0 0 .3rem}}p{{margin:0;opacity:.7}}</style><h1>{0}</h1><p>{1}</p>", plain(title), plain(text))
}

/// A version of a file: another one as soon as it is written again.
fn version(m: &std::fs::Metadata) -> String {
    let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    format!("\"{at:x}-{:x}\"", m.len())
}

/// What `path` (an address: `/docs/a%20b.html?x`) is in `root`, a file or a folder, and its path below that. None: there is
/// nothing that is shown.
fn below(root: &Value, path: &str) -> Option<(PathBuf, PathBuf)> {
    let dir = Path::new(root["dir"].as_str()?).canonicalize().ok()?;
    let rel = unescaped(path.split(['?', '#']).next()?.strip_prefix('/')?);
    // (another `/` in front begins anew: at the top, or on Windows at another computer, which is asked by looking. There `a:b`
    // is a stream of file `a`, and `\` goes up and down as `/` does)
    if rel.contains('\0') || rel.starts_with(['/', '\\']) || cfg!(windows) && rel.contains([':', '\\']) || rel.split('/').any(|p| p.starts_with('.')) {
        return None;
    }
    // (where links lead counts, not what they are called)
    let at = dir.join(&rel).canonicalize().ok()?;
    let rel = at.strip_prefix(&dir).ok().filter(|r| !hidden(r))?.to_path_buf();
    (root["all"] != NAMED || rel.as_os_str().is_empty() || names(&dir, root["page"].as_str()?, &rel)).then_some((at, rel))
}

/// The file that `path` is there, open; of a folder, its index.
fn found(root: &Value, path: &str) -> Option<(File, std::fs::Metadata, PathBuf)> {
    let (mut at, mut rel) = below(root, path)?;
    if at.is_dir() {
        (at, rel) = below(root, &format!("{}/index.html", path.split(['?', '#']).next()?.trim_end_matches('/')))?;
    }
    let f = File::open(&at).ok()?;
    let m = f.metadata().ok()?;
    m.is_file().then_some((f, m, rel))
}

/// Whether page `page` in `dir` names `rel`: the file, or the folder below `dir` it is in.
fn names(dir: &Path, page: &str, rel: &Path) -> bool {
    let page = unescaped(page);
    let mut text = vec![];
    let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
    if rel == Path::new(&page) {
        return true;
    }
    let folder = rel.components().count() > 1;
    let read = File::open(dir.join(&page)).and_then(|f| f.take(4 << 20).read_to_end(&mut text)).is_ok();
    let text = String::from_utf8_lossy(&text);
    read && [first.clone(), escaped(&first)].iter().any(|n| text.contains(&if folder { format!("{n}/") } else { n.clone() }))
}

fn answer(root: &Value, first: &str, h: &[(String, String)]) -> Answer {
    let mut w = first.split(' ');
    let (method, path) = (w.next().unwrap_or_default(), w.next().unwrap_or_default());
    if !matches!(method, "GET" | "HEAD") {
        return words("405 Method Not Allowed", "Only files", "There is no server behind this page, only its files.");
    }
    let bare = path.split(['?', '#']).next().filter(|p| p.starts_with('/')).unwrap_or("/.");
    // (`/docs` is a folder: what its page names is beside `/docs/index.html`)
    if !bare.ends_with('/') && below(root, bare).is_some_and(|(at, _)| at.is_dir()) {
        let mut a = words("301 Moved Permanently", "A folder", "");
        a.head += &format!("Location: {bare}/\r\n");
        return a;
    }
    let none = || words("404 Not Found", &format!("There is no {}", crate::session::shown(&unescaped(bare).trim_start_matches('/').replace("  ", " "), 120)), "Nothing with this name is in the folder of this page, or it is hidden there.");
    let Some((f, m, rel)) = found(root, path) else { return none() };
    let v = version(&m);
    let keep = format!("Cache-Control: no-cache\r\nETag: {v}\r\n");
    let Some(kind) = kind(&rel) else {
        // (what no page is made of goes to nobody but the user who opened it: not to a script of a page either)
        let (mut b, alone) = (vec![], ws::header(h, "sec-fetch-dest") == Some("document") && root["all"] == WHOLE);
        let text = alone && (&f).take(2 << 20).read_to_end(&mut b).is_ok() && !b.contains(&0);
        if !text {
            return none();
        }
        let text = String::from_utf8_lossy(&b).into_owned();
        return Answer { code: "200 OK", kind: "text/plain; charset=utf-8".into(), head: keep, from: None, len: text.len() as u64, text };
    };
    if ws::header(h, "if-none-match").is_some_and(|t| t.split(',').any(|t| t.trim().trim_start_matches("W/") == v)) {
        return Answer { code: "304 Not Modified", kind: String::new(), head: keep, from: None, text: String::new(), len: 0 };
    }
    let mut full = kind.to_string();
    if kind == "text/html" {
        // (a page that says itself how it is written is believed)
        let mut b = vec![];
        let says = (&f).take(1024).read_to_end(&mut b).is_ok() && String::from_utf8_lossy(&b).to_ascii_lowercase().contains("charset");
        if !says {
            full += "; charset=utf-8";
        }
    } else if kind.starts_with("text/") || kind == "application/json" {
        full += "; charset=utf-8";
    }
    let len = m.len();
    let part = ws::header(h, "range").filter(|_| ws::header(h, "if-range").is_none_or(|r| r == v)).and_then(|r| part_of(r, len));
    let head = format!("{keep}Accept-Ranges: bytes\r\n");
    match part {
        None => Answer { code: "200 OK", kind: full, head, from: Some((f, 0)), text: String::new(), len },
        Some(None) => Answer { code: "416 Range Not Satisfiable", kind: full, head: format!("{head}Content-Range: bytes */{len}\r\n"), from: None, text: String::new(), len: 0 },
        Some(Some((a, b))) => Answer { code: "206 Partial Content", kind: full, head: format!("{head}Content-Range: bytes {a}-{b}/{len}\r\n"), from: Some((f, a)), text: String::new(), len: b - a + 1 },
    }
}

/// `bytes=100-199`, `100-` or `-100` of `len`, first and last; `Some(None)`: outside of it. (Films are asked for in parts.)
fn part_of(range: &str, len: u64) -> Option<Option<(u64, u64)>> {
    let (a, b) = range.trim().strip_prefix("bytes=")?.split_once('-')?;
    let (a, b): (Option<u64>, Option<u64>) = (a.trim().parse().ok(), b.trim().parse().ok());
    let (from, to) = match (a, b) {
        (Some(a), b) => (a, b.unwrap_or(u64::MAX).min(len.saturating_sub(1))),
        (None, Some(n)) if n > 0 => (len.saturating_sub(n), len.saturating_sub(1)),
        _ => return None,
    };
    Some((from <= to && from < len).then_some((from, to)))
}

/// Whether one of the files in `were` ([path, version], "": there was none) is another one by now.
pub fn changed(secret: &[u8], by: &By, v: &Value) -> Result<Value> {
    by.has(secret, v)?;
    let now = |path: &str| found(&v["root"], path).map(|(_, m, _)| version(&m)).unwrap_or_default();
    Ok(json!(v["were"].as_array().into_iter().flatten().any(|w| w[1].as_str() != Some(&now(w[0].as_str().unwrap_or_default())))))
}

/// One request, or the connection to a port here: `what` says which (near.rs).
pub fn serve(secret: &[u8], by: &By, what: &Value, s: Stream) -> Result<()> {
    if let Some(port) = what["port"].as_u64().and_then(|p| u16::try_from(p).ok()) {
        ensure!(by.writes, "This computer may only read there.");
        return carry(s, dial(port));
    }
    by.has(secret, what)?;
    let mut r = BufReader::new(&s);
    let (first, h) = ws::head(&mut r)?;
    let mut a = answer(&what["root"], &first, &h);
    let kind = if a.kind.is_empty() { String::new() } else { format!("Content-Type: {}\r\n", a.kind) };
    let mut w = &s;
    write!(w, "HTTP/1.1 {}\r\n{kind}Content-Length: {}\r\n{}Connection: close\r\n\r\n", a.code, a.len, a.head)?;
    if !first.starts_with("HEAD ") {
        w.write_all(a.text.as_bytes())?;
        if let Some((f, from)) = &mut a.from {
            f.seek(SeekFrom::Start(*from))?;
            std::io::copy(&mut f.take(a.len), &mut w)?;
        }
    }
    s.done();
    Ok(())
}

/// What listens on `port` of this computer: some servers are on one of its two addresses only.
pub fn dial(port: u16) -> std::io::Result<TcpStream> {
    let wait = Duration::from_secs(3);
    TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), wait).or_else(|e| TcpStream::connect_timeout(&([0, 0, 0, 0, 0, 0, 0, 1], port).into(), wait).map_err(|_| e))
}

/// A stream and a connection here, joined until one of them ends.
fn carry(s: Stream, c: std::io::Result<TcpStream>) -> Result<()> {
    let Ok(mut c) = c else {
        // (said as a page: whoever opened it reads it)
        let t = page_of("Nothing answers there", "What ran on this port has ended, or is just starting. Reload the page once it is up.");
        write!(&s, "HTTP/1.1 502 Bad Gateway\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{t}", t.len())?;
        s.done();
        return Ok(());
    };
    c.set_nodelay(true)?;
    let mut to = c.try_clone()?;
    std::thread::scope(|scope| {
        scope.spawn(|| {
            // (over there it was let go of, or the line broke: the server here hears it)
            let clean = std::io::copy(&mut &s, &mut to).is_ok() && !s.broken();
            let _ = to.shutdown(if clean { Shutdown::Write } else { Shutdown::Both });
        });
        let _ = std::io::copy(&mut c, &mut &s);
        s.done();
        // (all of it is said: what still comes from there is for nobody)
        let _ = c.shutdown(Shutdown::Both);
        s.quiet();
    });
    Ok(())
}

// What runs here

/// What listens on this computer, is somebody's project, and answers a browser: [{port, what}], the lowest ports first.
pub fn servers(known: &[PathBuf]) -> Vec<Value> {
    let found = listening(known);
    let asks: Vec<_> = found.into_iter().take(40).map(|(port, what)| std::thread::spawn(move || answers(port).then(|| json!({"port": port, "what": what})))).collect();
    asks.into_iter().filter_map(|a| a.join().ok().flatten()).take(12).collect()
}

/// Whether it speaks as a web server does. (Asked for something small: a page may take a dev server a while to make.)
fn answers(port: u16) -> bool {
    let ask = || -> Result<bool> {
        let mut c = dial(port)?;
        c.set_read_timeout(Some(Duration::from_millis(1500)))?;
        write!(c, "GET /favicon.ico HTTP/1.1\r\nHost: localhost:{port}\r\nAccept: image/*\r\nConnection: close\r\n\r\n")?;
        let mut b = [0; 5];
        c.read_exact(&mut b)?;
        Ok(&b == b"HTTP/")
    };
    ask().unwrap_or(false)
}

/// Whether a program that works in `dir` is one of the user's own: in a folder tazuna worked in (`known`), or in the home
/// folder; the system's and apps' run in `/`, in the home folder itself, or in a library of theirs.
#[cfg_attr(windows, allow(dead_code))]
fn own(dir: &Path, known: &[PathBuf]) -> bool {
    known.iter().any(|k| dir.starts_with(k) && k.components().count() > 1 && platform::home().is_none_or(|h| *k != h)) || platform::home().is_some_and(|h| dir.starts_with(&h) && dir != h && !["Library", "AppData", ".local", ".cache"].iter().any(|d| dir.starts_with(h.join(d))))
}

fn called(dir: &Path, program: &str) -> String {
    format!("{}, {program}", dir.file_name().unwrap_or_default().to_string_lossy())
}

#[cfg(target_os = "macos")]
fn listening(known: &[PathBuf]) -> Vec<(u16, String)> {
    let run = |args: &[&str]| std::process::Command::new("/usr/sbin/lsof").args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let found = lsof(&run(&["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpcn"]));
    let ids: Vec<String> = found.iter().map(|f| f.0.to_string()).collect();
    // (where each of them works, in one question)
    let dirs = if ids.is_empty() { String::new() } else { run(&["-a", "-p", &ids.join(","), "-d", "cwd", "-Fpn"]) };
    let (mut pid, mut at) = (0, std::collections::HashMap::new());
    for l in dirs.lines() {
        match l.split_at_checked(1) {
            Some(("p", n)) => pid = n.parse().unwrap_or(0),
            Some(("n", d)) => drop(at.insert(pid, PathBuf::from(d))),
            _ => {}
        }
    }
    found.into_iter().filter_map(|(pid, program, port)| at.get(&pid).filter(|d| own(d, known)).map(|d| (port, called(d, &program)))).collect()
}

/// `lsof -Fpcn`: each process by its number and name, then what it listens on.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn lsof(said: &str) -> Vec<(u32, String, u16)> {
    let (mut pid, mut program, mut out) = (0, String::new(), Vec::<(u32, String, u16)>::new());
    for l in said.lines() {
        match l.split_at_checked(1) {
            Some(("p", n)) => pid = n.parse().unwrap_or(0),
            Some(("c", n)) => program = n.to_string(),
            Some(("n", at)) => if let Some(port) = at.rsplit(':').next().and_then(|p| p.parse().ok()) {
                if pid != 0 && pid != std::process::id() && port >= 1024 && !out.iter().any(|(_, _, p)| *p == port) {
                    out.push((pid, program.clone(), port));
                }
            },
            _ => {}
        }
    }
    out.sort_by_key(|(_, _, p)| *p);
    out
}

#[cfg(all(unix, not(target_os = "macos")))]
fn listening(known: &[PathBuf]) -> Vec<(u16, String)> {
    let ports: Vec<(u64, u16)> = ["/proc/net/tcp", "/proc/net/tcp6"].iter().filter_map(|p| std::fs::read_to_string(p).ok()).flat_map(|t| proc_net(&t)).collect();
    let mut out: Vec<(u16, String)> = vec![];
    // (only the user's own processes say what they have open)
    for p in std::fs::read_dir("/proc").into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().bytes().all(|b| b.is_ascii_digit()))) {
        let Some(dir) = std::fs::read_link(p.join("cwd")).ok().filter(|d| own(d, known)) else { continue };
        for s in std::fs::read_dir(p.join("fd")).into_iter().flatten().flatten().filter_map(|e| std::fs::read_link(e.path()).ok()) {
            let inode = s.to_string_lossy().strip_prefix("socket:[").and_then(|s| s.trim_end_matches(']').parse::<u64>().ok());
            if let Some((_, port)) = inode.and_then(|i| ports.iter().find(|q| q.0 == i)) && !out.iter().any(|o| o.0 == *port) {
                out.push((*port, called(&dir, std::fs::read_to_string(p.join("comm")).unwrap_or_default().trim())));
            }
        }
    }
    out.sort();
    out
}

/// `/proc/net/tcp`: what listens, by its inode and port.
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
fn proc_net(said: &str) -> Vec<(u64, u16)> {
    said.lines().skip(1).filter_map(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        let port = u16::from_str_radix(w.get(1)?.rsplit(':').next()?, 16).ok()?;
        (*w.get(3)? == "0A" && port >= 1024).then_some((w.get(9)?.parse().ok()?, port))
    }).collect()
}

/// Windows tells no program's folder: a dev server's command line has its project in it.
#[cfg(windows)]
fn listening(known: &[PathBuf]) -> Vec<(u16, String)> {
    const ASK: &str = "$p=@{};Get-CimInstance Win32_Process|%{$p[[int]$_.ProcessId]=$_};Get-NetTCPConnection -State Listen|?{$_.LocalPort -ge 1024}|sort LocalPort -Unique|%{$q=$p[[int]$_.OwningProcess];if($q){\"$($_.LocalPort)`t$($q.Name)`t$($q.CommandLine)\"}}";
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let mut c = std::process::Command::new(Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    std::os::windows::process::CommandExt::creation_flags(c.args(["-NoProfile", "-NonInteractive", "-Command", ASK]).stdin(std::process::Stdio::null()), 0x0800_0000);
    windows_said(&c.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(), &platform::home().unwrap_or_default().to_string_lossy(), known)
}

/// Lines of port, program and command line: the ones a language runs in (its own server, or one it starts), or whose command
/// line lies in a project below `home` or in one that is `known`.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_said(said: &str, home: &str, known: &[PathBuf]) -> Vec<(u16, String)> {
    const RUNS: [&str; 14] = ["node", "python", "python3", "pythonw", "py", "ruby", "php", "java", "dotnet", "deno", "bun", "go", "cargo", "perl"];
    let small = |d: &str| d.replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase();
    // (what a path begins with that is one, and how it goes on)
    let roots: Vec<(String, String)> = std::iter::once((format!("{}\\", small(home)), String::new()))
        .chain(known.iter().filter_map(|k| small(&k.to_string_lossy()).rsplit_once('\\').map(|(d, n)| (format!("{d}\\"), format!("{n}\\"))))).collect();
    said.lines().filter_map(|l| {
        let mut w = l.trim_end().splitn(3, '\t');
        let (port, program, line) = (w.next()?.trim().parse().ok()?, w.next()?.trim(), w.next().unwrap_or_default().replace('/', "\\"));
        let program = program.strip_suffix(".exe").unwrap_or(program);
        // (the first path below the home folder that no app was installed to; a name in it may have a space, the user's too)
        let low = line.to_ascii_lowercase();
        let own = roots.iter().flat_map(|(root, then)| low.match_indices(root).map(move |(i, m)| (i, i + m.len(), then))).map(|(i, at, then)| {
            let end = if line[..i].ends_with('"') { '"' } else { ' ' };
            (line[at..].split(end).next().unwrap_or_default().to_string(), then)
        }).filter(|(p, then)| p.to_ascii_lowercase().starts_with(then.as_str())).map(|p| p.0).find(|p| p.contains('\\') && !["appdata\\", "."].iter().any(|d| p.to_ascii_lowercase().starts_with(d)));
        let last = |d: &str| d.rsplit('\\').next().unwrap_or_default().to_string();
        Some((port, match own.as_deref().map(|p| p.split_once("\\node_modules\\").ok_or(p)) {
            // (...\shop\node_modules\vite\bin\vite.js, or ...\node_modules\.bin\..\vite\...)
            Some(Ok((dir, rest))) => format!("{}, {}", last(dir), rest.split('\\').find(|n| ![".bin", "..", ""].contains(n)).unwrap_or(program)),
            Some(Err(p)) => {
                // (what is built in a project lies some folders below it)
                let dir = p.rsplit_once('\\').map_or("", |p| p.0);
                let dir = ["\\target", "\\bin", "\\dist", "\\build", "\\.venv", "\\venv"].iter().filter_map(|b| dir.find(b)).min().map_or(dir, |i| &dir[..i]);
                format!("{}, {program}", last(dir))
            }
            None if RUNS.contains(&program.to_ascii_lowercase().as_str()) => program.to_string(),
            None => return None,
        }))
    }).collect()
}

/// Whether something answers on `port` here, for the first look at it.
pub fn answers_at(port: u16) -> Result<Value> {
    if dial(port).is_err() {
        bail!("Nothing runs on localhost:{port} there.");
    }
    Ok(json!(true))
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
