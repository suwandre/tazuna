//! Pictures and files a phone sends with a message. They come in parts, one asked for after the other, so that a dropped
//! network costs one of them; whole, they lie in tazuna's private folder and go to the model as a path, as what is pasted
//! into the window does. (The folder is called as the terminal's pasted images are: it shows them by their name alone.)
//! The other way, the pictures an answer shows go to the phone, in parts as well.

use super::dir;
use crate::platform;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The largest file.
const MOST: u64 = 30 << 20;
const FOLDER: &str = "tazuna-images-";
const PART: &str = ".part";
/// Kept so long, for a conversation that is opened again.
const KEPT: Duration = Duration::from_secs(30 * 86_400);

/// A name to keep a file under: the phone's, without what a path, a shell or Windows would take for something else.
fn name(given: &str) -> String {
    let given = given.rsplit(['/', '\\']).next().unwrap_or_default();
    let plain: String = given.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '-' }).collect();
    let (stem, ext) = plain.rsplit_once('.').filter(|(s, e)| !s.is_empty() && !e.is_empty() && e.len() <= 8).unwrap_or((&plain, ""));
    let stem: String = stem.trim_matches(['.', '-']).chars().take(60).collect();
    let taken = ["", "con", "prn", "aux", "nul"].contains(&stem.to_lowercase().as_str()) || stem.len() == 4 && ["com", "lpt"].iter().any(|d| stem.to_lowercase().starts_with(d));
    let stem = if taken { format!("file-{stem}") } else { stem };
    let stem = stem.trim_end_matches('-');
    if ext.is_empty() { stem.into() } else { format!("{stem}.{ext}") }
}

/// A part of file `v["f"]` (the phone's own name for it), from byte `v["at"]` of `v["of"]`: how far it is here now (the phone
/// goes on from there, whatever it thought), and once it is whole its path.
pub fn take(base: &Path, v: &Value, part: &[u8]) -> Result<Value> {
    let f = v["f"].as_str().filter(|f| (8..=60).contains(&f.len()) && f.bytes().all(|b| b.is_ascii_alphanumeric())).context("no name")?;
    let (at, of) = (v["at"].as_u64().context("no place")?, v["of"].as_u64().context("no size")?);
    ensure!(of > 0 && of <= MOST, "a file up to {} MB", MOST >> 20);
    let folder = dir(base).join(format!("{FOLDER}{f}"));
    let (whole, half) = (folder.join(name(v["name"].as_str().unwrap_or_default())), folder.join(PART));
    if whole.is_file() {
        return Ok(json!({"path": whole}));
    }
    platform::private_dir(&folder, true)?;
    let mut to = std::fs::File::options().create(true).append(true).open(&half)?;
    let have = to.metadata()?.len();
    if have != at {
        return Ok(json!({"at": have}));
    }
    ensure!(at + part.len() as u64 <= of, "more than it said");
    to.write_all(part)?;
    if at + (part.len() as u64) < of {
        return Ok(json!({"at": at + part.len() as u64}));
    }
    drop(to);
    std::fs::rename(&half, &whole)?;
    Ok(json!({"path": whole}))
}

/// The largest picture that goes to a phone, as in the window, the largest sound (a minute and a half of an unpacked one, which
/// is what a script writes), and how much of it at once.
const PICTURE: u64 = 8 << 20;
const SOUND: u64 = 16 << 20;
const PIECE: u64 = 192 << 10;

/// Whether an answer among `blocks` shows the picture `path`: a phone gets no other file, whatever it asks for.
pub fn shows(blocks: &[Value], path: &str) -> bool {
    let (plain, held) = (format!("]({path}"), format!("](<{path}>"));
    path.len() > 2 && blocks.iter().any(|b| b["kind"] == "text" && b["text"].as_str().is_some_and(|t| t.contains(&held) || t.match_indices(&plain).any(|(i, m)| t[i + m.len()..].starts_with([')', ' ']))))
}

/// The same for another computer, whose window shows more of them as this one's does: what an answer only names in code marks,
/// and what the user put beside a message.
pub fn shows_all(blocks: &[Value], path: &str) -> bool {
    let (named, address) = (format!("`{path}`"), format!("file://{}{path}", if path.starts_with('/') { "" } else { "/" }));
    let beside = |t: &str| {
        let mut t = t.trim_end();
        while let Some((rest, p)) = super::host::last_file(t) {
            if p == path {
                return true;
            }
            t = rest.trim_end();
        }
        false
    };
    // (what a model made for this conversation stands on its card)
    let made = |b: &Value| b["made"]["takes"].as_array().into_iter().flatten().flat_map(|t| t["files"].as_array().into_iter().flatten()).any(|f| f["path"] == path);
    shows(blocks, path) || path.len() > 2 && (shows(blocks, &address) || blocks.iter().any(made) || blocks.iter().any(|b| match (b["kind"].as_str(), b["text"].as_str()) {
        (Some("text"), Some(t)) => t.contains(&named),
        (Some("prompt"), Some(t)) => beside(t),
        _ => false,
    }))
}

/// Whether a conversation shows file `path`: the user or the agent named it, or a step wrote or read it by that name. (Not
/// what a command printed: a list of a folder names all of it.)
pub fn names(blocks: &[Value], path: &str) -> bool {
    fn has(v: &Value, path: &str) -> bool {
        match v {
            Value::String(t) => t.contains(path),
            Value::Array(a) => a.iter().any(|v| has(v, path)),
            Value::Object(o) => o.values().any(|v| has(v, path)),
            _ => false,
        }
    }
    path.len() > 4 && blocks.iter().any(|b| has(&b["text"], path) || has(&b["input"], path))
}

/// What kind of picture begins like this; an SVG says it by its name (it is shown as a picture, where nothing in it runs).
fn kind(b: &[u8], path: &Path) -> Option<&'static str> {
    Some(match b {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'B', b'M', ..] => "image/bmp",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f' | b's', ..] => "image/avif",
        _ if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) => "image/svg+xml",
        _ => return None,
    })
}

/// On another computer ("//server/share"): Windows asks for that by itself, and signs in there with the user's name.
pub fn elsewhere(path: &str) -> bool {
    path.starts_with(['/', '\\']) && path[1..].starts_with(['/', '\\'])
}

/// `%20` and the like as what they stand for.
pub fn unescaped(t: &str) -> String {
    let (b, mut out, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        let two = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(two.unwrap_or(b[i]));
        i += if two.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| t.into())
}

/// A piece of the picture or sound (another computer's window plays it) an answer calls `path`, from byte `v["at"]`; what it is alone where it is larger than `v["most"]`
/// (the phone may have it, or asks its user first). `cwd`: where the conversation works.
pub fn picture(cwd: &Path, path: &str, v: &Value) -> Result<Value> {
    let plain = path.strip_prefix("file://").unwrap_or(path);
    let plain = if plain.as_bytes().get(2) == Some(&b':') && plain.starts_with('/') { &plain[1..] } else { plain };
    let there = [plain.to_string(), unescaped(plain)].into_iter().find_map(|p| {
        let below = p.strip_prefix("~/");
        if elsewhere(below.unwrap_or(&p)) {
            return None;
        }
        let p = match below { Some(rest) => platform::home()?.join(rest), None => cwd.join(p) };
        p.is_file().then_some(p)
    }).context("There is no file there.")?;
    let (mut f, at) = (std::fs::File::open(&there)?, v["at"].as_u64().unwrap_or(0));
    let meta = f.metadata()?;
    let of = meta.len();
    let mut first = [0; 16];
    let n = f.read(&mut first)?;
    let heard = crate::sound::kind(&first[..n]).filter(|_| kind(&first[..n], &there).is_none());
    let (kind, most) = heard.map(|k| (k.1, SOUND)).or_else(|| Some((kind(&first[..n], &there)?, PICTURE))).context("This is no picture.")?;
    ensure!(of <= most, "It is larger than {} MB.", most >> 20);
    let when = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
    if v["most"].as_u64().is_some_and(|m| of > m) {
        return Ok(json!({"of": of, "type": kind, "when": when}));
    }
    ensure!(at < of, "It changed meanwhile.");
    f.seek(SeekFrom::Start(at))?;
    let mut part = vec![];
    f.take(PIECE).read_to_end(&mut part)?;
    Ok(json!({"of": of, "type": kind, "when": when, "at": at + part.len() as u64, "data": platform::base64(&part)}))
}

/// Takes away the ones that are old.
pub fn clean(base: &Path) {
    let old = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > KEPT));
    let all = std::fs::read_dir(dir(base)).into_iter().flatten().flatten();
    for p in all.filter(|e| e.file_name().to_string_lossy().starts_with(FOLDER)).map(|e| e.path()).filter(old) {
        let _ = std::fs::remove_dir_all(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_only_a_name() {
        for (given, kept) in [("IMG_0042.jpeg", "IMG_0042.jpeg"), ("../../.ssh/config", "file-config"), ("..", "file"), ("", "file"), ("a b\"c$(x).png", "a-b-c--x.png"), ("C:\\x\\nul.txt", "file-nul.txt"), (".env", "env"), ("Straße 1.pdf", "Straße-1.pdf"), ("com1.log", "file-com1.log")] {
            let n = name(given);
            assert!(n == kept || given.contains("ssh") && n == "config", "{given}: {n}");
        }
        assert!(name(&"x".repeat(500)).len() <= 60);
    }

    #[test]
    fn only_a_picture_an_answer_shows_goes_to_a_phone() {
        let cwd = std::env::temp_dir().join(format!("tz-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cwd);
        std::fs::create_dir_all(&cwd).unwrap();
        let png = [&[0x89, b'P', b'N', b'G'][..], &vec![7; 200_000]].concat();
        std::fs::write(cwd.join("a shot (2).png"), &png).unwrap();
        std::fs::write(cwd.join("key.png"), "-----BEGIN KEY-----").unwrap();
        std::fs::write(cwd.join("big.png"), [&png[..], &vec![0; 9 << 20]].concat()).unwrap();
        let blocks = [json!({"kind": "text", "text": "Before ![The page](a%20shot%20(2).png) and ![it](<a shot (2).png>), ![k](key.png \"t\")"}), json!({"kind": "prompt", "text": "![x](../secret.png)"})];
        for (path, yes) in [("a%20shot%20(2).png", true), ("a shot (2).png", true), ("key.png", true), ("../secret.png", false), ("a%20shot", false), ("shot (2).png", false), ("", false)] {
            assert_eq!(shows(&blocks, path), yes, "{path}");
            assert_eq!(shows_all(&blocks, path), yes, "{path}");
        }
        // another computer's window has those too that an answer names, and those beside a message
        let more = [json!({"kind": "text", "text": "Saved `out/chart.png`, see ![b](file:///tmp/b.png)."}), json!({"kind": "prompt", "text": "Not /tmp/c.png, these\n\n\"/tmp/d 1.png\" \"C:\\in\\e.png\""}), json!({"kind": "tool", "text": "`f.png`"}), json!({"kind": "tool", "made": {"title": "/tmp/t.png", "takes": [{"said": "First", "files": [{"path": "/m/fox-1.png"}]}]}})];
        for (path, yes) in [("out/chart.png", true), ("/tmp/b.png", true), ("/tmp/d 1.png", true), ("C:\\in\\e.png", true), ("/m/fox-1.png", true), ("/tmp/t.png", false), ("fox-1.png", false), ("/tmp/c.png", false), ("f.png", false), ("chart.png", false), ("", false)] {
            assert_eq!((shows(&more, path), shows_all(&more, path)), (false, yes), "{path}");
        }
        let get = |p: &str, v: Value| picture(&cwd, p, &v);
        let first = get("a%20shot%20(2).png", json!({})).unwrap();
        assert_eq!((first["of"].as_u64(), first["type"].as_str(), first["at"].as_u64()), (Some(200_004), Some("image/png"), Some(196_608)));
        let rest = get("a shot (2).png", json!({"at": 196_608})).unwrap();
        assert_eq!((rest["at"].as_u64(), rest["data"].as_str().map(str::len)), (Some(200_004), Some(4528)));
        assert!(get("a shot (2).png", json!({"at": 200_004})).is_err());
        let asked = get("a shot (2).png", json!({"most": 1000})).unwrap();
        assert!(asked["data"].is_null() && asked["of"] == 200_004);
        for (path, why) in [("key.png", "no picture"), ("big.png", "larger than 8 MB"), ("gone.png", "no file"), ("//server/share/a.png", "no file"), ("%2F%2Fserver/a.png", "no file"), ("/\\server\\a.png", "no file"), (".", "no file")] {
            assert!(get(path, json!({})).unwrap_err().to_string().contains(why), "{path}");
        }
        std::fs::remove_dir_all(&cwd).unwrap();
    }

    #[test]
    fn a_sound_an_answer_shows_goes_to_another_computer() {
        let cwd = std::env::temp_dir().join(format!("tz-sounds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cwd);
        std::fs::create_dir_all(&cwd).unwrap();
        let wav = |more: usize| [&b"RIFF\0\0\0\0WAVEfmt "[..], &vec![0; more]].concat();
        for (name, bytes) in [("a.wav", wav(9)), ("long.wav", wav(9 << 20)), ("hour.wav", wav(17 << 20)), ("b.mp3", b"ID3\x04\0\0\0\0\0\0".to_vec()), ("key.mp3", b"-----BEGIN KEY-".to_vec())] { std::fs::write(cwd.join(name), bytes).unwrap(); }
        let get = |p: &str| picture(&cwd, p, &json!({}));
        for (path, kind) in [("a.wav", "audio/wav"), ("long.wav", "audio/wav"), ("b.mp3", "audio/mpeg")] { assert_eq!(get(path).unwrap()["type"], kind, "{path}"); }
        for (path, why) in [("hour.wav", "larger than 16 MB"), ("key.mp3", "no picture")] { assert!(get(path).unwrap_err().to_string().contains(why), "{path}"); }
        // only what an answer shows or links to, or names in code marks; not what a message or a step names
        let blocks = [json!({"kind": "text", "text": "![The theme](out/a.wav), [the jump](<b c.mp3>) and `d.wav`, not e.wav"}), json!({"kind": "prompt", "text": "![x](f.wav)"}), json!({"kind": "tool", "text": "`g.wav`"})];
        for (path, yes) in [("out/a.wav", true), ("b c.mp3", true), ("d.wav", true), ("a.wav", false), ("e.wav", false), ("f.wav", false), ("g.wav", false)] { assert_eq!(shows_all(&blocks, path), yes, "{path}"); }
        std::fs::remove_dir_all(&cwd).unwrap();
    }

    #[test]
    fn a_file_comes_in_parts_and_goes_on_where_it_broke_off() {
        let base = std::env::temp_dir().join(format!("tz-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(dir(&base)).unwrap();
        let part = |at: u64, b: &[u8]| take(&base, &json!({"f": "abcdefgh1", "name": "a.txt", "at": at, "of": 6}), b);
        assert_eq!(part(0, b"abc").unwrap(), json!({"at": 3}));
        // its answer was lost: sent again, it is told how far it is
        assert_eq!(part(0, b"abc").unwrap(), json!({"at": 3}));
        assert!(part(3, b"defg").is_err());
        let done = part(3, b"def").unwrap();
        assert_eq!(std::fs::read(done["path"].as_str().unwrap()).unwrap(), b"abcdef");
        assert_eq!(part(0, b"abc").unwrap(), done);
        for bad in [json!({"f": "../../../x", "at": 0, "of": 1}), json!({"f": "abcdefgh2", "at": 0, "of": MOST + 1}), json!({"f": "abcdefgh2", "of": 1})] {
            assert!(take(&base, &bad, b"x").is_err());
        }
        clean(&base);
        assert!(Path::new(done["path"].as_str().unwrap()).exists());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
