//! Pictures and files a phone sends with a message. They come in parts, one asked for after the other, so that a dropped
//! network costs one of them; whole, they lie in tazuna's private folder and go to the model as a path, as what is pasted
//! into the window does. (The folder is called as the terminal's pasted images are: it shows them by their name alone.)

use super::dir;
use crate::platform;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::io::Write;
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
