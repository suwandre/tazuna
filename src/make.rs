//! The `make` tool: pictures, music and sounds, texts read aloud, and recordings written down (stt.rs), each from a model that
//! does it, for the agent (which cannot) and for the user at the message box. One tool for all of it: another kind costs a few words in it.
//!
//! Each kind (`Job`) is off until the user picks a model for it (Settings, Models by job; `/image`, `/music`, `/speak`, `/transcribe`): until
//! then nothing is told to the agent and nothing is paid. Everything made is kept in tazuna's own folder (`made/<chat>/`) and stands on a card in the conversation; into the
//! project goes only the one that is chosen, by the user's click or by the agent with its usual permissions. What a round may
//! cost is asked about from `ask_from` dollars on, and always where nobody can say before what it will be.
//!
//! A card is one JSON value (`Made` in desktop/src/lib/making.ts), sent and recorded whole at each change (`harness_made`), so a
//! conversation opened again has it as it was left. `news`: the agent has not been told of it yet (`told`).
use crate::{models, sound};
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub mod stt;

pub const TOOL: &str = "mcp__tazuna_window__make";
/// The most of one round.
const MOST: usize = 4;
/// A bigger answer is nothing for a window.
const BIGGEST: u64 = 40 << 20;
/// How long one may take.
const LONGEST: Duration = Duration::from_secs(300);
/// When a provider that had too much to do is asked once more.
const AGAIN: Duration = Duration::from_millis(if cfg!(test) { 40 } else { 6_000 });

/// What can be made: each kind has a model of its own, kept in the setting under this name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Job { #[default] Picture, Music, Voice, /** speech to text: it makes nothing, it writes down */ Write }

impl Job {
    pub const ALL: [Job; 4] = [Job::Picture, Job::Music, Job::Voice, Job::Write];

    pub fn id(self) -> &'static str {
        match self { Job::Picture => "picture", Job::Music => "music", Job::Voice => "voice", Job::Write => "write" }
    }

    /// As the tool calls it: "write" would be taken for a file to write.
    fn kind(self) -> &'static str {
        if self == Job::Write { "text" } else { self.id() }
    }

    pub fn of(id: &str) -> Option<Job> {
        Job::ALL.into_iter().find(|j| j.id() == id)
    }

    /// Its command at the message box, without the slash.
    pub fn command(self) -> &'static str {
        match self { Job::Picture => "image", Job::Music => "music", Job::Voice => "speak", Job::Write => "transcribe" }
    }

    fn does(self) -> &'static str {
        match self { Job::Picture => "makes pictures", Job::Music => "makes music and sounds", Job::Voice => "reads aloud", Job::Write => "writes speech down" }
    }

    fn nobody(self, when: &str) -> String {
        format!("no model {} {when}: pick one in Settings, Models by job, or with /{}", self.does(), self.command())
    }

    /// The one a call is for, by what it says; as models say it, too ("speech", "sound").
    fn said(v: &Value, on: &[Job]) -> Job {
        let t = v.as_str().unwrap_or_default().to_lowercase();
        let has = |w: &[&str]| w.iter().any(|x| t.contains(x));
        if has(&["transcri", "to text", "written", "write"]) || t.trim() == "text" { Job::Write } else if has(&["voice", "speech", "speak", "read"]) { Job::Voice } else if has(&["music", "sound", "song", "track", "audio"]) { Job::Music } else if t.is_empty() && on.len() == 1 { on[0] } else { Job::Picture }
    }
}

/// The words every conversation pays for while it is on, on a model without a tool search: only of the kinds that are.
pub fn tool() -> Value {
    tool_for(&on())
}

fn tool_for(on: &[Job]) -> Value {
    let (pictures, music, voice, write) = (on.contains(&Job::Picture) || on.is_empty(), on.contains(&Job::Music), on.contains(&Job::Voice), on.contains(&Job::Write));
    let s = |d: &str| json!({"type": "string", "description": d});
    if on == [Job::Write] {
        return json!({"name": "make", "description": "Writes down what is said in a recording or a film, with the times and who speaks where that is known: you cannot hear it yourself. By a model the user picked; it costs them money, and they get the text on a card with the sound.", "inputSchema": {"type": "object", "properties": {"from": s("the recording's path")}, "required": ["from"]}});
    }
    let sounds = music || voice;
    let several = usize::from(pictures) + usize::from(music) + usize::from(voice) + usize::from(write) > 1;
    let join = |a: &[(bool, &str)], and: &str| {
        let w: Vec<&str> = a.iter().filter(|x| x.0).map(|x| x.1).collect();
        w.split_last().map_or(String::new(), |(l, r)| if r.is_empty() { l.to_string() } else { format!("{}{and}{l}", r.join(", ")) })
    };
    let about = if !sounds {
        "Makes pictures with the image model the user picked, and shows them on a card. It costs the user money: for photos, illustrations, logos, textures, not for what SVG or code draws as well. They are kept outside the project and come back small for you to look at; copy the one that is used to where it belongs (resize or convert it as needed). Made more than one, the user can choose on the card: say which you would take.".to_string()
    } else {
        let makes = join(&[(pictures, "pictures"), (music, "music"), (music, "sounds")], " and ");
        let does = match (makes.is_empty(), voice) { (true, _) => "Reads a text aloud".to_string(), (_, true) => format!("Makes {makes}, or reads a text aloud,"), _ => format!("Makes {makes}") };
        format!("{does} with models the user picked, and shows them on a card. It costs the user money{}. They are kept outside the project{}; copy the one that is used to where it belongs (convert it as needed). You cannot hear a sound: say what you asked for, not how it came out. Made more than one, the user can choose on the card.",
            if pictures { ": pictures for photos, illustrations, logos, textures, not for what SVG or code draws as well" } else { "" }, if pictures { ", and pictures come back small for you to look at" } else { "" })
    };
    let about = if write { format!("{about} Kind “text” is the other way round: it writes down what is said in the recording or film in `from`, with the times and who speaks where that is known.") } else { about };
    let mut p = serde_json::Map::new();
    if several { p.insert("kind".into(), json!({"type": "string", "enum": Job::ALL.iter().filter(|j| on.contains(j)).map(|j| j.kind()).collect::<Vec<_>>()})); }
    let prompt = [(pictures, "what is on it, its style and background, words on it in quotes"), (music, "style, instruments, mood, tempo, length, whether anyone sings, or the sound itself"), (voice, "the words to read, nothing else")];
    let named = |x: &[(bool, &str)]| if several { x.iter().zip(["picture: ", "music: ", "voice: "]).filter(|(x, _)| x.0).map(|(x, n)| format!("{n}{}", x.1)).collect::<Vec<_>>().join("; ") } else { join(x, "") };
    p.insert("prompt".into(), s(&format!("{}{}", named(&prompt), if write { "; text: not needed" } else { "" })));
    p.insert("title".into(), s("2 to 4 words for the card"));
    if pictures || voice { p.insert("count".into(), json!({"type": "integer", "description": match (pictures, voice) { (true, false) => "1 to 4, default 1", (false, _) => "how many voices to choose from, 1 to 4, default 1", _ => "1 to 4 pictures or voices to choose from, default 1" }})); }
    if voice {
        p.insert("voice".into(), s("a voice's name, or what it is like: \"calm older woman, Irish\". Lines that belong together: the same name each time"));
        p.insert("how".into(), s("how it is spoken: \"slowly, like a secret\""));
    }
    if pictures { p.insert("shape".into(), s(if sounds { "of a picture: 1:1 (default), 16:9, 9:16, 4:3, 3:4, 3:2 or 2:3" } else { "1:1 (default), 16:9, 9:16, 4:3, 3:4, 3:2 or 2:3" })); }
    let from = match (pictures, music) { (true, false) => "paths of pictures to change or go by", (true, true) => "paths of pictures, or of a track, to change or go by", (false, true) => "path of a track to change or go by", _ => "" };
    let from = [from, if write { "text: the recording's path" } else { "" }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("; ");
    if !from.is_empty() { p.insert("from".into(), json!({"type": "array", "items": {"type": "string"}, "description": from})); }
    p.insert("put".into(), s(&format!("where it belongs in the project, like {}: the card's button puts the user's choice there", if pictures { "assets/logo.png" } else { "assets/intro.mp3" })));
    json!({"name": "make", "description": about, "inputSchema": {"type": "object", "properties": p, "required": [if write { "kind" } else { "prompt" }]}})
}

/// What a price is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Each { #[default] One, /** 1,000 letters read */ Letters, /** a second of it, however long it gets */ Second }

/// A model that makes one of them, at one of the user's providers.
#[derive(Clone, Debug, PartialEq)]
pub struct Maker {
    pub job: Job,
    pub id: String,
    pub name: String,
    pub via: String,
    model: String,
    url: String,
    var: String,
    /** dollars for `each`; None: the list does not say */ pub price: Option<f64>,
    each: Each,
    /** dollars per token, in and out, where it is charged by them */ per: Option<[f64; 2]>,
    /** it can go by a picture or a track given to it; a voice: it takes directions */ edits: bool,
    /** the pixels to ask for by shape, where its list says them */ sizes: Vec<(String, String)>,
    /** a voice's kind of file ("" as "mp3"), and the most letters it reads at once */ format: String,
    most: Option<usize>,
    /** it names no voices to choose from */ unnamed: bool,
    /** it only changes a picture that is given to it */ needs: bool,
    /** Antseed's: who sells it there, the cheapest first */ sellers: Vec<Seller>,
}

/// One who sells a model on Antseed's market.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Seller { peer: String, name: String, /** the model as this one calls it */ service: String, price: Option<f64>, per: Option<[f64; 2]>, /** the words a request to it may have; None: it does not say */ takes: Option<Vec<String>>, /** it takes pictures to change */ image: bool, /** a voice's kinds of file */ formats: Vec<String> }

impl Maker {
    fn json(&self) -> Value {
        json!({"id": self.id, "name": self.name, "via": self.via, "model": self.model, "url": self.url, "var": self.var, "price": self.price, "per": self.per, "edits": self.edits, "sizes": self.sizes, "job": self.job.id(), "each": match self.each { Each::One => "one", Each::Letters => "letters", Each::Second => "second" }, "format": self.format, "unnamed": self.unnamed, "most": self.most, "needs": self.needs, "sellers": self.sellers})
    }

    fn read(v: &Value) -> Option<Maker> {
        let s = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        Some(Maker { id: s("id")?, name: s("name")?, via: s("via")?, model: s("model")?, url: s("url")?, var: s("var")?, price: v["price"].as_f64(), per: serde_json::from_value(v["per"].clone()).unwrap_or_default(),
            edits: v["edits"] == true, sizes: serde_json::from_value(v["sizes"].clone()).unwrap_or_default(), job: v["job"].as_str().and_then(Job::of).unwrap_or_default(),
            each: match v["each"].as_str() { Some("letters") => Each::Letters, Some("second") => Each::Second, _ => Each::One }, format: s("format").unwrap_or_default(), most: v["most"].as_u64().map(|n| n as usize), unnamed: v["unnamed"] == true,
            needs: v["needs"] == true, sellers: serde_json::from_value(v["sellers"].clone()).unwrap_or_default() })
    }

    /// What its price is for, after the sum.
    fn unit(&self) -> &'static str {
        match (self.job, self.each) { (_, Each::Second) => "a second", (Job::Voice, _) => "for 1,000 letters", (Job::Music, _) => "a track", (Job::Write, _) => "an hour", _ => "a picture" }
    }

    /// What one is of what is counted: a voice's thousands of letters, a sound's seconds (None: how long it gets is its own to say).
    fn size(&self, words: &str) -> Option<f64> {
        if self.job == Job::Voice { Some(words.chars().count() as f64 / 1000.0) } else if self.each == Each::Second { self.secs(words) } else { Some(1.0) }
    }

    /// How long it is asked to be, where the request says that as a number: half a minute of music where the words name no length.
    fn secs(&self, words: &str) -> Option<f64> {
        if self.via != CHEAPER || self.each != Each::Second { return None }
        if self.model.starts_with("music") { Some(long(words).unwrap_or(30.0).clamp(3.0, 600.0)) } else { long(words).map(|s| s.clamp(0.5, 30.0)) }
    }

    /// What is made there goes off a plan the user has: no dollars for one.
    fn plan(&self) -> bool {
        models::LOGINS.iter().any(|l| l.name == self.via && l.plan)
    }

    fn openrouter(&self) -> bool {
        self.via == "OpenRouter"
    }

    /// The model as a request names it: at Antseed with the seller, or its gateway would pick one, at that one's price.
    fn asked_as(&self) -> String {
        self.sellers.first().map_or_else(|| self.model.clone(), |s| format!("{}@{}", s.peer, s.service))
    }

    fn url(&self) -> String {
        models::antseed_now(&self.url).trim_end_matches('/').to_string()
    }

    /// As it is for this one: a picture to change goes to a seller who takes one, at that seller's price.
    fn given(mut self, change: bool) -> Maker {
        if change && self.sellers.iter().any(|s| s.image) {
            self.sellers.retain(|s| s.image);
            (self.price, self.per) = (self.sellers[0].price, self.sellers[0].per);
        }
        self
    }

    /// OpenRouter's second entry for a model, at half the price: it is made some time within a day, by another way of asking.
    fn batch(&self) -> bool {
        self.openrouter() && self.model.ends_with(":batch")
    }

    /// It cannot be picked: whatever it is given, it cannot do it here.
    fn off(&self) -> bool {
        self.batch() || stt::never(self).is_some()
    }

    /// What there is to know of it before it is picked.
    fn says(&self) -> Option<&'static str> {
        if self.batch() { Some("only in batches, hours later") } else if let Some((short, _)) = stt::never(self) { Some(short) } else if self.needs { Some("only changes pictures") }
        // (what SubRouter's sellers write for it, one of them in Chinese: found under one word)
        else if self.model.to_lowercase().contains("nsfw") || self.model.contains("无限制") { Some("uncensored") } else { None }
    }

    /// Why it cannot do this one, by whether it is given something to go by.
    fn cannot(&self, given: bool) -> Option<String> {
        if self.batch() { return Some(format!("{} is made in batches, hours after it was asked for, which tazuna cannot do yet. The same model without “batch” makes it now", self.name)) }
        if let Some((_, why)) = stt::never(self) { return Some(format!("{} {why}", self.name)) }
        if self.needs && !given { return Some(format!("{} only changes pictures: it has to be given one", self.name)) }
        None
    }
}

// ── who can: from the providers' own lists, as they were last fetched (models.rs) ──

// All of them are listed, whatever they are for or let through: what one cannot do is said on it (`Maker::says`).

const CHEAPER: &str = "Cheaper Inference";
const QWEN: &str = "Qwen Cloud Token Plan";

/// How many seconds the words ask for: "30 seconds", "a 10-second loop", "1:30", "2 min", "30 Sekunden". Not "80s synths".
fn long(words: &str) -> Option<f64> {
    let t = words.to_lowercase();
    let w: Vec<&str> = t.split(|c: char| c.is_whitespace() || "-,;()".contains(c)).filter(|w| !w.is_empty()).collect();
    (0..w.len()).find_map(|i| {
        let end = w[i].find(|c: char| !c.is_ascii_digit() && c != '.' && c != ':').unwrap_or(w[i].len());
        let (n, unit) = w[i].split_at(end);
        if let Some((m, s)) = n.split_once(':') {
            return (unit.is_empty() && s.len() == 2).then(|| Some(m.parse::<f64>().ok()? * 60.0 + s.parse::<f64>().ok().filter(|s| *s < 60.0)?)).flatten();
        }
        let n: f64 = n.trim_end_matches('.').parse().ok()?;
        // (a decade is one word)
        if unit == "s" && n % 10.0 == 0.0 && n >= 50.0 { return None }
        let unit = if unit.is_empty() { w.get(i + 1)?.trim_end_matches(['.', ':', '!']) } else { unit.trim_end_matches(['.', ':', '!']) };
        let of = |all: &[&str]| all.contains(&unit);
        let one = if of(&["s", "sec", "secs", "second", "seconds", "sek", "sekunde", "sekunden", "detik"]) { 1.0 } else if of(&["min", "mins", "minute", "minutes", "minuten", "menit"]) { 60.0 } else { return None };
        Some(n * one).filter(|s| *s > 0.0)
    })
}

/// It only changes a picture, by its name.
fn needs(id: &str) -> bool {
    let id = id.to_lowercase();
    id.ends_with("-edit") || ["-fill", "remove-background", "upscale"].iter().any(|w| id.contains(w))
}

/// "gemini-nano-banana-2.1" as "Gemini Nano Banana 2.1".
fn nice(id: &str) -> String {
    tidy(&id.rsplit('/').next().unwrap_or(id).split(['-', '_', ' ']).filter(|w| !w.is_empty()).map(|w| match w {
        "gpt" | "mai" | "nai" | "nsfw" | "tts" | "stt" | "asr" | "hd" => w.to_uppercase(),
        _ => { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
    }).collect::<Vec<_>>().join(" "))
}

/// A version that lost its dot has it again: "GPT Image 2 6 Flare", "Seedream V5 5", "Qwen3 0 6b".
fn tidy(name: &str) -> String {
    let digits = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    let mut out: Vec<String> = vec![];
    for w in name.split_whitespace() {
        let last = out.last().map(|l| l.trim_start_matches(['v', 'V']).to_string()).unwrap_or_default();
        let w = match w { "Hd" => "HD", "Xl" => "XL", "Sdxl" => "SDXL", "Elevenlabs" => "ElevenLabs", "Assemblyai" => "AssemblyAI", w => w };
        let small = w.strip_suffix('b').is_some_and(digits) && matches!(last.as_str(), "0" | "1");
        if last.len() == 1 && digits(&last) && w.len() <= 2 && (digits(w) || small) { let l = out.last_mut().unwrap(); l.push('.'); l.push_str(w) } else { out.push(w.into()) }
    }
    out.join(" ")
}

fn maker(via: &str, (url, var): (&str, &str), model: &str, name: String) -> Maker {
    Maker { id: format!("{}:{model}", via.to_lowercase()), name, via: via.into(), model: model.into(), url: url.into(), var: var.into(), price: None, per: None, edits: false, sizes: vec![], job: Job::Picture, each: Each::One, format: String::new(), most: None, unnamed: false, needs: false, sellers: vec![] }
}

/// OpenRouter's (`/models?output_modalities=image`): a price for a picture is written there as one for 4,175 tokens (4,096 with
/// some), checked on 2026-12-31 against the price list of single models ($0.01 for Muse Image 2).
fn on_openrouter(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    let has = |x: &Value, k: &str, w: &str| x["architecture"][k].as_array().is_some_and(|a| a.iter().any(|m| m == w));
    let data = list["data"].as_array().or(list.as_array());
    data.into_iter().flatten().filter(|x| has(x, "output_modalities", "image")).filter_map(|x| {
        let id = x["id"].as_str()?;
        let name = x["name"].as_str().map(|n| n.split_once(": ").map_or(n, |n| n.1).to_string()).unwrap_or_else(|| nice(id));
        let p = |k: &str| x["pricing"][k].as_str().and_then(|p| p.parse::<f64>().ok()).or(x["pricing"][k].as_f64()).unwrap_or(0.0);
        let mut m = maker("OpenRouter", at, id, name);
        m.edits = has(x, "input_modalities", "image");
        m.needs = m.edits && (needs(id) || !has(x, "input_modalities", "text"));
        m.price = Some(p("image_output")).filter(|t| *t > 0.0 && p("prompt") == 0.0).and_then(|t| [4175.0, 4096.0].iter().map(|n| t * n).find(|d| (d * 1e4 - (d * 1e4).round()).abs() < 0.02).map(|d| (d * 1e4).round() / 1e4));
        Some(m)
    }).collect()
}

/// OpenRouter's that make music, from the list of those that also write: at a price for each request.
fn tunes_on_openrouter(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    let has = |x: &Value, k: &str| x["architecture"][k].as_array().is_some_and(|a| a.iter().any(|m| m == "audio"));
    list["data"].as_array().or(list.as_array()).into_iter().flatten().filter_map(|x| {
        let (id, price) = (x["id"].as_str().filter(|_| has(x, "output_modalities"))?, x["pricing"]["request"].as_str()?.parse::<f64>().ok().filter(|p| *p > 0.0)?);
        let name = x["name"].as_str().map_or_else(|| nice(id), |n| n.split_once(": ").map_or(n, |n| n.1).to_string());
        Some(Maker { job: Job::Music, price: Some(price), edits: has(x, "input_modalities"), ..maker("OpenRouter", at, id, name) })
    }).collect()
}

/// OpenRouter's voices (models.rs `voice_list`): by the letter, or by tokens; what is charged by the second makes sounds of
/// any kind from a description, so it stands with the music.
fn voices_on_openrouter(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    list["data"].as_array().into_iter().flatten().filter_map(|x| {
        let id = x["id"].as_str()?;
        let mut m = maker("OpenRouter", at, id, x["name"].as_str().map_or_else(|| nice(id), String::from));
        speaks(&mut m, x);
        match (x["in"].as_f64().unwrap_or(0.0), x["out"].as_f64().unwrap_or(0.0)) {
            (0.0, 0.0) => m.price = id.ends_with(":free").then_some(0.0),
            (0.0, s) => (m.job, m.each, m.price, m.edits) = (Job::Music, Each::Second, Some(s), false),
            (l, 0.0) => m.price = Some(l * 1000.0),
            (i, o) => m.per = Some([i, o]),
        }
        Some(m)
    }).collect()
}

/// `m` as one that reads aloud, with what OpenRouter's list has on it.
fn speaks(m: &mut Maker, x: &Value) {
    let has = |f: &str| x["formats"].as_array().is_some_and(|a| a.iter().any(|v| v == f));
    (m.job, m.each, m.edits, m.most) = (Job::Voice, Each::Letters, x["how"] == true, x["most"].as_u64().map(|n| n as usize));
    m.unnamed = x["voices"].as_array().is_some_and(Vec::is_empty);
    // (an MP3 plays everywhere and is small; bare samples are put in a file here, sound.rs `wav`)
    m.format = ["mp3", "wav", "pcm"].into_iter().find(|f| has(f)).unwrap_or("mp3").into();
}

/// SubRouter's: a price where the model has one, or where all who sell it there ask the same. `said`: OpenRouter's voices, by
/// whose names SubRouter sells the same ones.
fn on_subrouter(list: &str, at: (&str, &str), said: &Value) -> Vec<Maker> {
    #[derive(serde::Deserialize)]
    struct List { data: Vec<Model> }
    #[derive(serde::Deserialize)]
    struct Model { #[serde(default)] model_name: String, #[serde(default)] quota_type: u8, #[serde(default)] model_price: f64, #[serde(default)] supported_endpoint_types: Option<Vec<String>>, #[serde(default)] provider_prices: Option<Vec<Offer>> }
    #[derive(serde::Deserialize)]
    struct Offer { #[serde(default)] category: Option<String>, #[serde(default)] is_per_call: bool, #[serde(default)] fixed_price: f64, #[serde(default)] input_price: f64, #[serde(default)] output_price: f64, #[serde(default)] billing_expr: Option<String> }
    let Ok(list) = serde_json::from_str::<List>(list) else { return vec![] };
    list.data.into_iter().filter_map(|x| {
        let (id, ways, by) = (x.model_name.as_str(), x.supported_endpoint_types.unwrap_or_default(), x.provider_prices.unwrap_or_default());
        let tokens = || by.iter().filter(|o| !o.is_per_call && o.output_price > 0.0).map(|o| [o.input_price / 1e6, o.output_price / 1e6]).reduce(|a, b| if b[1] < a[1] { b } else { a });
        if ways.iter().any(|w| w == "audio-transcription") { return Some(stt::on_subrouter(at, id, tokens())) }
        let of = |w: &str| by.iter().any(|o| o.category.as_deref().is_some_and(|c| c.contains(w)));
        if ways.iter().any(|w| w == "audio-speech") {
            let mut m = maker("SubRouter", at, id, nice(id));
            speaks(&mut m, sound::entry(said, id).unwrap_or(&Value::Null));
            // ("strlen(…) * 15.3": dollars for a million letters)
            let letter = |o: &Offer| o.billing_expr.as_deref().filter(|e| e.contains("strlen("))?.rsplit('*').next()?.trim_matches(|c: char| !c.is_ascii_digit()).parse::<f64>().ok();
            m.price = by.iter().map(letter).reduce(|a, b| if a == b { a } else { None }).flatten().map(|p| (p * 1e3).round() / 1e6);
            return Some(m);
        }
        if id.contains("lyria") { return Some(Maker { job: Job::Music, ..maker("SubRouter", at, id, nice(id)) }) }
        let way = |w: &str| ways.iter().any(|x| x == w);
        if !way("image-generation") && !way("image-edit") && !way("openai-image") && !of("image") { return None }
        let mut m = maker("SubRouter", at, id, nice(id));
        m.needs = needs(id) || way("image-edit") && !way("image-generation");
        m.edits = m.needs || way("image-edit");
        let one = by.first().map_or(0.0, |o| o.fixed_price);
        m.price = Some(if x.quota_type == 1 { x.model_price } else if by.iter().all(|o| o.is_per_call && o.fixed_price == one) { one } else { 0.0 }).filter(|p| *p > 0.0);
        let all = by.iter().filter(|o| !o.is_per_call && o.output_price > 0.0).map(|o| [o.input_price / 1e6, o.output_price / 1e6]).collect::<Vec<_>>();
        m.per = (all.len() == by.len() && !by.is_empty()).then(|| all.into_iter().reduce(|a, b| if b[1] < a[1] { b } else { a })).flatten().filter(|_| m.price.is_none());
        Some(m)
    }).collect()
}

/// Mortera's: rupiah a picture, by how large it is, or a letter read. (Its list has "image" alone as what some take, which
/// draw from words all the same: Muse Image 2, tried on 2026-12-31.)
fn on_mortera(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    let data = list["data"].as_array().or(list.as_array());
    data.into_iter().flatten().filter_map(|x| {
        let (id, takes, p) = (x["id"].as_str()?, x["architecture"]["input_modalities"].as_array()?, &x["pricing"]);
        if x["capabilities"]["transcription"] == true { return Some(stt::on_mortera(x, id, at)) }
        if x["architecture"]["output_modalities"] == json!(["audio"]) {
            let mut m = maker("Mortera", at, id, x["name"].as_str().map_or_else(|| nice(id), String::from));
            speaks(&mut m, &Value::Null);
            m.price = p["unit_prices"]["perUnit"]["default"].as_f64().filter(|_| p["unit_prices"]["unit"] == "character").map(|r| r * 1000.0 / crate::engine::IDR_PER_USD);
            return Some(m);
        }
        if x["architecture"]["output_modalities"] != json!(["image"]) { return None }
        let mut m = maker("Mortera", at, id, x["name"].as_str().map_or_else(|| nice(id), String::from));
        m.edits = takes.iter().any(|t| t == "image");
        m.needs = m.edits && needs(id);
        let (spec, per) = (&p["generation_spec"], &p["unit_prices"]["perUnit"]);
        // (no size said: it makes the one it is set to)
        let size = if spec["sizeMode"] == "pixels" { "1k" } else { spec["defaultResolution"].as_str().unwrap_or("1k") };
        m.price = per[size].as_f64().or(per["default"].as_f64()).filter(|_| p["unit_prices"]["unit"] == "image").map(|r| r / crate::engine::IDR_PER_USD);
        m.sizes = spec["pixelSizes"].as_object().into_iter().flatten().filter_map(|(shape, s)| Some((shape.clone(), s["1k"].as_str()?.to_string()))).collect();
        Some(m)
    }).collect()
}

/// Cheaper Inference's: a picture at a price of its own or by its tokens, a voice by the letter or by tokens, and, which its list
/// has among the voices, music and sounds by the second. `said`: as at SubRouter.
fn on_cheaper(list: &str, at: (&str, &str), said: &Value) -> Vec<Maker> {
    #[derive(serde::Deserialize)]
    struct List { data: Vec<Model> }
    #[derive(serde::Deserialize)]
    struct Model { id: String, #[serde(default)] r#type: String, #[serde(default)] owned_by: Option<String>, #[serde(default)] is_free: Option<bool>, #[serde(default)] supported_endpoints: Option<Vec<String>>, #[serde(default)] capabilities: Option<Can>, #[serde(default)] pricing: Option<Price> }
    #[derive(serde::Deserialize, Default)]
    struct Can { #[serde(default)] image_edit: Option<bool> }
    #[derive(serde::Deserialize, Default)]
    struct Price { #[serde(default)] input_per_million: Value, #[serde(default)] output_per_million: Value, #[serde(default)] image_output_per_million: Value, #[serde(default)] media_unit_price: Value, #[serde(default)] media_unit: Option<String> }
    let Ok(list) = serde_json::from_str::<List>(list) else { return vec![] };
    let usd = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok()).or(v.as_f64()).filter(|d| d.is_finite() && *d > 0.0);
    let to = |d: f64, by: f64| (d / by * 1e12).round() / 1e12;
    list.data.into_iter().filter_map(|x| {
        let (id, p, free) = (x.id.as_str(), x.pricing.unwrap_or_default(), x.is_free == Some(true));
        let (input, output, unit) = (usd(&p.input_per_million), usd(&p.output_per_million), p.media_unit.as_deref().unwrap_or_default());
        let mut m = maker(CHEAPER, at, id, nice(id));
        match x.r#type.as_str() {
            "image" => {
                let ways = x.supported_endpoints.unwrap_or_default();
                m.needs = needs(id) || !ways.is_empty() && ways.iter().all(|w| w.ends_with("/edits"));
                m.edits = m.needs || x.capabilities.unwrap_or_default().image_edit == Some(true);
                match usd(&p.image_output_per_million) {
                    Some(o) => m.per = Some([to(input.unwrap_or(0.0), 1e6), to(o, 1e6)]),
                    None => m.price = usd(&p.media_unit_price).filter(|_| unit == "image"),
                }
            }
            "speech" if unit == "second" => {
                // ("Music V2.5": whose it is says more)
                m.name = [x.owned_by.unwrap_or_default(), m.name].join(" ").trim().to_string();
                (m.job, m.each, m.price, m.format) = (Job::Music, Each::Second, input.map(|d| to(d, 1e6)), "mp3".into());
            }
            "speech" => {
                speaks(&mut m, sound::entry(said, id).unwrap_or(&Value::Null));
                match output { Some(o) => m.per = Some([to(input.unwrap_or(0.0), 1e6), to(o, 1e6)]), None => m.price = input.map(|d| to(d, 1e3)) }
            }
            "transcription" => m = stt::on_cheaper(at, id, &x.owned_by.unwrap_or_default(), [input, output], unit == "token"),
            _ => return None,
        }
        if free { (m.price, m.per) = (Some(0.0), None) }
        Some(m)
    }).collect()
}

/// Mistral's voices (models.rs `refresh_mistral_voices`): its list has no prices. A model it has under two names stands there once.
fn on_mistral(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    let mut had: Vec<String> = vec![];
    list["data"].as_array().into_iter().flatten().filter_map(|x| {
        let id = x["id"].as_str()?;
        if had.iter().any(|h| h == id) { return None }
        had.extend(x["aliases"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)));
        if ["audio_transcription", "audio_transcription_realtime"].iter().any(|c| x["capabilities"][*c] == true) { return Some(stt::on_mistral(x, id, at)) }
        let mut m = maker("Mistral", at, id, x["name"].as_str().map_or_else(|| nice(id), String::from));
        speaks(&mut m, &Value::Null);
        Some(m)
    }).collect()
}

/// Those on Qwen Cloud's plan, whose list has names alone: paid by the plan.
fn on_qwen(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    list["data"].as_array().into_iter().flatten().filter_map(|x| {
        let id = x["id"].as_str()?;
        if id.contains("-asr") { return Some(stt::on_qwen(id, at)) }
        let mut m = maker(QWEN, at, id, nice(id));
        if id.contains("tts") { speaks(&mut m, &json!({"voices": []})) } else if id.contains("image") { m.edits = true } else { return None }
        Some(m)
    }).collect()
}

/// OmniRoute's, a gateway on this computer: what is connected there is paid there, or free.
fn on_omniroute(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    list["data"].as_array().into_iter().flatten().filter(|x| x["type"] == "image").filter_map(|x| {
        let id = x["id"].as_str()?;
        let mut m = maker("OmniRoute", at, id, x["name"].as_str().map_or_else(|| nice(id), String::from));
        m.edits = x["input_modalities"].as_array().is_some_and(|a| a.iter().any(|t| t == "image"));
        (m.needs, m.price) = (m.edits && needs(id), Some(0.0));
        let sizes: Vec<(f64, &str)> = x["supported_sizes"].as_array().into_iter().flatten().filter_map(|s| { let s = s.as_str()?; let (w, h) = s.split_once('x')?; Some((w.parse::<f64>().ok()? / h.parse::<f64>().ok()?, s)) }).collect();
        // (the last of those that are as near: the largest)
        let near = |r: f64| sizes.iter().rev().min_by(|a, b| (a.0.ln() - r.ln()).abs().total_cmp(&(b.0.ln() - r.ln()).abs())).map(|s| s.1.to_string());
        m.sizes = SHAPES.iter().filter_map(|s| Some((s.0.to_string(), near(s.1)?))).collect();
        Some(m)
    }).collect()
}

/// Antseed's answers on who sells pictures and voices, as tazuna keeps them (models.rs `refresh_antseed_makers`): of each model
/// what `on_antseed` reads, its sellers the cheapest first. A seller with a price from … to … is taken at the higher one, so
/// that nothing costs more than was said; who gives it away to holders of Antseed's own coin alone comes after who does to all.
pub fn trim_antseed(data: &[Value]) -> Vec<Value> {
    data.iter().filter_map(|m| {
        let voice = match m["type"].as_str()? { "speech" => true, "image" => false, _ => return None };
        let mut by: Vec<(bool, Seller, Value)> = m["peers"].as_array()?.iter().filter_map(|p| {
            let (can, usd) = (&p["capabilities"], |k: &str| p[k].as_f64().filter(|d| d.is_finite() && *d >= 0.0));
            let list = |v: &Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>()).filter(|a| !a.is_empty());
            let units = p["unitBillingModels"]["openai-audio-speech"]["components"].as_array();
            // (by the letter; any other way of counting is not known here)
            let price = if voice { units.filter(|u| u.len() == 1 && u[0]["unit"] == "input_characters").and_then(|u| u[0]["priceUsd"].as_f64()).map(|d| (d * 1e12).round() / 1e9) } else { usd("maxImageUsdPerImage") };
            let per = (!voice && price.is_none()).then(|| Some([usd("inputUsdPerMillion")? / 1e6, usd("outputUsdPerMillion")? / 1e6])).flatten().filter(|p| p[1] > 0.0);
            let takes = list(&can["supportedParameters"]);
            let image = takes.as_ref().map_or_else(|| can["inputs"].as_array().is_some_and(|i| i.iter().any(|x| x == "image")), |t| t.iter().any(|x| x == "image"));
            let peer = p["peerId"].as_str().filter(|i| i.len() == 40)?;
            Some((p["freeTier"]["base"]["stakersOnly"] == true && price == Some(0.0), Seller { peer: peer.into(), name: p["displayName"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&peer[..8]).into(),
                service: p["serviceId"].as_str().or(m["id"].as_str())?.into(), price, per, takes, image, formats: list(&can["speech"]["formats"]).unwrap_or_default() }, can["speech"]["voices"].clone()))
        }).collect();
        by.sort_by(|a, b| a.1.price.unwrap_or(f64::MAX).total_cmp(&b.1.price.unwrap_or(f64::MAX)).then(a.0.cmp(&b.0)));
        let voices = by.iter().map(|b| &b.2).chain([&m["voices"]]).find(|v| v.as_array().is_some_and(|a| !a.is_empty())).cloned().unwrap_or_else(|| json!([]));
        (!by.is_empty()).then(|| json!({"id": m["id"], "name": m["name"], "type": m["type"], "voices": voices, "sellers": by.into_iter().map(|b| b.1).collect::<Vec<_>>()}))
    }).collect()
}

/// Antseed's, a market: each model with who sells it, at the cheapest one's price. One some give away and others sell stands
/// there twice, so that what was picked as free never costs.
fn on_antseed(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    list["data"].as_array().into_iter().flatten().flat_map(|x| {
        let id = x["id"].as_str().unwrap_or_default();
        let all: Vec<Seller> = serde_json::from_value(x["sellers"].clone()).unwrap_or_default();
        let name = x["name"].as_str().map_or_else(|| nice(id), |n| tidy(n.rsplit('/').next().unwrap_or(n))).trim_start_matches("Tts ").trim_start_matches("TTS ").to_string();
        let (free, paid): (Vec<Seller>, Vec<Seller>) = all.into_iter().partition(|s| s.price == Some(0.0));
        [(free, ":free", " (free)"), (paid, "", "")].into_iter().filter(|s| !s.0.is_empty() && !id.is_empty()).map(|(mut by, tail, said)| {
            let mut m = maker("Antseed", at, id, format!("{name}{said}"));
            m.id.push_str(tail);
            if x["type"] == "speech" {
                (m.job, m.each, m.unnamed) = (Job::Voice, Each::Letters, x["voices"].as_array().is_none_or(Vec::is_empty));
                m.format = ["mp3", "wav", "pcm"].into_iter().find(|f| by[0].formats.iter().any(|x| x == f)).unwrap_or("mp3").into();
                // (another seller only in its place who sends the same kind of file)
                let first = by[0].peer.clone();
                by.retain(|s| s.peer == first || s.formats.contains(&m.format));
            } else { (m.edits, m.needs) = (by.iter().any(|s| s.image), needs(id)) }
            (m.price, m.per, m.sellers) = (by[0].price, by[0].per, by);
            m
        }).collect::<Vec<_>>()
    }).collect()
}

/// Every maker of the user's providers, where there is a key.
pub fn makers() -> Vec<Maker> {
    let Ok(dir) = crate::labels::dir() else { return vec![] };
    let text = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let value = |f: &str| serde_json::from_str::<Value>(&text(f)).unwrap_or_default();
    let said = value(models::OPENROUTER_VOICES);
    ["OpenRouter", "SubRouter", "Mortera", "Antseed", CHEAPER, "Mistral", QWEN, "OmniRoute"].into_iter().filter_map(|n| {
        let l = models::LOGINS.iter().find(|l| l.name == n)?;
        let at = (l.url, *l.vars.iter().find(|v| models::key(v).is_some_and(|k| k != "signed-in"))?);
        Some(match n {
            "OpenRouter" => {
                let (own, all) = (on_openrouter(&value(models::OPENROUTER_IMAGES), at), value("openrouter-models.json"));
                let own = if own.is_empty() { on_openrouter(&all, at) } else { own };
                own.into_iter().chain(tunes_on_openrouter(&all, at)).chain(voices_on_openrouter(&said, at)).chain(stt::on_openrouter(&value(models::OPENROUTER_WRITERS), at)).collect()
            }
            "SubRouter" => on_subrouter(&text("subrouter-pricing.json"), at, &said),
            "Antseed" => on_antseed(&value(models::ANTSEED_MAKERS), at).into_iter().chain(stt::on_antseed(&value("antseed-models.json"), at)).collect(),
            CHEAPER => on_cheaper(&text("cheaperinference-models.json"), at, &said),
            "Mistral" => on_mistral(&value(models::MISTRAL_VOICES), at),
            QWEN => on_qwen(&value("qwen-cloud-token-plan-models.json"), at),
            "OmniRoute" => on_omniroute(&value("omniroute-models.json"), at),
            _ => on_mortera(&value("mortera-models.json"), at),
        })
    }).flatten().collect()
}

// ── the setting: {"picture": {…}, "music": {…}, "voice": {…}, "see": {…} (see.rs), "ask_from": 0.1, "seen": {id: {"cost": 0.04, "secs": 14}}} ──

pub(crate) fn setting_file() -> Option<PathBuf> {
    // (a test never reads or changes the user's own)
    if cfg!(test) { return None }
    crate::platform::home().map(|h| h.join(".config/tazuna/jobs.json"))
}

pub(crate) fn kept(file: Option<PathBuf>) -> Value {
    file.and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

/// Written whole: another chat that read the file as it was being written found nobody picked, and what it then kept itself
/// lost the user's picks. One at a time, across every tazuna that runs: each changes what the one before it wrote.
pub(crate) fn keep(file: Option<PathBuf>, change: impl FnOnce(&mut Value)) -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let file = file.ok_or("no home folder")?;
    let _ = file.parent().map(std::fs::create_dir_all);
    // (a disk that has no locks: as good as it goes without)
    let _others = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(file.with_extension("lock")).and_then(|f| f.lock().map(|()| f));
    let mut v = kept(Some(file.clone()));
    change(&mut v);
    crate::mcpc::write_private(&file, &v).map_err(|e| format!("{e:#}"))
}

#[cfg(test)]
thread_local! { /// A test's own makers.
    static CHOSEN: std::cell::RefCell<Vec<Maker>> = const { std::cell::RefCell::new(vec![]) } }

/// A maker for a test, on its own thread (none: nobody): at `url`, `price` a picture.
#[cfg(test)]
pub fn makes(at: Option<(&str, Option<f64>)>) {
    CHOSEN.set(at.map(|(url, price)| Maker { price, edits: true, ..maker("X", (url, "TAZUNA_TEST_MAKE_KEY"), "m", "M".into()) }).into_iter().collect());
}

/// A maker for each of these, on a test's own thread, at an address where nobody answers.
#[cfg(test)]
pub fn does(jobs: &[Job]) {
    CHOSEN.set(jobs.iter().map(|j| Maker { job: *j, price: Some(0.01), ..maker("X", ("http://127.0.0.1:9", "TAZUNA_TEST_MAKE_KEY"), "m", "M".into()) }).collect());
}

/// Who makes these: picked, and with a key still.
pub fn chosen(job: Job) -> Option<Maker> {
    #[cfg(test)]
    if let Some(m) = CHOSEN.with_borrow(|c| c.iter().find(|m| m.job == job).cloned()) { return Some(m) }
    Maker::read(&kept(setting_file())[job.id()]).filter(|m| m.job == job && models::key(&m.var).is_some())
}

/// What there is a model for.
pub fn on() -> Vec<Job> {
    Job::ALL.into_iter().filter(|j| chosen(*j).is_some()).collect()
}

/// The one named `id`, as its provider's list has it now; the one picked as it was picked, where the list lost it.
fn named(job: Job, id: &str) -> Option<Maker> {
    let mine = chosen(job).filter(|m| m.id == id);
    makers().into_iter().find(|m| m.job == job && m.id == id).or(mine)
}

/// Picks who makes them (None: nobody).
pub fn pick(job: Job, id: Option<&str>) -> Result<(), String> {
    let m = match id { Some(id) => Some(named(job, id).ok_or("none of your providers has that model any more")?), None => None };
    if let Some(why) = m.as_ref().filter(|m| m.off()).and_then(|m| m.cannot(true)) { return Err(why) }
    // (its voices, which can take ten seconds to come: there by the time the first one is asked for)
    if let Some(m) = m.clone().filter(|m| m.job == Job::Voice && !cfg!(test)) { std::thread::spawn(move || sound::voices(&m.via, &m.model, &m.url, &models::key(&m.var).unwrap_or_default())); }
    keep(setting_file(), |v| v[job.id()] = m.map_or(Value::Null, |m| m.json()))
}

/// From how many dollars on the user is asked first (0: always; None: never).
pub fn ask_from(dollars: Option<f64>) -> Result<(), String> {
    keep(setting_file(), |v| v["ask_from"] = json!(dollars.filter(|d| d.is_finite() && *d >= 0.0)))
}

fn asks_from(v: &Value) -> Option<f64> {
    if v.get("ask_from").is_some_and(Value::is_null) { None } else { Some(v["ask_from"].as_f64().unwrap_or(0.1)) }
}

/// The setting as the window draws it (`Jobs` in making.ts).
pub fn view() -> Value {
    let mut v = shown(&kept(setting_file()), makers());
    // (who looks at pictures is a job like these in the window, see.rs)
    if let Some(l) = v["list"].as_array_mut() {
        let all = crate::app_catalog().unwrap_or_default();
        l.extend([crate::see::view(&all), crate::hear::job(&all)]);
    }
    if let Ok(base) = crate::labels::dir() { v["kept"] = room(&base) }
    v
}

/// Where all of it lies in tazuna's folder `base`, written the system's own way throughout: on Windows `base` has both kinds of
/// slash in it, and its Explorer opens another folder for such a path.
fn made(base: &Path) -> PathBuf { base.join("made").components().collect() }

/// What the files made so far take, over every conversation: how many, their bytes, and where they are.
pub fn room(base: &Path) -> Value {
    let dir = made(base);
    let (mut n, mut bytes) = (0u64, 0u64);
    for f in chats(&dir).iter().flat_map(|d| files_in(d)) { n += 1; bytes += f.metadata().map_or(0, |m| m.len()) }
    json!({"files": n, "bytes": bytes, "dir": dir})
}

/// The conversations' folders in `made`, and what a folder there holds: this file's own kind alone, no link followed.
fn chats(made: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(made).into_iter().flatten().flatten().filter(|d| d.file_type().is_ok_and(|t| t.is_dir())).map(|d| d.path()).collect()
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let ours = |p: &Path| p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "webp", "gif", "svg", "mp3", "wav", "ogg", "flac", "m4a"].contains(&e) || e == "txt" && p.file_stem().and_then(|s| s.to_str()?.rsplit_once('-')).is_some_and(|n| n.1.parse::<u32>().is_ok()));
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.file_type().is_ok_and(|t| t.is_file())).map(|f| f.path()).filter(|p| ours(p)).collect()
}

/// Deletes what was made, in every conversation (the user's, asked first by who calls). What was put in a project is a copy
/// there and stays. A conversation's folder goes once it is empty.
pub fn clear(base: &Path) -> Result<(), String> {
    if !STOPS.lock().unwrap().is_empty() { return Err("something is being made right now: clear them once it is done".into()) }
    let mut not = None;
    for d in chats(&made(base)) {
        for f in files_in(&d) { if let Err(e) = std::fs::remove_file(&f) { not.get_or_insert(format!("{}: {e}", f.display())); } }
        let _ = std::fs::remove_dir(&d);
    }
    not.map_or(Ok(()), Err)
}

/// Whether one of the models picked is at this provider.
pub fn uses(via: &str) -> bool {
    Job::ALL.into_iter().any(|j| chosen(j).is_some_and(|m| m.via == via))
}

/// OpenRouter's lists of models that make pictures, of voices and of those that write speech down, and Mistral's, fetched where there is none yet or it is over a day old (the
/// hourly one may be an hour away for who has just added a key), and Antseed's, whose sellers change by the hour; `then` as
/// they come. At most one try in ten minutes.
pub fn look(then: impl Fn() + Send + 'static) {
    static TRIED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let (pictures, voices) = (models::key("OPENROUTER_API_KEY").is_some() && models::day_old(models::OPENROUTER_IMAGES), models::voices_wanted());
    let market = models::key("ANTSEED_API_KEY").is_some() && models::older(models::ANTSEED_MAKERS, 3600);
    let mistral = models::key("MISTRAL_API_KEY").is_some() && models::day_old(models::MISTRAL_VOICES);
    let writers = models::key("OPENROUTER_API_KEY").is_some() && models::day_old(models::OPENROUTER_WRITERS);
    if cfg!(test) || !pictures && !voices && !market && !mistral && !writers { return }
    let mut tried = TRIED.lock().unwrap();
    if tried.is_some_and(|t| t.elapsed().as_secs() < 600) { return }
    *tried = Some(std::time::Instant::now());
    std::thread::spawn(move || {
        if pictures { models::refresh_images() }
        if writers { models::refresh_writers() }
        if voices { models::refresh_voices() }
        if mistral { models::refresh_mistral_voices() }
        if pictures || voices || mistral || writers { then() }
        // (from the user's own gateway, which may be a slow line away)
        if market { models::refresh_antseed_makers(); then() }
    });
}

fn shown(v: &Value, all: Vec<Maker>) -> Value {
    json!({"ask_from": asks_from(v), "list": Job::ALL.map(|job| {
        let (pick, mut all) = (Maker::read(&v[job.id()]), all.iter().filter(|m| m.job == job).cloned().collect::<Vec<_>>());
        // (a model picked never goes away by itself, whatever its provider's list says today)
        if let Some(p) = &pick && !all.iter().any(|m| m.id == p.id) { all.insert(0, p.clone()) }
        json!({"id": job.id(), "pick": pick.map(|p| p.id), "models": all.iter().map(|m| {
            // (music is always made anew, also when it is to be changed)
            let mut j = json!({"id": m.id, "name": m.name, "via": m.via, "price": m.price, "unit": m.unit(), "edits": m.edits || job == Job::Music});
            if let Some(c) = v["seen"][&m.id]["cost"].as_f64().filter(|_| m.price.is_none()) { j["last"] = json!(c) }
            if m.unnamed { j["unnamed"] = json!(true) }
            if m.needs { j["needs"] = json!(true) }
            // (to change one it may go to another seller, at another price)
            if m.edits && let c = m.clone().given(true) && c.price != m.price { j["change"] = json!(c.price) }
            if let Some(s) = m.says() { j["says"] = json!(s) }
            if m.plan() { j["about"] = json!("on your plan") }
            if m.off() { j["off"] = json!(m.cannot(true)) }
            j
        }).collect::<Vec<_>>()})
    })})
}

/// The terminal's lists as they were last shown: `/image 3` means what stood there then.
static NAMED: Mutex<[Vec<String>; 4]> = Mutex::new([const { Vec::new() }; 4]);

pub fn numbered(job: Job, n: usize) -> Option<String> {
    NAMED.lock().unwrap()[job as usize].get(n.checked_sub(1)?).cloned()
}

/// The setting for the terminal (`/image`, `/music`, `/speak`, `/transcribe`), line by line, and whether a line stands back: the models whose
/// name or provider has `q` in it, those with a price first.
pub fn panel(job: Job, q: &str, no: Option<&str>) -> Vec<(String, bool)> {
    let v = kept(setting_file());
    lines(job, &v, makers(), q, no)
}

fn lines(job: Job, v: &Value, all: Vec<Maker>, q: &str, no: Option<&str>) -> Vec<(String, bool)> {
    let (pick, c) = (Maker::read(&v[job.id()]), job.command());
    let mut out: Vec<(String, bool)> = no.map(|n| (n.to_string(), false)).into_iter().collect();
    out.push((match &pick {
        Some(m) => format!("{} through {} {}, when the agent asks for {} or you write /{c} and {}. /{c} off ends that.", m.name, m.via, job.does(), if job == Job::Picture { "one" } else { "it" }, match job { Job::Picture => "what it should show", Job::Music => "what it should sound like", Job::Voice => "what it should read", Job::Write => "which recording" }),
        None => format!("Nobody {} yet: pick a model by its number, /{c} 1.", job.does()),
    }, false));
    let words: Vec<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
    let mut all: Vec<Maker> = all.into_iter().filter(|m| m.job == job).filter(|m| { let t = format!("{} {} {}", m.name, m.model, m.via).to_lowercase(); words.iter().all(|w| t.contains(w)) }).collect();
    // (what is charged by the second is no price beside one for a whole track)
    all.sort_by(|a, b| (a.each == Each::Second).cmp(&(b.each == Each::Second)).then(a.price.unwrap_or(f64::MAX).total_cmp(&b.price.unwrap_or(f64::MAX))).then(a.name.cmp(&b.name)));
    if all.is_empty() {
        out.push((if words.is_empty() { format!("None of your providers has one. {} do: /login adds one.", if job == Job::Write { "OpenRouter, Cheaper Inference, Mortera, Mistral and SubRouter" } else if job == Job::Music { "OpenRouter, SubRouter and Cheaper Inference" } else { "OpenRouter, SubRouter, Mortera, Antseed and Cheaper Inference" }) } else { format!("No model for {} has “{q}” in its name.", match job { Job::Picture => "pictures", Job::Music => "music and sounds", Job::Voice => "voices", Job::Write => "speech to text" }) }, true));
        NAMED.lock().unwrap()[job as usize].clear();
        return out;
    }
    let more = all.len().saturating_sub(30);
    all.truncate(30);
    NAMED.lock().unwrap()[job as usize] = all.iter().map(|m| m.id.clone()).collect();
    out.push((String::new(), true));
    let unit = |m: &Maker| if job == Job::Picture { String::new() } else { format!(" {}", m.unit()) };
    for (i, m) in all.iter().enumerate() {
        let cost = m.price.map(|p| if p == 0.0 { "free".into() } else { format!("{}{}", dollars(p), unit(m)) }).or_else(|| v["seen"][&m.id]["cost"].as_f64().map(|c| format!("{}{} last time", dollars(c), unit(m)))).unwrap_or_else(|| if m.plan() { "on your plan" } else { "its price is not listed" }.into());
        out.push((format!("{:>2}  {} through {}, {cost}{}", i + 1, m.name, m.via, m.says().map_or(String::new(), |s| format!(", {s}"))), pick.as_ref().is_some_and(|p| p.id != m.id)));
    }
    if more > 0 { out.push((format!("and {more} more: /{c} find and a word of its name"), true)) }
    out
}

// ── what is asked for ──

/// The shapes: as OpenRouter names them, how wide for their height, the pixels GPT Image takes and those others do.
const SHAPES: [(&str, f64, &str, &str); 7] = [
    ("1:1", 1.0, "1024x1024", "1024x1024"), ("16:9", 16.0 / 9.0, "1536x1024", "1792x1024"), ("9:16", 9.0 / 16.0, "1024x1536", "1024x1792"), ("4:3", 4.0 / 3.0, "1536x1024", "1152x864"),
    ("3:4", 0.75, "1024x1536", "864x1152"), ("3:2", 1.5, "1536x1024", "1536x1024"), ("2:3", 2.0 / 3.0, "1024x1536", "1024x1536")];

/// A shape said by name, by its sides ("1920x1080", "16:9") or as a number: the nearest of those there are.
fn shape_of(v: &Value) -> usize {
    let ratio = v.as_f64().or_else(|| {
        let t = v.as_str()?.trim().to_lowercase();
        match t.as_str() { "square" => return Some(1.0), "wide" | "landscape" => return Some(16.0 / 9.0), "tall" | "portrait" => return Some(9.0 / 16.0), _ => {} }
        let (w, h) = t.split_once([':', 'x', '×', '/'])?;
        Some(w.trim().parse::<f64>().ok()? / h.trim().parse::<f64>().ok()?)
    }).filter(|r| r.is_finite() && *r > 0.0).unwrap_or(1.0);
    (0..SHAPES.len()).min_by(|a, b| (SHAPES[*a].1.ln() - ratio.ln()).abs().total_cmp(&(SHAPES[*b].1.ln() - ratio.ln()).abs())).unwrap_or(0)
}

#[derive(Default)]
struct Ask { /** a voice: the words it reads */ prompt: String, shape: usize, /** pictures (or a track) to go by: their media type and bytes */ from: Vec<(&'static str, Vec<u8>)>, /** a voice's: which one, and how it speaks */ voice: Option<String>, how: Option<String> }

/// One of a round: what is asked for, and what it is called on the card (a picture: by its number).
#[derive(Default)]
struct One { ask: Ask, name: String, note: String }

/// What goes out for one picture: where to, its kind, and the body.
fn request(m: &Maker, a: &Ask) -> (String, String, Vec<u8>) {
    let (shape, _, gpt, other) = SHAPES[a.shape];
    let url = m.url();
    if m.openrouter() {
        let mut b = json!({"model": m.model, "prompt": a.prompt, "n": 1, "aspect_ratio": shape});
        if !a.from.is_empty() {
            b["input_references"] = a.from.iter().map(|(mime, d)| json!({"type": "image_url", "image_url": {"url": format!("data:{mime};base64,{}", crate::mcp::base64(d))}})).collect();
        }
        return (format!("{url}/images"), "application/json".into(), b.to_string().into_bytes());
    }
    if m.via == QWEN {
        // (a picture to change stands before the words: its guide)
        let content: Vec<Value> = a.from.iter().map(|(mime, d)| json!({"image": format!("data:{mime};base64,{}", crate::mcp::base64(d))})).chain([json!({"text": a.prompt})]).collect();
        let mut b = json!({"model": m.model, "input": {"messages": [{"role": "user", "content": content}]}, "parameters": {"n": 1}});
        if a.from.is_empty() || a.shape != 0 { b["parameters"]["size"] = json!(other.replace('x', "*")) }
        return (qwen(&url, "aigc/multimodal-generation/generation"), "application/json".into(), b.to_string().into_bytes());
    }
    let size = m.sizes.iter().find(|s| s.0 == shape).map_or(if m.model.contains("gpt-image") { gpt } else { other }, |s| s.1.as_str());
    // (some behind a gateway take no size and make a square: the words say it too)
    let prompt = if a.shape == 0 { a.prompt.clone() } else { format!("{}\n\nFormat: {}, {shape}.", a.prompt, if SHAPES[a.shape].1 > 1.0 { "wide" } else { "tall" }) };
    let mut words = vec![("model", m.asked_as()), ("prompt", prompt), ("n", "1".into()), ("size", size.to_string())];
    // (OpenAI's own models refuse the word; Mortera's docs have it)
    if m.via == "Mortera" && a.from.is_empty() { words.push(("response_format", "b64_json".into())) }
    // (Antseed's sellers each say what they take, and some refuse the rest: one that sends addresses alone refuses "b64_json".
    // Where one says nothing, what Antseed's own guide sends)
    if let Some(s) = m.sellers.first() {
        let takes = |w: &str| s.takes.as_ref().map_or(w == "n" || w == "response_format", |t| t.iter().any(|x| x == w));
        if a.shape != 0 && takes("aspect_ratio") && !takes("size") { words.push(("aspect_ratio", shape.into())) }
        words.push(("response_format", "b64_json".into()));
        words.retain(|w| matches!(w.0, "model" | "prompt") || takes(w.0));
    }
    if a.from.is_empty() {
        let b: Value = words.into_iter().map(|(k, v)| (k.to_string(), if k == "n" { json!(1) } else { json!(v) })).collect::<serde_json::Map<_, _>>().into();
        return (format!("{url}/images/generations"), "application/json".into(), b.to_string().into_bytes());
    }
    let field = if a.from.len() == 1 { "image" } else { "image[]" };
    let names: Vec<String> = a.from.iter().enumerate().map(|(i, f)| format!("{}.{}", i + 1, f.0.rsplit('/').next().unwrap_or("png"))).collect();
    let (kind, b) = form(&words, &a.from.iter().zip(&names).map(|((mime, d), n)| (field, n.as_str(), *mime, d.as_slice())).collect::<Vec<_>>());
    (format!("{url}/images/edits"), kind, b)
}

/// Words and files (field, name, media type, bytes) as a form sends them: its media type, and the body.
fn form(words: &[(&str, String)], files: &[(&str, &str, &str, &[u8])]) -> (String, Vec<u8>) {
    let edge = format!("tazuna-{:x}", now().as_nanos());
    let mut b: Vec<u8> = vec![];
    for (k, v) in words {
        b.extend(format!("--{edge}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").bytes());
    }
    for (field, name, mime, d) in files {
        b.extend(format!("--{edge}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{name}\"\r\nContent-Type: {mime}\r\n\r\n").bytes());
        b.extend(*d);
        b.extend(b"\r\n");
    }
    b.extend(format!("--{edge}--\r\n").bytes());
    (format!("multipart/form-data; boundary={edge}"), b)
}

/// Qwen Cloud's own way in, beside the one that speaks as OpenAI's does.
fn qwen(url: &str, what: &str) -> String {
    format!("{}/api/v1/services/{what}", url.split("/compatible-mode").next().unwrap_or(url))
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// What a file is by how it begins: its ending and media type. Only what a browser shows as a picture (sounds: `kind_of`).
pub(crate) fn kind(b: &[u8]) -> Option<(&'static str, &'static str)> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some(("png", "image/png")),
        [0xff, 0xd8, 0xff, ..] => Some(("jpg", "image/jpeg")),
        [b'G', b'I', b'F', b'8', ..] => Some(("gif", "image/gif")),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(("webp", "image/webp")),
        _ => { let t = String::from_utf8_lossy(&b[..b.len().min(600)]).trim_start_matches('\u{feff}').trim_start().to_lowercase(); (t.starts_with("<svg") || t.starts_with("<?xml") && t.contains("<svg")).then_some(("svg", "image/svg+xml")) }
    }
}

/// A picture or a sound.
fn kind_of(b: &[u8]) -> Option<(&'static str, &'static str)> {
    kind(b).or_else(|| sound::kind(b))
}

fn http(most: Duration, hops: u32) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(most)).max_redirects(hops).http_status_as_error(false).build().into()
}

/// What came back: the bytes, what they are said to be, the name OpenRouter has for the request, and what Antseed (of what is sold
/// by tokens alone) or Cheaper Inference says it cost.
#[derive(Default)]
struct Came { bytes: Vec<u8>, kind: String, id: Option<String>, cost: Option<f64> }

/// Why nothing came: the provider's number for it (0: none, and it may be paid for), and in words.
struct No { code: u16, why: String }

impl From<No> for String { fn from(n: No) -> String { n.why } }
impl From<String> for No { fn from(why: String) -> No { No { code: 0, why } } }

/// The answer, and the maker as it was asked. At Antseed the cheapest seller is asked, and where that one is gone or busy the
/// next, up to three, none much dearer than was said. Only then: who refuses what is asked for has answered.
fn asked(m: &Maker, what: impl Fn(&Maker) -> (String, String, Vec<u8>)) -> Result<(Came, Maker), No> {
    if m.sellers.is_empty() { return Ok((sent(m, what(m), true)?, m.clone())) }
    let by: Vec<Seller> = m.sellers.iter().filter(|s| s.price == m.price || s.price.zip(m.price).is_some_and(|(a, b)| a <= b * 1.5)).take(3).cloned().collect();
    let mut no = None;
    for (i, s) in by.iter().enumerate() {
        let one = Maker { price: s.price, per: s.per, sellers: vec![s.clone()], ..m.clone() };
        match sent(&one, what(&one), i + 1 == by.len()) {
            Ok(c) => return Ok((c, one)),
            Err(n) if !matches!(n.code, 404 | 408 | 422 | 429 | 500..) => return Err(n),
            Err(n) => { no.get_or_insert(n); }
        }
    }
    Err(no.unwrap_or_else(|| format!("nobody sells {} at {} right now", m.name, m.via).into()))
}

/// One request to who makes it; `wait`: it is asked once more where it has too much to do. An error says whether it may have been
/// charged.
fn sent(m: &Maker, (url, kind_of, body): (String, String, Vec<u8>), wait: bool) -> Result<Came, No> {
    let key = models::key(&m.var).ok_or_else(|| format!("there is no key for {} any more", m.via))?;
    let (http, start) = (http(LONGEST, 0), Instant::now());
    loop {
        let r = http.post(&url).header("Authorization", format!("Bearer {}", key.trim())).header("Content-Type", kind_of.as_str()).send(&body[..]);
        let (code, came) = match r {
            Ok(mut r) => {
                let h = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).map(String::from);
                let (kind, id) = (h("content-type").unwrap_or_default().to_lowercase(), h("x-generation-id"));
                let cost = h("x-antseed-estimated-cost-usd").filter(|_| !m.sellers.is_empty()).and_then(|c| c.parse::<f64>().ok()).filter(|c| *c > 0.0).or_else(|| h("x-ci-billed-cost-usd").filter(|_| m.via == CHEAPER)?.parse().ok()).filter(|c: &f64| c.is_finite() && *c >= 0.0);
                (r.status().as_u16(), Came { bytes: r.body_mut().with_config().limit(BIGGEST * 2).read_to_vec().map_err(|_| format!("{} broke off its answer; it may have charged for it", m.via))?, kind, id, cost })
            }
            Err(ureq::Error::Timeout(_)) => return Err(format!("{} did not answer within {} minutes; it may have charged for it", m.via, LONGEST.as_secs() / 60).into()),
            Err(_) => return Err(format!("{} cannot be reached", m.via).into()),
        };
        let v: Value = if (200..300).contains(&code) && !came.bytes.trim_ascii_start().starts_with(b"{") { Value::Null } else { serde_json::from_slice(&came.bytes).unwrap_or_default() };
        if (200..300).contains(&code) && v["error"].is_null() { return Ok(came) }
        // (too much at once: nothing was made, so once more. Any other error could have been charged: never by itself)
        if code == 429 && wait && start.elapsed() < AGAIN * 3 {
            std::thread::sleep(AGAIN);
            continue;
        }
        return Err(No { code, why: refused(m, code, &v) });
    }
}

/// Why it was not made, by what the provider answered.
fn refused(m: &Maker, code: u16, v: &Value) -> String {
    // (a seller's own words, without Antseed's around them)
    let why = [&v["error"]["peer_message"], &v["error"]["message"], &v["message"], &v["error"]].into_iter().find_map(|m| m.as_str()).map(|m| m.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(240).collect::<String>()).filter(|m| !m.is_empty());
    match code {
        401 | 403 if why.is_none() => format!("{} refused the key", m.via),
        // (some hold back the price of the longest answer first: there may be a little left)
        402 => format!("there is not enough credit at {}{}", m.via, why.filter(|w| w.contains("subscription")).map_or(String::new(), |w| format!(" ({w})"))),
        429 => format!("{} is busy, or a limit there is reached", m.via),
        _ => format!("{}{} answered {code}{}", m.via, m.sellers.first().map_or(String::new(), |s| format!("’s seller {}", s.name)), why.map_or(String::new(), |w| format!(": {w}"))),
    }
}

/// One asked for: its bytes, and what it cost where that is known.
fn one(m: &Maker, a: &Ask) -> Result<(Vec<u8>, Option<f64>), String> {
    match m.job { Job::Picture => picture(m, a), Job::Voice => speech(m, a), Job::Music => track(m, a), Job::Write => Err("it writes down, it makes nothing".into()) }
}

fn picture(m: &Maker, a: &Ask) -> Result<(Vec<u8>, Option<f64>), String> {
    let (came, m) = asked(m, |m| request(m, a))?;
    let v: Value = serde_json::from_slice(&came.bytes).unwrap_or_default();
    let (d, u, market) = (&v["data"][0], &v["usage"], !m.sellers.is_empty());
    let n = |a: &str, b: &str| u[a].as_f64().or(u[b].as_f64());
    let cost = u["cost"].as_f64().filter(|_| !market).or(came.cost).or(m.price).or_else(|| Some(n("input_tokens", "prompt_tokens")? * m.per?[0] + n("output_tokens", "completion_tokens")? * m.per?[1])).filter(|c| c.is_finite() && *c >= 0.0);
    let cost = if m.plan() { Some(0.0) } else { cost };
    let inline = |t: &str| crate::browse::unbase64(&t.split_once("base64,").map_or(t, |t| t.1).split_whitespace().collect::<String>());
    // (some of Antseed's sellers answer as Venice does)
    let bytes = match (d["b64_json"].as_str().or(v["images"][0].as_str()).filter(|t| !t.is_empty()), d["url"].as_str().or(v["output"]["choices"][0]["message"]["content"][0]["image"].as_str())) {
        (Some(t), _) => inline(t),
        (_, Some(u)) if u.starts_with("data:") => inline(u),
        // (its address, for an hour or so: no key goes along. A stranger's leads out to the internet, nowhere else)
        (_, Some(u)) if market && (!u.starts_with("https://") || models::own_machine(models::host_of(u))) => None,
        (_, Some(u)) => fetched(u),
        _ => None,
    };
    match bytes.filter(|b| kind(b).is_some()) {
        Some(b) => Ok((b, cost)),
        None => Err(format!("{} sent no picture that can be read; it may have charged for it", m.via)),
    }
}

/// What lies at an address an answer names.
fn fetched(u: &str) -> Option<Vec<u8>> {
    if !u.starts_with("https://") && !u.starts_with("http://") { return None }
    http(Duration::from_secs(90), 4).get(u).call().ok().filter(|r| r.status().is_success()).and_then(|mut r| r.body_mut().with_config().limit(BIGGEST).read_to_vec().ok())
}

/// A request to have something read or, by the models that do, heard: nearly everywhere the same (OpenAI's).
fn spoken(m: &Maker, a: &Ask) -> (String, String, Vec<u8>) {
    if m.via == QWEN {
        let b = json!({"model": m.model, "input": {"text": a.prompt, "voice": a.voice.as_deref().unwrap_or("longanhuan_v3.6"), "format": "mp3"}});
        return (qwen(&m.url(), "audio/tts/SpeechSynthesizer"), "application/json".into(), b.to_string().into_bytes());
    }
    let mut b = json!({"model": m.asked_as(), "input": a.prompt, "response_format": if m.format.is_empty() { "mp3" } else { &m.format }});
    if let Some(v) = &a.voice { b[if m.via == "Mistral" { "voice_id" } else { "voice" }] = json!(v) }
    if m.job == Job::Music && m.via == CHEAPER {
        let (secs, t) = (m.secs(&a.prompt), a.prompt.to_lowercase());
        if m.model.starts_with("music") {
            b["music_length_ms"] = json!((secs.unwrap_or(30.0) * 1000.0) as u64);
            if ["instrumental", "no vocals", "without vocals", "no singing", "no voice", "no lyrics", "nobody sings"].iter().any(|w| t.contains(w)) { b["force_instrumental"] = json!(true) }
        } else {
            if let Some(s) = secs { b["duration_seconds"] = json!(s) }
            if t.contains("loop") { b["loop"] = json!(true) }
        }
    }
    // (one that takes no directions would refuse the word, or read on as before)
    if let Some(h) = a.how.as_ref().filter(|_| m.edits && m.job == Job::Voice) { b["instructions"] = json!(h) }
    (format!("{}/audio/speech", m.url()), "application/json".into(), b.to_string().into_bytes())
}

/// The sound itself, as a file: bare samples get a head that says how fast they play ("audio/pcm;rate=44100;channels=1").
fn heard(m: &Maker, came: Came) -> Result<Vec<u8>, String> {
    let of = |k: &str| came.kind.split(';').find_map(|p| p.trim().strip_prefix(k)?.parse::<u32>().ok());
    if came.kind.starts_with("audio/pcm") || came.kind.starts_with("audio/l16") || sound::kind(&came.bytes).is_none() && m.format == "pcm" && !came.kind.contains("json") && !came.kind.starts_with("text/") {
        if came.bytes.len() > 400 { return Ok(sound::wav(&came.bytes, of("rate=").unwrap_or(24_000), of("channels=").unwrap_or(1) as u16)) }
    } else if sound::kind(&came.bytes).is_some() { return Ok(came.bytes) }
    // (Mistral puts it in its answer, Qwen Cloud's plan says where it lies)
    let v: Value = serde_json::from_slice(&came.bytes).unwrap_or_default();
    let b = v["audio_data"].as_str().and_then(crate::browse::unbase64).or_else(|| fetched(v["output"]["audio"]["url"].as_str()?));
    if let Some(b) = b.filter(|b| sound::kind(b).is_some()) { return Ok(b) }
    Err(format!("{} sent no sound that can be read; it may have charged for it", m.via))
}

/// What OpenRouter charged for a request, asked for by its name: a moment later it knows.
fn billed(m: &Maker, id: Option<&str>) -> Option<f64> {
    let (id, key) = (id.filter(|_| m.openrouter())?, models::key(&m.var)?);
    let http = http(Duration::from_secs(10), 0);
    (0..5).find_map(|n| {
        if n > 0 { std::thread::sleep(AGAIN / 5) }
        let v: Value = serde_json::from_str(&http.get(format!("{}/generation", m.url.trim_end_matches('/'))).query("id", id).header("Authorization", format!("Bearer {}", key.trim())).call().ok()?.body_mut().read_to_string().ok()?).ok()?;
        v["data"]["total_cost"].as_f64().filter(|c| c.is_finite() && *c >= 0.0)
    })
}

fn speech(m: &Maker, a: &Ask) -> Result<(Vec<u8>, Option<f64>), String> {
    let (came, m) = asked(m, |m| spoken(m, a))?;
    let (id, m, said) = (came.id.clone(), &m, came.cost.filter(|_| m.via == CHEAPER).or(m.plan().then_some(0.0)));
    let b = heard(m, came)?;
    // (SubRouter's formula counts with `strlen`, which may be bytes: rather too much said than too little)
    let letters = if m.via == "SubRouter" { a.prompt.len() } else { a.prompt.chars().count() };
    Ok((b, said.or_else(|| m.price.map(|p| p * letters as f64 / 1000.0)).or_else(|| billed(m, id.as_deref()))))
}

/// Music: Google's models write it as a chat's answer, in parts, each MP3 on its own in base64. Sounds: as a voice is asked.
fn track(m: &Maker, a: &Ask) -> Result<(Vec<u8>, Option<f64>), String> {
    if m.each == Each::Second {
        let came = sent(m, spoken(m, a), true)?;
        let (id, said) = (came.id.clone(), came.cost);
        let b = heard(m, came)?;
        let cost = said.or_else(|| billed(m, id.as_deref())).or_else(|| Some(m.price? * sound::secs(&b)?));
        return Ok((b, cost));
    }
    let content = if a.from.is_empty() { json!(a.prompt) } else {
        std::iter::once(json!({"type": "text", "text": a.prompt})).chain(a.from.iter().map(|(mime, d)| json!({"type": "input_audio", "input_audio": {"data": crate::mcp::base64(d), "format": if *mime == "audio/wav" { "wav" } else { "mp3" }}}))).collect()
    };
    let b = json!({"model": m.model, "modalities": ["audio", "text"], "stream": true, "messages": [{"role": "user", "content": content}]});
    let came = sent(m, (format!("{}/chat/completions", m.url.trim_end_matches('/')), "application/json".into(), b.to_string().into_bytes()), true)?;
    let text = String::from_utf8_lossy(&came.bytes);
    let (mut bytes, mut cost) = (vec![], None);
    // (an answer in one piece: the same under `message`)
    let parts = text.lines().filter_map(|l| l.strip_prefix("data:")).map(str::trim).filter(|l| l.starts_with('{')).chain(Some(text.trim()).filter(|t| t.starts_with('{')));
    for v in parts.filter_map(|p| serde_json::from_str::<Value>(p).ok()) {
        let c = &v["choices"][0];
        if !v["error"].is_null() || c["finish_reason"] == "error" { return Err(refused(m, came_code(&v), if v["error"].is_null() { c } else { &v })) }
        for d in [&c["delta"], &c["message"]] { if let Some(b) = d["audio"]["data"].as_str().and_then(crate::browse::unbase64) { bytes.extend(b) } }
        cost = v["usage"]["cost"].as_f64().filter(|c| c.is_finite() && *c >= 0.0).or(cost);
    }
    if sound::kind(&bytes).is_none() { return Err(format!("{} sent no sound that can be read; it may have charged for it", m.via)) }
    Ok((bytes, cost.or(m.price)))
}

/// The number of an error that came in the middle of an answer.
fn came_code(v: &Value) -> u16 {
    v["error"]["code"].as_u64().and_then(|c| u16::try_from(c).ok()).unwrap_or(502)
}

// ── a card ──

/// Where things go: the project, tazuna's own folder, and the conversation, whose name the folder of what it had made has.
#[derive(Clone, Debug, Default)]
pub struct Place { pub cwd: PathBuf, pub base: PathBuf, pub chat: String }

/// "Paper fox!" as "paper-fox".
fn slug(t: &str) -> String {
    let s: String = t.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join("-").chars().take(40).collect::<String>();
    if s.trim_matches('-').is_empty() { "picture".into() } else { s.trim_matches('-').into() }
}

/// The first words of it, whole ones, up to `most` letters (one that is longer: its beginning).
fn words_of(t: &str, most: usize) -> String {
    let mut out = String::new();
    for w in t.split_whitespace() {
        if !out.is_empty() && out.chars().count() + 1 + w.chars().count() > most { break }
        if !out.is_empty() { out.push(' ') }
        out.push_str(w);
    }
    out.chars().take(most).collect()
}

/// A title for a card nobody gave one: the first words of what was asked for.
fn title_of(prompt: &str) -> String {
    let (mut out, line) = (String::new(), prompt.lines().find(|l| !l.trim().is_empty()).unwrap_or("Pictures"));
    for w in line.split_whitespace() {
        if !out.is_empty() && out.chars().count() + w.chars().count() > 38 { break }
        if !out.is_empty() { out.push(' ') }
        out.push_str(w);
    }
    let out: String = out.trim_end_matches([',', '.', ':', ';']).chars().take(60).collect();
    let mut c = out.chars();
    c.next().map_or("Pictures".into(), |f| f.to_uppercase().chain(c).collect())
}

/// A place in the project as it may be written to: inside it, a picture (or a sound) by its ending, nothing hidden.
fn put_of(v: &Value, cwd: &Path, job: Job) -> Option<String> {
    let t = v.as_str()?.trim();
    let p = Path::new(t);
    let p = if p.is_absolute() { p.strip_prefix(cwd).ok()? } else { p };
    let parts: Vec<&str> = p.components().filter(|c| *c != Component::CurDir).map(|c| match c { Component::Normal(n) => n.to_str().filter(|n| !n.starts_with('.')), _ => None }).collect::<Option<_>>()?;
    let ends = p.extension().and_then(|e| e.to_str()).is_some_and(|e| match e.to_lowercase().as_str() { "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => job == Job::Picture, "mp3" | "wav" | "ogg" | "flac" | "m4a" => job != Job::Picture, _ => false });
    (ends && !parts.is_empty()).then(|| parts.join("/"))
}

/// Where one made from the message box would go: the project's folder for such files, if it has one.
fn place_for(m: &Maker, title: &str, cwd: &Path) -> Option<String> {
    if crate::platform::home().is_some_and(|h| h == cwd) || !cwd.is_dir() { return None }
    let (own, end): (&[&str], _) = if m.job == Job::Picture { (&[], "png") } else { (&["assets/audio", "assets/sounds", "public/audio", "public/sounds", "audio", "sounds"], if matches!(m.format.as_str(), "wav" | "pcm") { "wav" } else { "mp3" }) };
    let dir = own.iter().chain(&["assets", "public", "static", "images", "img", "src/assets"]).find(|d| (m.job == Job::Picture || !d.starts_with("im")) && cwd.join(d).is_dir());
    Some(format!("{}{}.{end}", dir.map_or(String::new(), |d| format!("{d}/")), slug(title)))
}

fn new_card(m: &Maker, title: String, put: Option<String>) -> Value {
    json!({"id": format!("made-{}", crate::live::new_uuid()), "kind": m.job.id(), "title": title, "by": m.name, "via": m.via, "maker": m.id, "state": "making", "want": 1, "shape": 1.0, "takes": [], "put": put, "at": null})
}

/// The rounds under way in this process, by their card: the user's stop.
static STOPS: Mutex<Vec<(String, Arc<AtomicBool>)>> = Mutex::new(Vec::new());

/// The card's Stop. False: nothing of it is under way here.
pub fn stop(id: &str) -> bool {
    let s = STOPS.lock().unwrap();
    s.iter().filter(|x| x.0 == id).map(|x| x.1.store(true, SeqCst)).count() > 0
}

pub fn under_way(id: &str) -> bool {
    STOPS.lock().unwrap().iter().any(|x| x.0 == id)
}

/// What a round tells tazuna on its way: {"made": the card}, {"heard": what was paid, for the conversation's sum}.
pub type Say = Arc<dyn Fn(Value) + Send + Sync>;

struct Round { made: Value, maker: Maker, ones: Arc<Vec<One>>, place: Place, /** from the card or the box, not the agent */ own: bool, say: Say }

type Answer = (usize, Result<(Vec<u8>, Option<f64>), String>);

impl Round {
    /// Makes them, each saved and shown as it comes. Back once all are there, or at the stop: what was on its way by then still
    /// arrives on the card, since it is paid for. The card as it stands, and why some did not come.
    fn go(mut self, over: &dyn Fn() -> bool) -> (Value, Vec<String>) {
        let id = self.made["id"].as_str().unwrap_or_default().to_string();
        let halt = Arc::new(AtomicBool::new(false));
        STOPS.lock().unwrap().push((id, halt.clone()));
        let seen = kept(setting_file())["seen"][&self.maker.id]["secs"].as_f64();
        (self.made["state"], self.made["want"], self.made["began"], self.made["shape"]) = (json!("making"), json!(self.ones.len()), json!(now().as_millis() as u64), json!(self.ones.first().map_or(1.0, |o| SHAPES[o.ask.shape].1)));
        self.made.as_object_mut().map(|m| { m.remove("why"); match seen { Some(s) => m.insert("about".into(), json!(s.round())), None => m.remove("about") } });
        (self.say)(json!({"made": self.made}));
        let (tx, rx) = channel();
        for i in 0..self.ones.len() {
            let (tx, m, o) = (tx.clone(), self.maker.clone(), self.ones.clone());
            std::thread::spawn(move || drop(tx.send((i, one(&m, &o[i].ask)))));
        }
        drop(tx);
        let mut got = Got { left: self.ones.len(), ..Default::default() };
        while got.left > 0 {
            if halt.load(SeqCst) || over() {
                (self.made["state"], self.made["late"]) = (json!("stopped"), json!(got.left));
                (self.say)(json!({"made": self.made}));
                let (now, whys) = (self.made.clone(), got.whys.clone());
                std::thread::spawn(move || { while got.left > 0 { self.take(&rx, &mut got, LONGEST) } self.end(got) });
                return (now, whys);
            }
            self.take(&rx, &mut got, Duration::from_millis(100));
        }
        let whys = got.whys.clone();
        (self.end(got), whys)
    }

    /// One answer, if it comes within `most`.
    fn take(&mut self, rx: &Receiver<Answer>, got: &mut Got, most: Duration) {
        let (slot, r) = match rx.recv_timeout(most) { Ok(r) => r, Err(RecvTimeoutError::Timeout) => return, Err(_) => { got.left = 0; return } };
        got.left -= 1;
        let (it, picture) = (&self.ones[slot], self.maker.job == Job::Picture);
        let mut long = None;
        let kept = r.and_then(|(b, cost)| {
            // (paid, whatever becomes of the file)
            match cost { Some(c) => got.cost += c, None => got.unknown = true }
            got.came += 1;
            long = sound::secs(&b);
            let title = self.made["title"].as_str().unwrap_or_default();
            // (a voice's file says whose it is)
            if it.ask.voice.is_some() { save(&b, &self.place, &format!("{} {}", words_of(title, 22), words_of(&it.name, 16))) } else { save(&b, &self.place, title) }
        });
        match kept {
            Ok(path) => {
                let i = self.made["takes"].as_array().map_or(0, |t| t.len().saturating_sub(1));
                let shape = crate::live::image_size(&path).filter(|_| picture).map(|(w, h)| f64::from(w) / f64::from(h.max(1)));
                if let Some(s) = shape { self.made["shape"] = json!((s * 1e4).round() / 1e4) }
                let t = &mut self.made["takes"][i];
                let n = t["files"].as_array().map_or(0, Vec::len);
                let mut one = json!({"path": path, "name": if picture { format!("Picture {}", n + 1) } else { it.name.clone() }});
                if !it.note.is_empty() { one["note"] = json!(it.note) }
                if let Some(s) = long { one["secs"] = json!((s * 100.0).round() / 100.0) }
                if let Some(v) = &it.ask.voice { one["voice"] = json!(v) }
                // (voices stand as they suit, the best first, whichever came first; pictures as they come)
                let at = if self.maker.job == Job::Voice { got.slots.iter().filter(|s| **s < slot).count() } else { n };
                got.slots.push(slot);
                if let Some(f) = t["files"].as_array_mut() { f.insert(at.min(n), one) }
                t["cost"] = json!(got.cost);
                if got.unknown { t["unpriced"] = json!(true) }
                (self.say)(json!({"made": self.made}));
            }
            Err(why) => if !got.whys.contains(&why) { got.whys.push(why) },
        }
    }

    /// The round is over: the card says so, and what was paid goes to the log and into the conversation's sum.
    fn end(self, got: Got) -> Value {
        let Round { mut made, maker, ones, place, own, say } = self;
        let id = made["id"].as_str().unwrap_or_default().to_string();
        let i = made["takes"].as_array().map_or(0, |t| t.len().saturating_sub(1));
        let n = made["takes"][i]["files"].as_array().map_or(0, Vec::len);
        let stopped = made["state"] == "stopped";
        made.as_object_mut().map(|m| m.remove("late"));
        if !stopped { made["state"] = json!(if n > 0 { "done" } else { "failed" }) }
        if !got.whys.is_empty() && !stopped { made["why"] = json!(upper(&format!("{}{}", if n > 0 { format!("{} of {} did not come: ", got.whys_n(n, &made), made["want"]) } else { String::new() }, got.whys.join("; ")))) }
        // (a round nothing came of is no round to choose from)
        if n == 0 && i > 0 && let Some(t) = made["takes"].as_array_mut() { t.pop(); }
        if own { made["news"] = json!(true) }
        {
            let mut s = STOPS.lock().unwrap();
            if let Some(at) = s.iter().position(|x| x.0 == id) { s.remove(at); }
        }
        let secs = now().as_secs_f64() - made["began"].as_f64().unwrap_or(0.0) / 1000.0;
        if got.came > 0 && !stopped {
            let size = ones.first().and_then(|o| maker.size(&o.ask.prompt)).unwrap_or(1.0).max(0.001);
            let each = (!got.unknown).then(|| got.cost / got.came as f64 / size);
            let _ = keep(setting_file(), |v| v["seen"][&maker.id] = json!({"cost": each, "secs": (secs * 10.0).round() / 10.0}));
        }
        say(json!({"made": made}));
        if got.came > 0 {
            let paid = json!({"cost": got.cost, "model": maker.model, "via": maker.via, "key_env": maker.var, "mode": "make", "own": own});
            if got.cost > 0.0 { crate::hear::log(&place.base, &paid) }
            say(json!({"heard": paid}));
        }
        made
    }
}

#[derive(Default)]
struct Got { left: usize, came: usize, cost: f64, /** one came without what it cost */ unknown: bool, /** which of those asked for are there */ slots: Vec<usize>, whys: Vec<String> }

impl Got {
    fn whys_n(&self, n: usize, made: &Value) -> u64 {
        made["want"].as_u64().unwrap_or(1).saturating_sub(n as u64)
    }
}

fn upper(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// One into the conversation's folder, under a name nothing there has.
fn save(b: &[u8], place: &Place, title: &str) -> Result<PathBuf, String> {
    let (ext, _) = kind_of(b).ok_or("it is no picture and no sound")?;
    laid(b, place, &slug(title), ext)
}

/// `b` in the conversation's folder, as "name-1.ext" or the next number that is free.
fn laid(b: &[u8], place: &Place, name: &str, ext: &str) -> Result<PathBuf, String> {
    let chat = if place.chat.is_empty() { "chat".to_string() } else { place.chat.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(60).collect() };
    let dir = made(&place.base).join(chat);
    let not = |e: std::io::Error| format!("it could not be saved in {}: {e}", dir.display());
    std::fs::create_dir_all(&dir).map_err(not)?;
    for n in 1.. {
        let at = dir.join(format!("{name}-{n}.{ext}"));
        // (two rounds can end at once)
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&at) {
            Ok(mut f) => return std::io::Write::write_all(&mut f, b).map(|()| at).map_err(not),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(not(e)),
        }
    }
    unreachable!()
}

/// The pictures to go by, read: each a picture by its bytes, small enough for a provider.
fn refs(paths: &[PathBuf]) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    paths.iter().map(|p| {
        let meta = std::fs::metadata(p).map_err(|_| format!("there is no file {}", p.display()))?;
        let mut head = [0u8; 16];
        let n = std::fs::File::open(p).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
        let (ext, _) = kind(&head[..n]).filter(|k| k.0 != "svg").ok_or_else(|| format!("{} is no picture that can be sent (PNG, JPEG, WebP or GIF)", p.display()))?;
        crate::live::image_to_send(p, ext, meta.len()).map_err(|e| format!("{}: {e}", p.display()))
    }).collect()
}

/// The files something is to go by, as they were said: in the project, or anywhere.
fn paths(v: &Value, cwd: &Path) -> Vec<PathBuf> {
    let all = match v { Value::Array(a) => a.iter().filter_map(Value::as_str).collect(), Value::String(t) => vec![t.as_str()], _ => vec![] };
    all.into_iter().map(str::trim).filter(|p| !p.is_empty()).take(8).map(|p| cwd.join(match p.strip_prefix("~/") { Some(r) => crate::platform::home().unwrap_or_default().join(r), None => PathBuf::from(p) })).collect()
}

/// `n` of what is made from words and what is given with them: pictures, or a track. Err: why this model cannot.
fn drawn(m: &Maker, prompt: &str, shape: usize, from: &[PathBuf], n: usize) -> Result<Vec<One>, String> {
    if let Some(why) = m.cannot(!from.is_empty()) { return Err(why) }
    if !from.is_empty() && !m.edits { return Err(format!("{} makes {} from words alone, not from others", m.name, if m.job == Job::Picture { "pictures" } else { "music" })) }
    let from = if m.job == Job::Picture { refs(from)? } else { tracks(from)? };
    Ok((0..n).map(|_| One { ask: Ask { prompt: prompt.into(), shape, from: from.clone(), ..Default::default() }, name: if m.job == Job::Music { "Track".into() } else { String::new() }, ..Default::default() }).collect())
}

/// A track to go by, read.
fn tracks(paths: &[PathBuf]) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    paths.iter().take(1).map(|p| {
        let size = std::fs::metadata(p).map_err(|_| format!("there is no file {}", p.display()))?.len();
        if size > 20 << 20 { return Err(format!("{} is larger than 20 MB", p.display())) }
        let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let (_, mime) = sound::kind(&b).filter(|k| matches!(k.0, "mp3" | "wav")).ok_or_else(|| format!("{} is no track that can be sent (MP3 or WAV)", p.display()))?;
        Ok((mime, b))
    }).collect()
}

/// Whether it is short enough to be read at once.
fn fits(m: &Maker, words: &str) -> Result<(), String> {
    let letters = words.chars().count();
    m.most.filter(|most| m.job == Job::Voice && letters > *most).map_or(Ok(()), |most| Err(format!("{} reads at most {most} letters at a time, and these are {letters}. Have it read in parts", m.name)))
}

/// `n` readings of `words`: by voices that suit, or by its own where it has no list of them (then each is another try, and what
/// was wished of the voice goes along as a direction, where it takes any).
fn readings(m: &Maker, words: &str, wish: &str, how: Option<&str>, n: usize, not: &[String]) -> Result<Vec<One>, String> {
    fits(m, words)?;
    let ask = |voice: Option<String>| Ask { prompt: words.into(), voice, how: how.map(String::from), ..Default::default() };
    let noted = |note: &str| [Some(note).filter(|n| !n.is_empty()), how.filter(|_| m.edits)].into_iter().flatten().collect::<Vec<_>>().join(", ").chars().take(80).collect::<String>();
    let all = sound::voices(&m.via, &m.model, &m.url, &models::key(&m.var).unwrap_or_default());
    if all.is_empty() {
        let how = [Some(wish), how].into_iter().flatten().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(". ");
        let ask = |v| Ask { how: Some(how.clone()).filter(|h| !h.is_empty()), ..ask(v) };
        return Ok((0..n).map(|i| One { ask: ask(None), name: format!("Reading {}", i + 1), note: noted("") }).collect());
    }
    Ok(sound::choose(&all, wish, words, n, not).into_iter().map(|v| One { ask: ask(Some(v.id)), name: v.name, note: noted(&v.note) }).collect())
}

/// Whether the user's cap on API spend leaves room.
fn capped(m: &Maker, base: &Path) -> Result<(), String> {
    let Some(cap) = crate::live::spend_cap().filter(|_| m.price != Some(0.0)) else { return Ok(()) };
    if crate::live::paid_since(&base.join("runs.jsonl"), now().as_secs().saturating_sub(86_400)) < cap { return Ok(()) }
    Err(format!("the user's cap on API spend (${cap:.2} in 24 hours) is reached"))
}

/// What is asked before a round, where it has to be: None, it goes ahead. `size`: `Maker::size`.
fn question(m: &Maker, want: usize, size: Option<f64>, v: &Value) -> Option<Value> {
    let from = asks_from(v).filter(|_| !m.plan())?;
    // (by the second: how many there will be is mostly the model's to say)
    let price = m.price.filter(|_| size.is_some());
    let (each, listed, size) = (price.or(v["seen"][&m.id]["cost"].as_f64()), price.is_some(), size.unwrap_or(1.0));
    let what = match (m.job, want) {
        (Job::Picture, 1) => "a picture".to_string(),
        (Job::Picture, _) => format!("{want} pictures"),
        (Job::Music, _) => if m.each == Each::Second { "this sound" } else { "this track" }.into(),
        (Job::Voice, 1) => "this read aloud".into(),
        (Job::Voice | Job::Write, _) => format!("{want} voices read this"),
    };
    let verb = if m.job == Job::Voice { "Have" } else { "Make" };
    let one = match m.job { Job::Picture => "a picture", Job::Music => "a track", Job::Voice | Job::Write => "a text read" };
    let (title, text) = match each.map(|c| c * want as f64 * size) {
        Some(c) if c < from => return None,
        Some(0.0) if from > 0.0 => return None,
        Some(c) => (format!("{verb} {what} for about {}?", dollars(c)), format!("{} through {}{}.", m.name, m.via, if listed { "".into() } else if m.each == Each::Second { ", as much as last time: how long it gets is its own to say".to_string() } else { format!(", {}: its list has no price for {one}", if m.job == Job::Voice { "going by last time" } else { "as much as last time" }) })),
        None if m.each == Each::Second => (format!("{verb} {what}? The price depends on how long it gets"), format!("{} takes {} a second from {}, for 2 minutes at most. What it cost is shown afterwards.", m.via, dollars(m.price.unwrap_or(0.0)), m.name)),
        None => (format!("{verb} {what}? The price is not known"), format!("{} lists no price for {one} from {}. What it cost is shown afterwards.", m.via, m.name)),
    };
    Some(json!({"kind": "price", "job": m.job.id(), "tool": TOOL, "title": title, "text": text, "yes": "Make it", "no": "Don’t"}))
}

/// One call of the agent's. `ask`: a question to the user, yes or no (an error: the reply was stopped); `over`: it was stopped.
pub fn call(input: &Value, place: &Place, ask: &dyn Fn(Value) -> Result<bool, String>, over: &dyn Fn() -> bool, say: Say) -> (Vec<Value>, bool) {
    let text = |t: String| json!({"type": "text", "text": t});
    let not = |w: String| (vec![text(format!("Not made: {w}"))], true);
    let s = |k: &str| input[k].as_str().map(str::trim).filter(|t| !t.is_empty());
    let job = Job::said(&input["kind"], &on());
    if job == Job::Write { return match stt::call(input, place, ask, over, say) { Ok(t) => (vec![text(t)], false), Err(w) => (vec![text(format!("Not written down: {w}"))], true) } }
    let Some(prompt) = s("prompt") else { return not(match job { Job::Picture => "prompt says what should be on it", Job::Music => "prompt says what it should sound like", Job::Voice | Job::Write => "prompt has the words to read" }.into()) };
    let Some(m) = chosen(job) else { return not(format!("no model {}: the user picked none or switched it off (Settings, Models by job, or /{})", job.does(), job.command())) };
    // (its price as the list has it today)
    let m = if cfg!(test) { m } else { named(job, &m.id).unwrap_or(m) };
    let from = if job == Job::Voice { vec![] } else { paths(&input["from"], &place.cwd) };
    let m = m.given(!from.is_empty());
    if let Err(e) = capped(&m, &place.base) { return not(e) }
    let want = input["count"].as_u64().or_else(|| s("count")?.parse().ok()).unwrap_or(1).clamp(1, MOST as u64) as usize;
    let shape = if job == Job::Picture { shape_of(&input["shape"]) } else { 0 };
    let ones = match job {
        Job::Voice => m.cannot(true).map_or_else(|| readings(&m, prompt, s("voice").unwrap_or_default(), s("how"), want, &[]), Err),
        _ => drawn(&m, prompt, shape, &from, if job == Job::Music { 1 } else { want }).map_err(|e| if from.is_empty() && m.needs { format!("{e}. Say which in `from`, or the user picks another model") } else if !from.is_empty() && !m.edits { format!("{e}. Describe it in the prompt, or the user picks another model") } else { e }),
    };
    let ones: Vec<One> = match ones { Ok(o) => o, Err(e) => return not(e) };
    let want = ones.len();
    let title = s("title").map_or_else(|| title_of(prompt), |t| t.chars().take(60).collect());
    let mut made = new_card(&m, title, put_of(&input["put"], &place.cwd, job));
    (made["want"], made["call"]) = (json!(want), json!(prompt));
    if job == Job::Voice { made["words"] = json!(prompt) }
    if !from.is_empty() { made["given"] = json!(from) }
    if let Some(mut q) = question(&m, want, m.size(prompt), &kept(setting_file())) {
        q["what"] = json!(prompt.chars().take(400).collect::<String>());
        (made["state"], made["shape"]) = (json!("asks"), json!(SHAPES[shape].1));
        say(json!({"made": made}));
        match ask(q) {
            Ok(true) => {}
            other => {
                (made["state"], made["why"]) = (json!("failed"), json!("Not made: you said no."));
                if other.is_err() { made["state"] = json!("stopped") }
                say(json!({"made": made}));
                return not(other.err().unwrap_or_else(|| "the user said no to what it would cost. Go on without it, or ask what they want instead".into()));
            }
        }
    }
    made["takes"] = json!([{"said": "First", "files": [], "cost": 0}]);
    let (made, whys) = Round { made, maker: m.clone(), ones: Arc::new(ones), place: place.clone(), own: false, say }.go(over);
    let its: Vec<Value> = made["takes"][0]["files"].as_array().cloned().unwrap_or_default();
    let files: Vec<PathBuf> = its.iter().filter_map(|f| f["path"].as_str().map(PathBuf::from)).collect();
    if made["state"] == "stopped" { return not(format!("the user stopped it. {} already on their way still come on the card", if job == Job::Picture { "Pictures" } else { "Sounds" })) }
    if files.is_empty() { return not(format!("{}. The user can pick another model in Settings, Models by job, or with /{}", whys.join("; "), job.command())) }
    let cost = &made["takes"][0];
    let mut out = format!("{} by {} through {}{}. The user {} on a card.\n", if job == Job::Voice { "Read" } else { "Made" }, m.name, m.via, if cost["unpriced"] == true { ", what it cost was not said".into() } else if m.price == Some(0.0) { ", free".into() } else { format!(", {}", dollars(cost["cost"].as_f64().unwrap_or(0.0))) }, match job { Job::Picture => "sees them", Job::Music => "hears it", Job::Voice | Job::Write => if files.len() == 1 { "hears it" } else { "hears them" } });
    for (i, (p, f)) in files.iter().zip(&its).enumerate() {
        let who = if job == Job::Voice { format!("{}{}: ", f["name"].as_str().unwrap_or_default(), f["note"].as_str().map_or(String::new(), |n| format!(" ({n})"))) } else { String::new() };
        let long = f["secs"].as_f64().map(|s| format!(", {s:.1} s"));
        out.push_str(&format!("{}. {who}{}{}\n", i + 1, p.display(), long.or_else(|| crate::live::image_size(p).filter(|_| job == Job::Picture).map(|(w, h)| format!(", {w} x {h}"))).unwrap_or_default()));
    }
    // (a list of bare names says nothing of what they are like: who knows the names can pick one)
    if let Some(wish) = s("voice").filter(|w| job == Job::Voice && its.iter().all(|f| f["voice"].is_string()) && !its.iter().any(|f| f["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(w)))) {
        let all = sound::voices(&m.via, &m.model, &m.url, &models::key(&m.var).unwrap_or_default());
        if !all.iter().any(|v| sound::suits(v, wish)) {
            let names: Vec<&str> = all.iter().take(40).map(|v| v.name.as_str()).collect();
            out.push_str(&format!("Its list says only the voices' names, not what they are like: {}{}. Name one if this does not suit\n", names.join(", "), if all.len() > 40 { format!(" and {} more", all.len() - 40) } else { String::new() }));
        }
    }
    if job == Job::Voice && its.iter().all(|f| f["voice"].is_null()) {
        out.push_str(&format!("{} has no list of voices{}. How alike its readings sound only the user can tell: no more of them to compare, a model with named voices is theirs to pick\n", m.name, if s("voice").is_some() && m.edits { ": it went by what you wrote of the voice" } else { "" }));
    }
    if job != Job::Picture && files.len() > 1 && let Some(p) = made["put"].as_str() { out.push_str(&format!("Leave the choice to the user, who hears the difference: the card's button puts the one they choose at {p}\n")) }
    if job == Job::Voice && s("how").is_some() && !m.edits { out.push_str(&format!("{} takes no directions for how to speak: it read plainly\n", m.name)) }
    if !whys.is_empty() { out.push_str(&format!("{} did not come: {}\n", want.saturating_sub(files.len()), whys.join("; "))) }
    let small: Vec<Value> = files.iter().filter(|_| job == Job::Picture).filter_map(|p| small(p)).collect();
    if !small.is_empty() { out.push_str(if files.len() == 1 { "Here it is, small:" } else { "Here they are, small, in this order:" }) }
    (std::iter::once(text(out.trim_end().to_string())).chain(small).collect(), false)
}

/// The same call from words typed after `tazuna make`: what to make, then how many and which kind where they are said, then for
/// a voice whose and how.
pub fn typed(a: &[String]) -> Value {
    let mut rest = a.iter().skip(1).peekable();
    let count = rest.next_if(|n| n.parse::<u8>().is_ok());
    let kind = rest.next_if(|k| Job::of(k).is_some());
    json!({"prompt": a.first(), "count": count, "kind": kind.map_or("picture", String::as_str), "voice": rest.next(), "how": rest.next()})
}

/// A picture small enough for a model to look at: by the Mac's own `sips`; elsewhere as it is, unless it is heavy.
fn small(path: &Path) -> Option<Value> {
    let size = std::fs::metadata(path).ok()?.len();
    let mut got: Option<(&'static str, Vec<u8>)> = None;
    if cfg!(target_os = "macos") {
        let out = std::env::temp_dir().join(format!("tazuna-small-{}.jpg", crate::live::new_uuid()));
        let done = std::process::Command::new("/usr/bin/sips").args(["-s", "format", "jpeg", "-s", "formatOptions", "80", "-Z", "512"]).arg(path).arg("--out").arg(&out).output();
        got = std::fs::read(&out).ok().filter(|b| done.is_ok_and(|d| d.status.success()) && kind(b).is_some()).map(|b| ("image/jpeg", b));
        let _ = std::fs::remove_file(&out);
    }
    if got.is_none() && size < 3 << 19 {
        let b = std::fs::read(path).ok()?;
        got = kind(&b).filter(|k| k.0 != "svg").map(|k| (k.1, b));
    }
    got.map(|(mime, b)| json!({"type": "image", "mimeType": mime, "data": crate::mcp::base64(&b)}))
}

// ── the user's own: from the message box and on a card ──

/// Asked for at the box: the card to show at once, and the work (blocking) that fills it.
pub fn own(cmd: &Value, place: Place, say: Say) -> Result<(Value, Box<dyn FnOnce() + Send>), String> {
    let job = cmd["job"].as_str().map_or(Some(Job::Picture), Job::of).ok_or("no model does that yet")?;
    if job == Job::Write { return stt::own(cmd, place, say) }
    let words = cmd["words"].as_str().map(str::trim).filter(|w| !w.is_empty()).ok_or(match job { Job::Picture => "write what the picture should show", Job::Music => "write what it should sound like", Job::Voice | Job::Write => "write what should be read" })?.to_string();
    let m = match cmd["model"].as_str() { Some(id) => named(job, id).ok_or("none of your providers has that model any more")?, None => chosen(job).ok_or_else(|| job.nobody("yet"))? };
    let from = if job == Job::Voice { vec![] } else { paths(&cmd["from"], &place.cwd) };
    let m = m.given(!from.is_empty());
    capped(&m, &place.base).map_err(|e| e.replace("the user's cap", "your cap"))?;
    let want = cmd["want"].as_u64().unwrap_or(1).clamp(1, MOST as u64) as usize;
    let (title, shape) = (title_of(&words), shape_of(&cmd["shape"]));
    // (which voices there are may have to be asked for first: the card says how many once that is known)
    let mut made = new_card(&m, title.clone(), place_for(&m, &title, &place.cwd));
    let want = if job == Job::Music { 1 } else { want };
    (made["want"], made["shape"], made["began"], made["call"], made["own"]) = (json!(want), json!(SHAPES[shape].1), json!(now().as_millis() as u64), json!(words), json!(true));
    made["takes"] = json!([{"said": "First", "files": [], "cost": 0}]);
    if job == Job::Voice { made["words"] = json!(words) }
    if !from.is_empty() { made["given"] = json!(from) }
    fits(&m, &words)?;
    let drawn = if job == Job::Voice { m.cannot(true).map_or(Ok(vec![]), Err)? } else { drawn(&m, &words, shape, &from, want)? };
    let (card, wish) = (made.clone(), cmd["voice"].as_str().unwrap_or_default().to_string());
    Ok((card, Box::new(move || {
        let ones = match job {
            Job::Voice => readings(&m, &words, &wish, None, want, &[]).unwrap_or_default(),
            _ => drawn,
        };
        Round { made, maker: m, ones: Arc::new(ones), place, own: true, say }.go(&|| false);
    })))
}

/// Another round on a card: changed as `cmd.text` says from the one chosen (`change`), or more of the same (`more`).
pub fn again(made: &Value, cmd: &Value, place: Place, say: Say) -> Result<Box<dyn FnOnce() + Send>, String> {
    if under_way(made["id"].as_str().unwrap_or_default()) { return Err("it is still being made".into()) }
    if made["kind"] == "written" { return stt::again(made, place, say) }
    let change = cmd["do"] == "change";
    let text = cmd["text"].as_str().map(str::trim).filter(|t| !t.is_empty());
    if change && text.is_none() { return Err("write what should change".into()) }
    let job = made["kind"].as_str().and_then(Job::of).unwrap_or_default();
    let m = made["maker"].as_str().and_then(|id| named(job, id)).or_else(|| chosen(job)).ok_or_else(|| job.nobody("any more"))?;
    // (what it was made from goes along again, where it is still there)
    let given: Vec<PathBuf> = if change || job == Job::Voice { vec![] } else { paths(&made["given"], &place.cwd).into_iter().filter(|p| p.is_file()).collect() };
    let m = m.given(change || !given.is_empty());
    if let Some(why) = m.cannot(change || !given.is_empty()) { return Err(format!("{why}.")) }
    capped(&m, &place.base).map_err(|e| e.replace("the user's cap", "your cap"))?;
    let (t, one) = (cmd["take"].as_u64().unwrap_or(0) as usize, cmd["one"].as_u64().unwrap_or(0) as usize);
    let file = made["takes"][t]["files"][one].clone();
    let was = file["path"].as_str().map(PathBuf::from).ok_or("that one is not there any more");
    if change && !m.edits && job != Job::Music { return Err(match job { Job::Voice | Job::Write => format!("{} takes no directions for how to speak. Another model does: Settings, Models by job.", m.name), _ => format!("{} makes pictures from words alone and cannot change one. Another model can: Settings, Models by job.", m.name) }) }
    let from = match job { Job::Picture if change => refs(&[was?])?, Job::Music if change && m.edits => tracks(&[was?])?, _ if change => { was?; vec![] } Job::Picture if m.edits => refs(&given)?, Job::Music if m.edits => tracks(&given)?, _ => vec![] };
    let first = made["call"].as_str().unwrap_or_default();
    let prompt = match (text.filter(|_| change), job) {
        (Some(t), Job::Picture) => format!("Change this picture: {t}\nLeave everything else as it is."),
        // (it went by these words, and by the track itself where the model takes one)
        (Some(t), Job::Music) => format!("{first}\n\n{}: {t}", if from.is_empty() { "But with this change" } else { "Keep to the track that is attached, but change this" }),
        _ => first.to_string(),
    };
    let mut made = made.clone();
    // (a first round nothing came of: this is it once more, as many as were asked for)
    let none = !made["takes"].as_array().into_iter().flatten().any(|t| t["files"].as_array().is_some_and(|f| !f.is_empty()));
    if none { made["takes"] = json!([]) }
    let want = if change { 1 } else if none { made["want"].as_u64().unwrap_or(1) as usize } else { made["takes"][0]["files"].as_array().map_or(1, Vec::len) }.clamp(1, MOST);
    let said = text.filter(|_| change).map_or(if none { "First" } else { match job { Job::Picture => "More", Job::Music => "Another", Job::Voice | Job::Write => "Others" } }.to_string(), |t| upper(&t.chars().take(60).collect::<String>()));
    if let Some(l) = made["takes"].as_array_mut() { l.push(json!({"said": said, "files": [], "cost": 0, "from": change.then_some([t, one])})) }
    let shape = if job == Job::Picture { shape_of(&made["shape"]) } else { 0 };
    // (voices heard already, over all rounds: "others" are others)
    let known: Vec<String> = made["takes"].as_array().into_iter().flatten().flat_map(|t| t["files"].as_array().into_iter().flatten()).filter_map(|f| f["voice"].as_str().map(String::from)).collect();
    (made["by"], made["via"], made["maker"]) = (json!(m.name), json!(m.via), json!(m.id));
    let how = text.filter(|_| change).map(String::from);
    fits(&m, &prompt)?;
    Ok(Box::new(move || {
        let ones = match job {
            // (the same voice, told how to speak)
            Job::Voice => readings(&m, &prompt, file["voice"].as_str().filter(|_| change).unwrap_or_default(), how.as_deref(), want, if change { &[] } else { &known }).unwrap_or_default(),
            _ => (0..want).map(|_| One { ask: Ask { prompt: prompt.clone(), shape, from: from.clone(), ..Default::default() }, name: "Track".into(), ..Default::default() }).collect(),
        };
        Round { made, maker: m, ones: Arc::new(ones), place, own: true, say }.go(&|| false);
    }))
}

/// A sum of a file's bytes, to know it again (FNV, 64 bits).
fn sum(b: &[u8]) -> String {
    format!("{:016x}", b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ u64::from(*x)).wrapping_mul(0x0100_0000_01b3)))
}

/// "Put in the project": the one chosen, copied to its place there. Never over a file that is not this card's own copy: then the
/// next free name. In another format than its name says, it is converted where the system can (Mac), else it gets its own ending.
pub fn put(made: &Value, cmd: &Value, cwd: &Path) -> Result<Value, String> {
    let (t, one) = (cmd["take"].as_u64().unwrap_or(0) as usize, cmd["one"].as_u64().unwrap_or(0) as usize);
    let src = made["takes"][t]["files"][one]["path"].as_str().map(PathBuf::from).ok_or("there is no such one")?;
    let to = put_of(&made["put"], cwd, made["kind"].as_str().and_then(Job::of).unwrap_or_default()).ok_or("it has no place in this project")?;
    let bytes = std::fs::read(&src).map_err(|e| format!("{}: {e}", src.display()))?;
    let (ext, _) = kind_of(&bytes).ok_or("the file is no picture or sound any more")?;
    let mut at = cwd.join(&to);
    let wants = at.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
    let same = |a: &str, b: &str| a == b || a == "jpeg" && b == "jpg";
    let bytes = if same(&wants, ext) { bytes } else { match if sound::kind(&bytes).is_some() { sound::converted(&src, &wants) } else { converted(&src, &wants) } { Some(b) => b, None => { at.set_extension(ext); bytes } } };
    let dir = at.parent().unwrap_or(cwd).to_path_buf();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // (a link in the project can lead out of it)
    if !dir.canonicalize().is_ok_and(|d| cwd.canonicalize().is_ok_and(|c| d.starts_with(c))) { return Err(format!("{} leads out of the project", dir.display())) }
    let mine = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file()) && std::fs::read(p).is_ok_and(|b| sum(&b) == sum(&bytes) || made["sum"] == sum(&b).as_str());
    let stem = at.file_stem().and_then(|s| s.to_str()).unwrap_or("picture").to_string();
    let end = at.extension().and_then(|s| s.to_str()).unwrap_or(ext).to_string();
    let mut n = 1;
    while std::fs::symlink_metadata(&at).is_ok() && !mine(&at) {
        n += 1;
        at = dir.join(format!("{stem}-{n}.{end}"));
    }
    std::fs::write(&at, &bytes).map_err(|e| format!("{}: {e}", at.display()))?;
    let mut m = made.clone();
    (m["at"], m["put"], m["sum"], m["news"]) = (json!([t, one]), json!(at.strip_prefix(cwd).unwrap_or(&at).to_string_lossy().replace('\\', "/")), json!(sum(&bytes)), json!(true));
    Ok(m)
}

/// Out of the project again: only the copy this card put there, unchanged since.
pub fn back(made: &Value, cwd: &Path) -> Result<Value, String> {
    let to = put_of(&made["put"], cwd, made["kind"].as_str().and_then(Job::of).unwrap_or_default()).filter(|_| made["at"].is_array()).ok_or("it is not in the project")?;
    let at = cwd.join(&to);
    match std::fs::read(&at) {
        Ok(b) if made["sum"] == sum(&b).as_str() => std::fs::remove_file(&at).map_err(|e| format!("{to}: {e}"))?,
        Ok(_) => return Err(format!("{to} was changed since: it stays where it is")),
        Err(_) => {} // (gone already)
    }
    let mut m = made.clone();
    (m["at"], m["news"]) = (Value::Null, json!(true));
    Ok(m)
}

/// `path` as a PNG or a JPEG, by the Mac's own `sips`.
fn converted(path: &Path, to: &str) -> Option<Vec<u8>> {
    let format = match to { "png" => "png", "jpg" | "jpeg" => "jpeg", _ => return None };
    if !cfg!(target_os = "macos") { return None }
    let out = std::env::temp_dir().join(format!("tazuna-as-{}.{to}", crate::live::new_uuid()));
    let done = std::process::Command::new("/usr/bin/sips").args(["-s", "format", format]).arg(path).arg("--out").arg(&out).output();
    let b = std::fs::read(&out).ok().filter(|b| done.is_ok_and(|d| d.status.success()) && kind(b).is_some_and(|k| k.1.ends_with(format)));
    let _ = std::fs::remove_file(&out);
    b
}

/// What the agent has not been told of the cards the user worked on, as a note before the next message; the cards told of.
pub fn told<'a>(cards: impl Iterator<Item = &'a Value>) -> Option<(String, Vec<Value>)> {
    let (mut said, mut done, mut sounds, mut notes) = (vec![], vec![], false, vec![]);
    for m in cards.filter(|m| m["news"] == true && m["state"] != "making") {
        let t = m["takes"].as_array().map_or(0, |t| t.len().saturating_sub(1));
        let its: Vec<&Value> = m["takes"][t]["files"].as_array().into_iter().flatten().filter(|f| f["path"].is_string()).collect();
        let files: Vec<&str> = its.iter().filter_map(|f| f["path"].as_str()).collect();
        let mut one = m.clone();
        one.as_object_mut().map(|o| { o.remove("tell"); o.remove("news") });
        done.push(one);
        if m["kind"] == "written" { notes.extend(stt::news(m)); continue }
        if files.is_empty() { continue }
        let there = match (&m["at"], m["put"].as_str()) { (Value::Array(_), Some(p)) => format!("; the one the user chose is in the project as {p}"), _ => String::new() };
        // (names under their folder: whole paths would be taken for pictures the user attached, live.rs `send_typed`)
        let dir = Path::new(files[0]).parent().unwrap_or(Path::new("")).display().to_string();
        sounds |= m["kind"] == "voice" || m["kind"] == "music";
        // (a voice's name, so that the next line can have the same)
        let names: Vec<String> = its.iter().filter_map(|f| { let n = Path::new(f["path"].as_str()?).file_name()?.to_str()?; Some(f["name"].as_str().filter(|_| m["kind"] == "voice").map_or_else(|| n.to_string(), |v| format!("{n} ({v})"))) }).collect();
        said.push(format!("“{}” by {}, in the folder {dir}/ : {}{there}", m["title"].as_str().unwrap_or_default(), m["by"].as_str().unwrap_or_default(), names.join(", ")));
    }
    if done.is_empty() { return None }
    if !said.is_empty() { notes.insert(0, format!("the user had {} made without you, they are on screen: {}", if sounds { "these" } else { "pictures" }, said.join(". "))) }
    Some((if notes.is_empty() { String::new() } else { format!("[tazuna: {}]", notes.join(". ")) }, done))
}

/// A card's pictures and price as the terminal has them, which draws none.
pub fn words(made: &Value) -> String {
    let written = made["kind"] == "written";
    let files = made["takes"].as_array().into_iter().flatten().flat_map(|t| t["files"].as_array().into_iter().flatten()).filter_map(|f| f["path"].as_str()).filter(|_| !written);
    let cost: f64 = made["takes"].as_array().into_iter().flatten().filter_map(|t| t["cost"].as_f64()).sum();
    let mut out: Vec<String> = files.map(String::from).chain(Some(stt::script(made)).filter(|s| written && !s.is_empty())).chain(made["text"].as_str().map(|p| format!("saved as {p}"))).collect();
    if let Some(p) = made["put"].as_str().filter(|_| made["at"].is_array()) { out.push(format!("in the project: {p}")) }
    if let Some(w) = made["why"].as_str() { out.push(w.into()) }
    if cost > 0.0 { out.push(format!("{} by {} through {}", dollars(cost), made["by"].as_str().unwrap_or_default(), made["via"].as_str().unwrap_or_default())) }
    out.join("\n")
}

/// Dollars as the window says them (`usd` in types.ts), and below a tenth of a cent as they are.
pub fn dollars(c: f64) -> String {
    if c <= 0.0 { return "$0".into() }
    let t = format!("{c:.*}", if c < 0.001 { 5 } else if c < 0.01 { 4 } else if c < 1.0 { 3 } else { 2 });
    let cents = t.find('.').map_or(t.len(), |p| p + 3);
    format!("${}{}", &t[..cents], t[cents..].trim_end_matches('0'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::tests::stand_in;

    /// A PNG of `w` by `h` by its head alone, `n` to tell it from others.
    fn png(w: u32, h: u32, n: u8) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0, n]);
        b
    }

    pub(super) fn at() -> (&'static str, &'static str) { ("https://p.example/v1", "K") }

    pub(super) fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tazuna-make-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    pub(super) fn with_key() {
        // SAFETY: this variable is these tests' alone, always with this value
        unsafe { std::env::set_var("TAZUNA_TEST_MAKE_KEY", "k-1") };
    }

    /// What was said on the way: the cards and what was paid.
    pub(super) fn listener() -> (Say, Arc<Mutex<Vec<Value>>>) {
        let all = Arc::new(Mutex::new(vec![]));
        let a = all.clone();
        (Arc::new(move |v| a.lock().unwrap().push(v)), all)
    }

    #[test]
    fn the_providers_lists_say_who_makes_pictures_and_for_how_much() {
        let or = json!({"data": [
            {"id": "meta/muse-image-2", "name": "Meta: Muse Image 2", "architecture": {"input_modalities": ["text", "image"], "output_modalities": ["image"]}, "pricing": {"image_token": "0.00000239520958083832", "image_output": "0.00000239520958083832"}},
            {"id": "black-forest-labs/flux.2-pro", "name": "FLUX.2 Pro", "architecture": {"input_modalities": ["text"], "output_modalities": ["image"]}, "pricing": {"image_output": "0.00000732421875"}},
            {"id": "openai/gpt-image-2.6-flare", "name": "OpenAI: GPT Image 2.6 Flare", "architecture": {"input_modalities": ["text", "image"], "output_modalities": ["image"]}, "pricing": {"prompt": "0.000008", "image_output": "0.00003"}},
            {"id": "recraft/remove-background", "name": "Recraft: Remove Background", "architecture": {"input_modalities": ["image"], "output_modalities": ["image"]}, "pricing": {}},
            {"id": "openai/gpt-image-2.6-flare:batch", "name": "OpenAI: GPT Image 2.6 Flare (batch)", "architecture": {"input_modalities": ["text", "image"], "output_modalities": ["image"]}, "pricing": {}},
            {"id": "a/uncensored", "name": "A: Uncensored", "architecture": {"input_modalities": ["text"], "output_modalities": ["image"]}, "pricing": {}},
            {"id": "a/talks", "name": "A: Talks", "architecture": {"output_modalities": ["text"]}, "pricing": {}}]});
        let m = on_openrouter(&or, at());
        assert_eq!(m.iter().map(|m| (m.id.as_str(), m.name.as_str(), m.price, m.edits)).collect::<Vec<_>>(),
            [("openrouter:meta/muse-image-2", "Muse Image 2", Some(0.01), true), ("openrouter:black-forest-labs/flux.2-pro", "FLUX.2 Pro", Some(0.03), false), ("openrouter:openai/gpt-image-2.6-flare", "GPT Image 2.6 Flare", None, true),
             ("openrouter:recraft/remove-background", "Remove Background", None, true), ("openrouter:openai/gpt-image-2.6-flare:batch", "GPT Image 2.6 Flare (batch)", None, true), ("openrouter:a/uncensored", "Uncensored", None, false)], "all that make pictures; by its tokens: no price made up");
        assert_eq!(m.iter().map(|m| (m.says(), m.cannot(false).is_some(), m.cannot(true).is_some())).collect::<Vec<_>>()[2..], [(None, false, false), (Some("only changes pictures"), true, false), (Some("only in batches, hours later"), true, true), (None, false, false)]);
        let call = |p: f64| json!({"category": "image", "is_per_call": true, "fixed_price": p, "input_price": 0, "output_price": 0});
        let by = |i: f64, o: f64| json!({"category": "image", "is_per_call": false, "fixed_price": 0, "input_price": i, "output_price": o});
        let sr = json!({"data": [
            {"model_name": "muse-image-2.0", "quota_type": 1, "model_price": 0.0059, "supported_endpoint_types": ["image-generation", "openai", "image-edit"], "provider_prices": [call(0.0059)]},
            {"model_name": "gpt-image-2.6-4k", "quota_type": 0, "model_price": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": [call(0.0004), call(0.0074)]},
            {"model_name": "gpt-image-9", "quota_type": 0, "model_price": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": [call(0.04)]},
            {"model_name": "mai-image-2.7", "quota_type": 0, "model_price": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": [by(6.0, 40.0), by(5.0, 30.0)]},
            {"model_name": "gemini-2.5-flash", "quota_type": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": [{"category": "chat", "input_price": 1, "output_price": 2}]},
            {"model_name": "seedream-5.5-NSFW", "quota_type": 1, "model_price": 0.1, "supported_endpoint_types": ["image-generation"], "provider_prices": [call(0.1)]},
            {"model_name": "wonder-3.5", "quota_type": 0, "supported_endpoint_types": ["openai", "image-edit"], "provider_prices": [call(0.02)]},
            {"model_name": "grok-image-edit", "quota_type": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": [call(0.02)]},
            {"model_name": "nobody-sells-it", "quota_type": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": null},
            {"model_name": "talks", "quota_type": 0, "supported_endpoint_types": null}]}).to_string();
        let m = on_subrouter(&sr, at(), &Value::Null);
        assert_eq!(m.iter().map(|m| (m.name.as_str(), m.price, m.edits, m.per)).collect::<Vec<_>>(),
            [("Muse Image 2.0", Some(0.0059), true, None), ("GPT Image 2.6 4k", None, false, None), ("GPT Image 9", Some(0.04), false, None), ("MAI Image 2.7", None, false, Some([5e-6, 3e-5])),
             ("Gemini 2.5 Flash", None, false, Some([1e-6, 2e-6])), ("Seedream 5.5 NSFW", Some(0.1), false, None), ("Wonder 3.5", Some(0.02), true, None), ("Grok Image Edit", Some(0.02), true, None), ("Nobody Sells It", None, false, None)], "whatever has a way to ask for pictures; sellers at two prices: not known which");
        assert_eq!(m.iter().filter(|m| m.needs).map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Wonder 3.5", "Grok Image Edit"]);
        assert!(m[5].says() == Some("uncensored") && maker("SubRouter", at(), "完全无限制-Qwen-2.1", String::new()).says() == Some("uncensored") && m[0].says().is_none());
        assert!(on_subrouter("not json", at(), &Value::Null).is_empty() && on_openrouter(&Value::Null, at()).is_empty() && on_mortera(&json!({}), at()).is_empty());
        let im = |id: &str, takes: Value, spec: Value, per: Value| json!({"id": id, "name": "N", "architecture": {"input_modalities": takes, "output_modalities": ["image"]}, "pricing": {"generation_spec": spec, "unit_prices": {"unit": "image", "perUnit": per}}});
        let mo = json!([im("gpt-image-2", json!(["text", "image"]), json!({"sizeMode": "pixels", "pixelSizes": {"16:9": {"1k": "1024x576"}, "1:1": {"4k": "9x9"}}}), json!({"1k": 163, "2k": 326})),
            im("seedream-5.5", json!(["text"]), json!({"sizeMode": "tier", "defaultResolution": "2k"}), json!({"1k": 163, "2k": 326})), im("muse-image-2", json!(["image"]), json!({}), json!({"1k": 150}))]);
        let m = on_mortera(&mo, at());
        assert_eq!(m.iter().map(|m| (m.id.as_str(), m.price, m.edits, m.sizes.len())).collect::<Vec<_>>(), [("mortera:gpt-image-2", Some(0.01), true, 1), ("mortera:seedream-5.5", Some(0.02), false, 0), ("mortera:muse-image-2", Some(150.0 / crate::engine::IDR_PER_USD), true, 0)]);
        assert!(!m[2].needs, "its list says pictures alone, and it draws from words");
        assert_eq!(Maker::read(&m[0].json()), Some(m[0].clone()));
        assert!(Maker::read(&json!({"id": "x"})).is_none() && Maker::read(&Value::Null).is_none());
    }

    /// Antseed's list as its gateway sends it, cut down to what is read.
    fn market() -> Value {
        let peer = |c: char, name: &str, more: Value| { let mut p = json!({"peerId": c.to_string().repeat(40), "displayName": name, "serviceId": "m"}); p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); p };
        let usd = |a: f64, b: f64, takes: Value| json!({"minImageUsdPerImage": a, "maxImageUsdPerImage": b, "inputUsdPerMillion": 0, "outputUsdPerMillion": 0, "capabilities": {"inputs": ["text"], "supportedParameters": takes}});
        let letters = |d: f64, f: Value, v: Value| json!({"unitBillingModels": {"openai-audio-speech": {"components": [{"unit": "input_characters", "priceUsd": d}]}}, "capabilities": {"speech": {"formats": f, "voices": v}}});
        let mut stakers = usd(0.0, 0.0, json!(["size"]));
        stakers["freeTier"] = json!({"base": {"stakersOnly": true}});
        json!([
            {"id": "z-image", "name": "Z Image", "type": "image", "peers": [peer('a', "Dear", usd(0.01, 0.01, json!(["size", "image"]))), peer('b', "Stakers", stakers), peer('c', "Gives", usd(0.0, 0.0, json!(["size"]))), peer('d', "Cheap", usd(0.001, 0.005, json!(["size", "n"]))), peer('e', "Near", usd(0.007, 0.007, Value::Null))]},
            {"id": "venice-gpt-image-2-6-flare-edit", "name": "Venice GPT Image 2 6 Flare Edit", "type": "image", "peers": [peer('a', "Hive", json!({"maxImageUsdPerImage": 0.18, "capabilities": {"inputs": ["text", "image"]}}))]},
            {"id": "ms/mai", "name": "a/Mai Image 2.7", "type": "image", "peers": [peer('a', "ByTokens", json!({"inputUsdPerMillion": 1.5, "outputUsdPerMillion": 11.0}))]},
            {"id": "tts-kokoro", "name": "Tts Kokoro", "type": "speech", "peers": [peer('a', "Wav", letters(2e-6, json!(["wav"]), json!(["af_heart"]))), peer('b', "Mp3", letters(1e-6, json!(["mp3", "wav"]), json!(["af_heart", "am_adam"])))]},
            {"id": "tts-speech-02", "name": "Tts Speech 02", "type": "speech", "peers": [peer('a', "One", letters(6e-5, json!(["mp3"]), json!([])))]},
            {"id": "gone", "type": "image", "peers": []}, {"id": "talks", "type": "text", "peers": [peer('a', "T", json!({}))]}, {"id": "clip", "type": "video", "peers": [peer('a', "V", json!({}))]}])
    }

    #[test]
    fn antseeds_market_is_listed_whole_at_its_cheapest_sellers() {
        let kept = trim_antseed(market().as_array().unwrap());
        let m = on_antseed(&json!({"data": kept}), at());
        assert_eq!(m.iter().map(|m| (m.id.as_str(), m.name.as_str(), m.job, m.price.map(|p| (p * 1e6).round() / 1e6), m.edits, m.needs, m.sellers.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>(), [
            ("antseed:z-image:free", "Z Image (free)", Job::Picture, Some(0.0), false, false, "Gives Stakers".to_string()),
            ("antseed:z-image", "Z Image", Job::Picture, Some(0.005), true, false, "Cheap Near Dear".into()),
            ("antseed:venice-gpt-image-2-6-flare-edit", "Venice GPT Image 2.6 Flare Edit", Job::Picture, Some(0.18), true, true, "Hive".into()),
            ("antseed:ms/mai", "Mai Image 2.7", Job::Picture, None, false, false, "ByTokens".into()),
            ("antseed:tts-kokoro", "Kokoro", Job::Voice, Some(0.001), false, false, "Mp3".into()),
            ("antseed:tts-speech-02", "Speech 02", Job::Voice, Some(0.06), false, false, "One".into())], "free and paid apart, the higher end of a price, a voice only from who sends the same kind of file");
        assert!(m[3].per == Some([1.5e-6, 1.1e-5]) && m[4].format == "mp3" && !m[4].unnamed && m[5].unnamed && kept[3]["voices"] == json!(["af_heart", "am_adam"]));
        assert!(m.iter().all(|m| Maker::read(&m.json()).as_ref() == Some(m)), "as it is kept once picked");
        // to change a picture: from who takes one, at that price
        let c = m[1].clone().given(true);
        assert_eq!((c.price, c.sellers.len(), c.asked_as()), (Some(0.01), 1, format!("{}@m", "a".repeat(40))));
        assert_eq!(m[1].clone().given(false), m[1]);
        // each seller is sent what it says it takes, and one that says nothing what Antseed's guide has
        let ask = |s: &str, from: usize| Ask { prompt: "fox".into(), shape: shape_of(&json!(s)), from: vec![("image/png", b"\x89PNG".to_vec()); from], ..Default::default() };
        let j = |m: &Maker, a: &Ask| { let (url, _, b) = request(m, a); assert!(url.ends_with("/images/generations")); serde_json::from_slice::<Value>(&b).unwrap() };
        let with = |takes: Option<&[&str]>| Maker { sellers: vec![Seller { peer: "p".into(), service: "s".into(), takes: takes.map(|t| t.iter().map(|x| x.to_string()).collect()), ..Default::default() }], ..m[1].clone() };
        assert_eq!(j(&with(Some(&["size"])), &ask("1:1", 0)), json!({"model": "p@s", "prompt": "fox", "size": "1024x1024"}));
        assert_eq!(j(&with(Some(&["n", "aspect_ratio", "response_format"])), &ask("16:9", 0)), json!({"model": "p@s", "prompt": "fox\n\nFormat: wide, 16:9.", "n": 1, "aspect_ratio": "16:9", "response_format": "b64_json"}));
        assert_eq!(j(&with(None), &ask("1:1", 0)), json!({"model": "p@s", "prompt": "fox", "n": 1, "response_format": "b64_json"}));
        let (url, _, b) = request(&with(Some(&["size", "image"])), &ask("1:1", 1));
        let t = String::from_utf8_lossy(&b).to_string();
        assert!(url.ends_with("/images/edits") && t.contains("name=\"model\"\r\n\r\np@s\r\n") && t.contains("name=\"size\"") && !t.contains("name=\"n\"") && !t.contains("response_format"), "{t}");
        for (a, b) in [("GPT Image 2 6 Flare", "GPT Image 2.6 Flare"), ("Seedream V5 5", "Seedream V5.5"), ("Qwen3 0 6b", "Qwen3 0.6b"), ("Krea 2 Turbo 90s", "Krea 2 Turbo 90s"), ("Flux 2 4k", "Flux 2 4k"), ("Speech 02 Hd", "Speech 02 HD"), ("Qwen3 4b", "Qwen3 4b"), ("Seedream 5 5 261028", "Seedream 5.5 261028")] { assert_eq!(tidy(a), b) }
    }

    #[test]
    fn the_next_seller_is_asked_only_where_the_first_is_gone() {
        with_key();
        let (url, seen) = stand_in(move |_, _, body| {
            let b: Value = serde_json::from_str(body).unwrap_or_default();
            let (who, what) = (b["model"].as_str().unwrap_or_default().split('@').next().unwrap_or_default().to_string(), b["prompt"].as_str().or(b["input"].as_str()).unwrap_or_default().to_string());
            let good = json!({"images": [crate::mcp::base64(&png(2, 2, 0))], "usage": {"cost": 9.0}}).to_string();
            match (who.as_str(), what.as_str()) {
                (_, "words") => (200, mp3("s")),
                (_, "address") => (200, json!({"data": [{"url": "https://127.0.0.1/x.png"}]}).to_string()),
                ("one", "policy") => (400, json!({"error": {"message": "Oops, pinned peer could not.\nOriginal Response", "peer_message": "Not this one"}}).to_string()),
                ("one", "busy") => (429, "{}".into()),
                ("one", "gone") | (_, "all gone") => (502, "Pinned peer is not reachable".into()),
                _ => (200, good),
            }
        });
        let by = |n: &str, p: f64| Seller { peer: n.into(), name: n.to_uppercase(), service: "s".into(), price: Some(p), ..Default::default() };
        let m = Maker { price: Some(0.01), sellers: vec![by("one", 0.01), by("two", 0.012), by("three", 0.02)], ..maker("Antseed", (&url, "TAZUNA_TEST_MAKE_KEY"), "m", "M".into()) };
        let get = |m: &Maker, p: &str| { seen.lock().unwrap().clear(); let r = picture(m, &Ask { prompt: p.into(), ..Default::default() }).map(|x| x.1); (r, seen.lock().unwrap().len()) };
        assert_eq!(get(&m, "fine"), (Ok(Some(0.01)), 1), "at the list's price: a stranger's own word on its cost counts for nothing");
        assert_eq!([get(&m, "gone"), get(&m, "busy")], [(Ok(Some(0.012)), 2), (Ok(Some(0.012)), 2)], "at once, and at that one's price");
        assert_eq!(get(&m, "policy"), (Err("Antseed’s seller ONE answered 400: Not this one".into()), 1), "refused is refused: nobody else is tried");
        assert_eq!(get(&m, "all gone"), (Err("Antseed’s seller ONE answered 502".into()), 2), "never one at twice the price");
        assert_eq!(get(&m, "address"), (Err("Antseed sent no picture that can be read; it may have charged for it".into()), 1), "nothing on this computer is fetched for a stranger");
        let free = Maker { price: Some(0.0), sellers: vec![by("one", 0.0), by("two", 0.001)], ..m.clone() };
        assert_eq!(get(&free, "gone"), (Err("Antseed’s seller ONE answered 502".into()), 1), "free stays free");
        assert_eq!(speech(&Maker { job: Job::Voice, each: Each::Letters, ..m }, &Ask { prompt: "words".into(), ..Default::default() }), Ok((mp3("s").into_bytes(), Some(0.01 * 5.0 / 1000.0))));
        assert!(seen.lock().unwrap().last().unwrap().contains("\"model\":\"one@s\""));
    }

    #[test]
    fn the_other_providers_lists_say_who_makes_what() {
        let im = |id: &str, ways: Value, edit: bool, p: Value| json!({"id": id, "type": "image", "owned_by": "A", "is_free": false, "supported_endpoints": ways, "capabilities": {"image_edit": edit}, "pricing": p});
        let sp = |id: &str, by: &str, free: bool, p: Value| json!({"id": id, "type": "speech", "owned_by": by, "is_free": free, "supported_endpoints": ["/v1/audio/speech"], "capabilities": null, "pricing": p});
        let ci = json!({"data": [
            im("flux-2-klein-4b", json!(["/v1/images/generations"]), true, json!({"media_unit_price": "0.012041", "media_unit": "image", "image_output_per_million": null})),
            im("firered-image", json!(["/v1/images/edits"]), true, json!({"media_unit_price": "0.028000", "media_unit": "image"})),
            im("gpt-image-2.6-flare", json!(["/v1/images/generations", "/v1/images/edits"]), true, json!({"input_per_million": "4.95", "output_per_million": "29.7", "image_output_per_million": "29.700000"})),
            sp("eleven-v4", "ElevenLabs", false, json!({"input_per_million": "79.200000", "output_per_million": "0.000000", "media_unit": null})),
            sp("flash-tts", "Google", false, json!({"input_per_million": "0.495000", "output_per_million": "5.940000", "media_unit": "token"})),
            sp("s3-pro-free", "fish-audio", true, json!({"input_per_million": "0"})),
            sp("music-v2.5", "ElevenLabs", false, json!({"input_per_million": "2475.000000", "output_per_million": "0.000000", "media_unit": "second"})),
            sp("sound-effects-v2", "ElevenLabs", false, json!({"input_per_million": "1980.000000", "media_unit": "second"})),
            {"id": "talks", "type": "text", "pricing": null}, {"id": "films", "type": "video"}]});
        let said = json!({"data": [{"id": "google/flash-tts", "voices": ["Kore"], "formats": ["pcm", "wav"], "how": true}]});
        let m = on_cheaper(&ci.to_string(), at(), &said);
        assert_eq!(m.iter().map(|m| (m.name.as_str(), m.job, m.price, m.per, m.edits, m.needs, m.unit())).collect::<Vec<_>>(), [("Flux 2 Klein 4b", Job::Picture, Some(0.012041), None, true, false, "a picture"), ("Firered Image", Job::Picture, Some(0.028), None, true, true, "a picture"),
            ("GPT Image 2.6 Flare", Job::Picture, None, Some([4.95e-6, 2.97e-5]), true, false, "a picture"), ("Eleven V4", Job::Voice, Some(0.0792), None, false, false, "for 1,000 letters"), ("Flash TTS", Job::Voice, None, Some([4.95e-7, 5.94e-6]), true, false, "for 1,000 letters"),
            ("S3 Pro Free", Job::Voice, Some(0.0), None, false, false, "for 1,000 letters"), ("ElevenLabs Music V2.5", Job::Music, Some(0.002475), None, false, false, "a second"), ("ElevenLabs Sound Effects V2", Job::Music, Some(0.00198), None, false, false, "a second")]);
        assert!(m[4].format == "wav" && on_cheaper("not json", at(), &said).is_empty() && m.iter().all(|m| Maker::read(&m.json()).as_ref() == Some(m)));
        // one under two names stands there once
        let mi = json!({"data": [{"id": "voxtral-tts-2603", "name": "Voxtral TTS", "aliases": ["voxtral-tts-latest"]}, {"id": "voxtral-tts-latest", "name": "Voxtral TTS", "aliases": ["voxtral-tts-2603"]}, {"id": "voxtral-tts-3-1", "name": "Voxtral TTS 3.1", "aliases": []}]});
        assert_eq!(on_mistral(&mi, at()).iter().map(|m| (m.id.as_str(), m.job, m.price)).collect::<Vec<_>>(), [("mistral:voxtral-tts-2603", Job::Voice, None), ("mistral:voxtral-tts-3-1", Job::Voice, None)]);
        let qw = json!({"data": [{"id": "qwen3.8-max"}, {"id": "wan2.7-image-pro"}, {"id": "qwen-audio-3.0-tts-plus"}, {"id": "wan3.0-video"}, {"id": "qwen-audio-3.0-asr-flash"}]});
        let q = on_qwen(&qw, at());
        assert_eq!(q.iter().map(|m| (m.name.as_str(), m.job, m.edits, m.unnamed, m.plan())).collect::<Vec<_>>(), [("Wan2.7 Image Pro", Job::Picture, true, false, true), ("Qwen Audio 3.0 TTS Plus", Job::Voice, false, true, true), ("Qwen Audio 3.0 ASR Flash", Job::Write, false, false, true)]);
        let om = json!({"data": [{"id": "aihorde/2DN", "type": "image", "name": "2DN", "input_modalities": ["text", "image"], "supported_sizes": ["512x512", "768x768", "1024x1024", "1024x768", "768x1024"]}, {"id": "x/chat"}, {"id": "x/film", "type": "video"}]});
        let o = on_omniroute(&om, at());
        assert_eq!((o.len(), o[0].price, o[0].edits, o[0].plan()), (1, Some(0.0), true, false));
        assert_eq!(["1:1", "16:9", "9:16"].map(|s| o[0].sizes.iter().find(|x| x.0 == s).unwrap().1.as_str()), ["1024x1024", "1024x768", "768x1024"]);
        // what the lists of the terminal and the window say of a plan, and nobody is asked before it pays
        let j = shown(&json!({}), q.clone());
        assert_eq!((&j["list"][0]["models"][0]["about"], &j["list"][0]["models"][0]["price"]), (&json!("on your plan"), &Value::Null));
        assert!(lines(Job::Picture, &json!({}), q.clone(), "", None).iter().any(|l| l.0 == " 1  Wan2.7 Image Pro through Qwen Cloud Token Plan, on your plan"));
        assert!(question(&q[0], 4, Some(1.0), &json!({"ask_from": 0.0})).is_none());
    }

    #[test]
    fn the_other_providers_are_asked_in_their_own_way() {
        assert_eq!(["a calm harp, 45 seconds", "a 10-second loop", "8s of rain", "theme, 1:30, no vocals", "2 minutes long", "ein Lied, 30 Sekunden", "lagu 2 menit", "0.5 seconds", "a harp", "an 80s synth track", "a 16:9 frame", "120 bpm", "in the 1980s", "drop at 90.", "0 seconds"].map(long),
            [Some(45.0), Some(10.0), Some(8.0), Some(90.0), Some(120.0), Some(30.0), Some(120.0), Some(0.5), None, None, None, None, None, None, None]);
        let ask = |p: &str| Ask { prompt: p.into(), ..Default::default() };
        let body = |r: (String, String, Vec<u8>)| (r.0, serde_json::from_slice::<Value>(&r.2).unwrap());
        let at = ("https://p.example/v1", "K");
        let sound = |model: &str, price: f64| Maker { job: Job::Music, each: Each::Second, price: Some(price), format: "mp3".into(), ..maker(CHEAPER, at, model, "Tune".into()) };
        let (music, noise) = (sound("music-v2.5", 0.002475), sound("sound-effects-v2", 0.00198));
        assert_eq!(body(spoken(&music, &ask("a calm harp, 12 seconds, no vocals"))), ("https://p.example/v1/audio/speech".into(), json!({"model": "music-v2.5", "input": "a calm harp, 12 seconds, no vocals", "response_format": "mp3", "music_length_ms": 12000, "force_instrumental": true})));
        assert_eq!(body(spoken(&music, &ask("a song about rain"))).1["music_length_ms"], 30000, "half a minute where the words name no length");
        assert_eq!(body(spoken(&music, &ask("1 second"))).1["music_length_ms"], 3000);
        assert_eq!(body(spoken(&noise, &ask("rain, a 3 second loop"))).1, json!({"model": "sound-effects-v2", "input": "rain, a 3 second loop", "response_format": "mp3", "duration_seconds": 3.0, "loop": true}));
        assert_eq!(body(spoken(&noise, &ask("a door creaks"))).1, json!({"model": "sound-effects-v2", "input": "a door creaks", "response_format": "mp3"}));
        // its price is known before where its length is
        let q = |m: &Maker, p: &str, v: Value| question(m, 1, m.size(p), &v).map(|q| q["title"].as_str().unwrap().to_string());
        assert_eq!([q(&music, "a harp, 10 seconds", json!({})), q(&music, "a harp, 2 minutes", json!({})), q(&noise, "a door", json!({})), q(&noise, "a door", json!({"seen": {"cheaper inference:sound-effects-v2": {"cost": 0.01}}}))],
            [None, Some("Make this sound for about $0.297?".into()), Some("Make this sound? The price depends on how long it gets".into()), None]);
        let voice = Maker { job: Job::Voice, each: Each::Letters, ..maker("Mistral", at, "voxtral-tts", "V".into()) };
        assert_eq!(body(spoken(&voice, &Ask { voice: Some("en_paul_sad".into()), ..ask("Hi") })).1, json!({"model": "voxtral-tts", "input": "Hi", "response_format": "mp3", "voice_id": "en_paul_sad"}));
        let at = ("https://token-plan.example/compatible-mode/v1", "K");
        let q = maker(QWEN, at, "wan2.7-image", "Wan".into());
        assert_eq!(body(request(&q, &Ask { shape: 1, ..ask("a fox") })), ("https://token-plan.example/api/v1/services/aigc/multimodal-generation/generation".into(), json!({"model": "wan2.7-image", "input": {"messages": [{"role": "user", "content": [{"text": "a fox"}]}]}, "parameters": {"n": 1, "size": "1792*1024"}})));
        let b = body(request(&q, &Ask { from: vec![("image/png", vec![1, 2])], ..ask("blue") })).1;
        assert!(b["input"]["messages"][0]["content"] == json!([{"image": "data:image/png;base64,AQI="}, {"text": "blue"}]) && b["parameters"]["size"].is_null(), "{b}");
        let v = Maker { job: Job::Voice, ..q };
        assert_eq!(body(spoken(&v, &ask("Hi"))), ("https://token-plan.example/api/v1/services/audio/tts/SpeechSynthesizer".into(), json!({"model": "wan2.7-image", "input": {"text": "Hi", "voice": "longanhuan_v3.6", "format": "mp3"}})));
        assert_eq!(refused(&voice, 402, &json!({"message": "You need a subscription to access this API."})), "there is not enough credit at Mistral (You need a subscription to access this API.)");
        assert_eq!(refused(&music, 402, &json!({"error": {"message": "Insufficient wallet balance for the upfront reservation."}})), "there is not enough credit at Cheaper Inference");
    }

    /// The lists as they are on this computer (`TAZUNA_LISTS`: a folder with them): nobody who makes something is left out.
    #[test]
    fn nobody_on_the_real_lists_is_left_out() {
        let Ok(dir) = std::env::var("TAZUNA_LISTS") else { return };
        let text = |f: &str| std::fs::read_to_string(Path::new(&dir).join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        let value = |f: &str| serde_json::from_str::<Value>(&text(f)).unwrap();
        let count = |m: &[Maker], j: Job| m.iter().filter(|m| m.job == j).map(|m| m.model.as_str()).collect::<std::collections::BTreeSet<_>>().len();
        let has = |x: &Value, k: &str, w: &str| x[k].as_array().is_some_and(|a| a.iter().any(|v| v.as_str().is_some_and(|v| v.contains(w))));
        let data = |v: &Value| v["data"].as_array().or(v.as_array()).cloned().unwrap_or_default();
        let (or, sr, mo, an) = (value("or-images.json"), value("subrouter-pricing.json"), value("mortera-models.json"), value("antseed-all.json"));
        assert_eq!(count(&on_openrouter(&or, at()), Job::Picture), data(&or).len());
        let s = on_subrouter(&sr.to_string(), at(), &Value::Null);
        let makes = |x: &Value| has(x, "supported_endpoint_types", "image") || x["provider_prices"].as_array().is_some_and(|p| p.iter().any(|o| o["category"].as_str().is_some_and(|c| c.contains("image"))));
        assert_eq!((count(&s, Job::Picture), count(&s, Job::Voice)), (data(&sr).iter().filter(|x| makes(x)).count(), data(&sr).iter().filter(|x| has(x, "supported_endpoint_types", "audio-speech")).count()));
        let out = |v: &Value, w: Value| data(v).iter().filter(|x| x["architecture"]["output_modalities"] == w).count();
        let m = on_mortera(&mo, at());
        assert_eq!((count(&m, Job::Picture), count(&m, Job::Voice)), (out(&mo, json!(["image"])), out(&mo, json!(["audio"]))));
        let a = on_antseed(&json!({"data": trim_antseed(&data(&an))}), at());
        let of = |t: &str| data(&an).iter().filter(|x| x["type"] == t).count();
        assert_eq!((count(&a, Job::Picture), count(&a, Job::Voice)), (of("image"), of("speech")));
        // (their files as tazuna keeps them)
        let ci = value("cheaperinference-models.json");
        let c = on_cheaper(&ci.to_string(), at(), &Value::Null);
        let of = |v: &Value, t: &str| data(v).iter().filter(|x| x["type"] == t).count();
        assert_eq!((count(&c, Job::Picture), count(&c, Job::Voice) + count(&c, Job::Music)), (of(&ci, "image"), of(&ci, "speech")));
        let (om, qw, mi) = (value("omniroute-models.json"), value("qwen-cloud-token-plan-models.json"), value("mistral-voices.json"));
        assert_eq!(count(&on_omniroute(&om, at()), Job::Picture), of(&om, "image"));
        let named = |w: &str| data(&qw).iter().filter(|x| x["id"].as_str().is_some_and(|i| i.contains(w))).count();
        assert_eq!((count(&on_qwen(&qw, at()), Job::Picture), count(&on_qwen(&qw, at()), Job::Voice)), (named("image"), named("tts")));
        let names = |v: &Value| data(v).iter().filter_map(|x| x["name"].as_str().map(String::from)).collect::<std::collections::BTreeSet<_>>().len();
        assert_eq!(on_mistral(&mi, at()).len(), names(&mi));
        let (ow, asr) = (stt::on_openrouter(&value("or-stt.json"), at()), |v: &Value, k: &str| data(v).iter().filter(|x| x["capabilities"][k] == true).count());
        assert_eq!((ow.len(), count(&c, Job::Write), count(&m, Job::Write), count(&s, Job::Write), count(&on_qwen(&qw, at()), Job::Write), stt::on_antseed(&an, at()).len()), (data(&value("or-stt.json")).len(), of(&ci, "transcription"), asr(&mo, "transcription"), data(&sr).iter().filter(|x| has(x, "supported_endpoint_types", "audio-transcription")).count(), named("-asr"), 2));
        println!("Speech to text: OpenRouter {}, Cheaper Inference {}, Mortera {}, SubRouter {}, Mistral {}", ow.len(), count(&c, Job::Write), count(&m, Job::Write), count(&s, Job::Write), count(&on_mistral(&value("mistral-all.json"), at()), Job::Write));
        println!("Cheaper Inference {} pictures, {} voices, {} of music and sounds; OmniRoute {}; Qwen Cloud {}; Mistral {}", count(&c, Job::Picture), count(&c, Job::Voice), count(&c, Job::Music), of(&om, "image"), on_qwen(&qw, at()).len(), on_mistral(&mi, at()).len());
        println!("OpenRouter {}, SubRouter {} and {} voices, Mortera {} and {}, Antseed {} and {} ({} rows)", data(&or).len(), count(&s, Job::Picture), count(&s, Job::Voice), count(&m, Job::Picture), count(&m, Job::Voice), count(&a, Job::Picture), count(&a, Job::Voice), a.len());
    }

    #[test]
    fn a_picked_model_stays_and_the_list_says_its_price() {
        let (a, mut b) = (Maker { price: Some(0.01), ..maker("X", at(), "a", "A".into()) }, maker("Y", at(), "b", "B".into()));
        b.edits = true;
        let v = json!({"picture": b.json(), "seen": {"y:b": {"cost": 0.0412, "secs": 9}, "x:a": {"cost": 1.0}}});
        let j = shown(&v, vec![a.clone()]);
        assert_eq!(j, json!({"ask_from": 0.1, "list": [{"id": "picture", "pick": "y:b", "models": [
            {"id": "y:b", "name": "B", "via": "Y", "price": null, "unit": "a picture", "edits": true, "last": 0.0412}, {"id": "x:a", "name": "A", "via": "X", "price": 0.01, "unit": "a picture", "edits": false}]},
            {"id": "music", "pick": null, "models": []}, {"id": "voice", "pick": null, "models": []}, {"id": "write", "pick": null, "models": []}]}), "gone from its provider's list: still the one");
        assert_eq!([json!({}), json!({"ask_from": null}), json!({"ask_from": 0}), json!({"ask_from": 2.5})].map(|v| asks_from(&v)), [Some(0.1), None, Some(0.0), Some(2.5)]);
        // asked about: from a price on, always, never, and where nobody knows it
        let q = |m: &Maker, n: usize, v: Value| question(m, n, Some(1.0), &v).map(|q| q["title"].as_str().unwrap().to_string());
        let dear = Maker { price: Some(0.05), ..a.clone() };
        assert_eq!((q(&dear, 1, json!({})), q(&dear, 2, json!({}))), (None, Some("Make 2 pictures for about $0.10?".into())));
        assert_eq!((q(&dear, 4, json!({"ask_from": null})), q(&a, 1, json!({"ask_from": 0}))), (None, Some("Make a picture for about $0.01?".into())));
        assert_eq!((q(&b, 1, json!({})), q(&b, 1, v.clone()), q(&b, 4, v.clone())), (Some("Make a picture? The price is not known".into()), None, Some("Make 4 pictures for about $0.165?".into())), "what it cost last time stands for its price");
        assert_eq!(q(&Maker { price: Some(0.0), ..a.clone() }, 4, json!({})), None);
        // the terminal's list: by price, searched, and a number means what stood there
        let l = |q: &str| lines(Job::Picture, &v, vec![b.clone(), a.clone()], q, None);
        assert_eq!(l("").iter().map(|x| x.0.as_str()).collect::<Vec<_>>()[1..], ["", " 1  A through X, $0.01", " 2  B through Y, $0.041 last time"]);
        assert_eq!((numbered(Job::Picture, 2).as_deref(), numbered(Job::Picture, 0), numbered(Job::Picture, 3)), (Some("y:b"), None, None));
        assert!(l("a x").len() == 3 && l("zebra")[1].0.contains("“zebra”") && numbered(Job::Picture, 1).is_none());
        assert!(lines(Job::Picture, &json!({}), vec![], "", Some("No.")).iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join("|").starts_with("No.|Nobody makes pictures yet"));
        // the file: made, changed in one place, unreadable
        let f = temp("set").join("deep/jobs.json");
        keep(Some(f.clone()), |v| v["ask_from"] = json!(1)).unwrap();
        keep(Some(f.clone()), |v| v["picture"] = a.json()).unwrap();
        assert_eq!((kept(Some(f.clone()))["ask_from"].as_f64(), Maker::read(&kept(Some(f.clone()))["picture"])), (Some(1.0), Some(a)));
        // read while it is written, it is there whole; a change waits for the one another tazuna is at
        let (g, done) = (f.clone(), Arc::new(AtomicBool::new(false)));
        let (d, reads) = (done.clone(), std::thread::spawn({ let (f, done) = (f.clone(), done.clone()); move || { let mut n = 0; while !done.load(SeqCst) { assert!(!kept(Some(f.clone()))["picture"].is_null(), "after {n} reads"); n += 1; } n } }));
        (0..300).for_each(|i| keep(Some(g.clone()), |v| v["ask_from"] = json!(i)).unwrap());
        d.store(true, SeqCst);
        assert!(reads.join().unwrap() > 0);
        let other = std::fs::File::open(f.with_extension("lock")).unwrap();
        other.lock().unwrap();
        let waits = std::thread::spawn({ let f = f.clone(); move || keep(Some(f), |v| v["ask_from"] = json!(2)) });
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!((waits.is_finished(), kept(Some(f.clone()))["ask_from"].as_f64()), (false, Some(299.0)));
        other.unlock().unwrap();
        assert_eq!((waits.join().unwrap(), kept(Some(f.clone()))["ask_from"].as_f64()), (Ok(()), Some(2.0)));
        std::fs::write(&f, "[1").unwrap();
        assert!(kept(Some(f)) == json!({}) && keep(None, |_| {}).is_err());
    }

    #[test]
    fn each_provider_is_asked_in_its_own_way() {
        let of = |v: Value| SHAPES[shape_of(&v)].0;
        assert_eq!([json!(null), json!("square"), json!("wide"), json!("Portrait"), json!("16:9"), json!("1920x1080"), json!("3 : 2"), json!(1.0), json!(0.5625), json!(1.3333), json!("0:0"), json!("big"), json!(-3)].map(of),
            ["1:1", "1:1", "16:9", "9:16", "16:9", "16:9", "3:2", "1:1", "9:16", "4:3", "1:1", "1:1", "1:1"]);
        let ask = |shape: &str, from: usize| Ask { prompt: "a \"fox\"".into(), shape: shape_of(&json!(shape)), from: vec![("image/png", b"\x89PNG-1".to_vec()), ("image/jpeg", vec![0xff, 0xd8, 0xff])][..from].to_vec(), ..Default::default() };
        let j = |b: &[u8]| serde_json::from_slice::<Value>(b).unwrap();
        let or = maker("OpenRouter", ("https://o.example/api/v1/", "K"), "meta/muse", "M".into());
        let (url, kind, b) = request(&or, &ask("9:16", 1));
        assert_eq!((url.as_str(), kind.as_str()), ("https://o.example/api/v1/images", "application/json"));
        assert_eq!(j(&b), json!({"model": "meta/muse", "prompt": "a \"fox\"", "n": 1, "aspect_ratio": "9:16", "input_references": [{"type": "image_url", "image_url": {"url": "data:image/png;base64,iVBORy0x"}}]}));
        assert!(j(&request(&or, &ask("1:1", 0)).2).get("input_references").is_none());
        let sr = |m: &str| maker("SubRouter", at(), m, "M".into());
        let (url, _, b) = request(&sr("gpt-image-2"), &ask("16:9", 0));
        assert_eq!((url.as_str(), j(&b)), ("https://p.example/v1/images/generations", json!({"model": "gpt-image-2", "prompt": "a \"fox\"\n\nFormat: wide, 16:9.", "n": 1, "size": "1536x1024"})));
        assert_eq!((j(&request(&sr("muse"), &ask("16:9", 0)).2)["size"].clone(), j(&request(&sr("muse"), &ask("1:1", 0)).2)["prompt"].clone()), (json!("1792x1024"), json!("a \"fox\"")));
        let mut mo = maker("Mortera", at(), "gpt-image-2", "M".into());
        mo.sizes = vec![("16:9".into(), "1024x576".into())];
        let b = j(&request(&mo, &ask("16:9", 0)).2);
        assert_eq!((&b["size"], &b["response_format"]), (&json!("1024x576"), &json!("b64_json")));
        // one to change goes along as a form
        let (url, kind, b) = request(&mo, &ask("1:1", 2));
        let (edge, t) = (kind.strip_prefix("multipart/form-data; boundary=").unwrap(), String::from_utf8_lossy(&b).to_string());
        assert!(url.ends_with("/v1/images/edits") && t.starts_with(&format!("--{edge}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\ngpt-image-2\r\n--{edge}\r\n")) && t.ends_with(&format!("\r\n--{edge}--\r\n")), "{t}");
        assert!(t.contains("name=\"image[]\"; filename=\"1.png\"\r\nContent-Type: image/png\r\n\r\n") && t.contains("filename=\"2.jpeg\"") && b.windows(7).any(|w| w == b"\x89PNG-1\r"[..7].to_vec()));
        assert!(String::from_utf8_lossy(&request(&mo, &ask("1:1", 1)).2).contains("name=\"image\"; filename"));
    }

    #[test]
    fn a_picture_comes_or_it_is_said_why_not() {
        with_key();
        let b64 = |b: &[u8]| crate::mcp::base64(b);
        let own = Arc::new(Mutex::new(String::new()));
        let (me, n) = (own.clone(), std::sync::atomic::AtomicUsize::new(0));
        let (url, seen) = stand_in(move |line, _, body| {
            let what = serde_json::from_str::<Value>(body).ok().and_then(|b| b["prompt"].as_str().map(String::from)).unwrap_or_default();
            let ok = |v: Value| (200, v.to_string());
            match what.as_str() {
                _ if line.starts_with("GET /file") => (200, "<svg xmlns='x'></svg>".into()),
                "inline" => ok(json!({"data": [{"b64_json": b64(&png(2, 1, 0))}], "usage": {"cost": 0.02}})),
                "line breaks" => ok(json!({"data": [{"url": format!("data:image/png;base64,{}\n", b64(&png(2, 1, 0)))}]})),
                "address" => ok(json!({"data": [{"url": format!("{}/file", me.lock().unwrap())}]})),
                "tokens" => ok(json!({"data": [{"b64_json": b64(&png(2, 1, 0))}], "usage": {"input_tokens": 100, "output_tokens": 1000}})),
                "busy" if n.fetch_add(1, SeqCst) == 0 => (429, "{}".into()),
                "busy" => ok(json!({"data": [{"b64_json": b64(&png(3, 1, 0))}]})),
                "always busy" => (429, "{}".into()),
                "words" => ok(json!({"data": [{"b64_json": b64(b"I cannot draw that")}]})),
                "empty" => ok(json!({"data": []})),
                "refused in 200" => ok(json!({"error": {"message": "content   policy"}})),
                "key" => (401, "{}".into()),
                "money" => (402, "{}".into()),
                "not json" => (502, "<html>".into()),
                _ => (400, json!({"error": {"message": "no such\nmodel"}}).to_string()),
            }
        });
        *own.lock().unwrap() = url.clone();
        let m = maker("X", (&url, "TAZUNA_TEST_MAKE_KEY"), "m", "M".into());
        let get = |m: &Maker, p: &str| picture(m, &Ask { prompt: p.into(), ..Default::default() });
        assert_eq!(get(&Maker { price: Some(1.0), ..m.clone() }, "inline"), Ok((png(2, 1, 0), Some(0.02))), "what it says it cost, not the list");
        assert!(seen.lock().unwrap()[0].starts_with("POST /images/generations\n") && seen.lock().unwrap()[0].to_lowercase().contains("authorization: bearer k-1"));
        assert_eq!(get(&m, "line breaks"), Ok((png(2, 1, 0), None)));
        assert_eq!(get(&Maker { price: Some(0.5), ..m.clone() }, "address").map(|x| (kind(&x.0).unwrap().0, x.1)), Ok(("svg", Some(0.5))));
        assert!(!seen.lock().unwrap().iter().find(|s| s.starts_with("GET /file")).unwrap().to_lowercase().contains("authorization"), "the key stays with the provider");
        assert_eq!(get(&Maker { per: Some([1e-6, 1e-5]), ..m.clone() }, "tokens").unwrap().1.map(|c| (c * 1e6).round()), Some(10_100.0));
        assert!(get(&m, "busy").is_ok());
        let calls = |p: &str| seen.lock().unwrap().iter().filter(|s| s.contains(&format!("\"prompt\":\"{p}\""))).count();
        for (p, why) in [("words", "X sent no picture that can be read; it may have charged for it"), ("empty", "X sent no picture that can be read; it may have charged for it"), ("refused in 200", "X answered 200: content policy"), ("key", "X refused the key"),
            ("money", "there is not enough credit at X"), ("not json", "X answered 502"), ("other", "X answered 400: no such model")] {
            assert_eq!((get(&m, p), calls(p)), (Err(why.into()), 1), "never twice by itself");
        }
        assert!(get(&m, "always busy") == Err("X is busy, or a limit there is reached".into()) && calls("always busy") > 1);
        assert_eq!(get(&Maker { url: "http://127.0.0.1:9".into(), ..m.clone() }, "x"), Err("X cannot be reached".into()));
        assert_eq!(get(&Maker { var: "TAZUNA_TEST_NO_KEY".into(), ..m }, "x"), Err("there is no key for X any more".into()));
        for (b, k) in [(&b"GIF89a"[..], Some("gif")), (b"RIFF\0\0\0\0WEBPVP8", Some("webp")), (b"\xff\xd8\xff\xe0", Some("jpg")), (b"<?xml version='1'?><svg>", Some("svg")), (b"<?xml version='1'?><html>", None), (b"<html><svg>", None), (b"", None)] { assert_eq!(kind(b).map(|k| k.0), k) }
    }

    /// The agent's call from its words to its answer, against a provider played by this test.
    #[test]
    fn the_agent_gets_pictures_and_the_user_a_card() {
        with_key();
        let dir = temp("call");
        let n = std::sync::atomic::AtomicUsize::new(0);
        let (url, seen) = stand_in(move |_, _, body| match (body.contains("fails"), body.contains("one of two"), n.fetch_add(1, SeqCst)) {
            (true, ..) | (_, true, 3) => (500, json!({"error": {"message": "broken"}}).to_string()),
            (.., i) => (200, json!({"data": [{"b64_json": crate::mcp::base64(&png(1536, 1024, i as u8))}]}).to_string()),
        });
        let place = Place { cwd: dir.clone(), base: dir.join("own"), chat: "c-1/../x".into() };
        std::fs::write(dir.join("a.png"), png(4, 4, 9)).unwrap();
        std::fs::write(dir.join("a.txt"), "words").unwrap();
        let run = |v: Value, yes: Result<bool, String>| {
            let (say, all) = listener();
            let asked = Mutex::new(vec![]);
            let (c, failed) = call(&v, &place, &|q| { asked.lock().unwrap().push(q); yes.clone() }, &|| false, say);
            let all = all.lock().unwrap().clone();
            (c, failed, all, asked.into_inner().unwrap())
        };
        let text = |c: &[Value]| c[0]["text"].as_str().unwrap().to_string();
        makes(None);
        assert!(text(&run(json!({"prompt": "x"}), Ok(true)).0).starts_with("Not made: no model makes pictures: the user picked none"));
        makes(Some((&url, Some(0.02))));
        let (c, failed, all, asked) = run(json!({"prompt": "a paper fox", "title": "Paper fox!", "count": "2", "shape": "wide", "from": "a.png", "put": "assets/fox.png"}), Ok(true));
        let (base, sep) = (dir.join("own").join("made").join("c-1x"), std::path::MAIN_SEPARATOR);
        assert!(!failed && asked.is_empty() && base.join("paper-fox-1.png").is_file() && base.join("paper-fox-2.png").is_file(), "{c:?}");
        assert_eq!(text(&c), format!("Made by M through X, $0.04. The user sees them on a card.\n1. {0}{sep}paper-fox-1.png, 1536 x 1024\n2. {0}{sep}paper-fox-2.png, 1536 x 1024\nHere they are, small, in this order:", base.display()));
        assert!(c.len() == 3 && c[1]["type"] == "image", "{c:?}");
        let cards: Vec<&Value> = all.iter().filter_map(|v| v.get("made")).collect();
        let (first, last) = (cards[0], cards[cards.len() - 1]);
        assert!(first["state"] == "making" && first["want"] == 2 && first["call"] == "a paper fox" && first["takes"][0]["files"] == json!([]) && first["put"] == "assets/fox.png" && first["began"].as_u64() > Some(1_700_000_000_000), "{first}");
        assert!(cards.len() == 4 && cards[1]["takes"][0]["files"].as_array().unwrap().len() == 1 && last["state"] == "done" && last["shape"] == 1.5 && last["news"].is_null() && last["id"] == first["id"], "each as it comes: {last}");
        assert_eq!(all.last().unwrap()["heard"], json!({"cost": 0.04, "model": "m", "via": "X", "key_env": "TAZUNA_TEST_MAKE_KEY", "mode": "make", "own": false}));
        assert_eq!(crate::live::paid_since(&place.base.join("runs.jsonl"), 0), 0.04, "the cap counts it");
        assert!(seen.lock().unwrap()[0].starts_with("POST /images/edits\n"));
        // one of two came: said on the card and to the agent
        let (c, failed, all, _) = run(json!({"prompt": "one of two", "count": 2}), Ok(true));
        let card = all.iter().rev().find_map(|v| v.get("made")).unwrap().clone();
        assert!(!failed && text(&c).contains("\n1 did not come: X answered 500: broken\n") && card["state"] == "done" && card["why"] == "1 of 2 did not come: X answered 500: broken" && card["title"] == "One of two", "{card}");
        let (c, failed, all, _) = run(json!({"prompt": "it fails"}), Ok(true));
        let card = all.iter().rev().find_map(|v| v.get("made")).unwrap();
        assert!(failed && text(&c).starts_with("Not made: X answered 500: broken. The user can pick another") && card["state"] == "failed" && card["why"] == "X answered 500: broken" && !all.iter().any(|v| v.get("heard").is_some()), "{card}");
        // nothing of these goes out
        let before = seen.lock().unwrap().len();
        for (v, why) in [(json!({}), "prompt says"), (json!({"prompt": " "}), "prompt says"), (json!({"prompt": "x", "from": ["no.png"]}), "there is no file"), (json!({"prompt": "x", "from": ["a.txt"]}), "is no picture that can be sent")] {
            let (c, failed, all, _) = run(v, Ok(true));
            assert!(failed && text(&c).contains(why) && all.is_empty(), "{c:?}");
        }
        // dear: asked first, and a no is a no
        makes(Some((&url, Some(0.05))));
        let (c, failed, all, asked) = run(json!({"prompt": "x", "count": 9}), Ok(false));
        assert!(failed && text(&c).contains("the user said no") && asked[0]["title"] == "Make 4 pictures for about $0.20?" && asked[0]["kind"] == "price" && asked[0]["what"] == "x" && asked[0]["tool"] == TOOL);
        assert!(all.len() == 2 && all[0]["made"]["state"] == "asks" && all[1]["made"]["state"] == "failed" && seen.lock().unwrap().len() == before, "{all:?}");
        let (_, failed, all, _) = run(json!({"prompt": "x", "count": 2}), Err("stopped".into()));
        assert!(failed && all[1]["made"]["state"] == "stopped" && seen.lock().unwrap().len() == before);
        assert!(!run(json!({"prompt": "x", "count": 2}), Ok(true)).1);
        makes(None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Stopped while they are on their way: the agent goes on at once, and what comes after all is kept, since it is paid for.
    #[test]
    fn a_stop_does_not_wait_and_loses_nothing() {
        with_key();
        let dir = temp("stop");
        let (go, wait) = channel::<()>();
        let wait = Mutex::new(wait);
        let (url, _) = stand_in(move |_, _, _| { let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(20)); (200, json!({"data": [{"b64_json": crate::mcp::base64(&png(1, 1, 0))}]}).to_string()) });
        makes(Some((&url, Some(0.01))));
        let place = Place { cwd: dir.clone(), base: dir.clone(), chat: String::new() };
        let (say, all) = listener();
        let a = all.clone();
        // (the card's Stop, once it is there)
        let stopper = std::thread::spawn(move || loop {
            if let Some(id) = a.lock().unwrap().iter().find_map(|v| v["made"]["id"].as_str().map(String::from)) { assert!(under_way(&id) && stop(&id)); return id }
            std::thread::sleep(Duration::from_millis(5));
        });
        let start = Instant::now();
        let (c, failed) = call(&json!({"prompt": "slow"}), &place, &|_| Ok(true), &|| false, say);
        let id = stopper.join().unwrap();
        assert!(failed && c[0]["text"].as_str().unwrap().contains("the user stopped it") && start.elapsed() < Duration::from_secs(10));
        assert!(all.lock().unwrap().last().unwrap()["made"]["state"] == "stopped" && all.lock().unwrap().last().unwrap()["made"]["late"] == 1 && !dir.join("made/chat/slow-1.png").exists());
        go.send(()).unwrap();
        let until = Instant::now();
        while under_way(&id) || !all.lock().unwrap().iter().any(|v| v.get("heard").is_some()) { assert!(until.elapsed() < Duration::from_secs(15)); std::thread::sleep(Duration::from_millis(10)) }
        let all = all.lock().unwrap();
        let last = all.iter().rev().find_map(|v| v.get("made")).unwrap();
        assert!(last["state"] == "stopped" && last["late"].is_null() && last["takes"][0]["files"].as_array().unwrap().len() == 1 && dir.join("made/chat/slow-1.png").is_file() && all.last().unwrap()["heard"]["cost"] == 0.01, "{last}");
        assert!(!stop(&id), "over");
        // the whole reply stopped: the same
        let (say, _) = listener();
        assert!(call(&json!({"prompt": "slow"}), &place, &|_| Ok(true), &|| true, say).1);
        makes(None);
    }

    #[test]
    fn the_user_asks_changes_and_puts_one_in_the_project() {
        with_key();
        let dir = temp("own");
        std::fs::create_dir_all(dir.join("public")).unwrap();
        let n = std::sync::atomic::AtomicUsize::new(0);
        let (url, seen) = stand_in(move |_, _, body| if body.contains("Change this picture: break") { (400, "{}".into()) } else { (200, json!({"data": [{"b64_json": crate::mcp::base64(&png(8, 8, n.fetch_add(1, SeqCst) as u8))}]}).to_string()) });
        makes(Some((&url, Some(0.01))));
        let place = Place { cwd: dir.clone(), base: dir.join("own"), chat: "c".into() };
        let none = listener().0;
        assert!(own(&json!({"words": " "}), place.clone(), none.clone()).is_err() && own(&json!({"words": "x", "model": "gone:x"}), place.clone(), none.clone()).is_err());
        let (say, all) = listener();
        let newest = || all.lock().unwrap().iter().rev().find_map(|v| v.get("made")).cloned().unwrap();
        let (made, work) = own(&json!({"words": "a paper fox, folded from one sheet of orange paper", "want": 2, "shape": 1.0, "model": "x:m"}), place.clone(), say.clone()).unwrap();
        assert!(made["title"] == "A paper fox, folded from one sheet of" && made["put"] == "public/a-paper-fox-folded-from-one-sheet-of.png" && made["state"] == "making" && made["own"] == true, "{made}");
        work();
        let m = newest();
        assert!(m["news"] == true && m["takes"][0]["files"].as_array().unwrap().len() == 2 && all.lock().unwrap().last().unwrap()["heard"]["own"] == true, "{m}");
        // changed: the one chosen goes along, and the new one stands beside it
        again(&m, &json!({"do": "change", "take": 0, "one": 1, "text": "taller ears"}), place.clone(), say.clone()).unwrap()();
        let m = newest();
        assert!(m["takes"][1]["said"] == "Taller ears" && m["takes"][1]["from"] == json!([0, 1]) && m["takes"][1]["files"].as_array().unwrap().len() == 1 && m["want"] == 1, "{m}");
        assert!(seen.lock().unwrap().last().unwrap().contains("Change this picture: taller ears"));
        again(&m, &json!({"do": "more", "take": 1}), place.clone(), say.clone()).unwrap()();
        let m = newest();
        assert!(m["takes"][2]["files"].as_array().unwrap().len() == 2 && m["takes"][2]["said"] == "More" && seen.lock().unwrap().last().unwrap().contains("a paper fox, folded"), "{m}");
        // one that does not come is no round, and says why
        again(&m, &json!({"do": "change", "take": 0, "one": 0, "text": "break"}), place.clone(), say.clone()).unwrap()();
        let m = newest();
        assert!(m["takes"].as_array().unwrap().len() == 3 && m["state"] == "failed" && m["why"] == "X answered 400", "{m}");
        // a first round nothing came of, tried again: as many as were asked for, and it is the first round then
        let mut f = m.clone();
        (f["takes"], f["want"], f["id"]) = (json!([{"said": "First", "files": [], "cost": 0}]), json!(3), json!("made-again"));
        again(&f, &json!({"do": "more", "take": 0}), place.clone(), say.clone()).unwrap()();
        let f = newest();
        assert!(f["takes"].as_array().unwrap().len() == 1 && f["takes"][0]["said"] == "First" && f["takes"][0]["files"].as_array().unwrap().len() == 3 && f["state"] == "done" && f["why"].is_null(), "{f}");
        for c in [json!({"do": "change", "take": 0, "one": 0}), json!({"do": "change", "take": 0, "one": 7, "text": "x"}), json!({"do": "change", "take": 9, "one": 0, "text": "x"})] { assert!(again(&m, &c, place.clone(), say.clone()).is_err(), "{c}") }
        // into the project, another in its place, and out again
        let file = dir.join("public/a-paper-fox-folded-from-one-sheet-of.png");
        let p = put(&m, &json!({"take": 0, "one": 0}), &dir).unwrap();
        assert!(std::fs::read(&file).unwrap() == std::fs::read(p["takes"][0]["files"][0]["path"].as_str().unwrap()).unwrap() && p["at"] == json!([0, 0]) && p["news"] == true);
        let q = put(&p, &json!({"take": 0, "one": 1}), &dir).unwrap();
        assert!(q["put"] == p["put"] && q["at"] == json!([0, 1]) && std::fs::read_dir(dir.join("public")).unwrap().count() == 1, "in place of the one there");
        let b = back(&q, &dir).unwrap();
        assert!(b["at"].is_null() && !file.exists() && back(&b, &dir).is_err());
        // never over a file of theirs, nor one of its own that was changed since
        std::fs::write(&file, "theirs").unwrap();
        let r = put(&m, &json!({"take": 0, "one": 0}), &dir).unwrap();
        assert!(r["put"] == "public/a-paper-fox-folded-from-one-sheet-of-2.png" && std::fs::read_to_string(&file).unwrap() == "theirs");
        std::fs::write(dir.join(r["put"].as_str().unwrap()), "changed").unwrap();
        assert!(back(&r, &dir).unwrap_err().contains("was changed since") && put(&r, &json!({"take": 0, "one": 0}), &dir).unwrap()["put"].as_str().unwrap().ends_with("-of-2-2.png"));
        assert!(put(&m, &json!({"take": 5, "one": 0}), &dir).is_err());
        // a place outside, hidden or no picture's is none
        for p in ["../x.png", "/etc/x.png", ".git/x.png", "a/.x.png", "x.sh", "", "x"] { assert!(put_of(&json!(p), &dir, Job::Picture).is_none(), "{p}") }
        assert_eq!([put_of(&json!("./a/b.PNG"), &dir, Job::Picture), put_of(&json!(dir.join("c.jpg")), &dir, Job::Picture)], [Some("a/b.PNG".to_string()), Some("c.jpg".to_string())]);
        #[cfg(unix)]
        {
            let out = temp("outside");
            std::os::unix::fs::symlink(&out, dir.join("link")).unwrap();
            let mut l = m.clone();
            l["put"] = json!("link/x.png");
            assert!(put(&l, &json!({"take": 0, "one": 0}), &dir).unwrap_err().contains("leads out of the project") && std::fs::read_dir(&out).unwrap().count() == 0);
        }
        // a JPEG where a PNG is wanted: converted, or under its own ending where it cannot be (this one is no whole picture)
        let odd = dir.join("odd.jpg");
        std::fs::write(&odd, [0xff, 0xd8, 0xff, 0xe0]).unwrap();
        let mut j = m.clone();
        (j["takes"][0]["files"][0]["path"], j["put"]) = (json!(odd), json!("new/logo.png"));
        assert_eq!(put(&j, &json!({"take": 0, "one": 0}), &dir).unwrap()["put"], "new/logo.jpg");
        // the agent is told once, by names without their folder (a path would go along as a picture)
        let (note, told_of) = told([&q, &p["id"]].into_iter()).unwrap();
        assert!(note.starts_with("[tazuna: the user had pictures made without you") && note.contains("in the project as public/a-paper") && note.ends_with(']') && told_of.len() == 1 && told(told_of.iter()).is_none(), "{note}");
        assert!(words(&q).ends_with("$0.05 by M through X") && words(&q).contains("in the project: public/"), "{}", words(&q));
        makes(None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_picture_given_to_go_by_goes_along() {
        with_key();
        let dir = temp("given");
        let (url, seen) = stand_in(move |_, _, _| (200, json!({"data": [{"b64_json": crate::mcp::base64(&png(8, 8, 1))}]}).to_string()));
        let place = Place { cwd: dir.clone(), base: dir.join("own"), chat: "c".into() };
        std::fs::write(dir.join("a.png"), png(4, 4, 9)).unwrap();
        std::fs::write(dir.join("a.txt"), "words").unwrap();
        let set = |needs: bool, edits: bool| CHOSEN.set(vec![Maker { price: Some(0.01), needs, edits, ..maker("X", (&url, "TAZUNA_TEST_MAKE_KEY"), "m", "M".into()) }]);
        let (say, all) = listener();
        let newest = || all.lock().unwrap().iter().rev().find_map(|v| v.get("made")).cloned().unwrap();
        let no = |v: Value| own(&v, place.clone(), listener().0).err().unwrap();
        // at the box: with one attached it is changed, and more of the same go by it too
        set(true, true);
        own(&json!({"words": "make it blue", "from": [dir.join("a.png")], "model": "x:m"}), place.clone(), say.clone()).unwrap().1();
        let m = newest();
        assert!(m["state"] == "done" && m["given"] == json!([dir.join("a.png")]) && seen.lock().unwrap()[0].starts_with("POST /images/edits\n"), "{m}");
        again(&m, &json!({"do": "more", "take": 0}), place.clone(), say.clone()).unwrap()();
        assert!(newest()["takes"].as_array().unwrap().len() == 2 && seen.lock().unwrap().iter().all(|s| s.starts_with("POST /images/edits\n")) && seen.lock().unwrap().len() == 2);
        // one that only changes has to be given one: at the box, on a card whose picture is gone, and by the agent
        assert_eq!(no(json!({"words": "a fox"})), "M only changes pictures: it has to be given one");
        assert!(no(json!({"words": "x", "from": ["a.txt"]})).contains("is no picture that can be sent") && no(json!({"words": "x", "from": ["b.png"]})).contains("there is no file"));
        let run = |v: Value| { let (c, failed) = call(&v, &place, &|_| Ok(true), &|| false, listener().0); (c[0]["text"].as_str().unwrap().to_string(), failed) };
        assert_eq!(run(json!({"prompt": "a fox"})), ("Not made: M only changes pictures: it has to be given one. Say which in `from`, or the user picks another model".into(), true));
        assert!(!run(json!({"prompt": "bluer", "from": "a.png"})).1);
        std::fs::remove_file(dir.join("a.png")).unwrap();
        assert_eq!(again(&m, &json!({"do": "more", "take": 0}), place.clone(), say.clone()).err().unwrap(), "M only changes pictures: it has to be given one.");
        // and one that draws from words alone is given none
        std::fs::write(dir.join("a.png"), png(4, 4, 9)).unwrap();
        set(false, false);
        let n = seen.lock().unwrap().len();
        assert_eq!(no(json!({"words": "x", "from": ["a.png"]})), "M makes pictures from words alone, not from others");
        assert!(run(json!({"prompt": "x", "from": "a.png"})).0.ends_with("not from others. Describe it in the prompt, or the user picks another model") && seen.lock().unwrap().len() == n);
        CHOSEN.set(vec![]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_was_made_is_counted_and_cleared() {
        let dir = temp("room");
        assert_eq!(room(&dir), json!({"files": 0, "bytes": 0, "dir": dir.join("made")}));
        assert_eq!(room(&dir.join(".local/share"))["dir"], json!(dir.join(".local").join("share").join("made")), "one kind of slash");
        clear(&dir.join("nowhere")).ok();
        for (f, b) in [("made/c-1/fox-1.png", 10), ("made/c-1/line-moira-1.mp3", 5), ("made/c-2/a.wav", 1), ("made/c-2/call-1.txt", 4), ("made/c-2/notes.txt", 7), ("made/loose.png", 3), ("other/x.png", 9)] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![0; b]).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("other"), dir.join("made/c-3")).unwrap();
        assert_eq!((room(&dir)["files"].clone(), room(&dir)["bytes"].clone()), (json!(4), json!(20)));
        // (another test's round may be under way: then nothing is deleted)
        let t = std::time::Instant::now();
        while let Err(e) = clear(&dir) {
            assert!(e.contains("being made right now") && t.elapsed().as_secs() < 60, "{e}");
            std::thread::sleep(Duration::from_millis(20));
        }
        // what is not its own stays: another file, one through a link, one outside a conversation's folder
        assert!(room(&dir)["files"] == 0 && !dir.join("made/c-1").exists() && dir.join("made/c-2/notes.txt").exists() && dir.join("made/loose.png").exists() && dir.join("other/x.png").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_and_sums_are_short() {
        assert_eq!([slug("Paper fox!"), slug("Füchse & Co."), slug("狐"), slug(&"long ".repeat(20))], ["paper-fox", "f-chse-co", "picture", "long-long-long-long-long-long-long-long"]);
        assert_eq!([words_of("The fox waits by the gate until", 22), words_of("German Reporter Woman", 16), words_of("Donaudampfschifffahrt", 6), words_of("", 5)], ["The fox waits by the", "German Reporter", "Donaud", ""]);
        assert_eq!([title_of("\n a fox, in snow.\nmore"), title_of(""), title_of(&"x".repeat(90))], ["A fox, in snow".to_string(), "Pictures".into(), format!("X{}", "x".repeat(59))]);
        assert_eq!([0.0, 0.0004, 0.0059, 0.0236, 0.1, 1.5].map(dollars), ["$0", "$0.0004", "$0.0059", "$0.024", "$0.10", "$1.50"]);
        assert_eq!([nice("google/gemini-nano-banana-2.1"), nice("gpt-image_2")], ["Gemini Nano Banana 2.1", "GPT Image 2"]);
        assert!(tool().to_string().len() < 1_900, "every conversation pays for these words: {}", tool().to_string().len());
    }

    /// `n` bytes that begin as an MP3 does, in letters alone (the stand-in sends text).
    fn mp3(n: &str) -> String { format!("ID3\x04\0\0\0\0\0\0{n}") }

    fn sounds(url: &str, voice: Maker, music: Maker) -> (Maker, Maker) {
        let at = |m: Maker, id: &str| Maker { url: url.into(), id: id.into(), ..m };
        let (v, m) = (at(voice, "x:v"), at(music, "x:t"));
        CHOSEN.set(vec![v.clone(), m.clone()]);
        sound::HAS.set(sound::tests::some());
        (v, m)
    }

    fn voice() -> Maker { Maker { job: Job::Voice, each: Each::Letters, price: Some(0.01), edits: true, ..maker("X", ("", "TAZUNA_TEST_MAKE_KEY"), "v", "Reader".into()) } }

    fn music() -> Maker { Maker { job: Job::Music, price: Some(0.04), ..maker("X", ("", "TAZUNA_TEST_MAKE_KEY"), "t", "Lyre".into()) } }

    #[test]
    fn the_providers_lists_say_who_reads_and_who_plays() {
        let or = json!({"data": [
            {"id": "google/lyria-4", "name": "Google: Lyria 4", "architecture": {"input_modalities": ["text", "audio"], "output_modalities": ["text", "audio"]}, "pricing": {"prompt": "0", "request": "0.1"}},
            {"id": "google/lyria-3-clip", "name": "Google: Lyria 3 Clip", "architecture": {"input_modalities": ["text", "image"], "output_modalities": ["text", "audio"]}, "pricing": {"request": "0.04"}},
            {"id": "openai/gpt-audio", "name": "OpenAI: GPT Audio", "architecture": {"input_modalities": ["text", "audio"], "output_modalities": ["text", "audio"]}, "pricing": {"prompt": "0.0000025", "audio_output": "0.000064"}},
            {"id": "a/search", "architecture": {"output_modalities": ["text"]}, "pricing": {"request": "0.01"}}]});
        assert_eq!(tunes_on_openrouter(&or, at()).iter().map(|m| (m.name.as_str(), m.job, m.price, m.edits, m.unit())).collect::<Vec<_>>(), [("Lyria 4", Job::Music, Some(0.1), true, "a track"), ("Lyria 3 Clip", Job::Music, Some(0.04), false, "a track")], "one that answers in a voice, by tokens, makes no music");
        let said = json!({"data": [
            {"id": "hex/kokoro", "name": "Kokoro", "in": 0.000001, "out": 0.0, "voices": ["af_heart"], "formats": ["mp3", "pcm"], "how": false, "most": null},
            {"id": "fish/s3-pro:free", "name": "S3 Pro (free)", "in": 0.0, "out": 0.0, "voices": [], "formats": ["mp3", "pcm"], "how": true, "most": 500},
            {"id": "google/flash-tts", "name": "Flash TTS", "in": 0.0000005, "out": 0.000009, "voices": ["Kore"], "formats": ["pcm", "wav"], "how": true},
            {"id": "hey/gen", "name": "Hey", "in": 0.000004, "out": 0.0, "voices": ["nadine"], "formats": ["pcm"], "how": false},
            {"id": "seed/seed-audio-1", "name": "Seed Audio", "in": 0.0, "out": 0.0025, "voices": [], "formats": ["mp3"], "how": false}]});
        let all = voices_on_openrouter(&said, at());
        assert_eq!(all.iter().map(|m| (m.name.as_str(), m.job, m.price, m.per.is_some(), m.edits, m.format.as_str(), m.most, m.unit())).collect::<Vec<_>>(), [("Kokoro", Job::Voice, Some(0.001), false, false, "mp3", None, "for 1,000 letters"), ("S3 Pro (free)", Job::Voice, Some(0.0), false, true, "mp3", Some(500), "for 1,000 letters"),
            ("Flash TTS", Job::Voice, None, true, true, "wav", None, "for 1,000 letters"), ("Hey", Job::Voice, Some(0.004), false, false, "pcm", None, "for 1,000 letters"), ("Seed Audio", Job::Music, Some(0.0025), false, false, "mp3", None, "a second")]);
        assert_eq!(all.iter().map(|m| Maker::read(&m.json())).collect::<Vec<_>>(), all.iter().cloned().map(Some).collect::<Vec<_>>());
        let old = json!({"id": "x:a", "name": "A", "via": "X", "model": "a", "url": "u", "var": "K", "price": 0.01, "per": null, "edits": true, "sizes": []});
        assert_eq!(Maker::read(&old).map(|m| (m.job, m.each)), Some((Job::Picture, Each::One)), "picked before there were sounds");
        let by = |e: &str| json!({"category": "audio", "billing_expr": e});
        let sr = json!({"data": [
            {"model_name": "s3-pro:free", "supported_endpoint_types": ["openai", "audio-speech"], "provider_prices": [by("tier(\"characters\", float(max(1, strlen(param(\"input\") ?? \"\"))) * 15.3)")]},
            {"model_name": "flash-tts", "supported_endpoint_types": ["audio-speech"], "provider_prices": [by("tier(\"context_1\", c * 7.02 + p * 0.39)")]},
            {"model_name": "two-prices", "supported_endpoint_types": ["audio-speech"], "provider_prices": [by("strlen(x) * 10.2"), by("strlen(x) * 20")]},
            {"model_name": "gpt-transcribe", "supported_endpoint_types": ["audio-transcription"], "provider_prices": [by("p * 2")]},
            {"model_name": "google/lyria-3-pro", "supported_endpoint_types": ["openai"], "provider_prices": [{"category": "chat"}]}]}).to_string();
        assert_eq!(on_subrouter(&sr, at(), &said).iter().map(|m| (m.model.as_str(), m.job, m.price, m.format.as_str(), m.most)).collect::<Vec<_>>(),
            [("s3-pro:free", Job::Voice, Some(0.0153), "mp3", Some(500)), ("flash-tts", Job::Voice, None, "wav", None), ("two-prices", Job::Voice, None, "mp3", None), ("gpt-transcribe", Job::Write, None, "", None), ("google/lyria-3-pro", Job::Music, None, "", None)]);
        let mo = json!([{"id": "kokoro-82m", "name": "Kokoro", "architecture": {"input_modalities": ["text"], "output_modalities": ["audio"]}, "pricing": {"unit_prices": {"unit": "character", "perUnit": {"default": 1.63}}}},
            {"id": "seedance", "architecture": {"input_modalities": ["text"], "output_modalities": ["video", "audio"]}, "pricing": {"unit_prices": {"unit": "second", "perUnit": {"720p": 1400}}}}]);
        assert_eq!(on_mortera(&mo, at()).iter().map(|m| (m.name.as_str(), m.job, m.price.map(|p| (p * 1e6).round()))).collect::<Vec<_>>(), [("Kokoro", Job::Voice, Some(100_000.0))]);
        // in the setting each kind has its own list, and the terminal says what a price is for
        let v = json!({"voice": all[0].json(), "seen": {"openrouter:google/flash-tts": {"cost": 0.0146}}});
        let j = shown(&v, all.clone());
        assert!(j["list"][0]["models"] == json!([]) && j["list"][1]["models"][0]["unit"] == "a second" && j["list"][1]["models"][0]["edits"] == true && j["list"][2]["pick"] == "openrouter:hex/kokoro" && j["list"][2]["models"][2]["last"] == 0.0146 && j["list"][2]["models"].as_array().unwrap().len() == 4, "{j}");
        let l = lines(Job::Voice, &v, all.clone(), "", None).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(l, ["Kokoro through OpenRouter reads aloud, when the agent asks for it or you write /speak and what it should read. /speak off ends that.", "", " 1  S3 Pro (free) through OpenRouter, free", " 2  Kokoro through OpenRouter, $0.001 for 1,000 letters", " 3  Hey through OpenRouter, $0.004 for 1,000 letters", " 4  Flash TTS through OpenRouter, $0.015 for 1,000 letters last time"]);
        let l = lines(Job::Music, &v, all.into_iter().chain(tunes_on_openrouter(&or, at())).collect(), "", None).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(l, ["Nobody makes music and sounds yet: pick a model by its number, /music 1.", "", " 1  Lyria 3 Clip through OpenRouter, $0.04 a track", " 2  Lyria 4 through OpenRouter, $0.10 a track", " 3  Seed Audio through OpenRouter, $0.0025 a second"]);
        assert_eq!((numbered(Job::Voice, 1).as_deref(), numbered(Job::Music, 1).as_deref()), (Some("openrouter:fish/s3-pro:free"), Some("openrouter:google/lyria-3-clip")), "each its own numbers");
    }

    #[test]
    fn the_tool_has_the_words_of_what_is_on_alone() {
        let has = |on: &[Job]| { let t = tool_for(on); let p = t["inputSchema"]["properties"].as_object().unwrap().keys().cloned().collect::<Vec<_>>().join(" "); (p, t.to_string().len()) };
        assert_eq!(has(&[Job::Picture]).0, "prompt title count shape from put");
        assert_eq!(has(&[Job::Voice]).0, "prompt title count voice how put");
        assert_eq!(has(&[Job::Music]).0, "prompt title from put");
        assert_eq!(has(&Job::ALL).0, "kind prompt title count voice how shape from put");
        assert!(tool_for(&[]) == tool_for(&[Job::Picture]) && tool_for(&[Job::Voice])["description"].as_str().unwrap().starts_with("Reads a text aloud with models the user picked, and shows"), "{}", tool_for(&[Job::Voice]));
        assert!(tool_for(&Job::ALL)["description"].as_str().unwrap().starts_with("Makes pictures, music and sounds, or reads a text aloud, with models") && tool_for(&[Job::Music])["description"].as_str().unwrap().starts_with("Makes music and sounds with models"), "{}", tool_for(&Job::ALL));
        assert!(has(&Job::ALL).1 < 3_000 && has(&[Job::Voice]).1 < 1_700 && has(&[Job::Music]).1 < 1_500, "{:?}", [has(&Job::ALL).1, has(&[Job::Voice]).1, has(&[Job::Music]).1]);
        for (v, on, j) in [(json!("voice"), &Job::ALL[..], Job::Voice), (json!("Speech"), &Job::ALL, Job::Voice), (json!("sound effect"), &Job::ALL, Job::Music), (json!("image"), &Job::ALL, Job::Picture), (Value::Null, &Job::ALL, Job::Picture), (Value::Null, &[Job::Voice], Job::Voice), (Value::Null, &[], Job::Picture)] { assert_eq!(Job::said(&v, on), j, "{v}") }
        assert!(Job::ALL.iter().all(|j| Job::of(j.id()) == Some(*j)) && Job::of("video").is_none());
    }

    #[test]
    fn a_line_typed_in_a_terminal_says_what_it_wants() {
        let t = |a: &[&str]| typed(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let is = |n: Value, k: &str, v: Value, h: Value| json!({"prompt": "x", "count": n, "kind": k, "voice": v, "how": h});
        assert_eq!(t(&["x"]), is(Value::Null, "picture", Value::Null, Value::Null));
        assert_eq!(t(&["x", "3"]), is(json!("3"), "picture", Value::Null, Value::Null));
        assert_eq!(t(&["x", "music"]), is(Value::Null, "music", Value::Null, Value::Null));
        assert_eq!(t(&["x", "2", "voice", "a calm man", "softly"]), is(json!("2"), "voice", json!("a calm man"), json!("softly")));
        assert_eq!(t(&["x", "voice", "Moira"]), is(Value::Null, "voice", json!("Moira"), Value::Null));
        assert!(t(&[])["prompt"].is_null());
    }

    #[test]
    fn a_voice_and_a_track_are_asked_for_as_their_makers_want() {
        with_key();
        let j = |b: &[u8]| serde_json::from_slice::<Value>(b).unwrap();
        let ask = |v: Option<&str>, how: Option<&str>| Ask { prompt: "Hi \"fox\"".into(), voice: v.map(String::from), how: how.map(String::from), ..Default::default() };
        let v = Maker { url: "https://p.example/v1/".into(), ..voice() };
        let (url, kind, b) = spoken(&v, &ask(Some("moira"), Some("slowly")));
        assert_eq!((url.as_str(), kind.as_str(), j(&b)), ("https://p.example/v1/audio/speech", "application/json", json!({"model": "v", "input": "Hi \"fox\"", "response_format": "mp3", "voice": "moira", "instructions": "slowly"})));
        assert_eq!(j(&spoken(&Maker { edits: false, format: "wav".into(), ..v.clone() }, &ask(None, Some("slowly"))).2), json!({"model": "v", "input": "Hi \"fox\"", "response_format": "wav"}));
        // what comes back: a file, or bare samples that become one
        let came = |kind: &str, bytes: &[u8]| Came { bytes: bytes.to_vec(), kind: kind.into(), ..Default::default() };
        let w = heard(&v, came("audio/pcm;rate=44100;channels=2", &[3; 1000])).unwrap();
        assert!(sound::kind(&w).unwrap().0 == "wav" && w[22] == 2 && u32::from_le_bytes(w[24..28].try_into().unwrap()) == 44_100 && w.len() == 1044);
        assert_eq!(heard(&Maker { format: "pcm".into(), ..v.clone() }, came("application/octet-stream", &[3; 1000])).unwrap()[24..28], 24_000u32.to_le_bytes());
        assert_eq!(heard(&v, came("audio/mpeg", mp3("x").as_bytes())).unwrap(), mp3("x").as_bytes());
        for (k, b) in [("audio/pcm", &b"\0\0"[..]), ("audio/mpeg", b""), ("text/html", b"<html>"), ("application/json", &[b'{'; 900])] { assert!(heard(&Maker { format: "pcm".into(), ..v.clone() }, came(k, b)).unwrap_err().contains("no sound that can be read"), "{k}") }
        // music comes in parts, each with base64 of its own
        let part = |t: &str| format!("data: {}\n\n", json!({"choices": [{"delta": {"audio": {"data": crate::mcp::base64(t.as_bytes())}}}]}));
        let (url, seen) = stand_in(move |line, _, body| {
            let b: Value = serde_json::from_str(body).unwrap_or_default();
            let what = b["messages"][0]["content"].as_str().or(b["messages"][0]["content"][0]["text"].as_str()).or(b["input"].as_str()).unwrap_or_default().to_string();
            match what.as_str() {
                _ if line.starts_with("GET /generation?id=gen-1") => (200, json!({"data": {"total_cost": 0.0123}}).to_string()),
                _ if line.starts_with("GET /generation") => (404, "{}".into()),
                "parts" => (200, format!(": OPENROUTER PROCESSING\n\n{}{}data: {}\n\ndata: [DONE]\n\n", part(&mp3("a")), part("bc"), json!({"choices": [], "usage": {"cost": 0.05}}))),
                "whole" => (200, json!({"choices": [{"message": {"audio": {"data": crate::mcp::base64(mp3("w").as_bytes())}}}]}).to_string()),
                "breaks" => (200, format!("{}data: {}\n\n", part(&mp3("a")), json!({"error": {"code": 502, "message": "upstream\nis gone"}, "choices": [{"finish_reason": "error"}]}))),
                "silent" => (200, "data: {\"choices\": [{\"delta\": {\"content\": \"I cannot\"}}]}\n\ndata: [DONE]\n\n".into()),
                "poor" => (402, "{}".into()),
                _ => (200, mp3("s")),
            }
        });
        let m = Maker { url: url.clone(), ..music() };
        let get = |m: &Maker, p: &str| track(m, &Ask { prompt: p.into(), ..Default::default() });
        assert_eq!(get(&m, "parts"), Ok((mp3("abc").into_bytes(), Some(0.05))));
        assert!(seen.lock().unwrap()[0].starts_with("POST /chat/completions\n") && seen.lock().unwrap()[0].contains(r#""modalities":["audio","text"]"#) && seen.lock().unwrap()[0].contains(r#""stream":true"#));
        assert_eq!(get(&m, "whole"), Ok((mp3("w").into_bytes(), Some(0.04))), "its list's price where the answer has none");
        assert_eq!([get(&m, "breaks"), get(&m, "silent"), get(&m, "poor")].map(Result::unwrap_err), ["X answered 502: upstream is gone", "X sent no sound that can be read; it may have charged for it", "there is not enough credit at X"]);
        track(&m, &Ask { prompt: "parts".into(), from: vec![("audio/wav", b"RIFF".to_vec())], ..Default::default() }).unwrap();
        assert!(seen.lock().unwrap().last().unwrap().contains(r#"{"type":"input_audio","input_audio":{"data":"UklGRg==","format":"wav"}}"#), "{}", seen.lock().unwrap().last().unwrap());
        // by the second: the provider's bill, asked for afterwards
        let s = Maker { each: Each::Second, price: Some(0.0025), ..m.clone() };
        assert_eq!(get(&s, "a click"), Ok((mp3("s").into_bytes(), None)), "no bill, and no length to go by");
        assert!(seen.lock().unwrap().last().unwrap().starts_with("POST /audio/speech\n"));
        let or = Maker { via: "OpenRouter".into(), ..m };
        assert_eq!([billed(&or, Some("gen-1")), billed(&or, Some("gen-2")), billed(&or, None), billed(&s, Some("gen-1"))], [Some(0.0123), None, None, None]);
        assert_eq!(speech(&Maker { url, ..v }, &ask(None, None)), Ok((mp3("s").into_bytes(), Some(0.01 * 8.0 / 1000.0))), "by its letters");
    }

    /// The agent has a line read and a tune made; the user hears both on cards.
    #[test]
    fn the_agent_gets_voices_and_music() {
        with_key();
        let dir = temp("sound");
        let (url, seen) = stand_in(move |line, _, body| if line.contains("chat") { (200, format!("data: {}\n\n", json!({"choices": [{"delta": {"audio": {"data": crate::mcp::base64(mp3("tune").as_bytes())}}}]}))) } else if body.contains("en-GB-Daniel") && body.contains("one breaks") { (500, "{}".into()) } else { (200, mp3("line")) });
        let (v, m) = sounds(&url, voice(), music());
        let place = Place { cwd: dir.clone(), base: dir.join("own"), chat: "c".into() };
        let run = |j: Value, yes: bool| {
            let (say, all) = listener();
            let asked = Mutex::new(vec![]);
            let (c, failed) = call(&j, &place, &|q| { asked.lock().unwrap().push(q); Ok(yes) }, &|| false, say);
            let card = all.lock().unwrap().iter().rev().find_map(|v| v.get("made")).cloned().unwrap_or_default();
            (c[0]["text"].as_str().unwrap().to_string(), failed, card, asked.into_inner().unwrap(), c.len())
        };
        let (base, sep) = (dir.join("own").join("made").join("c"), std::path::MAIN_SEPARATOR);
        let (t, failed, card, asked, n) = run(json!({"kind": "voice", "prompt": "The fox is at the gate.", "title": "First line", "voice": "Moira", "how": "slowly", "put": "assets/line-1.mp3"}), true);
        assert!(!failed && asked.is_empty() && n == 1, "{t}");
        assert_eq!(t, format!("Read by Reader through X, $0.0002. The user hears it on a card.\n1. Moira (English, woman, slowly): {}{sep}first-line-moira-1.mp3", base.display()).replace("$0.0002", &dollars(0.01 * 23.0 / 1000.0)));
        assert!(card["kind"] == "voice" && card["words"] == "The fox is at the gate." && card["put"] == "assets/line-1.mp3" && card["takes"][0]["files"][0]["voice"] == "en-IE-Moira" && card["takes"][0]["files"][0]["name"] == "Moira" && card["takes"][0]["files"][0]["note"] == "English, woman, slowly" && card["state"] == "done", "{card}");
        assert!(seen.lock().unwrap()[0].contains(r#""instructions":"slowly""#) && seen.lock().unwrap()[0].contains(r#""voice":"en-IE-Moira""#));
        // several to choose from, of which one does not come
        let (t, failed, card, ..) = run(json!({"kind": "speech", "prompt": "The one breaks here.", "count": 3}), true);
        assert!(!failed && card["want"] == 3 && card["takes"][0]["files"].as_array().unwrap().len() == 2 && t.contains("\n1 did not come: X answered 500") && t.contains("Moira (English, woman): ") && t.contains("Greta (German, woman): "), "{t}\n{card}");
        // more than there are voices, one without directions, one with no list of voices
        assert_eq!(run(json!({"kind": "voice", "prompt": "The end.", "count": 4}), true).2["want"], 4);
        sounds(&url, Maker { edits: false, ..v.clone() }, m.clone());
        let (t, ..) = run(json!({"kind": "voice", "prompt": "The end.", "how": "slowly"}), true); assert!(!t.contains("Leave the choice"), "{t}");
        assert!(t.ends_with("Reader takes no directions for how to speak: it read plainly") && t.contains("Moira (English, woman): "), "{t}");
        sound::HAS.set(vec![]);
        let (_, _, card, ..) = run(json!({"kind": "voice", "prompt": "The end.", "count": 2, "voice": "Moira"}), true);
        assert!(card["takes"][0]["files"][0]["name"] == "Reading 1" && card["takes"][0]["files"][1]["name"] == "Reading 2" && card["takes"][0]["files"][0]["voice"].is_null(), "{card}");
        assert!(!seen.lock().unwrap().last().unwrap().contains("instructions"), "one that takes no directions gets none");
        // no list, but directions: what was wished of the voice is one of them, and the choice is the user's
        sounds(&url, v.clone(), m.clone());
        sound::HAS.set(vec![]);
        let (t, ..) = run(json!({"kind": "voice", "prompt": "The end.", "count": 2, "voice": "an old man", "how": "slowly", "put": "assets/end.mp3"}), true);
        assert!(seen.lock().unwrap().last().unwrap().contains(r#""instructions":"an old man. slowly""#) && t.contains("(slowly): ") && t.contains("Reader has no list of voices: it went by what you wrote of the voice. How alike") && t.contains("Leave the choice to the user") && t.ends_with("puts the one they choose at assets/end.mp3"), "{t}");
        // names alone: the agent is told them
        sounds(&url, v.clone(), m.clone());
        sound::HAS.set(sound::tests::named(&["tabitha", "bram"]));
        assert!(run(json!({"kind": "voice", "prompt": "The end.", "voice": "a calm man"}), true).0.ends_with("Its list says only the voices' names, not what they are like: Tabitha, Bram. Name one if this does not suit"));
        assert!(!run(json!({"kind": "voice", "prompt": "The end.", "voice": "bram"}), true).0.contains("Its list says") && !run(json!({"kind": "voice", "prompt": "The end."}), true).0.contains("Its list says"));
        // what cannot be read, and what is asked about first: by the letters, for each voice
        sounds(&url, Maker { most: Some(20), ..v.clone() }, m.clone());
        let before = seen.lock().unwrap().len();
        let (t, failed, ..) = run(json!({"kind": "voice", "prompt": "This one is too long for it."}), true);
        assert!(failed && t.starts_with("Not made: Reader reads at most 20 letters at a time, and these are 28"), "{t}");
        assert!(run(json!({"kind": "voice"}), true).0.contains("prompt has the words to read") && run(json!({"kind": "music", "prompt": " "}), true).0.contains("what it should sound like"));
        sounds(&url, v.clone(), m.clone());
        let (t, failed, card, asked, _) = run(json!({"kind": "voice", "prompt": "word ".repeat(1000).trim(), "count": 3}), false);
        assert!(failed && t.contains("the user said no") && asked[0]["title"] == "Have 3 voices read this for about $0.15?" && card["state"] == "failed" && seen.lock().unwrap().len() == before, "{asked:?}");
        // music: one at a time, whatever is asked for
        let (t, failed, card, ..) = run(json!({"kind": "music", "prompt": "a calm harp, no vocals", "title": "Theme", "count": 3, "put": "assets/theme.png"}), true);
        assert_eq!((t, failed), (format!("Made by Lyre through X, $0.04. The user hears it on a card.\n1. {}{sep}theme-1.mp3", base.display()), false));
        assert!(card["kind"] == "music" && card["want"] == 1 && card["put"].is_null() && card["words"].is_null(), "a picture's place is none for it: {card}");
        std::fs::write(dir.join("a.mp3"), mp3("a")).unwrap();
        std::fs::write(dir.join("a.txt"), "x").unwrap();
        assert!(run(json!({"kind": "music", "prompt": "x", "from": ["a.mp3"]}), true).0.contains("Lyre makes music from words alone"));
        sounds(&url, v.clone(), Maker { edits: true, ..m.clone() });
        assert!(!run(json!({"kind": "music", "prompt": "x", "from": ["a.mp3"]}), true).1 && run(json!({"kind": "music", "prompt": "x", "from": ["a.txt"]}), true).0.contains("is no track that can be sent") && run(json!({"kind": "music", "prompt": "x", "from": "no.mp3"}), true).0.contains("there is no file"));
        // a kind nobody makes
        assert!(run(json!({"kind": "picture", "prompt": "x"}), true).0.starts_with("Not made: no model makes pictures: the user picked none"));
        let q = |m: &Maker, v: Value| question(m, 1, m.size(""), &v).map(|q| format!("{} {}", q["title"].as_str().unwrap(), q["text"].as_str().unwrap()));
        let s = Maker { each: Each::Second, price: Some(0.0025), ..m.clone() };
        assert_eq!([q(&m, json!({})), q(&s, json!({})), q(&s, json!({"seen": {"x:t": {"cost": 0.02}}})), q(&Maker { price: Some(0.1), ..m.clone() }, json!({}))], [None, Some("Make this sound? The price depends on how long it gets X takes $0.0025 a second from Lyre, for 2 minutes at most. What it cost is shown afterwards.".into()), None, Some("Make this track for about $0.10? Lyre through X.".into())]);
        makes(None);
        sound::HAS.set(vec![]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_user_has_words_read_and_a_tune_changed() {
        with_key();
        let dir = temp("ownsound");
        std::fs::create_dir_all(dir.join("assets/audio")).unwrap();
        let n = std::sync::atomic::AtomicUsize::new(0);
        let (url, seen) = stand_in(move |line, _, _| { let x = mp3(&format!("{}", n.fetch_add(1, SeqCst))); if line.contains("chat") { (200, format!("data: {}\n\n", json!({"choices": [{"delta": {"audio": {"data": crate::mcp::base64(x.as_bytes())}}}]}))) } else { (200, x) } });
        let (v, m) = sounds(&url, voice(), music());
        let place = Place { cwd: dir.clone(), base: dir.join("own"), chat: "c".into() };
        let (say, all) = listener();
        let newest = || all.lock().unwrap().iter().rev().find_map(|v| v.get("made")).cloned().unwrap();
        let names = |m: &Value, t: usize| m["takes"][t]["files"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap().to_string()).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(" ");
        let (made, work) = own(&json!({"job": "voice", "words": "The fox is here.", "want": 2}), place.clone(), say.clone()).unwrap();
        assert!(made["kind"] == "voice" && made["words"] == "The fox is here." && made["put"] == "assets/audio/the-fox-is-here.mp3" && made["state"] == "making", "{made}");
        work();
        let c = newest();
        assert!(names(&c, 0) == "Daniel Moira" && c["news"] == true && c["state"] == "done", "{c}");
        // others are others; a changed one is the same voice, told how
        again(&c, &json!({"do": "more", "take": 0}), place.clone(), say.clone()).unwrap()();
        let c = newest();
        assert!(names(&c, 1) == "Greta Klaus" && c["takes"][1]["said"] == "Others", "{c}");
        let i = c["takes"][0]["files"].as_array().unwrap().iter().position(|f| f["name"] == "Daniel").unwrap();
        again(&c, &json!({"do": "change", "take": 0, "one": i, "text": "like a secret"}), place.clone(), say.clone()).unwrap()();
        let c = newest();
        assert!(names(&c, 2) == "Daniel" && c["takes"][2]["files"][0]["note"] == "English, man, like a secret" && c["takes"][2]["from"] == json!([0, i]) && seen.lock().unwrap().last().unwrap().contains(r#""instructions":"like a secret""#), "{c}");
        // into the project, under its own ending where the place wants another that cannot be had (this is no whole MP3)
        let p = put(&c, &json!({"take": 2, "one": 0}), &dir).unwrap();
        assert!(p["put"] == "assets/audio/the-fox-is-here.mp3" && dir.join("assets/audio/the-fox-is-here.mp3").is_file());
        let mut w = c.clone();
        w["put"] = json!("assets/line.wav");
        assert_eq!(put(&w, &json!({"take": 2, "one": 0}), &dir).unwrap()["put"], "assets/line.mp3");
        let (note, _) = told([&p].into_iter()).unwrap();
        assert!(note.starts_with("[tazuna: the user had these made without you") && note.contains("(Daniel); the one the user chose is in the project as assets/audio/the-fox"), "{note}");
        // one that takes no directions, and a text too long for it
        sounds(&url, Maker { edits: false, most: Some(10), ..v.clone() }, m.clone());
        assert!(again(&c, &json!({"do": "change", "take": 0, "one": 0, "text": "x"}), place.clone(), say.clone()).err().unwrap().contains("takes no directions") && again(&c, &json!({"do": "more", "take": 0}), place.clone(), say.clone()).err().unwrap().contains("at most 10 letters"));
        assert!(own(&json!({"job": "voice", "words": "more than ten letters"}), place.clone(), say.clone()).err().unwrap().contains("at most 10 letters") && own(&json!({"job": "video", "words": "x"}), place.clone(), say.clone()).is_err() && own(&json!({"job": "voice", "words": " "}), place.clone(), say.clone()).err() == Some("write what should be read".into()));
        // a tune: one, changed by words alone, or by the tune itself where the model takes one
        sounds(&url, v.clone(), m.clone());
        let (made, work) = own(&json!({"job": "music", "words": "a calm harp", "want": 4}), place.clone(), say.clone()).unwrap();
        assert!(made["want"] == 1 && made["put"] == "assets/audio/a-calm-harp.mp3", "{made}");
        work();
        let c = newest();
        again(&c, &json!({"do": "change", "take": 0, "one": 0, "text": "with a flute"}), place.clone(), say.clone()).unwrap()();
        assert!(seen.lock().unwrap().last().unwrap().contains(r"a calm harp\n\nBut with this change: with a flute") && newest()["takes"][1]["said"] == "With a flute");
        sounds(&url, v, Maker { edits: true, ..m });
        again(&c, &json!({"do": "change", "take": 0, "one": 0, "text": "with a flute"}), place.clone(), say.clone()).unwrap()();
        assert!(seen.lock().unwrap().last().unwrap().contains("input_audio") && seen.lock().unwrap().last().unwrap().contains("Keep to the track that is attached"));
        again(&c, &json!({"do": "more", "take": 0}), place.clone(), say.clone()).unwrap()();
        assert!(newest()["takes"][1]["said"] == "Another" && again(&c, &json!({"do": "change", "take": 0, "one": 5, "text": "x"}), place.clone(), say.clone()).is_err());
        makes(None);
        assert!(own(&json!({"job": "music", "words": "x"}), place, say).err().unwrap().starts_with("no model makes music and sounds yet: pick one in Settings"));
        sound::HAS.set(vec![]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The Mac turns an MP3 into the WAV a project wants (`afconvert`), and a WAV into an M4A.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_makes_the_kind_of_file_the_place_wants() {
        let dir = temp("as");
        let at = dir.join("a.wav");
        std::fs::write(&at, sound::wav(&(0..48_000).map(|i: i32| ((f64::from(i) * 0.05).sin() * 9000.0) as i16).flat_map(i16::to_le_bytes).collect::<Vec<_>>(), 24_000, 1)).unwrap();
        let m4a = sound::converted(&at, "m4a").unwrap();
        std::fs::write(dir.join("a.m4a"), &m4a).unwrap();
        let back = sound::converted(&dir.join("a.m4a"), "wav").unwrap();
        assert!(sound::kind(&m4a).unwrap().0 == "m4a" && (sound::secs(&back).unwrap() - 2.0).abs() < 0.2 && sound::converted(&at, "mp3").is_none() && sound::converted(&dir.join("no.wav"), "wav").is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
