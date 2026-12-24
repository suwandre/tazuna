//! The phone's page and its connection straight from this computer, on 127.0.0.1: what Tailscale (`tailscale serve`) hands on
//! to the user's own devices, with its certificate. A browser of this computer reaches it too, and a page of any site could
//! try: it gets no further than the first word without a paired phone's key.

use super::{host::{Ev, Out, Post}, seal::MOST, ws::{self, Got}};
use anyhow::{Result, ensure};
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
        let (code, kind, body) = if path == "/code" { (200, "application/json", br#"{"r":""}"#.to_vec()) } else if method == "GET" { file(path) } else { (405, "text/plain", b"GET only".to_vec()) };
        // what the page may do: its own files, and its connection; no other page may show it in a frame
        write!(s, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
            Content-Security-Policy: {POLICY}\r\nConnection: close\r\n\r\n", body.len())?;
        s.write_all(&body)?;
        return Ok(());
    }
    let Some(key) = ws::header(&h, "sec-websocket-key") else {
        return Ok(s.write_all(b"HTTP/1.1 400\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?);
    };
    write!(s, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", ws::accept(key))?;
    s.set_nodelay(true)?;
    // (a phone that went out of reach says nothing any more: the pings below, unanswered, end it)
    s.set_read_timeout(Some(Duration::from_secs(70)))?;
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
                    let _ = w.write_all(&ws::close(false));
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

const POLICY: &str = "default-src 'self'; connect-src 'self' wss: ws:; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// A file of the page: from TAZUNA_PHONE_WEB while it is worked on.
fn file(path: &str) -> (u16, &'static str, Vec<u8>) {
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
    let body = std::env::var_os("TAZUNA_PHONE_WEB").filter(|_| plain).and_then(|d| std::fs::read(PathBuf::from(d).join(name)).ok());
    body.map_or((404, "text/plain", b"nothing here".to_vec()), |b| (200, kind, b))
}
