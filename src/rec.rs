//! The recordings on disk. A conversation is written to `X.jsonl` as it happens. Once it is a week old it is packed into
//! `X.jsonl.gz`, about a fifth of the size, and read from there: everything that opens a recording opens it here by the
//! name it always had, so nothing else knows which of the two is there. Nothing is lost: it is the same file byte for byte,
//! any `gzip -d` gives it back, and a plain file that is there is always the one that is read.
//!
//! A recording is the one full copy of a conversation (claude's own go after 30 days), so the original is removed only when
//! the packed file is on the disk, was read back and is the same, and the original has not changed meanwhile. Whatever ends
//! the work halfway (a crash, a full disk) leaves the original as it was.

use crate::models::{Inflate, gz_data};
use miniz_oxide::{DataFormat, MZFlush, MZStatus, deflate::core::CompressorOxide, deflate::stream::deflate};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// `X.jsonl.gz` for `X.jsonl`.
fn packed(path: &Path) -> PathBuf {
    with(path, ".gz")
}

fn with(path: &Path, end: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(end);
    p.into()
}

/// The recording's file, and whether it is the packed one.
fn find(path: &Path) -> io::Result<(File, bool)> {
    if path.extension().is_some_and(|e| e == "gz") {
        return Ok((File::open(path)?, true));
    }
    match File::open(path) {
        // (the packed file is there before the plain one goes, so one of the two is always found)
        Err(e) if e.kind() == io::ErrorKind::NotFound => File::open(packed(path)).map(|f| (f, true)).map_err(|_| e),
        f => Ok((f?, false)),
    }
}

/// A recording to read through, a piece at a time.
pub fn open(path: &Path) -> io::Result<Box<dyn BufRead>> {
    let (file, gz) = find(path)?;
    Ok(if gz { Box::new(unpacked(file)?) } else { Box::new(BufReader::with_capacity(1 << 16, file)) })
}

/// What a gzip file holds, a piece at a time.
fn unpacked(file: File) -> io::Result<impl BufRead> {
    let mut from = BufReader::with_capacity(1 << 16, file);
    let head = from.fill_buf()?;
    let skip = head.len() - gz_data(head).ok_or_else(|| io::Error::other("not a gzip file"))?.len();
    from.consume(skip);
    Ok(BufReader::with_capacity(1 << 16, Inflate::new(from)))
}

/// A whole recording. A line cut off inside a letter (a full disk) costs that line alone.
pub fn read(path: &Path) -> io::Result<String> {
    let mut bytes = Vec::with_capacity(size(path) as usize);
    open(path)?.read_to_end(&mut bytes)?;
    Ok(String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

/// A recording's length as it was written, packed or not (0: there is none), and when it was last written to.
pub fn stat(path: &Path) -> Option<(u64, SystemTime)> {
    let (mut file, gz) = find(path).ok()?;
    let m = file.metadata().ok()?;
    let len = if gz { trailer(&mut file).ok()?.1.into() } else { m.len() };
    Some((len, m.modified().ok()?))
}

pub fn size(path: &Path) -> u64 {
    stat(path).map_or(0, |s| s.0)
}

/// A gzip file's last eight bytes: the checksum and the length of what it holds.
fn trailer(file: &mut File) -> io::Result<(u32, u32)> {
    let mut b = [0; 8];
    file.seek(SeekFrom::End(-8))?;
    file.read_exact(&mut b)?;
    let n = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    Ok((n(0), n(4)))
}

// ---------------------------------------------------------------- packing

/// Left as they are: what may still be read often or written to, and what is too small to matter (of 6,126 recordings the
/// 5,274 under 64 KB were 38 of 2,098 MB, 2026-12-23).
const AGE: Duration = Duration::from_secs(7 * 86_400);
const SMALL: u64 = 64 << 10;

/// What a run did: the recordings packed, their size before and after.
#[derive(Debug, Default, PartialEq)]
struct Done {
    files: usize,
    before: u64,
    after: u64,
}

/// Once a day, as a session starts: the week-old recordings packed by a process of its own, which gives way to all others
/// and goes on when this one ends. TAZUNA_PACK=0 keeps them as they are.
pub fn pack_later() {
    if cfg!(test) || std::env::var("TAZUNA_PACK").is_ok_and(|v| v == "0") {
        return;
    }
    let Some(mark) = mark() else { return };
    if std::fs::metadata(&mark).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 86_400)) {
        return;
    }
    // marked before it starts: one that fails is not started again by the next session, but tomorrow
    let marked = mark.parent().map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| File::options().create(true).append(true).open(&mark)).and_then(|f| f.set_modified(SystemTime::now()));
    if let (Ok(()), Ok(exe)) = (marked, std::env::current_exe()) {
        let null = std::process::Stdio::null;
        let mut c = std::process::Command::new(exe);
        let _ = crate::platform::detach(c.arg("pack-recordings").stdin(null()).stdout(null()).stderr(null())).spawn();
    }
}

/// Its time says when the packing last began, its lock that one is at it.
fn mark() -> Option<PathBuf> {
    Some(crate::platform::home()?.join(".cache/tazuna/packed"))
}

/// `tazuna pack-recordings`: now, whenever it last ran.
pub fn pack_now() -> anyhow::Result<()> {
    crate::platform::give_way();
    let mark = mark().ok_or_else(|| anyhow::anyhow!("no home folder"))?;
    if let Some(d) = mark.parent() {
        std::fs::create_dir_all(d)?;
    }
    let lock = File::options().create(true).append(true).open(&mark)?;
    if lock.try_lock().is_err() {
        println!("Another tazuna is packing the recordings now.");
        return Ok(());
    }
    let d = pack_all(&crate::labels::dir()?.join("sessions"), SystemTime::now(), &crate::platform::lives);
    let mb = |n: u64| n as f64 / 1e6;
    println!("{}", if d.files == 0 { "No recordings to pack.".into() } else { format!("Packed {} recording{}: {:.1} MB are now {:.1} MB.", d.files, if d.files == 1 { "" } else { "s" }, mb(d.before), mb(d.after)) });
    Ok(())
}

/// Every recording in `dir` that was last written a week before `now`, by a process that is gone.
fn pack_all(dir: &Path, now: SystemTime, lives: &dyn Fn(u32) -> bool) -> Done {
    let mut done = Done::default();
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.sort();
    for p in files {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with(".jsonl.gz.new") {
            // one that ended halfway (this process holds the lock: nobody is writing it)
            let _ = std::fs::remove_file(&p);
        }
        let Some(stem) = name.strip_suffix(".jsonl") else { continue };
        let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
        let old = m.modified().is_ok_and(|t| now.duration_since(t).is_ok_and(|d| d >= AGE));
        // (its length is kept in 32 bits: 4 GB)
        if !m.is_file() || !old || m.len() < SMALL || m.len() > u64::from(u32::MAX) {
            continue;
        }
        // <second>-<folder>-<process>: a session left open for a week still writes to its own
        if stem.rsplit_once('-').and_then(|(_, pid)| pid.parse().ok()).is_some_and(lives) {
            continue;
        }
        if let Ok(Some(after)) = pack(&p, &m) {
            done = Done { files: done.files + 1, before: done.before + m.len(), after: done.after + after };
        }
    }
    done
}

/// One recording (`was`: as it is now) packed, the plain file gone: its new size. None: left as it was.
fn pack(path: &Path, was: &std::fs::Metadata) -> io::Result<Option<u64>> {
    let (gz, new) = (packed(path), with(path, ".gz.new"));
    let as_it_was = || std::fs::symlink_metadata(path).is_ok_and(|m| m.len() == was.len() && m.modified().ok() == was.modified().ok());
    if std::fs::symlink_metadata(&gz).is_ok() {
        // the packing ended between its last two steps; where they differ, neither is ours to remove
        if !same(path, &gz)? || !as_it_was() {
            return Ok(None);
        }
    } else {
        let made = write_packed(path, &new, was).and_then(|()| same(path, &new)).and_then(|same| {
            let less = std::fs::metadata(&new)?.len() < was.len() / 10 * 9;
            if same && less && as_it_was() { std::fs::rename(&new, &gz).map(|()| true) } else { Ok(false) }
        });
        if !matches!(made, Ok(true)) {
            let _ = std::fs::remove_file(&new);
            return made.map(|_| None);
        }
        // its new name on the disk before the old file goes
        #[cfg(unix)]
        if let Some(d) = path.parent() {
            File::open(d)?.sync_all()?;
        }
    }
    let after = std::fs::metadata(&gz)?.len();
    std::fs::remove_file(path)?;
    Ok(Some(after))
}

/// `path` as a gzip file at `new`, with its time and permissions, on the disk when this returns.
fn write_packed(path: &Path, new: &Path, was: &std::fs::Metadata) -> io::Result<()> {
    let mut from = BufReader::with_capacity(1 << 16, File::open(path)?);
    let mut to = crate::platform::private_file(new, false)?;
    // no name, no time; made on an unknown system
    to.write_all(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff])?;
    let mut c = CompressorOxide::default();
    c.set_format_and_level(DataFormat::Raw, 6);
    let (mut out, mut sum, mut len) = (vec![0; 1 << 16], Crc::new(), 0u32);
    loop {
        let data = from.fill_buf()?;
        let r = deflate(&mut c, data, &mut out, if data.is_empty() { MZFlush::Finish } else { MZFlush::None });
        sum.add(&data[..r.bytes_consumed]);
        len = len.wrapping_add(r.bytes_consumed as u32);
        from.consume(r.bytes_consumed);
        to.write_all(&out[..r.bytes_written])?;
        match r.status {
            Ok(MZStatus::StreamEnd) => break,
            Ok(_) => {}
            Err(e) => return Err(io::Error::other(format!("{e:?}"))),
        }
    }
    to.write_all(&sum.end().to_le_bytes())?;
    to.write_all(&len.to_le_bytes())?;
    to.set_modified(was.modified()?)?;
    to.set_permissions(was.permissions())?;
    to.sync_all()
}

/// Whether the gzip file `gz` holds what `plain` does, byte for byte, and says so at its end.
fn same(plain: &Path, gz: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (BufReader::with_capacity(1 << 16, File::open(plain)?), unpacked(File::open(gz)?)?);
    let (mut sum, mut len) = (Crc::new(), 0u64);
    loop {
        let (x, y) = (a.fill_buf()?, b.fill_buf()?);
        let n = x.len().min(y.len());
        if x[..n] != y[..n] {
            return Ok(false);
        }
        if n == 0 {
            return Ok(x.is_empty() && y.is_empty() && trailer(&mut File::open(gz)?).is_ok_and(|t| (t.0, u64::from(t.1)) == (sum.end(), len)));
        }
        sum.add(&x[..n]);
        len += n as u64;
        a.consume(n);
        b.consume(n);
    }
}

/// The checksum at a gzip file's end (CRC-32).
struct Crc(u32);

static CRC: [u32; 256] = {
    let (mut t, mut i) = ([0; 256], 0);
    while i < 256 {
        let (mut c, mut bit) = (i as u32, 0);
        while bit < 8 {
            c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            bit += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

impl Crc {
    fn new() -> Crc {
        Crc(!0)
    }

    fn add(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |c, b| CRC[((c ^ u32::from(*b)) & 0xff) as usize] ^ (c >> 8));
    }

    fn end(&self) -> u32 {
        !self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let d = std::env::temp_dir().join(format!("tazuna-rec-{name}-{}", std::process::id()));
            std::fs::remove_dir_all(&d).ok();
            std::fs::create_dir_all(&d).unwrap();
            Folder(d)
        }

        /// A file last written `days` ago.
        fn file(&self, name: &str, days: u64, bytes: &[u8]) -> PathBuf {
            let p = self.0.join(name);
            std::fs::write(&p, bytes).unwrap();
            File::options().append(true).open(&p).unwrap().set_modified(now() - Duration::from_secs(days * 86_400)).unwrap();
            p
        }

        fn names(&self) -> Vec<String> {
            let mut l: Vec<_> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            l.sort();
            l
        }

        fn pack(&self) -> Done {
            pack_all(&self.0, now(), &|_| false)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    /// (one moment for a whole test run)
    fn now() -> SystemTime {
        static NOW: std::sync::LazyLock<SystemTime> = std::sync::LazyLock::new(SystemTime::now);
        *NOW
    }

    /// A recording's kind of text, `n` lines of it, no two alike.
    fn lines(n: usize) -> Vec<u8> {
        (0..n).flat_map(|i| format!("{{\"t\":{i},\"e\":{{\"type\":\"assistant\",\"text\":\"Größe {} 日本 {:x}\"}}}}\n", i * 7, i.wrapping_mul(0x9e37_79b9_7f4a_7c15)).into_bytes()).collect()
    }

    /// Bytes no packing makes smaller.
    fn noise(n: usize) -> Vec<u8> {
        let mut x = 0x2545_f491_4f6c_dd1d_u64;
        (0..n).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect()
    }

    #[test]
    fn a_packed_recording_reads_as_it_was_written() {
        let f = Folder::new("same");
        let text = lines(40_000);
        let p = f.file("1766000000-my app-12.jsonl", 8, &text);
        let was = (stat(&p).unwrap(), std::fs::metadata(&p).unwrap().permissions());
        let done = f.pack();
        assert_eq!((done.files, done.before, f.names()), (1, text.len() as u64, vec!["1766000000-my app-12.jsonl.gz".to_string()]));
        assert!(done.after * 3 < done.before, "{done:?}");
        // by the name it always had: its text, its lines, its length and its time
        assert_eq!(read(&p).unwrap().as_bytes(), text);
        assert_eq!(open(&p).unwrap().split(b'\n').map(|l| l.unwrap().len() + 1).sum::<usize>(), text.len());
        assert_eq!((stat(&p).unwrap(), std::fs::metadata(packed(&p)).unwrap().permissions()), was);
        // and by its new one
        assert_eq!(read(&packed(&p)).unwrap().as_bytes(), text);
        // the standard's own check value; gzip itself reads the file where there is one
        let mut c = Crc::new();
        c.add(b"123456789");
        assert_eq!(c.end(), 0xcbf4_3926);
        if let Ok(o) = std::process::Command::new("gzip").arg("-dc").arg(packed(&p)).output() {
            assert!(o.status.success() && o.stdout == text, "{}", String::from_utf8_lossy(&o.stderr));
        }
        // a second run finds nothing to do
        assert_eq!(f.pack(), Done::default());
    }

    #[test]
    fn only_old_finished_recordings_are_packed() {
        let f = Folder::new("which");
        let text = lines(3_000);
        for (name, days) in [("1-a-1.jsonl", 6), ("2-a-77.jsonl", 30), ("3-a.jsonl", 30), ("4-a-b-1.jsonl", 7), ("notes.txt", 30)] {
            f.file(name, days, &text);
        }
        f.file("5-small-1.jsonl", 30, &text[..SMALL as usize - 1]);
        f.file("6-noise-1.jsonl", 30, &noise(100_000));
        #[cfg(unix)]
        std::os::unix::fs::symlink(f.0.join("notes.txt"), f.0.join("7-link-1.jsonl")).unwrap();
        // 77 is still at work
        assert_eq!(pack_all(&f.0, now(), &|pid| pid == 77).files, 2);
        let names = f.names();
        let gz: Vec<&String> = names.iter().filter(|n| !n.ends_with(".jsonl") && *n != "notes.txt").collect();
        assert_eq!(gz, ["3-a.jsonl.gz", "4-a-b-1.jsonl.gz"], "{names:?}");
        assert!(names.iter().any(|n| n == "2-a-77.jsonl") && names.iter().any(|n| n == "6-noise-1.jsonl"));
        assert!(crate::platform::lives(std::process::id()) && !crate::platform::lives(0) && !crate::platform::lives(u32::MAX));
    }

    #[test]
    fn packing_cut_short_loses_nothing() {
        let f = Folder::new("cut");
        let text = lines(3_000);
        // halfway through the packed file: the original is whole, what was written goes
        let p = f.file("1-a-1.jsonl", 8, &text);
        f.file("1-a-1.jsonl.gz.new", 0, b"\x1f\x8b\x08half");
        assert_eq!(read(&p).unwrap().as_bytes(), text);
        assert_eq!((f.pack().files, f.names()), (1, vec!["1-a-1.jsonl.gz".to_string()]));
        // before the original went: the same in both, so now it goes
        let gz = std::fs::read(packed(&p)).unwrap();
        f.file("1-a-1.jsonl", 8, &text);
        assert_eq!((f.pack().files, f.names()), (1, vec!["1-a-1.jsonl.gz".to_string()]));
        assert_eq!(std::fs::read(packed(&p)).unwrap(), gz);
        // two that differ, by a byte, by their end or by a damaged packed one: both stay, and the plain one is read
        let mut other = text.clone();
        other[text.len() / 2] ^= 1;
        for (plain, zipped) in [(&other[..], &gz[..]), (&text[..text.len() - 1], &gz), (&[&text[..], b"x"].concat(), &gz), (&text, &gz[..gz.len() / 2]), (&text, b"none"), (&text, &{ let mut g = gz.clone(); let n = g.len(); g[n - 8] ^= 1; g })] {
            f.file("1-a-1.jsonl", 8, plain);
            f.file("1-a-1.jsonl.gz", 8, zipped);
            assert_eq!((f.pack().files, f.names().len()), (0, 2));
            assert_eq!((std::fs::read(&p).unwrap(), std::fs::read(packed(&p)).unwrap()), (plain.to_vec(), zipped.to_vec()));
        }
    }

    #[test]
    fn a_recording_written_to_meanwhile_stays() {
        let f = Folder::new("busy");
        let p = f.file("1-a-1.jsonl", 8, &lines(3_000));
        let was = std::fs::symlink_metadata(&p).unwrap();
        writeln!(File::options().append(true).open(&p).unwrap(), "{{}}").unwrap();
        assert_eq!((pack(&p, &was).unwrap(), f.names()), (None, vec!["1-a-1.jsonl".to_string()]));
    }

    #[test]
    fn what_cannot_be_read_says_so() {
        let f = Folder::new("bad");
        assert_eq!(read(&f.0.join("none.jsonl")).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!((stat(&f.0.join("none.jsonl")), size(&f.0.join("none.jsonl"))), (None, 0));
        let text = lines(3_000);
        let p = f.file("1-a-1.jsonl", 8, &text);
        f.pack();
        let gz = std::fs::read(packed(&p)).unwrap();
        // cut: an error at its end, and the lines before the cut are still there
        f.file("1-a-1.jsonl.gz", 8, &gz[..gz.len() / 2]);
        assert!(read(&p).is_err());
        let have: Vec<Vec<u8>> = open(&p).unwrap().split(b'\n').map_while(Result::ok).collect();
        assert!(have.len() > 1_000 && text.starts_with(&have[..have.len() - 1].join(&b'\n')));
        f.file("1-a-1.jsonl.gz", 8, b"no gzip file at all, only its name");
        assert!(read(&p).is_err() && open(&p).is_err());
    }
}
