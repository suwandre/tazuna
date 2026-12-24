//! WebSocket (RFC 6455), as much of it as the phone needs: the phone's browser opens one to this computer (Tailscale) or to
//! the relay, and this computer opens one to the relay. Text and binary messages, whole or in parts, pings and the close.

use crate::mcp::base64;
use anyhow::{Context, Result, bail, ensure};
use std::io::{Read, Write};

#[derive(Debug, PartialEq, Eq)]
pub enum Got {
    Text(String),
    Bytes(Vec<u8>),
    /// (to be answered with `pong`)
    Ping(Vec<u8>),
    Pong,
    Close,
}

const PONG: u8 = 10;

/// What the server answers to a client's `Sec-WebSocket-Key`.
pub fn accept(key: &str) -> String {
    let mut c = ring::digest::Context::new(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY);
    c.update(key.trim().as_bytes());
    c.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    base64(c.finish().as_ref())
}

/// One frame. `client`: a client's are masked.
fn frame(op: u8, data: &[u8], client: bool) -> Vec<u8> {
    let mut b = Vec::with_capacity(data.len() + 14);
    b.push(0x80 | op);
    let m = (client as u8) << 7;
    match data.len() {
        n @ 0..126 => b.push(m | n as u8),
        n @ 126..0x1_0000 => {
            b.push(m | 126);
            b.extend((n as u16).to_be_bytes());
        }
        n => {
            b.push(m | 127);
            b.extend((n as u64).to_be_bytes());
        }
    }
    if client {
        let mask = super::seal::random::<4>();
        b.extend(mask);
        b.extend(data.iter().zip(mask.iter().cycle()).map(|(d, m)| d ^ m));
    } else {
        b.extend(data);
    }
    b
}

pub fn text(t: &str, client: bool) -> Vec<u8> {
    frame(1, t.as_bytes(), client)
}

pub fn bytes(b: &[u8], client: bool) -> Vec<u8> {
    frame(2, b, client)
}

pub fn ping(client: bool) -> Vec<u8> {
    frame(9, b"", client)
}

pub fn pong(b: &[u8], client: bool) -> Vec<u8> {
    frame(PONG, b, client)
}

pub fn close(client: bool) -> Vec<u8> {
    frame(8, &1000u16.to_be_bytes(), client)
}

/// Reads messages of `most` bytes at most.
pub struct Reader<R> {
    r: R,
    /// The longest message there may be.
    pub most: usize,
    /// The parts of a message so far (pings may come between them).
    parts: Option<(u8, Vec<u8>)>,
    /// Why the other side closed it, as a number (0: it did not say).
    pub why: u16,
}

impl<R: Read> Reader<R> {
    pub fn new(r: R, most: usize) -> Self {
        Self { r, most, parts: None, why: 0 }
    }

    pub fn next(&mut self) -> Result<Got> {
        loop {
            let mut h = [0; 2];
            self.r.read_exact(&mut h)?;
            let (last, op) = (h[0] & 0x80 != 0, h[0] & 15);
            ensure!(h[0] & 0x70 == 0, "an extension nobody asked for");
            let len = match h[1] & 127 {
                126 => self.number::<2>()?,
                127 => self.number::<8>()?,
                n => n as u64,
            };
            let so_far = self.parts.as_ref().map_or(0, |p| p.1.len());
            ensure!(len <= (self.most - so_far.min(self.most)) as u64, "a message is too long");
            ensure!(op < 8 || (last && len < 126), "a control frame is too long");
            let mut mask = [0; 4];
            if h[1] & 128 != 0 {
                self.r.read_exact(&mut mask)?;
            }
            // (as it comes, not at once: a frame can say it is long and never send it)
            let mut data = Vec::new();
            (&mut self.r).take(len).read_to_end(&mut data)?;
            ensure!(data.len() as u64 == len, "the connection broke off");
            data.iter_mut().zip(mask.iter().cycle()).for_each(|(d, m)| *d ^= m);
            let (op, data) = match (op, self.parts.take()) {
                (8, _) => {
                    self.why = data.first_chunk().map_or(0, |c| u16::from_be_bytes(*c));
                    return Ok(Got::Close);
                }
                (9, parts) => {
                    self.parts = parts;
                    return Ok(Got::Ping(data));
                }
                (PONG, parts) => {
                    self.parts = parts;
                    return Ok(Got::Pong);
                }
                (0, Some((op, mut all))) => {
                    all.extend(data);
                    (op, all)
                }
                (1 | 2, None) => (op, data),
                _ => bail!("frames out of order"),
            };
            if !last {
                self.parts = Some((op, data));
                continue;
            }
            return Ok(if op == 1 { Got::Text(String::from_utf8(data).context("text that is none")?) } else { Got::Bytes(data) });
        }
    }

    fn number<const N: usize>(&mut self) -> Result<u64> {
        let mut b = [0; N];
        self.r.read_exact(&mut b)?;
        Ok(b.iter().fold(0, |n, x| n << 8 | *x as u64))
    }
}

/// The head of an HTTP message: its first line and its headers (names in small letters), 16 KB at most.
pub fn head(r: &mut impl Read) -> Result<(String, Vec<(String, String)>)> {
    let mut b = Vec::new();
    let mut one = [0];
    while !b.ends_with(b"\r\n\r\n") {
        ensure!(b.len() < 16 << 10, "the request's head is too long");
        r.read_exact(&mut one)?;
        b.push(one[0]);
    }
    let text = String::from_utf8_lossy(&b);
    let mut lines = text.split("\r\n");
    let first = lines.next().unwrap_or_default().to_string();
    Ok((first, lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect()))
}

pub fn header<'a>(h: &'a [(String, String)], k: &str) -> Option<&'a str> {
    h.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

/// Opens one as a client on a connection to `host`, `more` its own header lines: the answer's status (101: it is open) and
/// headers.
pub fn open(s: &mut (impl Read + Write), host: &str, path: &str, more: &str) -> Result<(u16, Vec<(String, String)>)> {
    let key = base64(&super::seal::random::<16>());
    let ask = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n{more}\r\n");
    s.write_all(ask.as_bytes())?;
    s.flush()?;
    let (first, h) = head(s)?;
    let status = first.split(' ').nth(1).and_then(|c| c.parse().ok()).with_context(|| format!("{host} said {first:?}"))?;
    ensure!(status != 101 || header(&h, "sec-websocket-accept") == Some(&accept(&key)), "{host} is no WebSocket server");
    Ok((status, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_of_the_standard_is_answered_as_there() {
        assert_eq!(accept("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn messages_of_every_length_come_as_they_went() {
        for client in [false, true] {
            for n in [0, 1, 125, 126, 65_535, 65_536, 100_000] {
                let b = vec![b'x'; n];
                let mut wire = bytes(&b, client);
                wire.extend(text("ü", client));
                let mut r = Reader::new(&wire[..], 100_000);
                assert_eq!((r.next().unwrap(), r.next().unwrap()), (Got::Bytes(b), Got::Text("ü".into())));
                assert!(r.next().is_err(), "nothing more");
            }
        }
        // the masked "Hello" of the standard
        let mut r = Reader::new(&[0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58][..], 9);
        assert_eq!(r.next().unwrap(), Got::Text("Hello".into()));
    }

    #[test]
    fn a_message_in_parts_with_a_ping_between_is_one() {
        let mut r = Reader::new(&[1, 3, b'H', b'e', b'l', 0x89, 0, 0x80, 2, b'l', b'o', 0x88, 0][..], 99);
        assert_eq!([r.next().unwrap(), r.next().unwrap(), r.next().unwrap()], [Got::Ping(vec![]), Got::Text("Hello".into()), Got::Close]);
    }

    #[test]
    fn what_is_too_long_or_out_of_order_ends_it() {
        let bad = |b: &[u8]| Reader::new(b, 100).next().is_err();
        assert!(bad(&bytes(&[0; 101], false)) && !bad(&bytes(&[0; 100], false)));
        assert!(bad(&[0x82, 127, 255, 255, 255, 255, 255, 255, 255, 255]), "a length nobody sends");
        assert!(bad(&[0x80, 1, b'x']), "a part of nothing");
        assert!(bad(&[1, 1, b'x', 0x81, 1, b'y']), "a new one inside another");
        assert!(bad(&[0xC1, 1, b'x']), "compressed, never agreed on");
        assert!(bad(&[0x82, 5, b'x']), "broken off");
        // parts that add up to too much
        let mut parts = vec![2, 60];
        parts.extend([0; 60]);
        parts.extend([0x80, 60]);
        parts.extend([0; 60]);
        assert!(bad(&parts));
    }
}
