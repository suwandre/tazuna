//! The phone's page and its connection straight from this computer, on 127.0.0.1: what Tailscale (`tailscale serve`) hands on
//! to the user's own devices, with its certificate. A browser of this computer reaches it too, and a page of any site could
//! try: it gets no further than the first word without a paired phone's key.

use super::{host::{Ev, Out, Post}, seal::MOST, ws::{self, Got}};
use anyhow::{Result, ensure};
use std::borrow::Cow;
use std::io::{BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}, mpsc::{RecvTimeoutError, Sender, channel}};
use std::time::Duration;

/// The longest message of one that has not proved who it is.
const FIRST: usize = 4096;
/// Connections at once: a phone keeps one, its browser asks for a few files beside it.
const MOST_OPEN: usize = 32;

pub fn serve(port: u16, tx: &Sender<Ev>, next: &Arc<AtomicUsize>) -> Result<u16> {
    let l = TcpListener::bind(("127.0.0.1", port))?;
    let port = l.local_addr()?.port();
    let (tx, next, open) = (tx.clone(), next.clone(), Arc::new(AtomicUsize::new(0)));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            if open.fetch_add(1, Ordering::Relaxed) >= MOST_OPEN {
                open.fetch_sub(1, Ordering::Relaxed);
                continue;
            }
            let (tx, next, open) = (tx.clone(), next.clone(), open.clone());
            std::thread::spawn(move || {
                let _ = one(s, &tx, &next);
                open.fetch_sub(1, Ordering::Relaxed);
            });
        }
    });
    Ok(port)
}

fn one(mut s: TcpStream, tx: &Sender<Ev>, next: &AtomicUsize) -> Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    s.set_write_timeout(Some(Duration::from_secs(20)))?;
    let mut r = BufReader::new(s.try_clone()?);
    let (first, h) = ws::head(&mut r)?;
    let mut words = first.split(' ');
    let (method, path) = (words.next().unwrap_or_default(), words.next().unwrap_or_default().split(['?', '#']).next().unwrap_or_default());
    if path != "/ws" {
        // (a typed code, whose computer the relay looks up: here there is one)
        let f = match (path, method) {
            ("/code", _) => File { code: 200, kind: "application/json", gz: false, body: br#"{"r":""}"#.into() },
            (_, "GET") => file(path),
            _ => File { code: 405, kind: "text/plain", gz: false, body: b"GET only".into() },
        };
        // (a name in assets/ says what is in it: it never changes)
        let cache = if f.code == 200 && path.starts_with("/assets/") { "private, max-age=31536000, immutable" } else { "no-cache" };
        write!(s, "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{}Cache-Control: {cache}\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
            Permissions-Policy: geolocation=(), microphone=(), camera=()\r\nContent-Security-Policy: {POLICY}\r\nConnection: close\r\n\r\n", f.code, f.kind, f.body.len(), if f.gz { "Content-Encoding: gzip\r\n" } else { "" })?;
        s.write_all(&f.body)?;
        return Ok(());
    }
    let Some(key) = ws::header(&h, "sec-websocket-key") else {
        return Ok(s.write_all(b"HTTP/1.1 400\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?);
    };
    write!(s, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", ws::accept(key))?;
    s.set_nodelay(true)?;
    // (a phone that went out of reach says nothing any more: the pings below, unanswered, end it; said to the side that
    // reads: on Windows a copy of a connection has limits of its own)
    r.get_ref().set_read_timeout(Some(Duration::from_secs(70)))?;
    let id = next.fetch_add(1, Ordering::Relaxed) as u64;
    let (to, rx) = channel::<Post>();
    let out = Out::new(to, 0);
    let mut w = s.try_clone()?;
    std::thread::spawn(move || {
        loop {
            let post = rx.recv_timeout(Duration::from_secs(30));
            let frame = match post.as_ref().map(|p| &p.what) {
                Ok(Got::Text(t)) => ws::text(t, false),
                Ok(Got::Bytes(b)) => ws::bytes(b, false),
                Ok(Got::Ping(p)) => ws::pong(p, false),
                Ok(Got::Pong) => continue,
                Err(RecvTimeoutError::Timeout) => ws::ping(false),
                Ok(Got::Close) | Err(RecvTimeoutError::Disconnected) => {
                    // (this side is done; what the phone still says is read for a moment. Both ways closed at once, a word of its
                    // own failed, and its browser dropped the line with the last word from here unread: why it was removed)
                    if w.write_all(&ws::close(false)).and_then(|()| w.shutdown(std::net::Shutdown::Write)).is_ok() {
                        std::thread::sleep(Duration::from_secs(2));
                    }
                    break;
                }
            };
            if w.write_all(&frame).is_err() {
                break;
            }
        }
        let _ = w.shutdown(std::net::Shutdown::Both);
    });
    let _ = tx.send(Ev::Phone(id, out.clone()));
    // (its first two words prove who it is, and are short)
    let (mut r, mut words) = (ws::Reader::new(r, FIRST), 0);
    while let Ok(m) = r.next() {
        words += usize::from(matches!(m, Got::Text(_) | Got::Bytes(_)));
        if words == 2 {
            r.most = MOST;
        }
        match m {
            Got::Ping(p) => out.send(Got::Ping(p)),
            Got::Pong => {}
            Got::Close => break,
            m => ensure!(tx.send(Ev::Got(id, m)).is_ok(), "the host ended"),
        }
    }
    let _ = tx.send(Ev::Gone(id));
    Ok(())
}

/// What the page may do: its own files, and its connection; no other page may show it in a frame. (As on the relay's site,
/// desktop/phone/public/_headers.)
const POLICY: &str = "default-src 'self'; connect-src 'self' wss: ws://127.0.0.1:*; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// The page as `npm run phone` packed it, "name packed? bytes" on a line and the bytes, for each file: so what a phone in the
/// user's own network runs came with tazuna, and from nobody's site.
#[cfg(feature = "page")]
const PAGE: &[u8] = include_bytes!("../../desktop/dist-phone.page");
#[cfg(not(feature = "page"))]
const PAGE: &[u8] = b"";

/// Whether a phone gets its page here. (TAZUNA_PHONE_WEB: a folder with it, while it is worked on.)
pub fn has_page() -> bool {
    !PAGE.is_empty() || std::env::var_os("TAZUNA_PHONE_WEB").is_some()
}

/// `name` in a page packed so, and whether its bytes are gzip.
fn packed<'a>(mut page: &'a [u8], name: &str) -> Option<(&'a [u8], bool)> {
    loop {
        let end = page.iter().position(|b| *b == b'\n')?;
        let mut line = std::str::from_utf8(&page[..end]).ok()?.split(' ');
        let (n, gz, len) = (line.next()?, line.next()? == "1", line.next()?.parse::<usize>().ok()?);
        let (body, rest) = page[end + 1..].split_at_checked(len)?;
        if n == name {
            return Some((body, gz));
        }
        page = rest;
    }
}

struct File {
    code: u16,
    kind: &'static str,
    gz: bool,
    body: Cow<'static, [u8]>,
}

fn file(path: &str) -> File {
    let name = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
    let kind = match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("woff2") => "font/woff2",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        Some("webmanifest") => "application/manifest+json",
        _ => "text/plain; charset=utf-8",
    };
    let plain = !name.is_empty() && name.split('/').all(|p| !p.starts_with('.') && !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)));
    let found = match std::env::var_os("TAZUNA_PHONE_WEB") {
        _ if !plain => None,
        Some(d) => std::fs::read(PathBuf::from(d).join(name)).ok().map(|b| (b.into(), false)),
        None => packed(PAGE, name).map(|(b, gz)| (b.into(), gz)),
    };
    found.map_or(File { code: 404, kind: "text/plain", gz: false, body: b"nothing here".into() }, |(body, gz)| File { code: 200, kind, gz, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A phone that says something just as it is let go still hears why: a browser whose own word fails to go out drops what
    /// it has not read yet.
    #[test]
    fn a_phone_that_is_let_go_can_still_talk_until_it_has_heard_why() {
        let (tx, rx) = channel();
        let port = serve(0, &tx, &Arc::new(AtomicUsize::new(1))).unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        assert_eq!(ws::open(&mut s, "127.0.0.1", "/ws", "").unwrap().0, 101);
        let Ok(Ev::Phone(_, out)) = rx.recv_timeout(Duration::from_secs(5)) else { panic!("no phone") };
        out.send(Got::Text("removed".into()));
        out.send(Got::Close);
        for n in 0..40 {
            s.write_all(&ws::text("still here?", true)).unwrap_or_else(|e| panic!("word {n}: {e}"));
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut r = ws::Reader::new(s, FIRST);
        assert_eq!((r.next().unwrap(), r.next().unwrap()), (Got::Text("removed".into()), Got::Close));
    }

    #[test]
    fn a_packed_page_gives_its_files() {
        let page = b"index.html 1 3\n\x1f\n\x8bassets/a-1.js 0 0\nsw.js 0 2\nab";
        assert_eq!(packed(page, "index.html"), Some((&b"\x1f\n\x8b"[..], true)), "a line's end in what is packed is none");
        assert_eq!((packed(page, "assets/a-1.js"), packed(page, "sw.js")), (Some((&b""[..], false)), Some((&b"ab"[..], false))));
        assert_eq!((packed(page, "ab"), packed(&page[..page.len() - 1], "sw.js"), packed(b"", "index.html")), (None, None, None));
    }

    #[test]
    #[cfg(feature = "page")]
    fn the_page_is_whole() {
        let text = |n: &str| { let (b, gz) = packed(PAGE, n).unwrap_or_else(|| panic!("no {n}")); if gz { crate::models::gunzip(b).unwrap() } else { b.to_vec() } };
        let html = String::from_utf8(text("index.html")).unwrap();
        let named: Vec<&str> = html.split('"').filter_map(|p| p.strip_prefix('/')).filter(|p| p.contains('.')).collect();
        assert!(named.iter().any(|n| n.ends_with(".js")) && named.iter().all(|n| packed(PAGE, n).is_some()), "{named:?}");
        assert!(html.contains(r#"rel="apple-touch-icon" href="data:image/png;base64,"#), "the iPhone's icon is in the page: it may be added while this computer can't be reached");
        assert!(["sw.js", "app.webmanifest", "iphone.webmanifest", "icon-512.png"].iter().all(|n| packed(PAGE, n).is_some()));
    }
}
