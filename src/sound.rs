//! What make.rs needs to know of sounds: the voices a model has and which of them suit a text, and what a file of sound is.
//!
//! Where the voices come from: OpenRouter's public list (models.rs `refresh_voices`) names them for each of its models, and
//! SubRouter's, which have no list of their own, under the same names; Antseed's sellers name theirs; Mortera tells them by
//! model, with a key, and says what each is like. OpenRouter's are names alone ("af_heart", "German_calm_lady"): what can be read from one is.
use crate::models;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voice {
    pub id: String,
    pub name: String,
    /** what it is like, in a few words: "Irish, woman" */ pub note: String,
    /** the language it is made for ("de"), "" where that is not said */ lang: &'static str,
    /** 'f', 'm', or neither said */ sex: Option<char>,
    /** all that is said of it, to be found by */ words: String,
}

/// Languages by their code, with what a voice or a wish may call them.
const LANGS: [(&str, &str); 45] = [("en", "English"), ("de", "German"), ("fr", "French"), ("es", "Spanish"), ("it", "Italian"), ("pt", "Portuguese"), ("nl", "Dutch"), ("id", "Indonesian"), ("pl", "Polish"), ("tr", "Turkish"), ("sv", "Swedish"),
    ("da", "Danish"), ("no", "Norwegian"), ("fi", "Finnish"), ("ja", "Japanese"), ("ko", "Korean"), ("zh", "Chinese"), ("ru", "Russian"), ("uk", "Ukrainian"), ("ar", "Arabic"), ("he", "Hebrew"), ("hi", "Hindi"), ("th", "Thai"), ("el", "Greek"),
    ("vi", "Vietnamese"), ("cs", "Czech"), ("sk", "Slovak"), ("hu", "Hungarian"), ("ro", "Romanian"), ("bg", "Bulgarian"), ("hr", "Croatian"), ("sr", "Serbian"), ("ms", "Malay"), ("tl", "Filipino"), ("bn", "Bengali"), ("ta", "Tamil"), ("te", "Telugu"),
    ("mr", "Marathi"), ("gu", "Gujarati"), ("ur", "Urdu"), ("fa", "Persian"), ("ca", "Catalan"), ("sw", "Swahili"), ("af", "Afrikaans"), ("zh", "Cantonese")];

fn lang_of(t: &str) -> Option<(&'static str, &'static str)> {
    let t = t.to_lowercase();
    let t = match t.split(['-', '_']).next().unwrap_or_default() { "gb" => "en", "cmn" | "yue" => "zh", "nb" | "nn" => "no", "fil" => "tl", x => x };
    LANGS.iter().find(|l| l.0 == t || l.1.to_lowercase() == t).copied()
}

fn sex_of(w: &str) -> Option<char> {
    match w {
        "female" | "woman" | "women" | "girl" | "lady" | "queen" | "grandma" | "mother" | "feminine" | "she" | "her" => Some('f'),
        "male" | "man" | "men" | "boy" | "guy" | "gentleman" | "grandpa" | "father" | "masculine" | "he" | "his" => Some('m'),
        _ => None,
    }
}

fn split(t: &str) -> Vec<String> {
    t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

fn upper(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// A voice of which only its name at the provider is known: "de-DE-Klaus:MAI-Voice-2.1" is Klaus, who is German.
fn by_id(id: &str) -> Voice {
    let plain = id.split(':').next().unwrap_or(id);
    let parts: Vec<&str> = plain.split(['_', '-', ' ']).filter(|p| !p.is_empty()).collect();
    let (mut lang, mut sex, mut name): (Option<(&str, &str)>, Option<char>, Vec<String>) = (None, None, vec![]);
    for (i, p) in parts.iter().enumerate() {
        let (low, end) = (p.to_lowercase(), i == 0 || i + 1 == parts.len());
        // (Kokoro's: "af_heart", American, female)
        if i == 0 && parts.len() == 2 && low.len() == 2 && let (Some(l), Some(s)) = (match &low[..1] { "a" | "b" => Some("en"), "e" => Some("es"), "f" => Some("fr"), "h" => Some("hi"), "i" => Some("it"), "j" => Some("ja"), "p" => Some("pt"), "z" => Some("zh"), _ => None }, match &low[1..] { "f" => Some('f'), "m" => Some('m'), _ => None }) {
            (lang, sex) = (lang_of(l), Some(s));
            continue;
        }
        if let Some(s) = sex_of(&low) { sex = sex.or(Some(s)); if low == "female" || low == "male" { continue } }
        if lang.is_none() && (low.len() > 3 || end) && let Some(l) = lang_of(p) { lang = Some(l); continue }
        // (a language with its country: "pt-BR-Luana", "aurora_pt_br")
        if low.len() == 2 && (i > 0 && lang_of(parts[i - 1]).is_some_and(|l| Some(l) == lang) || parts.len() == i + 2 && lang.is_none() && lang_of(p).is_some()) { lang = lang.or(lang_of(p)); continue }
        if ["multi", "uranus", "bigtts", "saturn", "aai", "aura", "flux", "qwen", "audio", "tts", "flash"].contains(&low.as_str()) || low.len() > 1 && low[..1] == *"v" && low[1..].bytes().all(|b| b.is_ascii_digit() || b == b'.') || low.len() == 2 && low.starts_with('p') && low.ends_with(|c: char| c.is_ascii_digit()) { continue }
        if low.bytes().all(|b| b.is_ascii_digit() || b == b'.') && name.last().is_none_or(|n| n != "voice") { continue }
        name.push(p.to_string());
    }
    let name = if name.is_empty() { plain.to_string() } else { name.join(" ") };
    let note = [lang.map(|l| l.1), sex.map(|s| if s == 'f' { "woman" } else { "man" })].into_iter().flatten().collect::<Vec<_>>().join(", ");
    Voice { words: format!("{id} {note}").to_lowercase(), name: upper(&name), id: id.into(), note, lang: lang.map_or("", |l| l.0), sex }
}

/// One of Mortera's, which says what it is like: "Anaya - Keen Support", hi, female.
fn told_of(v: &Value) -> Option<Voice> {
    let s = |k: &str| v[k].as_str().map(str::trim).filter(|t| !t.is_empty());
    let id = s("id")?;
    let guess = by_id(id);
    let (name, like) = s("name").map_or((guess.name.as_str(), None), |n| n.split_once(" - ").map_or((n, None), |(a, b)| (a.trim(), Some(b.trim()))));
    let lang = s("language").and_then(lang_of).or_else(|| lang_of(guess.lang));
    let sex = s("gender").and_then(|g| sex_of(&g.to_lowercase())).or(guess.sex);
    let about = s("description");
    let short = like.or(about.filter(|d| d.chars().count() <= 28));
    let from = s("accent").filter(|a| a.chars().count() <= 20).or(lang.map(|l| l.1));
    let who = sex.map(|s| if s == 'f' { "woman" } else { "man" });
    let note = [short, from, who.filter(|_| short.is_none())].into_iter().flatten().collect::<Vec<_>>().join(", ");
    // (a provider that has only the id says it twice)
    let name = if name == id { guess.name.clone() } else { upper(name) };
    Some(Voice { words: format!("{id} {name} {note} {} {} {}", about.unwrap_or_default(), lang.map_or("", |l| l.1), who.unwrap_or_default()).to_lowercase(), id: id.into(), name, note, lang: lang.map_or("", |l| l.0), sex })
}

/// Mistral's for `model`, which say what they are like in other words: "Paul - Sad", ["en_us"], male.
fn of_mistral(list: &Value, model: &str) -> Vec<Voice> {
    list["voices"].as_array().into_iter().flatten().filter(|v| v["compatible_tts_models"].as_array().is_none_or(|a| a.iter().any(|m| m == model))).filter_map(|v| {
        told_of(&serde_json::json!({"id": v["slug"].as_str().or(v["id"].as_str())?, "name": v["name"], "gender": v["gender"], "language": v["languages"][0], "description": v["description"]}))
    }).collect()
}

/// The language a text is in, by its letters and its small words; "" where that is not clear.
fn language(t: &str) -> &'static str {
    let has = |a: u32, b: u32| t.chars().any(|c| (a..=b).contains(&(c as u32)));
    if has(0x3040, 0x30ff) { return "ja" }
    if has(0xac00, 0xd7af) { return "ko" }
    if has(0x4e00, 0x9fff) { return "zh" }
    if has(0x0400, 0x04ff) { return if t.contains(['і', 'ї', 'є', 'ґ', 'І', 'Ї', 'Є']) { "uk" } else { "ru" } }
    for (a, b, l) in [(0x0600, 0x06ff, "ar"), (0x0590, 0x05ff, "he"), (0x0900, 0x097f, "hi"), (0x0e00, 0x0e7f, "th"), (0x0370, 0x03ff, "el")] { if has(a, b) { return l } }
    const SMALL: [(&str, &str); 9] = [("en", "the and is of to you it this that with for are was your we have not from our what"), ("de", "der die das und ist nicht ein eine ich du wir sie mit auf für von zu den dem es auch noch dein"),
        ("fr", "le la les et est une des du dans pour que qui vous nous je pas sur avec ce cette"), ("es", "el los las y es una del para que con no por su en está este esta tu"), ("it", "il lo gli e è una di che per non con sono della questo questa nel tuo"),
        ("pt", "o os as e é uma do da para que com não em seu sua você este esta no na"), ("nl", "de het een en is van niet dat op te met voor zijn wij je ook naar"), ("id", "yang dan di ini itu dengan untuk tidak dari ke kami kamu anda adalah akan pada"),
        ("pl", "i w nie na się jest to z do że jak ale dla tym twój")];
    let words = split(t);
    let mut n: Vec<(usize, &str)> = SMALL.iter().map(|(l, s)| (words.iter().filter(|w| s.split(' ').any(|x| x == w.as_str())).count(), *l)).collect();
    n.sort_by_key(|x| std::cmp::Reverse(x.0));
    if n[0].0 > n[1].0 { n[0].1 } else { "" }
}

/// Up to `n` voices for `text`: the one that is named (in whatever language the text is), else those most like what is wished for, in the text's language where a
/// voice has one, a woman and a man in turn where neither is asked for. None of `not` (heard already), as long as there are
/// others.
pub fn choose(all: &[Voice], wish: &str, text: &str, n: usize, not: &[String]) -> Vec<Voice> {
    let wish = wish.trim();
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    if let Some(v) = all.iter().find(|v| v.id == wish).or_else(|| all.iter().find(|v| same(&v.id, wish) || same(&v.name, wish))).filter(|_| n == 1) { return vec![v.clone()] }
    let words = split(wish);
    let sex = words.iter().find_map(|w| sex_of(w));
    let lang = words.iter().find_map(|w| (w.len() > 3).then(|| lang_of(w)).flatten()).map_or_else(|| language(text), |l| l.0);
    let score = |v: &Voice| {
        let its = split(&v.words);
        let name = split(&v.name);
        // (its whole name is in the wish: that one is meant. "New York Woman" is not, by a wish for a woman)
        let named = if !name.is_empty() && name.iter().all(|w| words.contains(w)) { 30 } else { 0 };
        let hits: i32 = words.iter().filter(|w| w.len() > 2 && sex_of(w).is_none() && its.contains(w)).count() as i32 * 3;
        named + hits + match (sex, v.sex) { (Some(a), Some(b)) => if a == b { 6 } else { -6 }, _ => 0 } + if v.lang.is_empty() || lang.is_empty() { i32::from(v.lang == "en") } else if v.lang == lang { 5 } else { -5 }
    };
    let mut left: Vec<(i32, &Voice)> = all.iter().filter(|v| !not.contains(&v.id)).map(|v| (score(v), v)).collect();
    if left.is_empty() { left = all.iter().map(|v| (score(v), v)).collect() }
    left.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut out: Vec<Voice> = vec![];
    while out.len() < n && !left.is_empty() {
        let (top, last) = (left[0].0, out.last().and_then(|v| v.sex));
        let i = left.iter().position(|(s, v)| *s == top && (last.is_none() || v.sex != last)).unwrap_or(0);
        out.push(left.remove(i).1.clone());
    }
    out
}

/// Whether anything known of `v` is as the wish has it; where not, who wished has to go by the names.
pub fn suits(v: &Voice, wish: &str) -> bool {
    let its = split(&v.words);
    split(wish).iter().any(|w| w.len() > 2 && its.contains(w) || sex_of(w).is_some() && sex_of(w) == v.sex)
}

/// What OpenRouter's list has on a model's voices (models.rs `refresh_voices`), by its id there or by the name alone.
pub fn entry<'a>(list: &'a Value, model: &str) -> Option<&'a Value> {
    let all = list["data"].as_array()?;
    let tail = |i: &str| i.rsplit('/').next().unwrap_or(i).to_lowercase();
    all.iter().find(|m| m["id"] == model).or_else(|| all.iter().find(|m| m["id"].as_str().is_some_and(|i| tail(i) == tail(model))))
}

#[cfg(test)]
thread_local! { /// A test's own voices.
    pub static HAS: std::cell::RefCell<Vec<Voice>> = const { std::cell::RefCell::new(vec![]) } }

/// The voices `model` has at `via`; none: it reads in one of its own, or nobody says. Asks Mortera at most once a week for each.
pub fn voices(via: &str, model: &str, url: &str, key: &str) -> Vec<Voice> {
    #[cfg(test)]
    if via == "X" { let _ = (url, key); return HAS.with_borrow(Clone::clone) }
    let Ok(dir) = crate::labels::dir() else { return vec![] };
    if via == "Mistral" {
        let list: Value = std::fs::read_to_string(dir.join(models::MISTRAL_VOICES)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        return of_mistral(&list, model);
    }
    if via != "Mortera" {
        let list = std::fs::read_to_string(dir.join(if via == "Antseed" { models::ANTSEED_MAKERS } else { models::OPENROUTER_VOICES })).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or_default();
        return entry(&list, model).and_then(|m| m["voices"].as_array()).into_iter().flatten().filter_map(Value::as_str).filter(|v| *v != "default").map(by_id).collect();
    }
    let file = dir.join(format!("voices-mortera-{}.json", model.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' }).collect::<String>()));
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 7 * 86_400));
    if !fresh {
        let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).max_redirects(0).build().into();
        let got = http.get(format!("{}/audio/voices", url.trim_end_matches('/'))).query("model", model).header("Authorization", format!("Bearer {}", key.trim())).call().ok().and_then(|mut r| r.body_mut().with_config().limit(8 << 20).read_to_string().ok());
        if let Some(t) = got.filter(|t| serde_json::from_str::<Value>(t).is_ok_and(|v| v["data"].is_array())) { let _ = std::fs::write(&file, t); }
    }
    let list: Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    list["data"].as_array().into_iter().flatten().filter_map(told_of).collect()
}

// ── a file of sound ──

/// What it is by how it begins: its ending and media type.
pub fn kind(b: &[u8]) -> Option<(&'static str, &'static str)> {
    match b {
        [b'I', b'D', b'3', ..] => Some(("mp3", "audio/mpeg")),
        [0xff, x, y, ..] if x & 0xe6 == 0xe2 && y & 0xf0 != 0xf0 => Some(("mp3", "audio/mpeg")),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => Some(("wav", "audio/wav")),
        [b'O', b'g', b'g', b'S', ..] => Some(("ogg", "audio/ogg")),
        [b'f', b'L', b'a', b'C', ..] => Some(("flac", "audio/flac")),
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => Some(("m4a", "audio/mp4")),
        _ => None,
    }
}

/// Bare samples (16 bits, as a provider sends them) as a file any player takes.
pub fn wav(pcm: &[u8], rate: u32, channels: u16) -> Vec<u8> {
    let pcm = &pcm[..pcm.len() & !1];
    let (long, step) = (u32::try_from(pcm.len()).unwrap_or(u32::MAX), channels * 2);
    let mut b = b"RIFF".to_vec();
    b.extend(long.saturating_add(36).to_le_bytes());
    b.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    b.extend(channels.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * u32::from(step)).to_le_bytes());
    b.extend(step.to_le_bytes());
    b.extend(b"\x10\0data");
    b.extend(long.to_le_bytes());
    b.extend(pcm);
    b
}

/// How long it is, in seconds: an MP3 by going through its frames, any other by what is written at its beginning (or, in an Ogg,
/// at its end). None: a kind that is not known here, or a broken file.
pub fn secs(b: &[u8]) -> Option<f64> {
    let le = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let s = match kind(b)?.0 {
        "wav" => {
            let (mut at, mut rate) = (12, 0u32);
            loop {
                let (id, long) = (b.get(at..at + 4)?, le(at + 4)?);
                if id == b"fmt " { rate = le(at + 16)? }
                // (one written as it came says no length: what is there counts)
                if id == b"data" { break (b.len() - at - 8).min(long as usize) as f64 / f64::from(rate) }
                at += 8 + long as usize + (long & 1) as usize;
            }
        }
        "mp3" => {
            // (a tag before the first frame: its length in four bytes of seven bits)
            let mut at = if b.starts_with(b"ID3") { b.get(6..10)?.iter().fold(0usize, |n, x| n << 7 | usize::from(x & 0x7f)) + 10 } else { 0 };
            let (mut s, mut lost) = (0.0, 0);
            while let Some([x, y, z]) = b.get(at..at + 3).and_then(|f| <[u8; 3]>::try_from(f).ok()) {
                let one = y & 0x18 == 0x18;
                let rates = if one { [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0] } else { [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0] };
                let (kbit, hz) = (rates[usize::from(z >> 4)], [44_100, 48_000, 32_000, 0][usize::from(z >> 2 & 3)] / match y & 0x18 { 0x18 => 1, 0x10 => 2, _ => 4 });
                if x != 0xff || y & 0xe6 != 0xe2 || y & 0x18 == 8 || kbit == 0 || hz == 0 {
                    // (what is no frame: between two parts joined, or at the end)
                    (at, lost) = (at + 1, lost + 1);
                    if lost > 8192 { break }
                    continue;
                }
                let many = if one { 1152 } else { 576 };
                (s, lost) = (s + f64::from(many) / f64::from(hz), 0);
                at += (many as usize / 8 * kbit * 1000) / hz as usize + usize::from(z >> 1 & 1);
            }
            s
        }
        // (the samples are counted in its first block, after how many there are a second: 20 bits and 36)
        "flac" => {
            let n = b.get(18..26)?.iter().fold(0u64, |n, x| n << 8 | u64::from(*x));
            (n & 0xf_ffff_ffff) as f64 / (n >> 44) as f64
        }
        // (each page says how many samples there were by its end: the last page's, less what is skipped at the start)
        "ogg" => {
            let last = b.windows(4).rposition(|w| w == b"OggS")?;
            let all = u64::from_le_bytes(b.get(last + 6..last + 14)?.try_into().ok()?);
            let head = b.get(28..76)?;
            let (rate, skip) = if head.starts_with(b"OpusHead") { (48_000, u64::from(u16::from_le_bytes([head[10], head[11]]))) } else if head.starts_with(b"\x01vorbis") { (u32::from_le_bytes(head[12..16].try_into().ok()?), 0) } else { return None };
            all.saturating_sub(skip) as f64 / f64::from(rate)
        }
        "m4a" => {
            let h = inside(inside(b, b"moov")?, b"mvhd")?;
            let be = |at: usize| Some(u64::from(u32::from_be_bytes(h.get(at..at + 4)?.try_into().ok()?)));
            if h.first()? == &1 { (be(24)? << 32 | be(28)?) as f64 / be(20)? as f64 } else { be(16)? as f64 / be(12)? as f64 }
        }
        _ => return None,
    };
    Some(s).filter(|s| s.is_finite() && *s > 0.0)
}

/// What is in the box `name` of an MP4 file, or of a box in it.
fn inside<'a>(b: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let mut at = 0;
    loop {
        let h = b.get(at..at + 8)?;
        let (long, head) = match u32::from_be_bytes(h[..4].try_into().ok()?) { 0 => (b.len() - at, 8), 1 => (usize::try_from(u64::from_be_bytes(b.get(at + 8..at + 16)?.try_into().ok()?)).ok()?, 16), n => (n as usize, 8) };
        if long < head { return None }
        let end = at.checked_add(long)?;
        if &h[4..] == name { return b.get(at + head..end.min(b.len())) }
        at = end;
    }
}

/// `path` in another format, by the Mac's own `afconvert` (it writes no MP3).
pub fn converted(path: &Path, to: &str) -> Option<Vec<u8>> {
    let args = match to { "wav" => ["-f", "WAVE", "-d", "LEI16"], "m4a" => ["-f", "m4af", "-d", "aac"], _ => return None };
    if !cfg!(target_os = "macos") { return None }
    let out = std::env::temp_dir().join(format!("tazuna-as-{}.{to}", crate::live::new_uuid()));
    let done = std::process::Command::new("/usr/bin/afconvert").args(args).arg(path).arg(&out).output();
    let b = std::fs::read(&out).ok().filter(|b| done.is_ok_and(|d| d.status.success()) && kind(b).is_some_and(|k| k.0 == to));
    let _ = std::fs::remove_file(&out);
    b
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    pub fn some() -> Vec<Voice> { ["en-IE-Moira", "en-GB-Daniel", "de-DE-Klaus", "de-DE-Greta"].iter().zip(['f', 'm', 'm', 'f']).map(|(i, s)| { let v = by_id(i); Voice { sex: Some(s), note: format!("{}, {}", v.note, if s == 'f' { "woman" } else { "man" }), ..v } }).collect() }

    pub fn named(ids: &[&str]) -> Vec<Voice> { ids.iter().map(|i| by_id(i)).collect() }

    #[test]
    fn a_voices_name_says_who_it_is() {
        let v = |id: &str| { let v = by_id(id); (v.name, v.note, v.lang) };
        let is = |a: &str, b: &str, c: &'static str| (a.to_string(), b.to_string(), c);
        for (id, want) in [("af_heart", is("Heart", "English, woman", "en")), ("pm_alex", is("Alex", "Portuguese, man", "pt")), ("de-DE-Klaus:MAI-Voice-2.1", is("Klaus", "German", "de")), ("pt-BR-Luana:MAI-Voice-2.1", is("Luana", "Portuguese", "pt")), ("aura-2-thalia-en", is("Thalia", "English", "en")),
            ("German_calm_lady", is("Calm lady", "German, woman", "de")), ("English_expressive_narrator", is("Expressive narrator", "English", "en")), ("en_paul_happy", is("Paul happy", "English", "en")), ("voice_3150", is("Voice 3150", "", "")), ("geffen_32", is("Geffen", "", "")), ("george", is("George", "", "")),
            ("multi_female_zendaya_p1_v3_uranus_bigtts", is("Zendaya", "woman", "")), ("qwen-audio-3.1-tts-flash-aurora_pt_br", is("Aurora", "Portuguese", "pt")), ("Zephyr", is("Zephyr", "", "")), ("aai-carrie", is("Carrie", "", ""))] { assert_eq!(v(id), want, "{id}") }
        let t = |j: Value| { let v = told_of(&j).unwrap(); (v.name, v.note, v.lang, v.sex) };
        assert_eq!(t(json!({"id": "00-1", "name": "Anaya - Keen Support", "language": "hi", "gender": "Female", "description": "Offers a clear and composed delivery, adept at guiding users."})), ("Anaya".into(), "Keen Support, Hindi".into(), "hi", Some('f')));
        assert_eq!(t(json!({"id": "eve", "name": "Eve", "language": null, "gender": "female", "description": "Energetic, upbeat"})), ("Eve".into(), "Energetic, upbeat".into(), "", Some('f')));
        assert_eq!(t(json!({"id": "af_alloy", "name": "af_alloy", "language": "en-US", "gender": "Female", "accent": null})), ("Alloy".into(), "English, woman".into(), "en", Some('f')));
        assert_eq!(t(json!({"id": "x", "name": "expressive Narrator", "language": "en-GB", "gender": "Male", "accent": "British"})), ("Expressive Narrator".into(), "British, man".into(), "en", Some('m')));
        assert!(told_of(&json!({"name": "no id"})).is_none());
    }

    #[test]
    fn a_text_and_a_wish_find_their_voices() {
        for (t, l) in [("The fox waits by the gate.", "en"), ("Der Fuchs wartet am Tor, und es ist kalt.", "de"), ("Le renard attend dans la cour.", "fr"), ("El zorro espera en la puerta para siempre.", "es"), ("La volpe è nel bosco e non dorme.", "it"), ("Rubah itu menunggu di gerbang dengan sabar.", "id"), ("De vos wacht op het pad.", "nl"),
            ("狐は門で待つ", "ja"), ("狐狸在门口等", "zh"), ("여우가 기다린다", "ko"), ("Лиса ждёт", "ru"), ("Лисиця чекає її", "uk"), ("الثعلب", "ar"), ("Go!", ""), ("", "")] { assert_eq!(language(t), l, "{t}") }
        let all = some();
        let ids = |w: &str, t: &str, n: usize, not: &[&str]| choose(&all, w, t, n, &not.iter().map(ToString::to_string).collect::<Vec<_>>()).into_iter().map(|v| v.name).collect::<Vec<_>>().join(" ");
        assert_eq!([ids("", "The fox is here.", 3, &[]), ids("", "Der Fuchs ist nicht da.", 2, &[]), ids("", "Go!", 1, &[])], ["Moira Daniel Greta", "Klaus Greta", "Moira"], "its language first, a woman and a man in turn");
        assert_eq!([ids("daniel", "x", 1, &[]), ids("de-de-greta", "The fox is here.", 1, &[]), ids("a German man", "The fox is here.", 1, &[]), ids("Moira, please", "Der Fuchs ist da und die Eule", 1, &[]), ids("older man", "The fox is here.", 1, &[])], ["Daniel", "Greta", "Klaus", "Moira", "Daniel"]);
        assert_eq!([ids("", "The fox is here.", 1, &["en-IE-Moira"]), ids("", "The fox is here.", 1, &["en-IE-Moira", "en-GB-Daniel", "de-DE-Klaus", "de-DE-Greta"]), ids("", "The fox is here.", 9, &[])], ["Daniel", "Moira", "Moira Daniel Greta Klaus"], "others, as long as there are");
        assert!(choose(&[], "x", "y", 3, &[]).is_empty());
        // the words for a woman are nobody's name
        let two = [json!({"id": "1", "name": "New York Woman", "language": "en", "gender": "Female"}), json!({"id": "2", "name": "Orla - Storyteller", "language": "en-IE", "gender": "Female", "accent": "Irish", "description": "Warm and older"})].iter().filter_map(told_of).collect::<Vec<_>>();
        assert_eq!([choose(&two, "older Irish woman, warm", "x", 1, &[])[0].name.as_str(), choose(&two, "", "x", 1, &[])[0].name.as_str(), choose(&two, "the new york woman", "x", 1, &[])[0].name.as_str()], ["Orla", "New York Woman", "New York Woman"]);
        assert!(suits(&two[1], "someone Irish") && suits(&two[1], "a lady") && !suits(&two[1], "a calm man") && !suits(&by_id("tabitha"), "a calm man"));
        let list = json!({"data": [{"id": "fish/s2.1-pro", "voices": []}, {"id": "eleven/eleven-v4", "voices": ["george"]}]});
        assert!(entry(&list, "eleven-v4").is_some() && entry(&list, "eleven/eleven-v4").is_some() && entry(&list, "v4").is_none() && entry(&Value::Null, "x").is_none());
    }

    #[test]
    fn a_file_of_sound_says_what_it_is_and_how_long() {
        let w = wav(&vec![1; 24_001], 12_000, 1);
        assert_eq!((kind(&w).unwrap().0, secs(&w), w.len()), ("wav", Some(1.0), 24_044), "an odd byte is none of a sample's");
        // a FLAC's first block, an Ogg's last page (Opus, with what is skipped at the start), an MP4's head: after the sound, with
        // a large box before it, in either of its two sizes; a recorder's, which says no length
        let mut f = b"fLaC\0\0\0\x22\x10\0\x10\0\0\0\0\0\0\0".to_vec();
        f.extend((16_000u64 << 44 | 15 << 36 | 40_000).to_be_bytes());
        assert_eq!((secs(&f), secs(&f[..20])), (Some(2.5), None));
        let page = |n: u64, d: &[u8]| { let mut p = b"OggS\0\0".to_vec(); p.extend(n.to_le_bytes()); p.extend([0; 12]); p.extend([1, d.len() as u8]); p.extend(d); p };
        let mut head = b"OpusHead\x01\x01\x38\x01\x80\xbb\0\0\0\0\0".to_vec();
        head.resize(60, 0);
        assert_eq!(secs(&[page(0, &head), page(48_312, b"x")].concat()), Some(1.0));
        let mut v = b"\x01vorbis\0\0\0\0\x01".to_vec();
        v.extend(44_100u32.to_le_bytes());
        v.resize(60, 0);
        assert_eq!((secs(&[page(0, &v), page(88_200, b"x")].concat()), secs(&page(5, &[7; 60]))), (Some(2.0), None));
        let bx = |n: &[u8], d: &[u8]| [&(d.len() as u32 + 8).to_be_bytes()[..], n, d].concat();
        let old = [&[0; 12][..], &600u32.to_be_bytes(), &1_500u32.to_be_bytes()].concat();
        let new = [&[1, 0, 0, 0][..], &[0; 16], &1_000u32.to_be_bytes(), &7_000u64.to_be_bytes()].concat();
        let big = [&1u32.to_be_bytes()[..], b"mdat", &24u64.to_be_bytes(), &[0; 8]].concat();
        assert_eq!(secs(&[bx(b"ftyp", b"M4A "), big, bx(b"moov", &bx(b"mvhd", &old))].concat()), Some(2.5));
        assert_eq!(secs(&[bx(b"ftyp", b"mp42"), bx(b"moov", &[bx(b"udta", b"x"), bx(b"mvhd", &new)].concat())].concat()), Some(7.0));
        assert_eq!([secs(&bx(b"ftyp", b"M4A ")), secs(&[bx(b"ftyp", b"M4A "), bx(b"moov", &bx(b"mvhd", &[0; 20]))].concat()), secs(&[&bx(b"ftyp", b"M4A ")[..], &[0, 0, 0, 3, b'm', b'o', b'o', b'v']].concat())], [None; 3]);
        // an MP3 of ten frames at 128 kbit and 44.1 kHz, bare, with a tag before it, and with rubbish between two parts
        let frame = [&[0xff, 0xfb, 0x90, 0x44][..], &[0; 413]].concat();
        let bare = frame.repeat(10);
        let near = |b: &[u8], s: f64| assert!((secs(b).unwrap() - s).abs() < 0.002, "{:?}", secs(b));
        near(&bare, 0.2612);
        near(&[&b"ID3\x04\0\0\0\0\0\x05HELLO"[..], &bare, b"TAG", &bare].concat(), 0.5224);
        // (22.05 kHz, as Kokoro's come)
        near(&[&[0xff, 0xf3, 0xc0, 0xc4][..], &[0; 413]].concat().repeat(10), 0.2612);
        for (b, k) in [(&b"OggS\0"[..], Some("ogg")), (b"fLaC\0", Some("flac")), (b"\0\0\0\x20ftypM4A ", Some("m4a")), (b"\xff\xd8\xff\xe0", None), (b"RIFF\0\0\0\0WEBP", None), (b"", None), (b"\xff\xff\xff\xff", None)] { assert_eq!(kind(b).map(|k| k.0), k, "{b:?}") }
        assert!([&b"ID3"[..], b"OggS\0", b"RIFF\0\0\0\0WAVE", b"RIFF\0\0\0\0WAVEdata\0\0\0\0", b"nothing"].iter().all(|b| secs(b).is_none()));
    }
}
