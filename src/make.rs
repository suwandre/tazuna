//! The `make` tool: pictures from a model that makes them, for the agent (which cannot) and for the user at the message box.
//!
//! Off until the user picks a model (Settings, Models by job; `/image`): until then nothing is told to the agent and nothing is
//! paid. Everything made is kept in tazuna's own folder (`made/<chat>/`) and stands on a card in the conversation; into the
//! project goes only the one that is chosen, by the user's click or by the agent with its usual permissions. What a round may
//! cost is asked about from `ask_from` dollars on, and always where the provider's list has no price for a picture.
//!
//! A card is one JSON value (`Made` in desktop/src/lib/making.ts), sent and recorded whole at each change (`harness_made`), so a
//! conversation opened again has it as it was left. `news`: the agent has not been told of it yet (`told`).
use crate::models;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const TOOL: &str = "mcp__tazuna_window__make";
/// The most pictures of one round.
const MOST: usize = 4;
/// A bigger answer is no picture for a window.
const BIGGEST: u64 = 40 << 20;
/// How long one picture may take.
const LONGEST: Duration = Duration::from_secs(300);
/// When a provider that had too much to do is asked once more.
const AGAIN: Duration = Duration::from_millis(if cfg!(test) { 40 } else { 6_000 });

/// The words every conversation pays for while it is on, on a model without a tool search.
pub fn tool() -> Value {
    json!({"name": "make", "description": "Makes pictures with the image model the user picked, and shows them on a card. It costs the user money: for photos, illustrations, logos, textures, not for what SVG or code draws as well. They are kept outside the project and come back small for you to look at; copy the one that is used to where it belongs (resize or convert it as needed). Made more than one, the user can choose on the card: say which you would take.",
        "inputSchema": {"type": "object", "properties": {
            "prompt": {"type": "string", "description": "what is on it, its style and background, words on it in quotes"},
            "title": {"type": "string", "description": "2 to 4 words for the card"},
            "count": {"type": "integer", "description": "1 to 4, default 1"},
            "shape": {"type": "string", "description": "1:1 (default), 16:9, 9:16, 4:3, 3:4, 3:2 or 2:3"},
            "from": {"type": "array", "items": {"type": "string"}, "description": "paths of pictures to change or go by"},
            "put": {"type": "string", "description": "where it belongs in the project, like assets/logo.png: the card's button puts the user's choice there"}}, "required": ["prompt"]}})
}

/// A model that makes pictures, at one of the user's providers.
#[derive(Clone, Debug, PartialEq)]
pub struct Maker {
    pub id: String,
    pub name: String,
    pub via: String,
    model: String,
    url: String,
    var: String,
    /** dollars a picture; None: the list does not say */ pub price: Option<f64>,
    /** dollars per token, in and out, where it is charged by them */ per: Option<[f64; 2]>,
    /** it can go by a picture given to it */ edits: bool,
    /** the pixels to ask for by shape, where its list says them */ sizes: Vec<(String, String)>,
}

impl Maker {
    fn json(&self) -> Value {
        json!({"id": self.id, "name": self.name, "via": self.via, "model": self.model, "url": self.url, "var": self.var, "price": self.price, "per": self.per, "edits": self.edits, "sizes": self.sizes})
    }

    fn read(v: &Value) -> Option<Maker> {
        let s = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        Some(Maker { id: s("id")?, name: s("name")?, via: s("via")?, model: s("model")?, url: s("url")?, var: s("var")?, price: v["price"].as_f64(), per: serde_json::from_value(v["per"].clone()).unwrap_or_default(),
            edits: v["edits"] == true, sizes: serde_json::from_value(v["sizes"].clone()).unwrap_or_default() })
    }

    fn openrouter(&self) -> bool {
        self.via == "OpenRouter"
    }
}

// ── who can: from the providers' own lists, as they were last fetched (models.rs) ──

/// Left out: what is not for making a picture from words, a batch's delay, and models offered for having no limits.
fn left_out(id: &str) -> bool {
    let id = id.to_lowercase();
    ["nsfw", "uncensored", "无限制", ":batch", "-fill", "-edit", "remove-background", "upscale", "panorama"].iter().any(|w| id.contains(w))
}

/// "gemini-nano-banana-2.1" as "Gemini Nano Banana 2.1".
fn nice(id: &str) -> String {
    id.rsplit('/').next().unwrap_or(id).split(['-', '_', ' ']).filter(|w| !w.is_empty()).map(|w| match w {
        "gpt" | "mai" | "nai" => w.to_uppercase(),
        _ => { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
    }).collect::<Vec<_>>().join(" ")
}

fn maker(via: &str, (url, var): (&str, &str), model: &str, name: String) -> Maker {
    Maker { id: format!("{}:{model}", via.to_lowercase()), name, via: via.into(), model: model.into(), url: url.into(), var: var.into(), price: None, per: None, edits: false, sizes: vec![] }
}

/// OpenRouter's (`/models?output_modalities=image`): a price for a picture is written there as one for 4,175 tokens (4,096 with
/// some), checked on 2026-12-31 against the price list of single models ($0.01 for Muse Image 2).
fn on_openrouter(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    let has = |x: &Value, k: &str, w: &str| x["architecture"][k].as_array().is_some_and(|a| a.iter().any(|m| m == w));
    let data = list["data"].as_array().or(list.as_array());
    data.into_iter().flatten().filter(|x| has(x, "output_modalities", "image")).filter_map(|x| {
        let id = x["id"].as_str().filter(|i| !left_out(i))?;
        let name = x["name"].as_str().map(|n| n.split_once(": ").map_or(n, |n| n.1).to_string()).unwrap_or_else(|| nice(id));
        let p = |k: &str| x["pricing"][k].as_str().and_then(|p| p.parse::<f64>().ok()).or(x["pricing"][k].as_f64()).unwrap_or(0.0);
        let mut m = maker("OpenRouter", at, id, name);
        m.edits = has(x, "input_modalities", "image");
        m.price = Some(p("image_output")).filter(|t| *t > 0.0 && p("prompt") == 0.0).and_then(|t| [4175.0, 4096.0].iter().map(|n| t * n).find(|d| (d * 1e4 - (d * 1e4).round()).abs() < 0.02).map(|d| (d * 1e4).round() / 1e4));
        Some(m)
    }).collect()
}

/// SubRouter's: a price where the model has one, or where all who sell it there ask the same.
fn on_subrouter(list: &str, at: (&str, &str)) -> Vec<Maker> {
    #[derive(serde::Deserialize)]
    struct List { data: Vec<Model> }
    #[derive(serde::Deserialize)]
    struct Model { #[serde(default)] model_name: String, #[serde(default)] quota_type: u8, #[serde(default)] model_price: f64, #[serde(default)] supported_endpoint_types: Option<Vec<String>>, #[serde(default)] provider_prices: Option<Vec<Offer>> }
    #[derive(serde::Deserialize)]
    struct Offer { #[serde(default)] category: Option<String>, #[serde(default)] is_per_call: bool, #[serde(default)] fixed_price: f64, #[serde(default)] input_price: f64, #[serde(default)] output_price: f64 }
    let Ok(list) = serde_json::from_str::<List>(list) else { return vec![] };
    list.data.into_iter().filter_map(|x| {
        let (id, ways, by) = (x.model_name.as_str(), x.supported_endpoint_types.unwrap_or_default(), x.provider_prices.unwrap_or_default());
        // (a model that talks has the way too: Gemini 2.5 Flash)
        if left_out(id) || !ways.iter().any(|w| w == "image-generation") || by.is_empty() || !by.iter().any(|o| o.category.as_deref().is_some_and(|c| c.contains("image"))) { return None }
        let mut m = maker("SubRouter", at, id, nice(id));
        m.edits = ways.iter().any(|w| w == "image-edit");
        let one = by[0].fixed_price;
        m.price = Some(if x.quota_type == 1 { x.model_price } else if by.iter().all(|o| o.is_per_call && o.fixed_price == one) { one } else { 0.0 }).filter(|p| *p > 0.0);
        let all = by.iter().filter(|o| !o.is_per_call && o.output_price > 0.0).map(|o| [o.input_price / 1e6, o.output_price / 1e6]).collect::<Vec<_>>();
        m.per = (all.len() == by.len()).then(|| all.into_iter().reduce(|a, b| if b[1] < a[1] { b } else { a })).flatten().filter(|_| m.price.is_none());
        Some(m)
    }).collect()
}

/// Mortera's: rupiah a picture, by how large it is; those that only change a picture are left out.
fn on_mortera(list: &Value, at: (&str, &str)) -> Vec<Maker> {
    let data = list["data"].as_array().or(list.as_array());
    data.into_iter().flatten().filter_map(|x| {
        let (id, takes, p) = (x["id"].as_str().filter(|i| !left_out(i))?, x["architecture"]["input_modalities"].as_array()?, &x["pricing"]);
        if x["architecture"]["output_modalities"] != json!(["image"]) || !takes.iter().any(|t| t == "text") { return None }
        let mut m = maker("Mortera", at, id, x["name"].as_str().map_or_else(|| nice(id), String::from));
        m.edits = takes.iter().any(|t| t == "image");
        let (spec, per) = (&p["generation_spec"], &p["unit_prices"]["perUnit"]);
        // (no size said: it makes the one it is set to)
        let size = if spec["sizeMode"] == "pixels" { "1k" } else { spec["defaultResolution"].as_str().unwrap_or("1k") };
        m.price = per[size].as_f64().or(per["default"].as_f64()).filter(|_| p["unit_prices"]["unit"] == "image").map(|r| r / crate::engine::IDR_PER_USD);
        m.sizes = spec["pixelSizes"].as_object().into_iter().flatten().filter_map(|(shape, s)| Some((shape.clone(), s["1k"].as_str()?.to_string()))).collect();
        Some(m)
    }).collect()
}

/// Every maker of the user's providers, where there is a key.
pub fn makers() -> Vec<Maker> {
    let Ok(dir) = crate::labels::dir() else { return vec![] };
    let text = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let value = |f: &str| serde_json::from_str::<Value>(&text(f)).unwrap_or_default();
    ["OpenRouter", "SubRouter", "Mortera"].into_iter().filter_map(|n| {
        let l = models::LOGINS.iter().find(|l| l.name == n)?;
        let at = (l.url, *l.vars.iter().find(|v| models::key(v).is_some_and(|k| k != "signed-in"))?);
        Some(match n {
            "OpenRouter" => { let own = on_openrouter(&value(models::OPENROUTER_IMAGES), at); if own.is_empty() { on_openrouter(&value("openrouter-models.json"), at) } else { own } }
            "SubRouter" => on_subrouter(&text("subrouter-pricing.json"), at),
            _ => on_mortera(&value("mortera-models.json"), at),
        })
    }).flatten().collect()
}

// ── the setting: {"picture": {…}, "ask_from": 0.1, "seen": {id: {"cost": 0.04, "secs": 14}}} ──

fn setting_file() -> Option<PathBuf> {
    // (a test never reads or changes the user's own)
    if cfg!(test) { return None }
    crate::platform::home().map(|h| h.join(".config/tazuna/jobs.json"))
}

fn kept(file: Option<PathBuf>) -> Value {
    file.and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn keep(file: Option<PathBuf>, change: impl FnOnce(&mut Value)) -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let file = file.ok_or("no home folder")?;
    let mut v = kept(Some(file.clone()));
    change(&mut v);
    file.parent().map(std::fs::create_dir_all).transpose().and_then(|_| std::fs::write(&file, v.to_string())).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(test)]
thread_local! { /// A test's own maker.
    static CHOSEN: std::cell::RefCell<Option<Maker>> = const { std::cell::RefCell::new(None) } }

/// A maker for a test, on its own thread (none: nobody): at `url`, `price` a picture.
#[cfg(test)]
pub fn makes(at: Option<(&str, Option<f64>)>) {
    CHOSEN.set(at.map(|(url, price)| Maker { price, edits: true, ..maker("X", (url, "TAZUNA_TEST_MAKE_KEY"), "m", "M".into()) }));
}

/// Who makes the pictures: picked, and with a key still.
pub fn chosen() -> Option<Maker> {
    #[cfg(test)]
    if let Some(m) = CHOSEN.with_borrow(Clone::clone) { return Some(m) }
    Maker::read(&kept(setting_file())["picture"]).filter(|m| models::key(&m.var).is_some())
}

/// The one named `id`, as its provider's list has it now; the one picked as it was picked, where the list lost it.
fn named(id: &str) -> Option<Maker> {
    let mine = chosen().filter(|m| m.id == id);
    makers().into_iter().find(|m| m.id == id).or(mine)
}

/// Picks who makes pictures (None: nobody).
pub fn pick(id: Option<&str>) -> Result<(), String> {
    let m = match id { Some(id) => Some(named(id).ok_or("none of your providers has that model any more")?), None => None };
    keep(setting_file(), |v| v["picture"] = m.map_or(Value::Null, |m| m.json()))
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
    let ours = |p: &Path| p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "webp", "gif", "svg"].contains(&e));
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.file_type().is_ok_and(|t| t.is_file())).map(|f| f.path()).filter(|p| ours(p)).collect()
}

/// Deletes what was made, in every conversation (the user's, asked first by who calls). What was put in a project is a copy
/// there and stays. A conversation's folder goes once it is empty.
pub fn clear(base: &Path) -> Result<(), String> {
    if !STOPS.lock().unwrap().is_empty() { return Err("pictures are being made right now: clear them once they are done".into()) }
    let mut not = None;
    for d in chats(&made(base)) {
        for f in files_in(&d) { if let Err(e) = std::fs::remove_file(&f) { not.get_or_insert(format!("{}: {e}", f.display())); } }
        let _ = std::fs::remove_dir(&d);
    }
    not.map_or(Ok(()), Err)
}

/// OpenRouter's list of models that make pictures, fetched where there is none yet or it is over a day old (the hourly one
/// may be an hour away for who has just added a key); `then` once it is there. At most one try in ten minutes.
pub fn look(then: impl FnOnce() + Send + 'static) {
    static TRIED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let Ok(file) = crate::labels::dir().map(|d| d.join(models::OPENROUTER_IMAGES)) else { return };
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 86_400));
    if cfg!(test) || fresh || models::key("OPENROUTER_API_KEY").is_none() { return }
    let mut tried = TRIED.lock().unwrap();
    if tried.is_some_and(|t| t.elapsed().as_secs() < 600) { return }
    *tried = Some(std::time::Instant::now());
    std::thread::spawn(move || { models::refresh_images(); if file.exists() { then() } });
}

fn shown(v: &Value, mut all: Vec<Maker>) -> Value {
    let pick = Maker::read(&v["picture"]);
    // (a model picked never goes away by itself, whatever its provider's list says today)
    if let Some(p) = &pick && !all.iter().any(|m| m.id == p.id) { all.insert(0, p.clone()) }
    json!({"ask_from": asks_from(v), "list": [{"id": "picture", "pick": pick.map(|p| p.id), "models": all.iter().map(|m| {
        let mut j = json!({"id": m.id, "name": m.name, "via": m.via, "price": m.price, "unit": "a picture", "edits": m.edits});
        if let Some(c) = v["seen"][&m.id]["cost"].as_f64().filter(|_| m.price.is_none()) { j["last"] = json!(c) }
        j
    }).collect::<Vec<_>>()}]})
}

/// The terminal's list as it was last shown: `/image 3` means what stood there then.
static NAMED: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn numbered(n: usize) -> Option<String> {
    NAMED.lock().unwrap().get(n.checked_sub(1)?).cloned()
}

/// The setting for the terminal (`/image`), line by line, and whether a line stands back: the models whose name or provider has
/// `q` in it, those with a price first.
pub fn panel(q: &str, no: Option<&str>) -> Vec<(String, bool)> {
    let v = kept(setting_file());
    lines(&v, makers(), q, no)
}

fn lines(v: &Value, all: Vec<Maker>, q: &str, no: Option<&str>) -> Vec<(String, bool)> {
    let pick = Maker::read(&v["picture"]);
    let mut out: Vec<(String, bool)> = no.map(|n| (n.to_string(), false)).into_iter().collect();
    out.push((match &pick {
        Some(m) => format!("{} through {} makes pictures, when the agent asks for one or you write /image and what it should show. /image off ends that.", m.name, m.via),
        None => "Nobody makes pictures yet: pick a model by its number, /image 1.".into(),
    }, false));
    let words: Vec<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
    let mut all: Vec<Maker> = all.into_iter().filter(|m| { let t = format!("{} {} {}", m.name, m.model, m.via).to_lowercase(); words.iter().all(|w| t.contains(w)) }).collect();
    all.sort_by(|a, b| a.price.unwrap_or(f64::MAX).total_cmp(&b.price.unwrap_or(f64::MAX)).then(a.name.cmp(&b.name)));
    if all.is_empty() {
        out.push((if words.is_empty() { "None of your providers has one. OpenRouter, SubRouter and Mortera do: /login adds one.".into() } else { format!("No model for pictures has “{q}” in its name.") }, true));
        NAMED.lock().unwrap().clear();
        return out;
    }
    let more = all.len().saturating_sub(30);
    all.truncate(30);
    *NAMED.lock().unwrap() = all.iter().map(|m| m.id.clone()).collect();
    out.push((String::new(), true));
    for (i, m) in all.iter().enumerate() {
        let cost = m.price.map(dollars).or_else(|| v["seen"][&m.id]["cost"].as_f64().map(|c| format!("{} last time", dollars(c)))).unwrap_or_else(|| "its price is not listed".into());
        out.push((format!("{:>2}  {} through {}, {cost}", i + 1, m.name, m.via), pick.as_ref().is_some_and(|p| p.id != m.id)));
    }
    if more > 0 { out.push((format!("and {more} more: /image find and a word of its name"), true)) }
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

struct Ask { prompt: String, shape: usize, /** pictures to go by: their media type and bytes */ from: Vec<(&'static str, Vec<u8>)> }

/// What goes out for one picture: where to, its kind, and the body.
fn request(m: &Maker, a: &Ask) -> (String, String, Vec<u8>) {
    let (shape, _, gpt, other) = SHAPES[a.shape];
    let url = m.url.trim_end_matches('/');
    if m.openrouter() {
        let mut b = json!({"model": m.model, "prompt": a.prompt, "n": 1, "aspect_ratio": shape});
        if !a.from.is_empty() {
            b["input_references"] = a.from.iter().map(|(mime, d)| json!({"type": "image_url", "image_url": {"url": format!("data:{mime};base64,{}", crate::mcp::base64(d))}})).collect();
        }
        return (format!("{url}/images"), "application/json".into(), b.to_string().into_bytes());
    }
    let size = m.sizes.iter().find(|s| s.0 == shape).map_or(if m.model.contains("gpt-image") { gpt } else { other }, |s| s.1.as_str());
    // (some behind a gateway take no size and make a square: the words say it too)
    let prompt = if a.shape == 0 { a.prompt.clone() } else { format!("{}\n\nFormat: {}, {shape}.", a.prompt, if SHAPES[a.shape].1 > 1.0 { "wide" } else { "tall" }) };
    if a.from.is_empty() {
        let mut b = json!({"model": m.model, "prompt": prompt, "n": 1, "size": size});
        // (OpenAI's own models refuse the word; Mortera's docs have it)
        if m.via == "Mortera" { b["response_format"] = json!("b64_json") }
        return (format!("{url}/images/generations"), "application/json".into(), b.to_string().into_bytes());
    }
    let edge = format!("tazuna-{:x}", now().as_nanos());
    let mut b: Vec<u8> = vec![];
    for (k, v) in [("model", m.model.as_str()), ("prompt", &prompt), ("n", "1"), ("size", size)] {
        b.extend(format!("--{edge}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").bytes());
    }
    let field = if a.from.len() == 1 { "image" } else { "image[]" };
    for (i, (mime, d)) in a.from.iter().enumerate() {
        b.extend(format!("--{edge}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{}.{}\"\r\nContent-Type: {mime}\r\n\r\n", i + 1, mime.rsplit('/').next().unwrap_or("png")).bytes());
        b.extend(d);
        b.extend(b"\r\n");
    }
    b.extend(format!("--{edge}--\r\n").bytes());
    (format!("{url}/images/edits"), format!("multipart/form-data; boundary={edge}"), b)
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// What a file is by how it begins: its ending and media type. Only what a browser shows as a picture.
fn kind(b: &[u8]) -> Option<(&'static str, &'static str)> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some(("png", "image/png")),
        [0xff, 0xd8, 0xff, ..] => Some(("jpg", "image/jpeg")),
        [b'G', b'I', b'F', b'8', ..] => Some(("gif", "image/gif")),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(("webp", "image/webp")),
        _ => { let t = String::from_utf8_lossy(&b[..b.len().min(600)]).trim_start_matches('\u{feff}').trim_start().to_lowercase(); (t.starts_with("<svg") || t.starts_with("<?xml") && t.contains("<svg")).then_some(("svg", "image/svg+xml")) }
    }
}

/// One picture asked for: its bytes, and what it cost where that is known. An error says whether it may have been charged.
fn picture(m: &Maker, a: &Ask) -> Result<(Vec<u8>, Option<f64>), String> {
    let key = models::key(&m.var).ok_or_else(|| format!("there is no key for {} any more", m.via))?;
    let (url, kind_of, body) = request(m, a);
    let agent = |most: Duration, hops: u32| -> ureq::Agent { ureq::Agent::config_builder().timeout_global(Some(most)).max_redirects(hops).http_status_as_error(false).build().into() };
    let (http, start) = (agent(LONGEST, 0), Instant::now());
    let v: Value = loop {
        let r = http.post(&url).header("Authorization", format!("Bearer {}", key.trim())).header("Content-Type", kind_of.as_str()).send(&body[..]);
        let (code, text) = match r {
            Ok(mut r) => (r.status().as_u16(), r.body_mut().with_config().limit(BIGGEST * 2).read_to_string().map_err(|_| format!("{} broke off its answer; it may have charged for it", m.via))?),
            Err(ureq::Error::Timeout(_)) => return Err(format!("{} did not answer within {} minutes; it may have charged for it", m.via, LONGEST.as_secs() / 60)),
            Err(_) => return Err(format!("{} cannot be reached", m.via)),
        };
        let v: Value = serde_json::from_str(&text).unwrap_or_default();
        if (200..300).contains(&code) && v["error"].is_null() { break v }
        // (too much at once: nothing was made, so once more. Any other error could have been charged: never by itself)
        if code == 429 && start.elapsed() < AGAIN * 3 {
            std::thread::sleep(AGAIN);
            continue;
        }
        let why = [&v["error"]["message"], &v["message"], &v["error"]].into_iter().find_map(|m| m.as_str()).map(|m| m.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(240).collect::<String>()).filter(|m| !m.is_empty());
        return Err(match code {
            401 | 403 if why.is_none() => format!("{} refused the key", m.via),
            402 => format!("there is no credit left at {}", m.via),
            429 => format!("{} is busy, or a limit there is reached", m.via),
            _ => format!("{} answered {code}{}", m.via, why.map_or(String::new(), |w| format!(": {w}"))),
        });
    };
    let (d, u) = (&v["data"][0], &v["usage"]);
    let n = |a: &str, b: &str| u[a].as_f64().or(u[b].as_f64());
    let cost = u["cost"].as_f64().or(m.price).or_else(|| Some(n("input_tokens", "prompt_tokens")? * m.per?[0] + n("output_tokens", "completion_tokens")? * m.per?[1])).filter(|c| c.is_finite() && *c >= 0.0);
    let inline = |t: &str| crate::browse::unbase64(&t.split_once("base64,").map_or(t, |t| t.1).split_whitespace().collect::<String>());
    let bytes = match (d["b64_json"].as_str().filter(|t| !t.is_empty()), d["url"].as_str()) {
        (Some(t), _) => inline(t),
        (_, Some(u)) if u.starts_with("data:") => inline(u),
        // (its address, for an hour or so: no key goes along)
        (_, Some(u)) if u.starts_with("https://") || u.starts_with("http://") => agent(Duration::from_secs(90), 4).get(u).call().ok().filter(|r| r.status().is_success()).and_then(|mut r| r.body_mut().with_config().limit(BIGGEST).read_to_vec().ok()),
        _ => None,
    };
    match bytes.filter(|b| kind(b).is_some()) {
        Some(b) => Ok((b, cost)),
        None => Err(format!("{} sent no picture that can be read; it may have charged for it", m.via)),
    }
}

// ── a card ──

/// Where things go: the project, tazuna's own folder, and the conversation, whose name the folder of its pictures has.
#[derive(Clone, Debug, Default)]
pub struct Place { pub cwd: PathBuf, pub base: PathBuf, pub chat: String }

/// "Paper fox!" as "paper-fox".
fn slug(t: &str) -> String {
    let s: String = t.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join("-").chars().take(40).collect::<String>();
    if s.trim_matches('-').is_empty() { "picture".into() } else { s.trim_matches('-').into() }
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

/// A place in the project as it may be written to: inside it, a picture by its ending, nothing hidden.
fn put_of(v: &Value, cwd: &Path) -> Option<String> {
    let t = v.as_str()?.trim();
    let p = Path::new(t);
    let p = if p.is_absolute() { p.strip_prefix(cwd).ok()? } else { p };
    let parts: Vec<&str> = p.components().filter(|c| *c != Component::CurDir).map(|c| match c { Component::Normal(n) => n.to_str().filter(|n| !n.starts_with('.')), _ => None }).collect::<Option<_>>()?;
    let ends = p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg"));
    (ends && !parts.is_empty()).then(|| parts.join("/"))
}

/// Where one made from the message box would go: the project's folder for such files, if it has one.
fn place_for(title: &str, cwd: &Path) -> Option<String> {
    if crate::platform::home().is_some_and(|h| h == cwd) || !cwd.is_dir() { return None }
    let dir = ["assets", "public", "static", "images", "img", "src/assets"].into_iter().find(|d| cwd.join(d).is_dir());
    Some(format!("{}{}.png", dir.map_or(String::new(), |d| format!("{d}/")), slug(title)))
}

fn new_card(m: &Maker, title: String, put: Option<String>) -> Value {
    json!({"id": format!("made-{}", crate::live::new_uuid()), "kind": "picture", "title": title, "by": m.name, "via": m.via, "maker": m.id, "state": "making", "want": 1, "shape": 1.0, "takes": [], "put": put, "at": null})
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

struct Round { made: Value, maker: Maker, ask: Ask, want: usize, place: Place, /** from the card or the box, not the agent */ own: bool, say: Say }

impl Round {
    /// Makes them, each saved and shown as it comes. Back once all are there, or at the stop: what was on its way by then still
    /// arrives on the card, since it is paid for. The card as it stands, and why some did not come.
    fn go(mut self, over: &dyn Fn() -> bool) -> (Value, Vec<String>) {
        let id = self.made["id"].as_str().unwrap_or_default().to_string();
        let halt = Arc::new(AtomicBool::new(false));
        STOPS.lock().unwrap().push((id, halt.clone()));
        let seen = kept(setting_file())["seen"][&self.maker.id]["secs"].as_f64();
        (self.made["state"], self.made["want"], self.made["began"], self.made["shape"]) = (json!("making"), json!(self.want), json!(now().as_millis() as u64), json!(SHAPES[self.ask.shape].1));
        self.made.as_object_mut().map(|m| { m.remove("why"); match seen { Some(s) => m.insert("about".into(), json!(s.round())), None => m.remove("about") } });
        (self.say)(json!({"made": self.made}));
        let (tx, rx) = channel();
        let ask = Arc::new(std::mem::replace(&mut self.ask, Ask { prompt: String::new(), shape: 0, from: vec![] }));
        for _ in 0..self.want {
            let (tx, m, a) = (tx.clone(), self.maker.clone(), ask.clone());
            std::thread::spawn(move || drop(tx.send(picture(&m, &a))));
        }
        drop(tx);
        let mut got = Got { left: self.want, ..Default::default() };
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
    fn take(&mut self, rx: &Receiver<Result<(Vec<u8>, Option<f64>), String>>, got: &mut Got, most: Duration) {
        let r = match rx.recv_timeout(most) { Ok(r) => r, Err(RecvTimeoutError::Timeout) => return, Err(_) => { got.left = 0; return } };
        got.left -= 1;
        let kept = r.and_then(|(b, cost)| {
            // (paid, whatever becomes of the file)
            match cost { Some(c) => got.cost += c, None => got.unknown = true }
            got.came += 1;
            save(&b, &self.place, self.made["title"].as_str().unwrap_or_default())
        });
        match kept {
            Ok(path) => {
                let i = self.made["takes"].as_array().map_or(0, |t| t.len().saturating_sub(1));
                let shape = crate::live::image_size(&path).map(|(w, h)| f64::from(w) / f64::from(h.max(1)));
                if let Some(s) = shape { self.made["shape"] = json!((s * 1e4).round() / 1e4) }
                let t = &mut self.made["takes"][i];
                let n = t["files"].as_array().map_or(0, Vec::len);
                if let Some(f) = t["files"].as_array_mut() { f.push(json!({"path": path, "name": format!("Picture {}", n + 1)})) }
                t["cost"] = json!(got.cost);
                if got.unknown { t["unpriced"] = json!(true) }
                (self.say)(json!({"made": self.made}));
            }
            Err(why) => if !got.whys.contains(&why) { got.whys.push(why) },
        }
    }

    /// The round is over: the card says so, and what was paid goes to the log and into the conversation's sum.
    fn end(self, got: Got) -> Value {
        let Round { mut made, maker, place, own, say, .. } = self;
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
            let each = (!got.unknown).then(|| got.cost / got.came as f64);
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
struct Got { left: usize, came: usize, cost: f64, /** one came without what it cost */ unknown: bool, whys: Vec<String> }

impl Got {
    fn whys_n(&self, n: usize, made: &Value) -> u64 {
        made["want"].as_u64().unwrap_or(1).saturating_sub(n as u64)
    }
}

fn upper(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// A picture into the conversation's folder, under a name nothing there has.
fn save(b: &[u8], place: &Place, title: &str) -> Result<PathBuf, String> {
    let (ext, _) = kind(b).ok_or("it is no picture")?;
    let chat = if place.chat.is_empty() { "chat".to_string() } else { place.chat.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(60).collect() };
    let (dir, name) = (made(&place.base).join(chat), slug(title));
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

/// Whether the user's cap on API spend leaves room.
fn capped(m: &Maker, base: &Path) -> Result<(), String> {
    let Some(cap) = crate::live::spend_cap().filter(|_| m.price != Some(0.0)) else { return Ok(()) };
    if crate::live::paid_since(&base.join("runs.jsonl"), now().as_secs().saturating_sub(86_400)) < cap { return Ok(()) }
    Err(format!("the user's cap on API spend (${cap:.2} in 24 hours) is reached"))
}

/// What is asked before a round, where it has to be: None, it goes ahead.
fn question(m: &Maker, want: usize, v: &Value) -> Option<Value> {
    let from = asks_from(v)?;
    let (each, listed) = (m.price.or(v["seen"][&m.id]["cost"].as_f64()), m.price.is_some());
    let what = if want == 1 { "a picture".to_string() } else { format!("{want} pictures") };
    let (title, text) = match each {
        Some(c) if c * (want as f64) < from => return None,
        Some(0.0) if from > 0.0 => return None,
        Some(c) => (format!("Make {what} for about {}?", dollars(c * want as f64)), format!("{} through {}{}.", m.name, m.via, if listed { "" } else { ", as much as last time: its list has no price for a picture" })),
        None => (format!("Make {what}? The price is not known"), format!("{} lists no price for a picture from {}. What it cost is shown afterwards.", m.via, m.name)),
    };
    Some(json!({"kind": "price", "tool": TOOL, "title": title, "text": text, "yes": "Make it", "no": "Don’t"}))
}

/// One call of the agent's. `ask`: a question to the user, yes or no (an error: the reply was stopped); `over`: it was stopped.
pub fn call(input: &Value, place: &Place, ask: &dyn Fn(Value) -> Result<bool, String>, over: &dyn Fn() -> bool, say: Say) -> (Vec<Value>, bool) {
    let text = |t: String| json!({"type": "text", "text": t});
    let not = |w: String| (vec![text(format!("Not made: {w}"))], true);
    let s = |k: &str| input[k].as_str().map(str::trim).filter(|t| !t.is_empty());
    let Some(prompt) = s("prompt") else { return not("prompt says what should be on it".into()) };
    let Some(m) = chosen() else { return not("no model makes pictures any more: the user switched it off (Settings, Models by job, or /image)".into()) };
    // (its price as the list has it today)
    let m = if cfg!(test) { m } else { named(&m.id).unwrap_or(m) };
    if let Err(e) = capped(&m, &place.base) { return not(e) }
    let want = input["count"].as_u64().or_else(|| s("count")?.parse().ok()).unwrap_or(1).clamp(1, MOST as u64) as usize;
    let from: Vec<PathBuf> = match &input["from"] { Value::Array(a) => a.iter().filter_map(Value::as_str).map(String::from).collect(), Value::String(t) if !t.trim().is_empty() => vec![t.clone()], _ => vec![] }
        .iter().take(8).map(|p| place.cwd.join(match p.trim().strip_prefix("~/") { Some(r) => crate::platform::home().unwrap_or_default().join(r), None => PathBuf::from(p.trim()) })).collect();
    if !from.is_empty() && !m.edits { return not(format!("{} makes pictures from words alone, not from others. Describe it in the prompt, or the user picks another model", m.name)) }
    let from = match refs(&from) { Ok(f) => f, Err(e) => return not(e) };
    let title = s("title").map_or_else(|| title_of(prompt), |t| t.chars().take(60).collect());
    let mut made = new_card(&m, title, put_of(&input["put"], &place.cwd));
    (made["want"], made["call"]) = (json!(want), json!(prompt));
    let shape = shape_of(&input["shape"]);
    if let Some(mut q) = question(&m, want, &kept(setting_file())) {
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
    let (made, whys) = Round { made, maker: m.clone(), ask: Ask { prompt: prompt.into(), shape, from }, want, place: place.clone(), own: false, say }.go(over);
    let files: Vec<PathBuf> = made["takes"][0]["files"].as_array().into_iter().flatten().filter_map(|f| f["path"].as_str().map(PathBuf::from)).collect();
    if made["state"] == "stopped" { return not("the user stopped it. Pictures already on their way still come on the card".into()) }
    if files.is_empty() { return not(format!("{}. The user can pick another model in Settings, Models by job, or with /image", whys.join("; "))) }
    let cost = &made["takes"][0];
    let mut out = format!("Made by {} through {}{}. The user sees them on a card.\n", m.name, m.via, if cost["unpriced"] == true { ", what it cost was not said".into() } else { format!(", {}", dollars(cost["cost"].as_f64().unwrap_or(0.0))) });
    for (i, p) in files.iter().enumerate() {
        out.push_str(&format!("{}. {}{}\n", i + 1, p.display(), crate::live::image_size(p).map_or(String::new(), |(w, h)| format!(", {w} x {h}"))));
    }
    if !whys.is_empty() { out.push_str(&format!("{} did not come: {}\n", want.saturating_sub(files.len()), whys.join("; "))) }
    let small: Vec<Value> = files.iter().filter_map(|p| small(p)).collect();
    if !small.is_empty() { out.push_str(if files.len() == 1 { "Here it is, small:" } else { "Here they are, small, in this order:" }) }
    (std::iter::once(text(out.trim_end().to_string())).chain(small).collect(), false)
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

/// Pictures asked for at the box: the card to show at once, and the work (blocking) that fills it.
pub fn own(cmd: &Value, place: Place, say: Say) -> Result<(Value, impl FnOnce() + Send + 'static), String> {
    let words = cmd["words"].as_str().map(str::trim).filter(|w| !w.is_empty()).ok_or("write what the picture should show")?.to_string();
    let m = match cmd["model"].as_str() { Some(id) => named(id).ok_or("none of your providers has that model any more")?, None => chosen().ok_or("no model makes pictures yet: pick one in Settings, Models by job, or with /image")? };
    capped(&m, &place.base).map_err(|e| e.replace("the user's cap", "your cap"))?;
    let want = cmd["want"].as_u64().unwrap_or(1).clamp(1, MOST as u64) as usize;
    let (title, shape) = (title_of(&words), shape_of(&cmd["shape"]));
    let mut made = new_card(&m, title.clone(), place_for(&title, &place.cwd));
    (made["want"], made["shape"], made["began"], made["call"], made["own"]) = (json!(want), json!(SHAPES[shape].1), json!(now().as_millis() as u64), json!(words), json!(true));
    made["takes"] = json!([{"said": "First", "files": [], "cost": 0}]);
    let r = Round { made: made.clone(), maker: m, ask: Ask { prompt: words, shape, from: vec![] }, want, place, own: true, say };
    Ok((made, move || drop(r.go(&|| false))))
}

/// Another round on a card: changed as `cmd.text` says from the one chosen (`change`), or more of the same (`more`).
pub fn again(made: &Value, cmd: &Value, place: Place, say: Say) -> Result<impl FnOnce() + Send + 'static, String> {
    if under_way(made["id"].as_str().unwrap_or_default()) { return Err("it is still being made".into()) }
    let change = cmd["do"] == "change";
    let text = cmd["text"].as_str().map(str::trim).filter(|t| !t.is_empty());
    if change && text.is_none() { return Err("write what should change".into()) }
    let m = made["maker"].as_str().and_then(named).or_else(chosen).ok_or("no model makes pictures any more: pick one in Settings, Models by job, or with /image")?;
    capped(&m, &place.base).map_err(|e| e.replace("the user's cap", "your cap"))?;
    let (t, one) = (cmd["take"].as_u64().unwrap_or(0) as usize, cmd["one"].as_u64().unwrap_or(0) as usize);
    let was = made["takes"][t]["files"][one]["path"].as_str().map(PathBuf::from);
    if change && !m.edits { return Err(format!("{} makes pictures from words alone and cannot change one. Another model can: Settings, Models by job.", m.name)) }
    let from = if change { refs(&[was.ok_or("that picture is not there any more")?])? } else { vec![] };
    let first = made["call"].as_str().unwrap_or_default();
    let prompt = match text { Some(t) if change => format!("Change this picture: {t}\nLeave everything else as it is."), _ => first.to_string() };
    let mut made = made.clone();
    // (a first round nothing came of: this is it once more, as many as were asked for)
    let none = !made["takes"].as_array().into_iter().flatten().any(|t| t["files"].as_array().is_some_and(|f| !f.is_empty()));
    if none { made["takes"] = json!([]) }
    let want = if change { 1 } else if none { made["want"].as_u64().unwrap_or(1) as usize } else { made["takes"][0]["files"].as_array().map_or(1, Vec::len) }.clamp(1, MOST);
    let said = text.filter(|_| change).map_or(if none { "First" } else { "More" }.to_string(), |t| upper(&t.chars().take(60).collect::<String>()));
    if let Some(l) = made["takes"].as_array_mut() { l.push(json!({"said": said, "files": [], "cost": 0, "from": change.then_some([t, one])})) }
    let shape = shape_of(&made["shape"]);
    (made["by"], made["via"], made["maker"]) = (json!(m.name), json!(m.via), json!(m.id));
    let r = Round { made, maker: m, ask: Ask { prompt, shape, from }, want, place, own: true, say };
    Ok(move || drop(r.go(&|| false)))
}

/// A sum of a file's bytes, to know it again (FNV, 64 bits).
fn sum(b: &[u8]) -> String {
    format!("{:016x}", b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ u64::from(*x)).wrapping_mul(0x0100_0000_01b3)))
}

/// "Put in the project": the one chosen, copied to its place there. Never over a file that is not this card's own copy: then the
/// next free name. In another format than its name says, it is converted where the system can (Mac), else it gets its own ending.
pub fn put(made: &Value, cmd: &Value, cwd: &Path) -> Result<Value, String> {
    let (t, one) = (cmd["take"].as_u64().unwrap_or(0) as usize, cmd["one"].as_u64().unwrap_or(0) as usize);
    let src = made["takes"][t]["files"][one]["path"].as_str().map(PathBuf::from).ok_or("there is no such picture")?;
    let to = put_of(&made["put"], cwd).ok_or("it has no place in this project")?;
    let bytes = std::fs::read(&src).map_err(|e| format!("{}: {e}", src.display()))?;
    let (ext, _) = kind(&bytes).ok_or("the file is no picture any more")?;
    let mut at = cwd.join(&to);
    let wants = at.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
    let same = |a: &str, b: &str| a == b || a == "jpeg" && b == "jpg";
    let bytes = if same(&wants, ext) { bytes } else { match converted(&src, &wants) { Some(b) => b, None => { at.set_extension(ext); bytes } } };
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
    let to = put_of(&made["put"], cwd).filter(|_| made["at"].is_array()).ok_or("it is not in the project")?;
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
    let (mut said, mut done) = (vec![], vec![]);
    for m in cards.filter(|m| m["news"] == true && m["state"] != "making") {
        let t = m["takes"].as_array().map_or(0, |t| t.len().saturating_sub(1));
        let files: Vec<&str> = m["takes"][t]["files"].as_array().into_iter().flatten().filter_map(|f| f["path"].as_str()).collect();
        let mut one = m.clone();
        one.as_object_mut().map(|o| o.remove("news"));
        done.push(one);
        if files.is_empty() { continue }
        let there = match (&m["at"], m["put"].as_str()) { (Value::Array(_), Some(p)) => format!("; the one the user chose is in the project as {p}"), _ => String::new() };
        // (names under their folder: whole paths would be taken for pictures the user attached, live.rs `send_typed`)
        let dir = Path::new(files[0]).parent().unwrap_or(Path::new("")).display().to_string();
        let names: Vec<_> = files.iter().filter_map(|f| Path::new(f).file_name()?.to_str()).collect();
        said.push(format!("“{}” by {}, in the folder {dir}/ : {}{there}", m["title"].as_str().unwrap_or_default(), m["by"].as_str().unwrap_or_default(), names.join(", ")));
    }
    if done.is_empty() { return None }
    let note = if said.is_empty() { String::new() } else { format!("[tazuna: the user had pictures made without you, they are on screen: {}]", said.join(". ")) };
    Some((note, done))
}

/// A card's pictures and price as the terminal has them, which draws none.
pub fn words(made: &Value) -> String {
    let files = made["takes"].as_array().into_iter().flatten().flat_map(|t| t["files"].as_array().into_iter().flatten()).filter_map(|f| f["path"].as_str());
    let cost: f64 = made["takes"].as_array().into_iter().flatten().filter_map(|t| t["cost"].as_f64()).sum();
    let mut out: Vec<String> = files.map(String::from).collect();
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

    fn at() -> (&'static str, &'static str) { ("https://p.example/v1", "K") }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tazuna-make-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    fn with_key() {
        // SAFETY: this variable is these tests' alone, always with this value
        unsafe { std::env::set_var("TAZUNA_TEST_MAKE_KEY", "k-1") };
    }

    /// What was said on the way: the cards and what was paid.
    fn listener() -> (Say, Arc<Mutex<Vec<Value>>>) {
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
            {"id": "recraft/remove-background", "name": "x", "architecture": {"output_modalities": ["image"]}, "pricing": {}},
            {"id": "a/talks", "name": "A: Talks", "architecture": {"output_modalities": ["text"]}, "pricing": {}}]});
        let m = on_openrouter(&or, at());
        assert_eq!(m.iter().map(|m| (m.id.as_str(), m.name.as_str(), m.price, m.edits)).collect::<Vec<_>>(),
            [("openrouter:meta/muse-image-2", "Muse Image 2", Some(0.01), true), ("openrouter:black-forest-labs/flux.2-pro", "FLUX.2 Pro", Some(0.03), false), ("openrouter:openai/gpt-image-2.6-flare", "GPT Image 2.6 Flare", None, true)], "by its tokens: no price made up");
        let call = |p: f64| json!({"category": "image", "is_per_call": true, "fixed_price": p, "input_price": 0, "output_price": 0});
        let by = |i: f64, o: f64| json!({"category": "image", "is_per_call": false, "fixed_price": 0, "input_price": i, "output_price": o});
        let sr = json!({"data": [
            {"model_name": "muse-image-2.0", "quota_type": 1, "model_price": 0.0059, "supported_endpoint_types": ["image-generation", "openai", "image-edit"], "provider_prices": [call(0.0059)]},
            {"model_name": "gpt-image-2.6-4k", "quota_type": 0, "model_price": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": [call(0.0004), call(0.0074)]},
            {"model_name": "gpt-image-9", "quota_type": 0, "model_price": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": [call(0.04)]},
            {"model_name": "mai-image-2.7", "quota_type": 0, "model_price": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": [by(6.0, 40.0), by(5.0, 30.0)]},
            {"model_name": "gemini-2.5-flash", "quota_type": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": [{"category": "chat", "input_price": 1, "output_price": 2}]},
            {"model_name": "seedream-5.5-NSFW", "quota_type": 1, "model_price": 0.1, "supported_endpoint_types": ["image-generation"], "provider_prices": [call(0.1)]},
            {"model_name": "nobody-sells-it", "quota_type": 0, "supported_endpoint_types": ["image-generation"], "provider_prices": null},
            {"model_name": "talks", "quota_type": 0, "supported_endpoint_types": null}]}).to_string();
        let m = on_subrouter(&sr, at());
        assert_eq!(m.iter().map(|m| (m.name.as_str(), m.price, m.edits, m.per)).collect::<Vec<_>>(),
            [("Muse Image 2.0", Some(0.0059), true, None), ("GPT Image 2.6 4k", None, false, None), ("GPT Image 9", Some(0.04), false, None), ("MAI Image 2.7", None, false, Some([5e-6, 3e-5]))], "sellers at two prices: not known which");
        assert!(on_subrouter("not json", at()).is_empty() && on_openrouter(&Value::Null, at()).is_empty() && on_mortera(&json!({}), at()).is_empty());
        let im = |id: &str, takes: Value, spec: Value, per: Value| json!({"id": id, "name": "N", "architecture": {"input_modalities": takes, "output_modalities": ["image"]}, "pricing": {"generation_spec": spec, "unit_prices": {"unit": "image", "perUnit": per}}});
        let mo = json!([im("gpt-image-2", json!(["text", "image"]), json!({"sizeMode": "pixels", "pixelSizes": {"16:9": {"1k": "1024x576"}, "1:1": {"4k": "9x9"}}}), json!({"1k": 163, "2k": 326})),
            im("seedream-5.5", json!(["text"]), json!({"sizeMode": "tier", "defaultResolution": "2k"}), json!({"1k": 163, "2k": 326})), im("muse-image-2", json!(["image"]), json!({}), json!({"1k": 150}))]);
        let m = on_mortera(&mo, at());
        assert_eq!(m.iter().map(|m| (m.id.as_str(), m.price, m.edits, m.sizes.len())).collect::<Vec<_>>(), [("mortera:gpt-image-2", Some(0.01), true, 1), ("mortera:seedream-5.5", Some(0.02), false, 0)], "one that only changes pictures is none");
        assert_eq!(Maker::read(&m[0].json()), Some(m[0].clone()));
        assert!(Maker::read(&json!({"id": "x"})).is_none() && Maker::read(&Value::Null).is_none());
    }

    #[test]
    fn a_picked_model_stays_and_the_list_says_its_price() {
        let (a, mut b) = (Maker { price: Some(0.01), ..maker("X", at(), "a", "A".into()) }, maker("Y", at(), "b", "B".into()));
        b.edits = true;
        let v = json!({"picture": b.json(), "seen": {"y:b": {"cost": 0.0412, "secs": 9}, "x:a": {"cost": 1.0}}});
        let j = shown(&v, vec![a.clone()]);
        assert_eq!(j, json!({"ask_from": 0.1, "list": [{"id": "picture", "pick": "y:b", "models": [
            {"id": "y:b", "name": "B", "via": "Y", "price": null, "unit": "a picture", "edits": true, "last": 0.0412}, {"id": "x:a", "name": "A", "via": "X", "price": 0.01, "unit": "a picture", "edits": false}]}]}), "gone from its provider's list: still the one");
        assert_eq!([json!({}), json!({"ask_from": null}), json!({"ask_from": 0}), json!({"ask_from": 2.5})].map(|v| asks_from(&v)), [Some(0.1), None, Some(0.0), Some(2.5)]);
        // asked about: from a price on, always, never, and where nobody knows it
        let q = |m: &Maker, n: usize, v: Value| question(m, n, &v).map(|q| q["title"].as_str().unwrap().to_string());
        let dear = Maker { price: Some(0.05), ..a.clone() };
        assert_eq!((q(&dear, 1, json!({})), q(&dear, 2, json!({}))), (None, Some("Make 2 pictures for about $0.10?".into())));
        assert_eq!((q(&dear, 4, json!({"ask_from": null})), q(&a, 1, json!({"ask_from": 0}))), (None, Some("Make a picture for about $0.01?".into())));
        assert_eq!((q(&b, 1, json!({})), q(&b, 1, v.clone()), q(&b, 4, v.clone())), (Some("Make a picture? The price is not known".into()), None, Some("Make 4 pictures for about $0.165?".into())), "what it cost last time stands for its price");
        assert_eq!(q(&Maker { price: Some(0.0), ..a.clone() }, 4, json!({})), None);
        // the terminal's list: by price, searched, and a number means what stood there
        let l = |q: &str| lines(&v, vec![b.clone(), a.clone()], q, None);
        assert_eq!(l("").iter().map(|x| x.0.as_str()).collect::<Vec<_>>()[1..], ["", " 1  A through X, $0.01", " 2  B through Y, $0.041 last time"]);
        assert_eq!((numbered(2).as_deref(), numbered(0), numbered(3)), (Some("y:b"), None, None));
        assert!(l("a x").len() == 3 && l("zebra")[1].0.contains("“zebra”") && numbered(1).is_none());
        assert!(lines(&json!({}), vec![], "", Some("No.")).iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join("|").starts_with("No.|Nobody makes pictures yet"));
        // the file: made, changed in one place, unreadable
        let f = temp("set").join("deep/jobs.json");
        keep(Some(f.clone()), |v| v["ask_from"] = json!(1)).unwrap();
        keep(Some(f.clone()), |v| v["picture"] = a.json()).unwrap();
        assert_eq!((kept(Some(f.clone()))["ask_from"].as_f64(), Maker::read(&kept(Some(f.clone()))["picture"])), (Some(1.0), Some(a)));
        std::fs::write(&f, "[1").unwrap();
        assert!(kept(Some(f)) == json!({}) && keep(None, |_| {}).is_err());
    }

    #[test]
    fn each_provider_is_asked_in_its_own_way() {
        let of = |v: Value| SHAPES[shape_of(&v)].0;
        assert_eq!([json!(null), json!("square"), json!("wide"), json!("Portrait"), json!("16:9"), json!("1920x1080"), json!("3 : 2"), json!(1.0), json!(0.5625), json!(1.3333), json!("0:0"), json!("big"), json!(-3)].map(of),
            ["1:1", "1:1", "16:9", "9:16", "16:9", "16:9", "3:2", "1:1", "9:16", "4:3", "1:1", "1:1", "1:1"]);
        let ask = |shape: &str, from: usize| Ask { prompt: "a \"fox\"".into(), shape: shape_of(&json!(shape)), from: vec![("image/png", b"\x89PNG-1".to_vec()), ("image/jpeg", vec![0xff, 0xd8, 0xff])][..from].to_vec() };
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
        let get = |m: &Maker, p: &str| picture(m, &Ask { prompt: p.into(), shape: 0, from: vec![] });
        assert_eq!(get(&Maker { price: Some(1.0), ..m.clone() }, "inline"), Ok((png(2, 1, 0), Some(0.02))), "what it says it cost, not the list");
        assert!(seen.lock().unwrap()[0].starts_with("POST /images/generations\n") && seen.lock().unwrap()[0].to_lowercase().contains("authorization: bearer k-1"));
        assert_eq!(get(&m, "line breaks"), Ok((png(2, 1, 0), None)));
        assert_eq!(get(&Maker { price: Some(0.5), ..m.clone() }, "address").map(|x| (kind(&x.0).unwrap().0, x.1)), Ok(("svg", Some(0.5))));
        assert!(!seen.lock().unwrap().iter().find(|s| s.starts_with("GET /file")).unwrap().to_lowercase().contains("authorization"), "the key stays with the provider");
        assert_eq!(get(&Maker { per: Some([1e-6, 1e-5]), ..m.clone() }, "tokens").unwrap().1.map(|c| (c * 1e6).round()), Some(10_100.0));
        assert!(get(&m, "busy").is_ok());
        let calls = |p: &str| seen.lock().unwrap().iter().filter(|s| s.contains(&format!("\"prompt\":\"{p}\""))).count();
        for (p, why) in [("words", "X sent no picture that can be read; it may have charged for it"), ("empty", "X sent no picture that can be read; it may have charged for it"), ("refused in 200", "X answered 200: content policy"), ("key", "X refused the key"),
            ("money", "there is no credit left at X"), ("not json", "X answered 502"), ("other", "X answered 400: no such model")] {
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
        assert!(text(&run(json!({"prompt": "x"}), Ok(true)).0).starts_with("Not made: no model makes pictures any more"));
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
        for p in ["../x.png", "/etc/x.png", ".git/x.png", "a/.x.png", "x.sh", "", "x"] { assert!(put_of(&json!(p), &dir).is_none(), "{p}") }
        assert_eq!([put_of(&json!("./a/b.PNG"), &dir), put_of(&json!(dir.join("c.jpg")), &dir)], [Some("a/b.PNG".to_string()), Some("c.jpg".to_string())]);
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
    fn what_was_made_is_counted_and_cleared() {
        let dir = temp("room");
        assert_eq!(room(&dir), json!({"files": 0, "bytes": 0, "dir": dir.join("made")}));
        assert_eq!(room(&dir.join(".local/share"))["dir"], json!(dir.join(".local").join("share").join("made")), "one kind of slash");
        clear(&dir.join("nowhere")).ok();
        for (f, b) in [("made/c-1/fox-1.png", 10), ("made/c-1/fox-2.jpg", 5), ("made/c-2/a.webp", 1), ("made/c-2/notes.txt", 7), ("made/loose.png", 3), ("other/x.png", 9)] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![0; b]).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("other"), dir.join("made/c-3")).unwrap();
        assert_eq!((room(&dir)["files"].clone(), room(&dir)["bytes"].clone()), (json!(3), json!(16)));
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
        assert_eq!([title_of("\n a fox, in snow.\nmore"), title_of(""), title_of(&"x".repeat(90))], ["A fox, in snow".to_string(), "Pictures".into(), format!("X{}", "x".repeat(59))]);
        assert_eq!([0.0, 0.0004, 0.0059, 0.0236, 0.1, 1.5].map(dollars), ["$0", "$0.0004", "$0.0059", "$0.024", "$0.10", "$1.50"]);
        assert_eq!([nice("google/gemini-nano-banana-2.1"), nice("gpt-image_2")], ["Gemini Nano Banana 2.1", "GPT Image 2"]);
        assert!(tool().to_string().len() < 1_900, "every conversation pays for these words: {}", tool().to_string().len());
    }
}
