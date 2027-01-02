//! What goes between this computer and a paired phone, sealed so that nothing in between (the relay, a proxy) can read or
//! change it. Both sides have a signing key of their own (ECDSA P-256; the phone's cannot be taken out of its browser) and
//! make a fresh pair for each connection (ECDH P-256), so a key that leaks later opens nothing recorded before. Only what
//! every phone's browser has built in (WebCrypto) and `ring` here. The phone's side: desktop/phone/seal.ts.
//!
//! A connection:    phone: {v, dev, e}      host: {e, s}         phone: {s}
//! Pairing:         phone: {v, pair, c}     host: {h, e, m?}     phone: {d, e, r, name, m, s}     host: {s, m}
//!
//! `T` is a hash of both identities and both fresh keys; each side signs it, so neither can be talked into another
//! conversation. In pairing the phone first sends `c`, a hash of what it will reveal: whoever sits in between has to choose
//! its own keys before it sees the other side's, and has one guess at the number both screens show (one in a million) for each
//! first word that this side answers. So whoever calls `meet` says how many it answers before the code is used up.

use crate::{mcpc::b64url, oauth::unb64url};
use anyhow::{Context, Result, bail, ensure};
use ring::{aead, agreement, digest, hkdf, hmac, rand, signature};
use ring::signature::KeyPair;
use serde_json::{Value, json};

/// A P-256 public key, uncompressed.
const POINT: usize = 65;
/// Sizes are rounded up to this: a relay that sees how long each packet is could otherwise guess at words as they stream.
const STEP: usize = 256;
/// Below it, deflate saves nothing.
const SMALL: usize = 600;
/// The largest message a phone may send (a photo, as text).
pub const MOST: usize = 24 << 20;

fn rng() -> rand::SystemRandom {
    rand::SystemRandom::new()
}

pub fn random<const N: usize>() -> [u8; N] {
    rand::generate(&rng()).ok().map(rand::Random::expose).expect("the system has no random numbers")
}

/// A code to type: 8 letters and digits, none of which looks like another.
pub fn code() -> String {
    const SET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    random::<8>().iter().map(|b| SET[(b % 32) as usize] as char).collect()
}

fn sha(parts: &[&[u8]]) -> [u8; 32] {
    let mut c = digest::Context::new(&digest::SHA256);
    parts.iter().for_each(|p| c.update(p));
    c.finish().as_ref().try_into().unwrap_or_default()
}

fn field(v: &Value, k: &str) -> Result<Vec<u8>> {
    unb64url(v[k].as_str().with_context(|| format!("no {k}"))?)
}

fn point(v: &Value, k: &str) -> Result<[u8; POINT]> {
    field(v, k)?.try_into().ok().with_context(|| format!("{k} is not a key"))
}

/// This computer's own signing key.
pub struct Key(signature::EcdsaKeyPair);

impl Key {
    /// A new one, as it is kept.
    pub fn make() -> Result<Vec<u8>> {
        let k = signature::EcdsaKeyPair::generate_pkcs8(&signature::ECDSA_P256_SHA256_FIXED_SIGNING, &rng());
        Ok(k.ok().context("no key could be made")?.as_ref().to_vec())
    }

    pub fn from(kept: &[u8]) -> Result<Self> {
        signature::EcdsaKeyPair::from_pkcs8(&signature::ECDSA_P256_SHA256_FIXED_SIGNING, kept, &rng()).map(Self).ok().context("the kept key cannot be read")
    }

    pub fn public(&self) -> [u8; POINT] {
        self.0.public_key().as_ref().try_into().unwrap_or([0; POINT])
    }

    pub fn sign(&self, parts: &[&[u8]]) -> Result<Vec<u8>> {
        self.0.sign(&rng(), &parts.concat()).map(|s| s.as_ref().to_vec()).ok().context("not signed")
    }
}

fn signed(public: &[u8], parts: &[&[u8]], sig: &[u8]) -> Result<()> {
    signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, public).verify(&parts.concat(), sig).ok().context("a signature does not fit")
}

/// A fresh key pair, used once.
pub struct Fresh(agreement::EphemeralPrivateKey, [u8; POINT]);

impl Fresh {
    pub fn new() -> Result<Self> {
        let k = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng()).ok().context("no key could be made")?;
        let p = k.compute_public_key().ok().and_then(|p| p.as_ref().try_into().ok()).context("no key could be made")?;
        Ok(Self(k, p))
    }

    pub fn public(&self) -> &[u8; POINT] {
        &self.1
    }

    /// The secret both sides come to, through `f`.
    pub fn with<R>(self, theirs: &[u8], f: impl FnOnce(&[u8]) -> R) -> Result<R> {
        agreement::agree_ephemeral(self.0, &agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, theirs), f).ok().context("not a key")
    }
}

/// `N` bytes for `info` from a secret.
pub fn derive<const N: usize>(salt: &[u8], secret: &[u8], info: &[u8]) -> [u8; N] {
    struct Len(usize);
    impl hkdf::KeyType for Len {
        fn len(&self) -> usize {
            self.0
        }
    }
    let mut out = [0; N];
    let done = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(secret).expand(&[info], Len(N)).and_then(|k| k.fill(&mut out));
    done.expect("a length HKDF can give");
    out
}

/// One direction's key, and how many packets went: each has its own number, so one left out, doubled or moved does not open.
struct Way(aead::LessSafeKey, u64);

impl Way {
    fn new(key: [u8; 32]) -> Self {
        Self(aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, &key).expect("32 bytes")), 0)
    }

    fn number(&mut self) -> aead::Nonce {
        let mut n = [0; 12];
        n[4..].copy_from_slice(&self.1.to_be_bytes());
        self.1 += 1;
        aead::Nonce::assume_unique_for_key(n)
    }
}

/// Seals what goes to the phone.
pub struct Seal(Way);
/// Opens what comes from it.
pub struct Open(Way);

/// A text as it goes into a packet: whether it is deflated, its length, itself, and zeros up to the next `STEP`.
fn packed(text: &[u8]) -> Vec<u8> {
    let small = (text.len() > SMALL).then(|| miniz_oxide::deflate::compress_to_vec(text, 6)).filter(|d| d.len() < text.len());
    let data = small.as_deref().unwrap_or(text);
    let mut b = Vec::with_capacity(data.len() + 5 + STEP + 16);
    b.push(small.is_some() as u8);
    b.extend((data.len() as u32).to_be_bytes());
    b.extend(data);
    b.resize((b.len() + 16).next_multiple_of(STEP) - 16, 0);
    b
}

fn unpacked(p: &[u8]) -> Result<Vec<u8>> {
    ensure!(p.len() >= 5, "a packet is cut");
    let len = u32::from_be_bytes([p[1], p[2], p[3], p[4]]) as usize;
    let data = p.get(5..5 + len).context("a packet is cut")?;
    match p[0] {
        0 => Ok(data.to_vec()),
        1 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, MOST).ok().context("a packet does not unpack"),
        _ => bail!("a packet of a newer tazuna"),
    }
}

impl Seal {
    pub fn seal(&mut self, text: &[u8]) -> Vec<u8> {
        let mut b = packed(text);
        let n = self.0.number();
        self.0.0.seal_in_place_append_tag(n, aead::Aad::empty(), &mut b).expect("a message under 64 GB");
        b
    }
}

impl Open {
    pub fn open(&mut self, mut b: Vec<u8>) -> Result<Vec<u8>> {
        let n = self.0.number();
        unpacked(self.0.0.open_in_place(n, aead::Aad::empty(), &mut b).ok().context("a packet does not open")?)
    }
}

/// Something that is kept sealed (sync/): under `key`, for the place `at` alone. A random number, then the packet.
pub fn lock(key: &[u8; 32], at: &str, text: &[u8]) -> Vec<u8> {
    let (n, mut b) = (random::<12>(), packed(text));
    let k = Way::new(*key).0;
    k.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(n), aead::Aad::from(at.as_bytes()), &mut b).expect("a message under 64 GB");
    [&n[..], &b].concat()
}

pub fn unlock(key: &[u8; 32], at: &str, sealed: &[u8]) -> Result<Vec<u8>> {
    let (n, b) = sealed.split_first_chunk::<12>().context("a record is cut")?;
    let mut b = b.to_vec();
    unpacked(Way::new(*key).0.open_in_place(aead::Nonce::assume_unique_for_key(*n), aead::Aad::from(at.as_bytes()), &mut b).ok().context("a record does not open")?)
}

/// The two directions of a connection whose fresh keys came to `secret`: (host to phone, phone to host).
fn ways(t: &[u8; 32], secret: &[u8]) -> ([u8; 32], [u8; 32]) {
    (derive(t, secret, b"tazuna host to phone"), derive(t, secret, b"tazuna phone to host"))
}

/// A paired phone's hello was answered: what its last word has to fit.
pub struct Greeted {
    t: [u8; 32],
    device: Vec<u8>,
    keys: ([u8; 32], [u8; 32]),
}

/// A paired phone's first word `m`, `device` its key as paired: the answer.
pub fn greet(host: &Key, device: &[u8], m: &Value) -> Result<(Value, Greeted)> {
    let (theirs, mine) = (point(m, "e")?, Fresh::new()?);
    let t = sha(&[b"tazuna phone 1", &host.public(), device, &theirs, mine.public()]);
    let answer = json!({"e": b64url(mine.public()), "s": b64url(&host.sign(&[b"host", &t])?)});
    let keys = mine.with(&theirs, |z| ways(&t, z))?;
    Ok((answer, Greeted { t, device: device.to_vec(), keys }))
}

impl Greeted {
    /// Its last word: it is the phone that was paired.
    pub fn done(self, m: &Value) -> Result<(Seal, Open)> {
        signed(&self.device, &[b"phone", &self.t], &field(m, "s")?)?;
        Ok((Seal(Way::new(self.keys.0)), Open(Way::new(self.keys.1))))
    }
}

/// A phone that is being paired: its promise `c`, and this side's fresh key.
pub struct Meeting {
    promise: Vec<u8>,
    mine: Fresh,
}

/// What pairing came to: the phone's key and name, and the number both screens show.
#[derive(Debug, PartialEq)]
pub struct Met {
    pub device: Vec<u8>,
    pub name: String,
    pub number: String,
}

pub fn mac(secret: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, secret), &parts.concat()).as_ref().to_vec()
}

/// Whether `m` is what `secret` makes of `parts`, in the same time whatever it is.
pub fn mac_fits(secret: &[u8], parts: &[&[u8]], m: &[u8]) -> bool {
    hmac::verify(&hmac::Key::new(hmac::HMAC_SHA256, secret), &parts.concat(), m).is_ok()
}

/// The first word of a phone to be paired: the answer.
pub fn meet(host: &Key, m: &Value) -> Result<(Value, Meeting)> {
    let promise = field(m, "c")?;
    let mine = Fresh::new()?;
    Ok((json!({"h": b64url(&host.public()), "e": b64url(mine.public())}), Meeting { promise, mine }))
}

/// The number for `t`, as both screens show it: "471 920".
fn number(t: &[u8; 32]) -> String {
    let n = u64::from_be_bytes(derive(t, b"", b"tazuna number")) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

impl Meeting {
    /// What the phone promised, and that it knows `secret` (the code's): the answer, the two directions and who it is.
    pub fn done(self, host: &Key, secret: &[u8], m: &Value) -> Result<(Value, Seal, Open, Met)> {
        let (device, theirs, r) = (point(m, "d")?, point(m, "e")?, field(m, "r")?);
        ensure!(sha(&[b"tazuna promise", &device, &theirs, &r])[..] == self.promise[..], "the phone changed its keys");
        let t = sha(&[b"tazuna pair 1", &host.public(), &device, &theirs, self.mine.public(), &sha(&[&r])]);
        ensure!(mac_fits(secret, &[b"phone", &t], &field(m, "m")?), "the code is not the one shown here");
        signed(&device, &[b"phone", &t], &field(m, "s")?)?;
        let answer = json!({"s": b64url(&host.sign(&[b"host", &t])?), "m": b64url(&mac(secret, &[b"host", &t]))});
        let (out, back) = self.mine.with(&theirs, |z| ways(&t, z))?;
        let name = crate::session::shown(m["name"].as_str().unwrap_or_default(), 40);
        let name = if name.trim().is_empty() { "Phone".into() } else { name.trim().to_string() };
        Ok((answer, Seal(Way::new(out)), Open(Way::new(back)), Met { device: device.to_vec(), name, number: number(&t) }))
    }
}

/// The side that calls: another of the user's computers (far.rs), and in the tests a phone (which itself runs
/// desktop/phone/seal.ts).
pub mod phone {
    use super::*;

    /// The first word to a computer that knows this one, and the keys of this connection.
    pub struct Hello(pub Value, Fresh);

    pub fn hello(id: &str) -> Result<Hello> {
        let f = Fresh::new()?;
        Ok(Hello(json!({"v": 1, "dev": id, "e": b64url(f.public())}), f))
    }

    impl Hello {
        /// What `host` answered: the last word, and the two directions.
        pub fn done(self, me: &Key, host: &[u8], m: &Value) -> Result<(Value, Seal, Open)> {
            let theirs = point(m, "e")?;
            let t = sha(&[b"tazuna phone 1", host, &me.public(), self.1.public(), &theirs]);
            signed(host, &[b"host", &t], &field(m, "s")?)?;
            let last = json!({"s": b64url(&me.sign(&[b"phone", &t])?)});
            let (back, out) = self.1.with(&theirs, |z| ways(&t, z))?;
            Ok((last, Seal(Way::new(out)), Open(Way::new(back))))
        }
    }

    /// The first word to one that does not know it yet: a promise of its keys.
    pub struct Asking(pub Value, Fresh, [u8; 16]);

    pub fn ask(me: &Key) -> Result<Asking> {
        let (f, r) = (Fresh::new()?, random::<16>());
        Ok(Asking(json!({"v": 1, "pair": true, "c": b64url(&sha(&[b"tazuna promise", &me.public(), f.public(), &r]))}), f, r))
    }

    pub struct Asked {
        t: [u8; 32],
        host: Vec<u8>,
        /// The number both screens show.
        pub number: String,
        seal: Seal,
        open: Open,
    }

    impl Asking {
        /// What it promised, and that it knows `secret`.
        pub fn tell(self, me: &Key, secret: &[u8], name: &str, m: &Value) -> Result<(Value, Asked)> {
            let (host, theirs) = (point(m, "h")?, point(m, "e")?);
            let t = sha(&[b"tazuna pair 1", &host, &me.public(), self.1.public(), &theirs, &sha(&[&self.2])]);
            let word = json!({"d": b64url(&me.public()), "e": b64url(self.1.public()), "r": b64url(&self.2), "name": name,
                "m": b64url(&mac(secret, &[b"phone", &t])), "s": b64url(&me.sign(&[b"phone", &t])?)});
            let (back, out) = self.1.with(&theirs, |z| ways(&t, z))?;
            Ok((word, Asked { t, host: host.to_vec(), number: number(&t), seal: Seal(Way::new(out)), open: Open(Way::new(back)) }))
        }
    }

    impl Asked {
        /// It knows the secret too: its key, and the two directions.
        pub fn done(self, secret: &[u8], m: &Value) -> Result<(Vec<u8>, Seal, Open)> {
            ensure!(mac_fits(secret, &[b"host", &self.t], &field(m, "m")?), "not the computer that showed the code");
            signed(&self.host, &[b"host", &self.t], &field(m, "s")?)?;
            Ok((self.host, self.seal, self.open))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Key {
        Key::from(&Key::make().unwrap()).unwrap()
    }

    #[test]
    fn a_paired_phone_and_the_computer_read_each_other_and_nobody_else_does() {
        let (host, me, other) = (key(), key(), key());
        let connect = |me: &Key, paired: &Key, host_seen: &Key| -> Result<_> {
            let hello = phone::hello("d1").unwrap();
            let (answer, greeted) = greet(&host, &paired.public(), &hello.0)?;
            let (last, seal, open) = hello.done(me, &host_seen.public(), &answer)?;
            let (s, o) = greeted.done(&last)?;
            Ok((s, o, seal, open))
        };
        let (mut s, mut o, mut seal, mut open) = connect(&me, &me, &host).unwrap();
        let long = "a line of a reply, ".repeat(400);
        for text in ["", "x", "{\"op\":\"home\"}", &long, &"ü".repeat(STEP)] {
            let packet = s.seal(text.as_bytes());
            assert_eq!(packet.len() % STEP, 0, "its length says little");
            assert_eq!(open.open(packet).unwrap(), text.as_bytes());
            assert_eq!(o.open(seal.seal(text.as_bytes())).unwrap(), text.as_bytes());
        }
        assert!(s.seal(long.as_bytes()).len() < long.len() / 10, "deflated");
        // another phone, and another computer behind the same address
        assert!(connect(&other, &me, &host).is_err());
        assert!(connect(&me, &me, &other).is_err());
    }

    #[test]
    fn a_packet_changed_doubled_or_left_out_does_not_open() {
        let (host, me) = (key(), key());
        let hello = phone::hello("d1").unwrap();
        let (answer, greeted) = greet(&host, &me.public(), &hello.0).unwrap();
        let (last, mut seal, _) = hello.done(&me, &host.public(), &answer).unwrap();
        let first = seal.seal(b"1");
        let second = seal.seal(b"2");
        let open = |packets: &[&Vec<u8>]| {
            let mut w = Way::new(greeted.keys.1);
            w.1 = 0;
            let mut o = Open(w);
            packets.iter().map(|p| o.open((*p).clone()).is_ok()).collect::<Vec<_>>()
        };
        assert_eq!(open(&[&first, &second]), [true, true]);
        assert_eq!(open(&[&second]), [false]);
        assert_eq!(open(&[&first, &first]), [true, false]);
        let mut bent = first.clone();
        bent[7] ^= 1;
        assert_eq!(open(&[&bent]), [false]);
        assert!(signed(&me.public(), &[b"phone", &greeted.t], &field(&last, "s").unwrap()).is_ok());
    }

    #[test]
    fn pairing_needs_the_code_and_shows_one_number_on_both_screens() {
        let (host, me, secret) = (key(), key(), random::<16>());
        let pair = |theirs: &[u8]| -> Result<_> {
            let asking = phone::ask(&me).unwrap();
            let (answer, meeting) = meet(&host, &asking.0)?;
            let (word, asked) = asking.tell(&me, theirs, "My iPhone\u{1b}[2J", &answer)?;
            let (answer, mut s, _, met) = meeting.done(&host, &secret, &word)?;
            let shown = asked.number.clone();
            let (h, _, mut open) = asked.done(theirs, &answer)?;
            assert_eq!(open.open(s.seal(b"hi"))?, b"hi");
            Ok((h, shown, met))
        };
        let (h, shown, met) = pair(&secret).unwrap();
        assert_eq!((h, &shown, &met.device), (host.public().to_vec(), &met.number, &me.public().to_vec()));
        assert!(shown.len() == 7 && !met.name.contains('\u{1b}') && met.name.starts_with("My iPhone"), "{shown} {}", met.name);
        assert!(pair(&random::<16>()).unwrap_err().to_string().contains("code"));
    }

    /// One in between who knows the code (a short typed one can be worked out): it pairs with both, and the numbers differ;
    /// and a phone's keys chosen after it saw the computer's are refused.
    #[test]
    fn one_in_between_shows_two_numbers() {
        let (host, me, bad, secret) = (key(), key(), key(), b"K7QF2M9X");
        let asking = phone::ask(&me).unwrap();
        let (fake_answer, fake) = meet(&bad, &asking.0).unwrap();
        let (word, asked) = asking.tell(&me, secret, "iPhone", &fake_answer).unwrap();
        fake.done(&bad, secret, &word).unwrap();
        let theirs = phone::ask(&bad).unwrap();
        let (answer, meeting) = meet(&host, &theirs.0).unwrap();
        let (word, _) = theirs.tell(&bad, secret, "iPhone", &answer).unwrap();
        assert_ne!(meeting.done(&host, secret, &word).unwrap().3.number, asked.number);
        let (promised, later) = (phone::ask(&bad).unwrap(), phone::ask(&bad).unwrap());
        let (answer, meeting) = meet(&host, &promised.0).unwrap();
        let (word, _) = later.tell(&bad, secret, "iPhone", &answer).unwrap();
        assert!(meeting.done(&host, secret, &word).err().unwrap().to_string().contains("changed its keys"));
    }
}
