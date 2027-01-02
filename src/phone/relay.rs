//! This computer's way to the relay (relay/worker.js): one connection out that stays open, so that a phone reaches it from
//! any network and nothing listens here. All phones come over it, each message with the number of its phone; what is in
//! them is sealed (seal.rs). It opens again by itself after a sleep or in another network.

use super::{host::{Ev, Out, Post}, now, seal, ws::{self, Got}};
use crate::{mcp::base64, mcpc::b64url};
use anyhow::{Context, Result, bail, ensure};
use rustls::{ClientConfig, ClientConnection, pki_types::ServerName};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, PoisonError, atomic::{AtomicBool, AtomicUsize, Ordering}, mpsc::{Receiver, RecvTimeoutError, Sender, channel}};
use std::time::{Duration, Instant};
use ureq::http::Uri;

/// A room is a hash of the computer's key: who has the key proves that the room is its own.
pub fn room(key: &seal::Key) -> String {
    b64url(&ring::digest::digest(&ring::digest::SHA256, &key.public()).as_ref()[..16])
}

const TEXT: u8 = 0;
const BYTES: u8 = 1;
const GONE: u8 = 2;
const CODE: u8 = 3;

/// The relay answers for a computer it heard from in the last 100 seconds.
const EACH: Duration = Duration::from_secs(45);
/// An answer that takes longer does not come.
const ANSWER: Duration = Duration::from_secs(8);

/// What the host tells this connection, beside what goes to the phones (`Post`).
#[derive(Clone)]
pub struct Relay {
    to: Sender<Post>,
    ended: Arc<AtomicBool>,
}

impl Relay {
    /// The code shown here begins with `start` ("": none is shown): a phone that types it finds this computer by that.
    pub fn code(&self, start: &str) {
        let _ = self.to.send(Post::plain(0, Got::Text(start.into())));
    }

    /// Phones come another way from now on.
    pub fn end(&self) {
        self.ended.store(true, Ordering::Relaxed);
        let _ = self.to.send(Post::plain(0, WAKE));
    }

    /// The computer slept: a new connection now, whatever the old one looks like.
    pub fn awake(&self) {
        let _ = self.to.send(Post::plain(0, Got::Pong));
    }
}

/// Connects to the relay at `url` and stays connected for as long as this process lives.
pub fn keep(url: String, key: seal::Key, tx: &Sender<Ev>, next: &Arc<AtomicUsize>) -> Relay {
    let (to, rx) = channel();
    let (tx, next, back, ended) = (tx.clone(), next.clone(), to.clone(), Arc::new(AtomicBool::new(false)));
    let relay = Relay { to, ended: ended.clone() };
    std::thread::spawn(move || {
        let (mut tries, mut skew) = (0, 0);
        while !ended.load(Ordering::Relaxed) {
            let began = Instant::now();
            let mut on = false;
            let why = match open(&url, &key, &mut skew) {
                Ok((w, r)) => {
                    on = true;
                    let _ = tx.send(Ev::Relay(None));
                    talk(w, r, &rx, &back, &tx, &next, &ended)
                }
                Err(e) => format!("{e:#}"),
            };
            if ended.load(Ordering::Relaxed) || tx.send(Ev::Relay(Some(why.clone()))).is_err() {
                return;
            }
            tries = super::line::tries(tries, began.elapsed(), on);
            let wait = match why.as_str() {
                SLEPT => Duration::ZERO,
                TAKEN => Duration::from_secs(300),
                // 1, 2, 4 … 60 seconds, unless it held for a while, and not all computers at once
                _ => Duration::from_millis((1000 << tries).min(60_000) * (80 + seal::random::<1>()[0] as u64 % 40) / 100),
            };
            let until = Instant::now() + wait;
            loop {
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(p) if matches!(p.what, Got::Pong) => {
                        tries = 0;
                        break;
                    }
                    Ok(_) if ended.load(Ordering::Relaxed) => return,
                    Ok(_) => {}
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    });
    relay
}

/// (one whose files were copied here with its key: no race with it)
const TAKEN: &str = "another computer took this one's place";
const SLEPT: &str = "this computer slept";
/// Only wakes who waits for something to write.
const WAKE: Got = Got::Close;

fn open(url: &str, key: &seal::Key, skew: &mut i64) -> Result<(Wire, Wire)> {
    let uri: Uri = url.parse().ok().with_context(|| format!("{url:?} is no address"))?;
    let here = uri.authority().with_context(|| format!("{url:?} is no address"))?.to_string();
    let room = room(key);
    for _ in 0..2 {
        let (mut w, r) = dial(&uri)?;
        let at = (now() as i64 + *skew).to_string();
        let sig = key.sign(&[format!("relay\n{here}\n{room}\n{at}").as_bytes()])?;
        let (status, h) = ws::open(&mut w, &here, &format!("/host?r={room}"), &format!("X-Tazuna: {}.{at}.{}\r\n", b64url(&key.public()), b64url(&sig)))?;
        match (status, ws::header(&h, "x-now").and_then(|t| t.parse::<i64>().ok())) {
            (101, _) => {
                // (`talk` looks whether it lives; on Windows a copy of a connection has limits of its own)
                r.patient()?;
                return Ok((w, r));
            }
            // (this computer's clock is wrong)
            (401, Some(t)) => *skew = t - now() as i64,
            (403, _) => bail!("This relay serves its owner's computers alone, and does not know this one yet: {room}"),
            _ => bail!("the relay said {status}"),
        }
    }
    bail!("the relay does not know this computer")
}

/// Carries it all until the connection ends: why it did.
fn talk(mut w: Wire, r: Wire, rx: &Receiver<Post>, back: &Sender<Post>, tx: &Sender<Ev>, next: &Arc<AtomicUsize>, ended: &AtomicBool) -> String {
    // it ended; it said something since it was last asked; another one took its place
    let [over, heard, taken] = [false, true, false].map(|b| Arc::new(AtomicBool::new(b)));
    let hears = {
        let (over, heard, taken, back, tx, next) = (over.clone(), heard.clone(), taken.clone(), back.clone(), tx.clone(), next.clone());
        std::thread::spawn(move || {
            let mut phones: HashMap<u32, (u64, Out)> = HashMap::new();
            let mut r = ws::Reader::new(r, seal::MOST + 5);
            while let Ok(m) = r.next() {
                heard.store(true, Ordering::Relaxed);
                let b = match m {
                    Got::Bytes(b) if b.len() >= 5 => b,
                    Got::Ping(p) => {
                        let _ = back.send(Post::plain(0, Got::Ping(p)));
                        continue;
                    }
                    Got::Close => {
                        taken.store(r.why == 4001, Ordering::Relaxed);
                        break;
                    }
                    _ => continue,
                };
                let (which, kind, data) = (u32::from_be_bytes([b[0], b[1], b[2], b[3]]), b[4], b[5..].to_vec());
                let said = match kind {
                    CODE => Ev::Code(data == b"ok"),
                    GONE => match phones.remove(&which) {
                        Some((id, _)) => Ev::Gone(id),
                        None => continue,
                    },
                    TEXT | BYTES => {
                        let (id, _) = phones.entry(which).or_insert_with(|| {
                            let (id, out) = (next.fetch_add(1, Ordering::Relaxed) as u64, Out::new(back.clone(), which));
                            let _ = tx.send(Ev::Phone(id, out.clone()));
                            (id, out)
                        });
                        Ev::Got(*id, if kind == TEXT { Got::Text(String::from_utf8_lossy(&data).into_owned()) } else { Got::Bytes(data) })
                    }
                    _ => continue,
                };
                if tx.send(said).is_err() {
                    break;
                }
            }
            phones.into_values().for_each(|(id, _)| drop(tx.send(Ev::Gone(id))));
            over.store(true, Ordering::Relaxed);
            let _ = back.send(Post::plain(0, WAKE));
        })
    };
    let (mut asked, mut why) = (Instant::now(), "the connection to the relay broke off");
    loop {
        let post = rx.recv_timeout(if heard.load(Ordering::Relaxed) { EACH } else { ANSWER }.saturating_sub(asked.elapsed()));
        if over.load(Ordering::Relaxed) || ended.load(Ordering::Relaxed) {
            break;
        }
        let frame = match post.as_ref().map(|p| (p.which, &p.what)) {
            Err(RecvTimeoutError::Timeout) if !heard.load(Ordering::Relaxed) => break,
            Err(RecvTimeoutError::Timeout) if asked.elapsed() < EACH => continue,
            Err(RecvTimeoutError::Timeout) => {
                heard.store(false, Ordering::Relaxed);
                asked = Instant::now();
                ws::text("ping", true)
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Ok((0, Got::Text(start))) => packet(0, CODE, start.as_bytes()),
            Ok((0, Got::Ping(p))) => ws::pong(p, true),
            Ok((0, Got::Pong)) => {
                why = SLEPT;
                break;
            }
            Ok((0, Got::Close)) => continue,
            Ok((n, Got::Text(t))) => packet(n, TEXT, t.as_bytes()),
            Ok((n, Got::Bytes(b))) => packet(n, BYTES, b),
            Ok((n, Got::Close)) => packet(n, GONE, b""),
            Ok(_) => continue,
        };
        if w.write_all(&frame).is_err() {
            break;
        }
    }
    let _ = w.tcp.shutdown(std::net::Shutdown::Both);
    let _ = hears.join();
    // what was for the phones of this connection goes to none of the next
    while rx.try_recv().is_ok() {}
    if taken.load(Ordering::Relaxed) { TAKEN } else { why }.into()
}

fn packet(which: u32, kind: u8, data: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(data.len() + 5);
    b.extend(which.to_be_bytes());
    b.push(kind);
    b.extend(data);
    ws::bytes(&b, true)
}

/// One side of a connection, with TLS or (on this computer, while it is worked on) without: one thread reads and another
/// writes, and neither waits for the other.
pub struct Wire {
    tcp: TcpStream,
    tls: Option<Arc<Mutex<ClientConnection>>>,
    plain: VecDeque<u8>,
}

/// A connection to `uri`, to write on and to read on.
pub(crate) fn dial(uri: &Uri) -> Result<(Wire, Wire)> {
    let host = uri.host().context("no host")?.to_string();
    let safe = uri.scheme_str() == Some("https");
    let near = matches!(host.as_str(), "127.0.0.1" | "localhost");
    ensure!(safe || near, "the address has to begin with https://");
    let port = uri.port_u16().unwrap_or(if safe { 443 } else { 80 });
    let proxy = ureq::Proxy::try_from_env().filter(|p| !near && p.protocol() == ureq::ProxyProtocol::Http && !p.is_no_proxy(uri));
    let mut tcp = match &proxy {
        Some(p) => reach(p.host(), p.port())?,
        None => reach(&host, port)?,
    };
    tcp.set_nodelay(true)?;
    tcp.set_read_timeout(Some(ANSWER))?;
    tcp.set_write_timeout(Some(Duration::from_secs(20)))?;
    if let Some(p) = &proxy {
        let who = p.username().map(|u| format!("Proxy-Authorization: Basic {}\r\n", base64(format!("{u}:{}", p.password().unwrap_or_default()).as_bytes()))).unwrap_or_default();
        write!(tcp, "CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n{who}\r\n")?;
        let (first, _) = ws::head(&mut tcp)?;
        ensure!(first.split(' ').nth(1) == Some("200"), "the proxy said {first:?}");
    }
    let tls = if safe {
        let mut c = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions()?
            .with_root_certificates(rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() }).with_no_client_auth();
        c.alpn_protocols = vec![b"http/1.1".to_vec()];
        let mut c = ClientConnection::new(Arc::new(c), ServerName::try_from(host).context("no host name")?)?;
        while c.is_handshaking() {
            c.complete_io(&mut tcp)?;
        }
        Some(Arc::new(Mutex::new(c)))
    } else {
        None
    };
    let other = Wire { tcp: tcp.try_clone()?, tls: tls.clone(), plain: VecDeque::new() };
    Ok((Wire { tcp, tls, plain: VecDeque::new() }, other))
}

impl Wire {
    /// Reads wait for as long as it takes (`dial` lets an answer take 8 seconds).
    pub(crate) fn patient(&self) -> Result<()> {
        Ok(self.tcp.set_read_timeout(None)?)
    }

    /// Ends the connection for both sides: who reads from it reads no more.
    pub(crate) fn end(&self) {
        let _ = self.tcp.shutdown(std::net::Shutdown::Both);
    }
}

fn reach(host: &str, port: u16) -> Result<TcpStream> {
    let mut why = None;
    for a in (host, port).to_socket_addrs().with_context(|| format!("{host} is not found"))? {
        match TcpStream::connect_timeout(&a, Duration::from_secs(6)) {
            Ok(s) => return Ok(s),
            Err(e) => why = Some(e),
        }
    }
    Err(why.map_or_else(|| anyhow::anyhow!("{host} is not found"), |e| anyhow::anyhow!("{host} does not answer: {e}")))
}

fn sent(c: &mut ClientConnection, tcp: &mut TcpStream) -> std::io::Result<()> {
    while c.wants_write() {
        c.write_tls(tcp)?;
    }
    Ok(())
}

impl Write for Wire {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let Some(c) = &self.tls else { return self.tcp.write(b) };
        let mut c = c.lock().unwrap_or_else(PoisonError::into_inner);
        let n = c.writer().write(b)?;
        sent(&mut c, &mut self.tcp)?;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.tcp.flush()
    }
}

impl Read for Wire {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let Some(tls) = &self.tls else { return self.tcp.read(b) };
        let mut raw = [0; 16 << 10];
        let mut came: &[u8] = &[];
        // (first what is opened already: some may have come with the handshake)
        while self.plain.is_empty() {
            {
                let mut c = tls.lock().unwrap_or_else(PoisonError::into_inner);
                loop {
                    if !unsealed(&mut c, &mut self.plain)? {
                        return Ok(0);
                    }
                    if came.is_empty() {
                        break;
                    }
                    c.read_tls(&mut came)?;
                    c.process_new_packets().map_err(std::io::Error::other)?;
                }
                sent(&mut c, &mut self.tcp)?;
            }
            if self.plain.is_empty() {
                // (without the lock: the other side writes meanwhile)
                let n = self.tcp.read(&mut raw)?;
                if n == 0 {
                    return Ok(0);
                }
                came = &raw[..n];
            }
        }
        self.plain.read(b)
    }
}

/// What came and is opened goes to `plain`. False: the other side said that it is the end.
fn unsealed(c: &mut ClientConnection, plain: &mut VecDeque<u8>) -> std::io::Result<bool> {
    let mut b = [0; 16 << 10];
    loop {
        match c.reader().read(&mut b) {
            Ok(0) => return Ok(!plain.is_empty()),
            Ok(n) => plain.extend(&b[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(true),
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A relay that answers `answers` one after another, and what was asked of it.
    fn stand_in(answers: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        (url, std::thread::spawn(move || answers.into_iter().map(|a| {
            let (mut s, _) = l.accept().unwrap();
            let (first, h) = ws::head(&mut s).unwrap();
            let a = a.replace("KEY", &ws::accept(ws::header(&h, "sec-websocket-key").unwrap()));
            s.write_all(a.as_bytes()).unwrap();
            format!("{first} {}", ws::header(&h, "x-tazuna").unwrap())
        }).collect()))
    }

    #[test]
    fn a_wrong_clock_is_asked_for_the_time_once() {
        let key = seal::Key::from(&seal::Key::make().unwrap()).unwrap();
        let open_ = |a: Vec<String>, skew: &mut i64| {
            let (url, asked) = stand_in(a);
            // (its answer is waited for only so long, and then it may be quiet)
            let r = open(&url, &key, skew).map(|(_, r)| assert_eq!(r.tcp.read_timeout().unwrap(), None)).map_err(|e| e.to_string());
            (r, asked.join().unwrap())
        };
        let yes = "HTTP/1.1 101 x\r\nSec-WebSocket-Accept: KEY\r\n\r\n".to_string();
        let at = |a: &str| a.rsplit('.').nth(1).unwrap().parse::<u64>().unwrap();
        let mut skew = 0;
        let (r, asked) = open_(vec![format!("HTTP/1.1 401 x\r\nX-Now: {}\r\n\r\n", now() + 9000), yes.clone()], &mut skew);
        assert!(r.is_ok() && skew.abs_diff(9000) < 3 && at(&asked[1]) - at(&asked[0]) >= 8998, "{r:?} {skew}");
        assert!(asked[0].starts_with(&format!("GET /host?r={} HTTP/1.1 {}.", room(&key), b64url(&key.public()))) && room(&key).len() == 22);
        // it is kept for the next time; one that says no twice is not asked for ever
        assert!(open_(vec![yes], &mut skew).0.is_ok());
        let no = format!("HTTP/1.1 401 x\r\nX-Now: {}\r\n\r\n", now());
        assert!(open_(vec![no.clone(), no], &mut skew).0.is_err());
        assert_eq!(open_(vec!["HTTP/1.1 429 x\r\n\r\n".into()], &mut skew).0, Err("the relay said 429".into()));
        let quiet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (w, r) = dial(&format!("http://{}", quiet.local_addr().unwrap()).parse().unwrap()).unwrap();
        assert_eq!([w, r].map(|x| x.tcp.read_timeout().unwrap()), [Some(ANSWER); 2], "one that takes the call and says nothing");
        assert!(open("http://example.com", &key, &mut skew).is_err_and(|e| e.to_string().contains("https://")), "nothing goes out without TLS");
    }

    /// Over the internet: `cargo test tls_carries -- --ignored`.
    #[test]
    #[ignore]
    fn tls_carries_much_both_ways() {
        let (mut w, mut r) = dial(&"https://www.cloudflare.com".parse().unwrap()).unwrap();
        let pad = "x".repeat(9000);
        for last in [false, true] {
            write!(w, "GET /robots.txt HTTP/1.1\r\nHost: www.cloudflare.com\r\nX-Pad: {pad}\r\n{}\r\n", if last { "Connection: close\r\n" } else { "" }).unwrap();
        }
        let mut b = Vec::new();
        r.read_to_end(&mut b).unwrap();
        let t = String::from_utf8_lossy(&b);
        assert!(t.matches("HTTP/1.1 ").count() >= 2, "{}", &t[..t.len().min(300)]);
    }
}
