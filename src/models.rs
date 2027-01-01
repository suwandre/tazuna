//! The model picker's list (`/model`): Claude's models through the `claude` CLI, and the own loop's routes that
//! bench/routes.py checked (~/.local/share/tazuna/routes.json: providers, price, cache share, the effort levels that differ
//! (every level can be picked), when checked), then every other SubRouter model with a public score, unchecked (SubRouter picks its
//! provider). Each row carries our bench's judge where we have runs and Artificial Analysis' intelligence index. A route is
//! ready when its key is in the environment and its host on the trusted list; otherwise it is listed, greyed out or
//! marked, with the reason.

use crate::model_servers;
use serde_json::Value;
use std::path::Path;

pub(crate) mod antseed;
pub(crate) mod tokenrouter;

pub const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The effort levels a Claude model takes and its default (Anthropic's effort docs, 2026-11-02: Opus 5.5, Sonnet 5.5,
/// Haiku 5.5 and Fable 5.2 take all five; Opus 5.5 and Haiku 5.5 default to medium, the others to high; the models
/// overview, 2026-12-21: Sonnet 5.6 to medium as well). Claude Code names them by family ("haiku", "sonnet") as well; a
/// family name keeps the default it had (boss mode's prompt says it). The own loop's models list theirs per route in
/// routes.json: the levels that differ (DeepSeek V4.1 Flash: high and max; Kimi: none).
pub fn claude_levels(model: &str) -> (&'static [&'static str], &'static str) {
    let m = model.trim_start_matches("claude-");
    let sonnet_medium = m.strip_prefix("sonnet-").is_some_and(|v| !crate::versions::older(v, "5.6"));
    let default = if m.starts_with("opus") || m.starts_with("haiku") || sonnet_medium { "medium" } else { "high" };
    (&LEVELS, default)
}

/// The level tazuna starts a Claude model at when nobody picks one: medium, and low on Opus 5.6 (the user, 2026-12-23), where
/// low stayed within the judge's noise of medium on three kinds of task for 6 to 25% less (CHANGELOG, 0.12.0). One model's
/// level, not its family's: Opus 5.5 at low lost 1.75 points and 8 checks in one round (0.1.47) and nothing in a later one.
/// Any other level is a pick away, and a picked one stays (`Live::effort_unpicked`).
pub fn claude_start(model: &str) -> &'static str {
    let id = model.rsplit('/').next().unwrap_or(model).replace('.', "-");
    let opus_56 = id.strip_prefix("claude-opus-5-6").is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()));
    if opus_56 { "low" } else { "medium" }
}
/// A Claude model's levels on a provider whose list names none (as TokenRouter's): Claude's own from adaptive thinking on
/// (4.6), none before (the engine sends those no effort: `shape_for`). None: not a Claude model. Providers list Claude for
/// the own loop on their key since 2026-11-30 (the user); the subscription stays on the claude CLI.
fn claude_efforts(id: &str) -> Option<Vec<String>> {
    let short = id.rsplit('/').next().unwrap_or(id);
    short.starts_with("claude-").then(|| if tokenrouter::adaptive(id) { claude_levels(short).0.iter().map(|e| e.to_string()).collect() } else { vec![] })
}
/// Whether this Claude model is in the installed claude's list as last read (`refresh_claude_models`) or the built-in one
/// (a newer one runs too, but without its effort levels). A dated id or a `[1m]` one is its model.
pub fn known_claude(model: &str) -> bool {
    let is = |id: &str| model.strip_prefix(id).is_some_and(|rest| rest.is_empty() || rest.starts_with('[')
        || rest.strip_prefix('-').is_some_and(|d| d.len() >= 8 && d.bytes().take(8).all(|b| b.is_ascii_digit())));
    let listed = claude_models_file().and_then(|f| read_claude_models(&f));
    CLAUDE.iter().any(|(id, _)| is(id)) || listed.is_some_and(|l| l.rows.iter().any(|(id, ..)| is(id)))
}

/// The model a session starts on when nobody picks one: Opus 5.6 (the user, 2026-12-23), and Opus 5.5 where the installed
/// claude's list, once read, lacks it (an older claude, an account it has not come to).
pub fn start_model() -> &'static str {
    start_model_in(claude_models_file().and_then(|f| read_claude_models(&f)).as_ref())
}

fn start_model_in(listed: Option<&ClaudeModels>) -> &'static str {
    if listed.is_none_or(|l| l.rows.iter().any(|(id, ..)| id == "claude-opus-5-6")) { "claude-opus-5-6" } else { "claude-opus-5-5" }
}

/// Whether nothing is known of this Claude model: not listed (`known_claude`), nor an older one of a listed family. Before
/// claude's list is read, a first run on Opus 5.5 was told that it is in no list.
pub fn new_claude(model: &str) -> bool {
    let version = |id: &str| -> Option<(String, Vec<u32>)> {
        let mut parts = id.strip_prefix("claude-")?.split(['-', '[']);
        Some((parts.next()?.to_string(), parts.map_while(|p| p.parse().ok().filter(|_| p.len() < 3)).collect()))
    };
    let Some((family, mine)) = version(model) else { return false };
    !known_claude(model) && !CLAUDE.iter().filter_map(|(id, _)| version(id)).any(|(f, v)| f == family && v > mine)
}

/// Claude's rows where the installed claude's own list was never read (`refresh_claude_models`): claude's own picker as of
/// 2.1.354 (2026-12-21). Until 0.7.0 these four were the only ones, and Opus and Sonnet 5.6 were missing on the day they
/// came out, though the claude underneath listed them (the user).
const CLAUDE: [(&str, &str); 4] =
    [("claude-opus-5-6", "Opus 5.6"), ("claude-sonnet-5-6", "Sonnet 5.6"), ("claude-haiku-5-5", "Haiku 5.5"), ("claude-fable-5-2", "Fable 5.2")];

/// The installed claude's models as `refresh_claude_models` keeps them in claude-models.json: the picker's rows (id, name,
/// effort levels), the older ones claude lists apart included.
#[derive(Debug, PartialEq)]
pub struct ClaudeModels {
    pub version: String,
    pub rows: Vec<ClaudeRow>,
}

/// A Claude model as the picker lists it: id, name, effort levels.
pub type ClaudeRow = (String, String, Vec<String>);

fn claude_models_file() -> Option<std::path::PathBuf> {
    // tests never read the user's own list
    if cfg!(test) { return None }
    crate::labels::dir().ok().map(|d| d.join("claude-models.json"))
}

fn read_claude_models(file: &Path) -> Option<ClaudeModels> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    let rows: Vec<ClaudeRow> = v["models"].as_array()?.iter().filter_map(|m| Some((m["id"].as_str()?.to_string(), m["label"].as_str()?.to_string(),
        m["efforts"].as_array().map(|e| e.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()))).collect();
    (!rows.is_empty()).then(|| ClaudeModels { version: v["version"].as_str().unwrap_or_default().to_string(), rows })
}

/// claude's `initialize` answer (`accounts::claude_init`) as the picker takes it: each model once by the id it runs ("default"
/// and "opus" are both claude-opus-5-6), in the picker's order (Opus, Sonnet, Haiku, Fable, then any other), then the older
/// ones claude lists apart ("overflow": Opus 5.5 to 4.6, Haiku 4.5, ...) in the same order, newest first as claude has them.
/// Until 2026-12-21 those were left out as claude's picker first shows them, and the user asked for all of claude's models.
/// Only plain ids (claude-, letters, digits, dashes). None: no model in it.
pub fn claude_list(init: &Value) -> Option<ClaudeModels> {
    let plain = |id: &str| id.starts_with("claude-") && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let mut rows: Vec<(bool, ClaudeRow)> = vec![];
    for m in init["models"].as_array()? {
        let Some(id) = m["resolvedModel"].as_str().or(m["value"].as_str()).filter(|id| plain(id)) else { continue };
        if rows.iter().any(|(_, (r, ..))| r == id) {
            continue;
        }
        // "default" comes first, named "Default (recommended)": the row takes the name its family's entry gives the same
        // model ("opus": Opus 5.6), else one from its id
        let label = init["models"].as_array()?.iter().find(|o| o["resolvedModel"] == id && o["value"] != "default")
            .and_then(|o| o["displayName"].as_str()).or(m["displayName"].as_str()).filter(|l| !l.is_empty() && !l.starts_with("Default"))
            .map_or_else(|| crate::ui::pretty_model(id), String::from);
        // the levels claude names; none where it says the model takes no effort, or says nothing of it for one before
        // adaptive thinking (Haiku 4.5 has neither field in 2.1.354)
        let efforts: Vec<String> = m["supportedEffortLevels"].as_array().into_iter().flatten().filter_map(|e| e.as_str().map(String::from)).collect();
        let efforts = if !efforts.is_empty() { efforts } else {
            match m["supportsEffort"].as_bool() {
                Some(true) => LEVELS.iter().map(|e| e.to_string()).collect(),
                Some(false) => vec![],
                None => claude_efforts(id).unwrap_or_default(),
            }
        };
        rows.push((m["overflow"] == true, (id.to_string(), label, efforts)));
    }
    let rank = |id: &str| ["opus", "sonnet", "haiku", "fable"].iter().position(|f| id.strip_prefix("claude-").is_some_and(|r| r.starts_with(f))).unwrap_or(4);
    rows.sort_by_key(|(older, (id, ..))| (*older, rank(id)));
    let rows: Vec<ClaudeRow> = rows.into_iter().map(|(_, r)| r).collect();
    (!rows.is_empty()).then(|| ClaudeModels { version: init["claude_code_version"].as_str().unwrap_or_default().to_string(), rows })
}

/// The picker's Claude rows: the installed claude's list as last read (claude-models.json in `dir`), else the built-in one.
fn claude_rows(dir: Option<&Path>) -> Vec<ClaudeRow> {
    dir.and_then(|d| read_claude_models(&d.join("claude-models.json"))).map(|l| l.rows)
        .unwrap_or_else(|| CLAUDE.iter().map(|(m, l)| (m.to_string(), l.to_string(), LEVELS.iter().map(|e| e.to_string()).collect())).collect())
}

/// Reads the installed claude's models again (`accounts::claude_init`, ~1 s of claude; callers run it off their thread)
/// when claude changed since the last read (`platform::install_mark`), or the read is older than `max_age` seconds (a
/// model can come to the same claude from Anthropic's side), and keeps them in claude-models.json. True when the rows
/// changed: the picker shows them again. A claude that cannot answer leaves the last list as it was.
pub fn refresh_claude_models(max_age: u64) -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    // one read at a time: the launch's and a picker's at once started claude twice
    static READING: AtomicBool = AtomicBool::new(false);
    if READING.swap(true, Ordering::SeqCst) {
        return false;
    }
    let changed = read_claude_models_again(max_age);
    READING.store(false, Ordering::SeqCst);
    changed
}

fn read_claude_models_again(max_age: u64) -> bool {
    let (Some(file), Some(mark)) = (claude_models_file(), crate::platform::install_mark("claude")) else { return false };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let kept: Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if kept["claude"] == mark.as_str() && now.saturating_sub(kept["at"].as_u64().unwrap_or(0)) < max_age {
        return false;
    }
    let Some(list) = crate::accounts::claude_init().and_then(|i| claude_list(&i)) else { return false };
    let was = read_claude_models(&file);
    let _ = file.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(&file, serde_json::json!({"claude": mark, "at": now, "version": list.version,
        "models": list.rows.iter().map(|(id, label, efforts)| serde_json::json!({"id": id, "label": label, "efforts": efforts})).collect::<Vec<_>>()}).to_string());
    was.is_none_or(|w| w.rows != list.rows)
}
/// A route checked longer ago than this is marked stale: provider prices move by the day (Sol's cheapest provider changed
/// within days, 2026-11-01).
const STALE_DAYS: u64 = 7;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Ready,
    /// The route's key variable is not set.
    NoKey,
    /// The provider is not on the trusted list: the code would go there.
    Untrusted,
    /// Usable, but no route was checked: SubRouter picks the provider (cache, price and quality unknown).
    Unchecked,
    /// The key is set, but SubRouter does not let it use this model (HTTP 403).
    NotOnKey,
}

/// The models a key may use, by its variable (SubRouter's /v1/models for that key); a key not in here is not checked.
pub type KeyModels = std::collections::HashMap<String, std::collections::HashSet<String>>;

#[derive(Clone, Debug)]
pub struct Choice {
    pub model: String,
    pub label: String,
    /// None: claude on the subscription. Some: the own loop on (provider URL, key variable, price "in,cached,out" per M).
    pub route: Option<(String, String, String)>,
    pub place: String,
    pub efforts: Vec<String>,
    pub price: String,
    pub note: String,
    pub stale: bool,
    pub state: State,
    /// Our bench's judge and its number of runs ("6.8 (308)"), Artificial Analysis' intelligence index ("32"); empty where
    /// unknown.
    pub bench: String,
    pub aa: String,
    /// The route's checked providers, each with a key of its own (bench/routes.py pin): one can be pinned in the picker.
    pub pins: Vec<Pin>,
}

#[derive(Clone, Debug)]
pub struct Pin {
    pub provider: String,
    pub key_env: String,
    /// Input and output, USD per M tokens.
    pub price: (f64, f64),
    pub state: State,
    /// Cached input, USD per M tokens, where the provider names it (else a tenth of input).
    pub cached: Option<f64>,
    /// The id that pins it on the same key, where a pin is a model id and not a key of its own: an Antseed seller is
    /// `<peerId>@<model>` on its gateway (antseed.com/skill.md). Empty: the key pins it (SubRouter's).
    pub model: String,
    /// What Antseed says of the seller (its gateway's /models); None for a SubRouter provider.
    pub seller: Option<Seller>,
}

/// An Antseed seller as its gateway reports it: trust score (0-100), success rate (0-1), median time to the first token,
/// health ("healthy", "degraded"...). None where it reports none. Not its tokens a second (antseed.rs `whole`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seller {
    pub peer: String,
    pub trust: Option<f64>,
    pub success: Option<f64>,
    pub first_token_ms: Option<u64>,
    pub health: String,
    pub window: Option<u64>,
}

impl Seller {
    /// In words, what is known: "98% success, 0.8 s first token, trust 81".
    pub fn said(&self) -> String {
        let parts = [
            self.window.map(|w| format!("{} context", crate::ui::human(w))),
            self.success.map(|s| format!("{}% success", (s * 100.0).round())),
            self.first_token_ms.map(|t| format!("{:.1} s first token", t as f64 / 1000.0)),
            self.trust.map(|t| format!("trust {}", t.round())),
            (!self.health.is_empty() && self.health != "healthy").then(|| self.health.clone()),
        ];
        parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
    }
}

/// An Antseed model id without its seller: `<peerId>@deepseek-v4.1-flash` is deepseek-v4.1-flash (a peer id is 40 hex
/// digits); any other id as it is.
pub fn unpinned(model: &str) -> &str {
    match model.split_once('@') {
        Some((peer, rest)) if peer.len() == 40 && peer.chars().all(|c| c.is_ascii_hexdigit()) => rest,
        _ => model,
    }
}

/// The pin (1..) of the row `c` whose model id is `model` (an Antseed seller's), for a session already pinned to it.
pub fn pin_of(c: &Choice, model: &str) -> Option<usize> {
    c.pins.iter().position(|p| !p.model.is_empty() && p.model == model).map(|i| i + 1)
}

/// The cached-input price is not in the provider list: a tenth of input, the usual discount.
/// TAZUNA_PRICE for a route: input, cached, output per million. Cached input is a tenth of input unless the route names
/// its own: Mistral bills DeepSeek 1017's at $0.007 against $0.30 (2.3%), GLM 5.3 Flash's at a fifth (2026-11-08).
fn route_price(input: f64, output: f64, cached: Option<f64>) -> String {
    format!("{input},{},{output}", cached.unwrap_or((input / 10.0 * 1e6).round() / 1e6))
}

/// The choice with its route pinned to its `i`-th checked provider (1..): that provider's key (or, for an Antseed seller,
/// its model id on the same key), price and state. 0: the route as it is, SubRouter or Antseed's gateway picking call by call.
pub fn pinned(c: &Choice, i: usize) -> Choice {
    let mut c = c.clone();
    let Some(p) = i.checked_sub(1).and_then(|i| c.pins.get(i)).cloned() else {
        if !c.pins.is_empty() {
            c.place.push_str(if c.pins[0].model.is_empty() { ", tab pins one" } else { ", tab pins a seller" });
        }
        return c;
    };
    if let Some(r) = c.route.as_mut() {
        r.1 = p.key_env.clone();
        r.2 = route_price(p.price.0, p.price.1, p.cached);
    }
    c.label = format!("{} ({})", c.label, p.provider);
    c.price = if p.price == (0.0, 0.0) { "free".into() } else { price_text(p.price.0, p.price.1, p.cached) };
    c.state = p.state;
    match &p.seller {
        Some(s) => {
            c.model = p.model.clone();
            let said = s.said();
            c.place = format!("Antseed, {} only ({}{}pinned; tab: next)", p.provider, said, if said.is_empty() { "" } else { "; " });
        }
        None => c.place = format!("SubRouter, {} only (pinned; tab: next)", p.provider),
    }
    c
}

/// Artificial Analysis' slug for a model name: lower case, dots as dashes.
fn slug(model: &str) -> String {
    model.to_lowercase().replace('.', "-")
}

fn scores(file: &Value, model: &str) -> (String, String) {
    let bench = file["bench"][model]["judge"].as_f64().map(|j| format!("{j:.1} ({})", file["bench"][model]["runs"].as_u64().unwrap_or(0)));
    (bench.unwrap_or_default(), file["aa"][slug(model)].as_f64().map(|a| format!("{a:.0}")).unwrap_or_default())
}

/// A price per M tokens in three significant digits, without the dollar sign: 0.01296 is 0.013, 1.17647 is 1.18.
pub(crate) fn per_m(x: f64) -> String {
    if x <= 0.0 {
        return "0".into();
    }
    let s = format!("{x:.*}", (2 - x.log10().floor() as i32).max(0) as usize);
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// Before a price that is the lowest of several providers', where the gateway picks which one answers.
pub const FROM: &str = "from ";
/// The price column of a router whose calls cost what the model it picks costs (OpenRouter lists those at -1).
pub const VARIES: &str = "varies";

/// The price column's text, USD per M: "input / cached input / output", "–" for a cached price the list does not state
/// (the route still counts a tenth of input then: `route_price`). Agents send mostly cached input, so a seller's cache
/// discount can matter more than its input price (the user, 2026-12-20).
fn price_text(input: f64, output: f64, cached: Option<f64>) -> String {
    format!("{} / {} / {}", per_m(input), cached.map_or("–".into(), per_m), per_m(output))
}

/// The list built into tazuna (bench/routes.py ship): what a user gets when there is no routes.json from our bench. The
/// checked SubRouter routes without key names (2026-11-06: the user's one SubRouter key, which carries each model's
/// providers, `tazuna subrouter`), the routes on public providers with that provider's usual key variable (Mistral), and
/// every SubRouter model the picker lists (0.1.77: until then a new install listed 4 SubRouter models and no Mistral, the
/// bench's machines 34 rows).
const SHIPPED: &str = include_str!("routes.json");

/// SubRouter's public price list (/api/pricing) as the catalog routes.json carries: per model its cheapest provider's
/// input and output price, the provider count, "chat" for a model that answers chat requests (by the endpoint types it
/// lists: no image, video, speech or embedding endpoint), and whether it takes Anthropic's Messages (the wire a `claude-`
/// id goes on). None for an empty or unreadable list. Only providers that state a price per token count: one that bills by
/// the call or by a formula ("tiered_expr") is listed at 0, and one such among 31 made DeepSeek V4.1 Flash read "free",
/// with no question before it and nothing against the spend cap (review 33: four DeepSeek rows). A model none of
/// whose providers states one is left out, as the engine refuses a model without a price; free providers beside paid ones
/// don't count either, since SubRouter picks which one answers.
fn subrouter_catalog(list: &Value) -> Option<Value> {
    const NOT_CHAT: [&str; 6] = ["openai-video", "image-generation", "image-edit", "audio-speech", "embeddings", "gemini-embedding"];
    let mut out = serde_json::Map::new();
    for m in list["data"].as_array()? {
        let (Some(name), Some(ps)) = (m["model_name"].as_str(), m["provider_prices"].as_array()) else { continue };
        let per_m = |p: &Value| Some((p["input_price"].as_f64()?, p["output_price"].as_f64()?));
        let paid: Vec<(f64, f64)> = ps.iter().filter_map(per_m).filter(|p| p.0 > 0.0 || p.1 > 0.0).collect();
        let free = |p: &Value| per_m(p) == Some((0.0, 0.0)) && p["is_per_call"] != true && matches!(p["billing_mode"].as_str(), None | Some("ratio"));
        if paid.is_empty() && !ps.iter().any(free) {
            continue;
        }
        let low = |f: fn(&(f64, f64)) -> f64| paid.iter().map(f).reduce(f64::min).unwrap_or(0.0);
        let types: Vec<&str> = m["supported_endpoint_types"].as_array().into_iter().flatten().filter_map(|t| t.as_str()).collect();
        let chat = types.iter().any(|t| ["openai", "anthropic"].contains(t)) && !types.iter().any(|t| NOT_CHAT.contains(t));
        out.insert(name.to_string(), serde_json::json!({"price": [low(|p| p.0), low(|p| p.1)], "providers": ps.len(),
                                                       "category": if chat { "chat" } else { "other" }, "messages": types.contains(&"anthropic")}));
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// The bench's routes.json, else the built-in list; true for the built-in one.
fn routes_file(routes: &Path) -> (Value, bool) {
    match std::fs::read_to_string(routes).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        Some(v) => (v, false),
        None => (serde_json::from_str(SHIPPED).unwrap_or_default(), true),
    }
}

/// The models SubRouter lets the key in `var` use: its /v1/models follows the key's model limits (a key limited to 18
/// models listed only those and answered 403 for another, 2026-11-08). None when the key is unset or SubRouter does not
/// answer.
pub fn key_models(var: &str) -> Option<std::collections::HashSet<String>> {
    let key = key(var)?;
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(15))).build().into();
    let mut r = http.get("https://subrouter.ai/v1/models").header("Authorization", format!("Bearer {}", key.trim())).call().ok()?;
    let d: Value = serde_json::from_str(&r.body_mut().read_to_string().ok()?).ok()?;
    let ms: std::collections::HashSet<String> = d["data"].as_array()?.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect();
    (!ms.is_empty()).then_some(ms)
}

/// A label's last part in parentheses: "gpt-6.1-sol (kriora)" is ("gpt-6.1-sol", "kriora"), a second route's
/// "deepseek-v4.1-flash-1017 (fast)" ("deepseek-v4.1-flash-1017", "fast").
pub fn label_tail(label: &str) -> Option<(&str, &str)> {
    label.strip_suffix(')')?.rsplit_once(" (")
}

/// The provider a row belongs to in `/model`'s first level (OMP-style: providers, then their models): Claude for the
/// subscription, else the route's host by its name.
pub fn provider_of(c: &Choice) -> String {
    if c.route.as_ref().is_some_and(|r| model_servers::is_key(&r.1)) {
        return c.place.clone();
    }
    if on_omniroute(c) {
        return "OmniRoute".into();
    }
    if let Some(l) = c.route.as_ref().and_then(|r| LOCAL.iter().find(|l| l.1 == r.0)) {
        return l.0.into();
    }
    if let Some(l) = login_of(c) {
        return l.name.into();
    }
    match c.route.as_ref() {
        None => "Claude".into(),
        // a machine of the user's (an address, not a name): the route's own name for it ("qwen3.8-flash-next@pc": pc)
        Some(r) if matches!(host_of(&r.0), "localhost") || host_of(&r.0).parse::<std::net::IpAddr>().is_ok() => {
            label_tail(&c.label).map_or(host_of(&r.0).to_string(), |(_, n)| n.to_string())
        }
        Some(r) => provider_name(&r.0, &r.1),
    }
}

/// A provider by its API's address and key variable: "SubRouter" for https://subrouter.ai/v1 (the run log records it since
/// 0.1.182, so the usage page can say where an API run ran), "MiniMax Plan" for MiniMax's URL with the plan's key (the URL
/// alone named it "MiniMax", and Fire Pass "Fireworks").
pub fn provider_name(url: &str, var: &str) -> String {
    if model_servers::is_key(var) {
        return model_servers::get(var).filter(|s| s.url == url).map_or_else(|| host_of(url).to_string(), |s| s.label());
    }
    if url == OMNIROUTE {
        return "OmniRoute".into();
    }
    let url = url.trim_end_matches('/');
    if let Some(l) = LOCAL.iter().find(|l| l.1 == url) {
        return l.0.into();
    }
    // the provider whose API and key these are, else whose host it is
    login_at(url, var).or_else(|| LOGINS.iter().find(|l| l.host() == host_of(url)))
        .map_or_else(|| host_of(url).to_string(), |l| l.name.to_string())
}

/// A provider's name for a sentence about it ("OpenRouter refused the key"), a model server's as it was given. None where
/// there is only an address: the sentence says "the provider" then.
pub fn said_name(url: &str, var: &str) -> Option<String> {
    if model_servers::is_key(var) {
        return model_servers::get(var).filter(|s| s.url == url).map(|s| s.name).filter(|n| !n.is_empty());
    }
    Some(provider_name(url, var)).filter(|n| n != host_of(url))
}

/// `/model`'s providers in their order (Claude, SubRouter, Mortera, Mistral, then the rest as they come), each with its
/// rows' indices.
pub fn providers(cs: &[Choice]) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = vec![];
    for (i, c) in cs.iter().enumerate() {
        let p = provider_of(c);
        match out.iter_mut().find(|(n, _)| *n == p) {
            Some((_, v)) => v.push(i),
            None => out.push((p, vec![i])),
        }
    }
    let rank = |n: &str| ["Claude", "SubRouter", "Mortera", "Mistral", "Mistral Vibe", "OpenRouter", "Kenari", "Cheaper Inference", "OmniRoute"].iter().position(|x| *x == n).unwrap_or(9);
    // some 70 since 0.1.196: Claude, the ones with a key (or on this machine), then the rest, each part in that order
    let keyless = |is: &[usize]| is.iter().all(|&i| cs[i].state == State::NoKey);
    out.sort_by_key(|(n, is)| (rank(n) > 0, keyless(is), rank(n)));
    out
}

/// A Claude row when the claude CLI is not signed in (`catalog`).
pub const CLAUDE_SIGNED_OUT: &str = "not signed in: run `claude auth login` in a terminal";
/// Claude's rows without the claude CLI, and a message that could not start it (design review 13).
pub const CLAUDE_NOT_INSTALLED: &str = "claude not installed: Claude Code is at https://claude.com/claude-code";
pub const CLAUDE_MISSING: &str = "Claude Code (the `claude` command) is not installed or not on PATH. Install it from \
    https://claude.com/claude-code, or pick another model with /model.";

/// Why a row cannot be picked as it is, in words that say what to do; None when it can.
pub fn why_not(c: &Choice) -> Option<String> {
    let Some((url, var, _)) = c.route.as_ref() else {
        return (c.state == State::NoKey).then(|| if crate::accounts::claude_installed() { CLAUDE_SIGNED_OUT } else { CLAUDE_NOT_INSTALLED }.to_string());
    };
    let host = seen_by(url);
    match c.state {
        State::NoKey if host == "subrouter.ai" => Some(format!("no SubRouter key. Two ways: `tazuna subrouter --manage` makes \
            one in your account with tested providers for each model (needs your account's access token); or bring your own \
            key: /login, or set {var} (its provider settings decide: a model without a list on it can land on any \
            provider)")),
        State::NoKey if let Some(l) = login_of(c).filter(|l| !l.sign_in().is_empty()) => crate::oauth::why_not(l).or_else(|| Some(format!("not signed in: /login signs in to {}", l.name))),
        State::NoKey if MISTRAL_PAIR.contains(&var.as_str()) && mistral_unsure() == Some(MistralUnsure::Pair) => Some(format!("the same key is \
            saved for Mistral and Mistral Vibe, and tazuna cannot tell whether it bills per token or the Vibe plan: /login, {}, enter keeps \
            it there", provider_of(c))),
        State::NoKey if var == MISTRAL_PAIR[1] && mistral_unsure() == Some(MistralUnsure::OldVibe) => Some("the key saved for both Mistral and \
            Mistral Vibe before is kept for Mistral Vibe until you say it is a Vibe key: /login, Mistral Vibe, enter keeps it, delete removes it".into()),
        State::NoKey => Some(format!("no key: /login, or set the environment variable {var} before starting tazuna{}", match var.as_str() {
            "MISTRAL_API_KEY" => " (a Mistral API key; a Vibe key goes under Mistral Vibe)",
            "MISTRAL_VIBE_API_KEY" => " (the Vibe API key at chat.mistral.ai/code/extensions, under Advanced >)",
            _ => "",
        })),
        State::Untrusted => {
            let hosts = std::iter::once(host.to_string()).chain(gateway_host(url)).collect::<Vec<_>>();
            Some(format!("not trusted: the code would go to {}; /login allows it, or add the line{} {} to {}", hosts.join(" and "),
                if hosts.len() > 1 { "s" } else { "" }, hosts.join(" and "), crate::platform::home().unwrap_or_default().join(".config/tazuna/trusted-providers").display()))
        }
        State::NotOnKey => Some(format!("not on your key: SubRouter does not let {var} use {} (the key's models: \
            https://subrouter.ai/console/keys)", c.model)),
        State::Ready | State::Unchecked => None,
    }
}

/// Who a turn on this API is paid to, for its receipt: the provider's name, or None where a turn pays nobody per token (a
/// machine of the user's, or OmniRoute's accounts, which are subscriptions). Antseed's gateway is on this machine, but each
/// call pays its seller.
pub fn paid_to(url: &str, var: &str) -> Option<String> {
    let antseed = is_antseed(url);
    (url != OMNIROUTE && !model_servers::is_key(var) && (antseed || subrouter_base(url).is_some() || !own_machine(host_of(url)))).then(|| provider_name(url, var))
}

/// Who sees the code a call to `url` sends, as the trusted list names it: the provider's `sees` where a gateway on this
/// machine sends it on (Antseed: "antseed.com"), else the URL's host. A gateway elsewhere sees it too: `gateway_host`.
pub fn seen_by(url: &str) -> &str {
    let at = listed(url);
    LOGINS.iter().find(|l| l.url == at && !l.sees.is_empty()).map_or_else(|| host_of(url), |l| l.sees)
}

/// The own loop on a plan's key (Mistral Vibe, Kimi Code, the coding plans): nothing billed per token; its calls are
/// priced at the route's reference price, as plan money like a Claude plan run's (the user, 2026-11-25).
pub fn on_plan(url: &str, var: &str) -> bool {
    !model_servers::is_key(var) && login_at(url, var).is_some_and(|l| l.plan)
}

/// The variables that, set where claude runs, bill its runs elsewhere than the Claude plan: tazuna writes the ones it sees
/// set into claude's init (`tazuna_env`, the names alone) for `claude_payer`.
pub const CLAUDE_BILLING_ENV: [&str; 5] = ["CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_API_KEY"];

/// Whether a claude run is on the Claude plan, and who is paid when it is not (None: not known): from its init's
/// `apiKeySource` ("none": the subscription's login) and which of CLAUDE_BILLING_ENV are `set` where it runs. The plan only
/// when nothing says otherwise: "none" read as the plan under Bedrock, Vertex or a gateway too, and an API key's run counted
/// as plan in the header and the run log (design review 12). The session (receipt, header) and the run log (usage and start
/// pages) ask this alone.
#[inline(never)]
pub fn claude_payer(key_source: Option<&str>, set: impl Fn(&str) -> bool) -> (bool, Option<&'static str>) {
    if set("CLAUDE_CODE_USE_BEDROCK") {
        (false, Some("Bedrock"))
    } else if set("CLAUDE_CODE_USE_VERTEX") {
        (false, Some("Vertex"))
    } else if set("ANTHROPIC_BASE_URL") || set("ANTHROPIC_AUTH_TOKEN") {
        (false, None)
    } else if key_source.map_or(set("ANTHROPIC_API_KEY"), |k| !k.is_empty() && k != "none") {
        (false, Some("Anthropic API"))
    } else {
        (true, None)
    }
}

/// A host that is the user's own: this machine, one on their network (a private, link-local or carrier-shared address,
/// IPv6's too; a `.local`, `.lan` or `.internal` name, a Tailscale one; a name without a dot), so a turn there pays nobody.
/// It named `gpu-box.local` and `[` (of `[::1]`) as providers (design review 11), and `gpu.tail1234.ts.net` (12).
pub(crate) fn own_machine(host: &str) -> bool {
    use std::net::IpAddr;
    let h = host.to_ascii_lowercase();
    let v4 = |a: std::net::Ipv4Addr| a.is_loopback() || a.is_private() || a.is_link_local() || a.is_unspecified() || (a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64);
    match h.parse::<IpAddr>() {
        Ok(IpAddr::V4(a)) => v4(a),
        Ok(IpAddr::V6(a)) => a.is_loopback() || a.is_unspecified() || a.segments()[0] & 0xfe00 == 0xfc00 || a.segments()[0] & 0xffc0 == 0xfe80 || a.to_ipv4_mapped().is_some_and(v4),
        Err(_) => !h.contains('.') || [".local", ".lan", ".internal", ".localhost", ".home.arpa", ".ts.net"].iter().any(|s| h.ends_with(s)),
    }
}

/// A URL's host: without the scheme, a user name, the port and the path; an IPv6 address without its brackets.
pub(crate) fn host_of(url: &str) -> &str {
    let rest = url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or_default();
    let rest = rest.rsplit('@').next().unwrap_or(rest);
    match rest.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => rest.split(':').next().unwrap_or_default(),
    }
}

/// Claude's models, then the checked routes, then the unchecked SubRouter models that have a public score; `trusted` says
/// whether a provider host may see the code, `keys` which models a key may use.
pub fn catalog(routes: &Path, trusted: impl Fn(&str) -> bool, keys: &KeyModels, now: u64) -> Vec<Choice> {
    reading_once(|| {
        SAVED.set(Some(saved_keys()));
        let out = catalog_rows(routes, trusted, keys, now);
        SAVED.set(None);
        out
    })
}

thread_local! {
    /// The small settings files a catalog and its rows ask about, read once for all of them while `reading_once` runs:
    /// the trusted providers, keys.json, the managed key, a sign-in's tokens. Some 3,000 rows each read them again: a
    /// model pick took 0.6 s and the window's list 1.2 s on a Windows PC, where every file open is scanned (2026-12-22).
    static ONCE: std::cell::RefCell<Option<Once>> = const { std::cell::RefCell::new(None) };
}

/// What `reading_once` has read: the files' text, and those read as JSON parsed (a sign-in's record holds its whole model
/// list, and each of its rows asked whether it is signed in: parsed again per row, 0.4 s a catalog).
#[derive(Default)]
struct Once {
    text: std::collections::HashMap<std::path::PathBuf, Option<String>>,
    json: std::collections::HashMap<std::path::PathBuf, std::rc::Rc<Value>>,
    /// `antseed_url`: each row asks it (`listed`) a few times, and each time looked at the environment and keys.json's date
    antseed: Option<String>,
}

/// `f` with each settings file (`read_settings`) read at most once. Only around reading: what `f` writes, it would not
/// read back.
pub fn reading_once<T>(f: impl FnOnce() -> T) -> T {
    struct Done(bool);
    impl Drop for Done {
        fn drop(&mut self) {
            if self.0 {
                ONCE.set(None);
            }
        }
    }
    let _done = Done(ONCE.with_borrow_mut(|m| m.is_none() && { *m = Some(Once::default()); true }));
    f()
}

/// A settings file's text (None: not there or unreadable), once per `reading_once`.
pub fn read_settings(p: &Path) -> Option<String> {
    ONCE.with_borrow_mut(|m| match m {
        Some(m) => m.text.entry(p.to_path_buf()).or_insert_with(|| std::fs::read_to_string(p).ok()).clone(),
        None => std::fs::read_to_string(p).ok(),
    })
}

/// A settings file read as JSON, leniently (missing or broken: `{}`), parsed once per `reading_once`. For reading only.
pub fn read_settings_json(p: &Path) -> std::rc::Rc<Value> {
    let parse = || std::rc::Rc::new(read_settings(p).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({})));
    if let Some(v) = ONCE.with_borrow(|m| m.as_ref().and_then(|m| m.json.get(p).cloned())) {
        return v;
    }
    let v = parse();
    ONCE.with_borrow_mut(|m| if let Some(m) = m { m.json.insert(p.to_path_buf(), v.clone()); });
    v
}

fn catalog_rows(routes: &Path, trusted: impl Fn(&str) -> bool, keys: &KeyModels, now: u64) -> Vec<Choice> {
    let (mut file, builtin) = routes_file(routes);
    // SubRouter's live price list, when tazuna has fetched it, over the copy from the release or the bench
    if let Some(c) = routes.parent().and_then(|d| std::fs::read_to_string(d.join("subrouter-pricing.json")).ok())
        .and_then(|t| subrouter_catalog(&serde_json::from_str(&t).unwrap_or_default())) {
        file["catalog"] = c;
    }
    let on_key = |var: &str, model: &str| keys.get(var).is_none_or(|ms| ms.contains(model));
    // who chose the providers behind SUBROUTER_API_KEY: tazuna (its managed key) or the user (their own key)
    let key_note = if key_is_managed() {
        "on tazuna's managed key"
    } else {
        "your own key decides the providers: tazuna subrouter --apply pins these on it, --manage makes a key with them"
    };
    // claude not installed, or installed and not signed in: its rows as a sign-in's are when signed out (why_not says what
    // to do)
    let claude = if !crate::accounts::claude_installed() || crate::accounts::claude_logged_in() == Some(false) { State::NoKey } else { State::Ready };
    // the installed claude's own models (`refresh_claude_models`), else the built-in four
    let mut out: Vec<Choice> = claude_rows(routes.parent()).into_iter().map(|(m, l, efforts)| Choice {
        bench: scores(&file, &m).0,
        aa: scores(&file, &m).1,
        model: m,
        label: l,
        route: None,
        place: "Claude subscription".into(),
        efforts,
        price: "plan".into(),
        note: String::new(),
        stale: false,
        state: claude,
        pins: vec![],
    }).collect();
    if let Some(dir) = routes.parent() {
        for server in model_servers::saved(dir) {
            let route = Some((server.url.clone(), model_servers::key_var(&server.url), "0,0,0".into()));
            let place = server.label();
            out.extend(server.models.iter().map(|id| Choice {
                label: id.clone(), model: id.clone(), route: route.clone(), place: place.clone(), efforts: server.effort_choices(id),
                price: "server".into(), note: "Saved model server; billing and availability are not monitored".into(),
                stale: false, state: State::Ready, bench: String::new(), aa: String::new(), pins: vec![],
            }));
        }
    }
    let mut rs: Vec<(&String, &Value)> = file["routes"].as_object().map(|o| o.iter().collect()).unwrap_or_default();
    rs.sort_by_key(|(m, _)| m.to_string());
    for (name, r) in rs {
        let Some(url) = r["url"].as_str() else { continue };
        let host = host_of(url);
        // a built-in SubRouter route names no key: the user's one SubRouter key, which carries the providers if they set them
        let shipped = builtin && host == "subrouter.ai";
        let Some(var) = r["key_env"].as_str().or((host == "subrouter.ai").then_some("SUBROUTER_API_KEY")) else { continue };
        // a second route for one model ("deepseek-v4.1-flash-1017@fast": another provider set) names its model
        let model = r["model"].as_str().map(String::from).unwrap_or_else(|| name.clone());
        let label = name.split_once('@').map_or(name.clone(), |(m, v)| format!("{m} ({v})"));
        let (input, output) = (r["price"][0].as_f64().unwrap_or(0.0), r["price"][1].as_f64().unwrap_or(0.0));
        let days = now.saturating_sub(r["vetted_at"].as_u64().unwrap_or(0)) / 86_400;
        let providers: Vec<&str> = r["providers"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        // the picker offers only the levels that differ (a user saw "medium" and "xhigh" for DeepSeek, which acts at
        // either as at high, 2026-11-06); a route that lists none ignores the effort
        let distinct: Vec<&str> = r["efforts"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let levels = if distinct.is_empty() { "effort is ignored" } else { "" };
        let state_of = |var: &str| if key(var).is_none() {
            State::NoKey
        } else if !trusted(host) {
            State::Untrusted
        } else if !on_key(var, &model) {
            State::NotOnKey
        } else {
            State::Ready
        };
        let state = state_of(var);
        // a route on a plan's key (Mistral Vibe): the plan pays, so "plan" and nothing against the $1 cap; its route keeps
        // the listed price as a reference, so a run shows what it would have cost at API prices (the user, 2026-11-25)
        let plan = on_plan(url, var);
        let mut pins: Vec<Pin> = r["pinned"].as_object().into_iter().flatten().filter_map(|(g, p)| Some(Pin {
            provider: g.clone(),
            key_env: p["key_env"].as_str()?.to_string(),
            price: (p["price"][0].as_f64()?, p["price"][1].as_f64()?),
            state: state_of(p["key_env"].as_str()?),
            cached: None,
            model: String::new(),
            seller: None,
        })).collect();
        pins.sort_by(|a, b| a.price.0.total_cmp(&b.price.0).then(a.provider.cmp(&b.provider)));
        out.push(Choice {
            model,
            label,
            route: Some((url.to_string(), var.to_string(), route_price(input, output, r["price"][2].as_f64()))),
            // another host (Mistral's API on a Vibe-plan key, 2026-11-07) is named by its host, not as SubRouter
            place: if host != "subrouter.ai" { host.to_string() } else if providers.is_empty() { "SubRouter".into() } else { format!("SubRouter ({})", providers.join(", ")) },
            // only the levels that differ (DeepSeek: off, high, max); a route that names none offers them all
            efforts: if distinct.is_empty() { LEVELS.iter().map(|e| e.to_string()).collect() } else { distinct.iter().map(|e| e.to_string()).collect() },
            price: if plan { "plan".into() } else { price_text(input, output, r["price"][2].as_f64()) },
            // a route added without our checks (Mortera's models, 2026-11-09) says so instead of a cache share and a date
            note: if r["unchecked"] == true {
                format!("not checked yet: prices from {}'s list; effort levels, cache and quality not measured", r["via"].as_str().unwrap_or(host))
            } else {
                let checked = match days {
                    0 => "today".to_string(),
                    1 => "yesterday".to_string(),
                    d => format!("{d} days ago"),
                };
                crate::ui::said_together([format!("cached {}%", r["cached"].as_u64().unwrap_or(0)).as_str(), &format!("checked {checked}"), levels, if shipped { key_note } else { "" }])
            },
            // the built-in list is as old as the release, and `tazuna upgrade` renews it
            stale: days > STALE_DAYS && !builtin,
            state,
            bench: scores(&file, r["model"].as_str().unwrap_or(name)).0,
            aa: scores(&file, r["model"].as_str().unwrap_or(name)).1,
            pins,
        });
    }
    // Mistral Vibe: Mistral's models again on the Vibe plan's key (Mistral names no model its plans leave out), "plan" in
    // place of the price, the API route's price kept as the reference; a user's own route of a model on that key stands
    // instead of its copy
    let vibe = LOGINS.iter().find(|l| l.vars == [MISTRAL_PAIR[1]]).expect("Mistral Vibe is a provider");
    let copies: Vec<Choice> = out.iter().filter(|c| c.route.as_ref().is_some_and(|r| r.1 == MISTRAL_PAIR[0] && r.0.trim_end_matches('/') == vibe.url))
        .filter(|c| !out.iter().any(|o| o.model == c.model && o.route.as_ref().is_some_and(|r| r.1 == MISTRAL_PAIR[1])))
        .map(|c| Choice { route: c.route.clone().map(|r| (vibe.url.to_string(), MISTRAL_PAIR[1].to_string(), r.2)), price: "plan".into(),
            state: if key(MISTRAL_PAIR[1]).is_none() { State::NoKey } else if !trusted(vibe.host()) { State::Untrusted } else { State::Ready },
            pins: vec![], ..c.clone() }).collect();
    out.extend(copies);
    // Mortera's own list (2026-11-09): every model that answers in text, from the copy `refresh_mortera` keeps
    // beside the routes file: the data folder in use, a test's own folder in tests
    if let Some(list) = routes.parent().and_then(|d| std::fs::read_to_string(d.join("mortera-models.json")).ok()) {
        out.extend(mortera_choices(&serde_json::from_str(&list).unwrap_or_default(), &file, &trusted));
    } else if key("MORTERA_API_KEY").is_none() {
        // no key, so no list yet: one greyed row, so Mortera is in /model with what it needs (it vanished on a PC whose
        // shell had no MORTERA_API_KEY, 2026-11-09)
        out.push(Choice {
            model: "mortera".into(),
            label: "Mortera's models".into(),
            route: Some(("https://mortera.cloud/v1".into(), "MORTERA_API_KEY".into(), "0,0,0".into())),
            place: "Mortera".into(),
            efforts: vec![],
            price: String::new(),
            note: "tazuna loads Mortera's model list at start once MORTERA_API_KEY is set".into(),
            stale: false,
            state: State::NoKey,
            bench: String::new(),
            aa: String::new(),
            pins: vec![],
        });
    }
    // OpenRouter's list (2026-11-11), from the copy `refresh_openrouter` keeps beside the routes file
    if let Some(list) = routes.parent().and_then(|d| std::fs::read_to_string(d.join("openrouter-models.json")).ok()) {
        out.extend(openrouter_choices(&serde_json::from_str(&list).unwrap_or_default(), &file, &trusted));
    }
    // kenari's list (2026-11-11), the same way (`refresh_kenari`)
    if let Some(list) = routes.parent().and_then(|d| std::fs::read_to_string(d.join("kenari-models.json")).ok()) {
        out.extend(kenari_choices(&serde_json::from_str(&list).unwrap_or_default(), &file, &trusted));
    }
    // CheaperInference's list (2026-11-16), kept like Mortera's (it needs the key)
    if let Some(list) = routes.parent().and_then(|d| std::fs::read_to_string(d.join("cheaperinference-models.json")).ok()) {
        out.extend(cheaper_choices(&serde_json::from_str(&list).unwrap_or_default(), &file, &trusted));
    }
    // OmniRoute's, on this machine (2026-11-17), the same way
    if let Some(list) = routes.parent().and_then(|d| std::fs::read_to_string(d.join("omniroute-models.json")).ok()) {
        out.extend(omniroute_choices(&serde_json::from_str(&list).unwrap_or_default(), &file, &trusted));
    }
    // every other SubRouter model with a public score (the list also holds image and video models), best first. One model
    // once: SubRouter lists some under two or three spellings ("claude-opus-5.5" and "anthropic/claude-opus-5.5" beside
    // "claude-opus-5-5", "DeepSeek-V4-Flash-0731" beside "deepseek-v4-flash-0731"); the lower-case, unprefixed spelling stays.
    // A model on another provider (Mortera, Mistral) or on the subscription does not hide SubRouter's own row for it: its
    // Claude is a SubRouter row since 2026-11-30 (the user), placed as SubRouter's (until then a pick of the copy could be
    // taken for the plan's, and ran Opus through SubRouter: a 403 on a key without it, 2026-11-08)
    let one = |m: &str| slug(m.strip_prefix("anthropic/").unwrap_or(m));
    let mut seen: std::collections::HashSet<String> =
        out.iter().filter(|c| c.route.as_ref().is_some_and(|r| host_of(&r.0) == "subrouter.ai")).map(|c| one(&c.model)).collect();
    // every chat model, by SubRouter's own category (image, video, audio and embedding models stay out), those with a
    // public score first; a list from before categories (no "category") keeps only the scored ones. Until 0.1.117 only the
    // scored ones were listed: about 20 of SubRouter's 311 chat models (2026-11-12)
    let mut rest: Vec<(f64, &String, &Value)> = file["catalog"].as_object().into_iter().flatten()
        .filter_map(|(m, c)| {
            let aa = file["aa"][slug(m)].as_f64();
            (c["category"] == "chat" || aa.is_some()).then_some((aa.unwrap_or(f64::NEG_INFINITY), m, c))
        }).collect();
    rest.sort_by(|a, b| b.0.total_cmp(&a.0).then((*a.1 != a.1.to_lowercase()).cmp(&(*b.1 != b.1.to_lowercase())))
        .then(a.1.starts_with("anthropic/").cmp(&b.1.starts_with("anthropic/"))).then(a.1.cmp(b.1)));
    // a `claude-` id goes on Messages (engine.rs): not one SubRouter serves only on Chat Completions
    rest.retain(|(_, m, c)| !(m.starts_with("claude-") && c["messages"] == false) && seen.insert(one(m)));
    let key = "SUBROUTER_API_KEY";
    for (_, model, c) in rest {
        let (input, output) = (c["price"][0].as_f64().unwrap_or(0.0), c["price"][1].as_f64().unwrap_or(0.0));
        // several providers, any of which may answer: the lowest price is where theirs start, not what a call costs
        let from = if c["providers"].as_u64().unwrap_or(0) > 1 && (input > 0.0 || output > 0.0) { FROM } else { "" };
        out.push(Choice {
            model: model.clone(),
            label: model.clone(),
            route: Some(("https://subrouter.ai/v1".into(), key.into(), route_price(input, output, None))),
            place: format!("SubRouter, {} providers", c["providers"].as_u64().unwrap_or(0)),
            efforts: claude_efforts(model).unwrap_or_else(|| LEVELS.iter().map(|e| e.to_string()).collect()),
            price: format!("{from}{}", price_text(input, output, None)),
            note: "unchecked: SubRouter picks the provider (the price is the cheapest one's)".into(),
            stale: false,
            state: if self::key(key).is_none() {
                State::NoKey
            } else if !trusted("subrouter.ai") {
                State::Untrusted
            } else if !on_key(key, model) {
                State::NotOnKey
            } else {
                State::Unchecked
            },
            bench: scores(&file, model).0,
            aa: scores(&file, model).1,
            pins: vec![],
        });
    }
    // the providers OMP lists (2026-11-22): models.dev's catalog for most (the data folder's copy, else the built-in one),
    // their own /models for a few, then the servers found on this machine at start
    let dir = routes.parent();
    let md = modelsdev_tsv(dir);
    out.extend(modelsdev_choices(&md, &file, &trusted));
    // Antseed's (2026-12-18), from the trimmed copy `refresh_antseed` keeps: its ids matched to models.dev's. Without a key
    // nothing, as OmniRoute's: a gateway on this machine is set up there first (/login names it)
    if let Some(list) = dir.and_then(|d| std::fs::read_to_string(d.join(ANTSEED_FILE)).ok()) {
        out.extend(antseed_choices(&serde_json::from_str(&list).unwrap_or_default(), &md, &file, &trusted));
    }
    for l in LOGINS.iter().filter(|l| l.source == Source::List) {
        match dir.and_then(|d| std::fs::read_to_string(d.join(list_file(l))).ok()) {
            Some(list) => {
                let list = serde_json::from_str(&list).unwrap_or_default();
                if l.url == tokenrouter::URL {
                    out.extend(tokenrouter::choices(l, &list, &md, &file, &trusted));
                } else {
                    out.extend(list_choices(l, &list, &md, &file, &trusted));
                }
            }
            // no key, so no list: one greyed row, so the provider is in /model with what it needs (as Mortera's)
            None if l.vars.iter().all(|v| self::key(v).is_none()) => out.push(Choice { model: list_file(l).trim_end_matches(".json").to_string(),
                label: format!("{}'s models", l.name), note: format!("tazuna loads {}'s model list at start once {} is set", l.name, l.vars[0]),
                ..login_row(l, "", None, vec![], &file, &trusted) }),
            None => {}
        }
    }
    // the sign-ins' models, as their records keep them (oauth.rs); before a sign-in one greyed row, as a keyed list's
    for l in LOGINS.iter().filter(|l| !l.sign_in().is_empty()) {
        // not signed in, ChatGPT's plan use declined, or no list yet: one greyed row that says which
        if let Some(why) = crate::oauth::why_not(l) {
            out.push(Choice { model: format!("{}-models", l.sign_in()), label: format!("{}'s models", l.name), note: crate::ui::said_together([l.note, why.as_str()]),
                state: State::NoKey, ..login_row(l, "", None, vec![], &file, &trusted) });
            continue;
        }
        let now = crate::mcpc::now();
        for m in crate::oauth::models(l) {
            let Some(id) = m["id"].as_str() else { continue };
            // OpenAI's Responses take an effort; Copilot's Chat Completions do not (omp: no reasoning fields there)
            let efforts = if m["api"] == "responses" { LEVELS.iter().map(|e| e.to_string()).collect() } else { vec![] };
            let listed = listed_price(&m, now);
            let c = Choice { label: m["name"].as_str().unwrap_or(id).to_string(), ..login_row(l, id, listed.map(|(i, c, o)| (i, o, Some(c))), efforts, &file, &trusted) };
            out.push(priced_by_list(c, &m, listed, now));
        }
    }
    if let Some(list) = dir.and_then(|d| std::fs::read_to_string(d.join(LOCAL_FILE)).ok()) {
        out.extend(local_choices(&serde_json::from_str(&list).unwrap_or_default(), &file));
    }
    out
}

/// Mortera's models as picker rows: those with text output, minus embeddings and image makers; Claude too, on Mortera's
/// Messages API with its key. Prices from its list, in rupiah; none of them checked by us yet.
fn mortera_choices(list: &Value, file: &Value, trusted: &impl Fn(&str) -> bool) -> Vec<Choice> {
    let mut rows: Vec<Choice> = list["data"].as_array().into_iter().flatten().filter_map(|m| {
        let id = m["id"].as_str()?;
        let out = m["architecture"]["output_modalities"].as_array();
        // (speech to text answers in text, but reads none: Nova 3 and Parakeet stood under "Free, runs now", review 33)
        let text = [out, m["architecture"]["input_modalities"].as_array()].iter().all(|l| l.is_none_or(|o| o.iter().any(|x| x == "text")));
        if !text || id.contains("embedding") || id.contains("image") || id.contains("banana") {
            return None;
        }
        let rp = crate::engine::mortera_idr(m);
        let usd = |k: &str| rp[k].as_f64().map(|r| r / crate::engine::IDR_PER_USD);
        let (input, output) = (usd("in")?, usd("out")?);
        Some(Choice {
            model: id.to_string(),
            label: id.to_string(),
            route: Some(("https://mortera.cloud/v1".into(), "MORTERA_API_KEY".into(), route_price(input, output, usd("cache")))),
            place: "Mortera".into(),
            // each model's own under `reasoning_efforts` where Mortera lists them (54 of 133, 2026-12-16)
            efforts: claude_efforts(id).or_else(|| model_servers::parse_efforts(&m["reasoning_efforts"], false))
                .unwrap_or_else(|| LEVELS.iter().map(|e| e.to_string()).collect()),
            price: price_text(input, output, usd("cache")),
            note: "not checked yet: prices from Mortera's list; effort levels, cache and quality not measured".into(),
            stale: false,
            state: if key("MORTERA_API_KEY").is_none() {
                State::NoKey
            } else if !trusted("mortera.cloud") {
                State::Untrusted
            } else {
                State::Ready
            },
            bench: scores(file, id).0,
            aa: scores(file, id).1,
            pins: vec![],
        })
    }).collect();
    rows.sort_by(|a, b| a.model.cmp(&b.model));
    rows
}

/// OpenRouter's models as picker rows: those that take tools (an agent needs them), Claude's (`anthropic/…`, on its Chat
/// Completions) among them, without the `:batch` copies. Newest free models first, then the newest paid ones (the user's order,
/// 2026-11-11). Free ones are rate-limited by OpenRouter and their providers may keep or train on prompts: their note
/// says so. Prices from the list, per token in USD.
pub(crate) fn openrouter_choices(list: &Value, file: &Value, trusted: &impl Fn(&str) -> bool) -> Vec<Choice> {
    let mut rows: Vec<(bool, i64, Choice)> = list["data"].as_array().into_iter().flatten().filter_map(|m| {
        let id = m["id"].as_str()?;
        let params: Vec<&str> = m["supported_parameters"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if id.ends_with(":batch") || !params.contains(&"tools") {
            return None;
        }
        let per_m_usd = |k: &str| m["pricing"][k].as_str().and_then(|p| p.parse::<f64>().ok()).map(|p| p * 1e6);
        let (input, output) = (per_m_usd("prompt")?, per_m_usd("completion")?);
        let free = input == 0.0 && output == 0.0;
        // a router (openrouter/auto): -1, each call billed at the model it picks; it read "free" (review 33). No price goes
        // with the route: the engine reads each call's cost from the reply (`engine::price`), and the spend cap applies
        let varies = input < 0.0 || output < 0.0;
        // each model's own under `reasoning.supported_efforts` where OpenRouter lists them (257 of 473, 2026-12-16)
        let efforts = claude_efforts(id).or_else(|| model_servers::parse_efforts(&m["reasoning"]["supported_efforts"], false)).unwrap_or_else(|| if params.iter().any(|p| *p == "reasoning" || *p == "reasoning_effort") { LEVELS.iter().map(|e| e.to_string()).collect() } else { vec![] });
        Some((free, m["created"].as_i64().unwrap_or(0), Choice {
            model: id.to_string(),
            label: id.to_string(),
            route: Some(("https://openrouter.ai/api/v1".into(), "OPENROUTER_API_KEY".into(),
                if varies { String::new() } else { route_price(input, output, per_m_usd("input_cache_read")) })),
            place: "OpenRouter".into(),
            efforts,
            price: if varies { VARIES.into() } else { price_text(input, output, per_m_usd("input_cache_read")) },
            note: if varies {
                "OpenRouter's router: each call costs what the model it picks costs".into()
            } else if free {
                "free on OpenRouter: rate-limited (a few dozen calls a minute and a daily cap, which one agent task can use up), and its providers may keep or train on your prompts".into()
            } else {
                "not checked yet: prices from OpenRouter's list; effort levels, cache and quality not measured".into()
            },
            stale: false,
            state: if key("OPENROUTER_API_KEY").is_none() {
                State::NoKey
            } else if !trusted("openrouter.ai") {
                State::Untrusted
            } else {
                State::Ready
            },
            bench: scores(file, id.rsplit('/').next().unwrap_or(id)).0,
            aa: scores(file, id.rsplit('/').next().unwrap_or(id)).1,
            pins: vec![],
        }))
    }).collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    rows.into_iter().map(|(_, _, c)| c).collect()
}

/// kenari's chat models that take tools, as picker rows (a gateway in Indonesia, the user's pick, 2026-11-11): one key and
/// balance for many providers, the OpenAI and Anthropic APIs both. Free ones first, then the paid ones, each in kenari's
/// order (its list has no dates); Claude too, billed by kenari, for a user without the subscription (the user, 2026-11-11).
/// Left out: image, voice and video models, and chat models without tool calls (an agent cannot work without them).
/// Prices are micro-rupiah per 1M tokens; the effort levels are each model's own.
fn kenari_choices(list: &Value, file: &Value, trusted: &impl Fn(&str) -> bool) -> Vec<Choice> {
    let mut rows: Vec<(bool, Choice)> = list["data"].as_array().into_iter().flatten().filter_map(|m| {
        let id = m["id"].as_str()?;
        let chat = m["endpoints"].as_array().is_some_and(|e| e.iter().any(|e| e == "chat"));
        if !chat || m["tool_call"] != true {
            return None;
        }
        let p = &m["pricing"];
        let usd = |k: &str| p[k].as_f64().map(|v| v / 1e6 / crate::engine::IDR_PER_USD);
        let free = p["free"] == true;
        // a free model's prices are null, not 0
        let (input, output) = if free { (usd("input").unwrap_or(0.0), usd("output").unwrap_or(0.0)) } else { (usd("input")?, usd("output")?) };
        let efforts = m["supported_reasoning_levels"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
        Some((free, Choice {
            model: id.to_string(),
            label: m["name"].as_str().filter(|n| !n.is_empty() && *n != id).map_or(id.to_string(), |n| format!("{n} ({id})")),
            route: Some(("https://kenari.id/v1".into(), "KENARI_API_KEY".into(), route_price(input, output, usd("cache_read")))),
            place: "Kenari".into(),
            efforts,
            price: if free { "free".into() } else { price_text(input, output, usd("cache_read")) },
            note: if free {
                "free on kenari: 5 calls a minute and 50 a day without a top-up (one agent task can use that up), 1,000 a day after a Rp 10,000 top-up".into()
            } else {
                "not checked yet: prices from kenari's list (rupiah); cache and quality not measured".into()
            },
            stale: false,
            state: if key("KENARI_API_KEY").is_none() {
                State::NoKey
            } else if !trusted("kenari.id") {
                State::Untrusted
            } else {
                State::Ready
            },
            bench: scores(file, id).0,
            aa: scores(file, id).1,
            pins: vec![],
        }))
    }).collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0)); // stable: kenari's own order within free and paid
    rows.into_iter().map(|(_, c)| c).collect()
}

/// OmniRoute's endpoint: a gateway the user runs on this machine.
pub(crate) const OMNIROUTE: &str = "http://localhost:20128/v1";

/// OmniRoute's model list into the data folder, each time the picker opens (and at start): it is on this machine and
/// answers in well under a second, and what it lists follows the accounts the user logs in and out of there (a list
/// read only at start showed Antigravity's models after a switch to Antigravity CLI, 2026-11-17). No key, or OmniRoute
/// not running: nothing, at once.
pub fn refresh_omniroute() {
    let Some(k) = key("OMNIROUTE_API_KEY").filter(|_| listens(OMNIROUTE)) else { return };
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(3))).build().into();
    let Ok(mut r) = http.get(&format!("{OMNIROUTE}/models")).header("Authorization", format!("Bearer {}", k.trim())).call() else { return };
    let Ok(body) = r.body_mut().with_config().limit(20 << 20).read_to_string() else { return };
    let ok = serde_json::from_str::<Value>(&body).is_ok_and(|v| v["data"].is_array());
    if let (true, Ok(dir)) = (ok, crate::labels::dir()) {
        let tmp = dir.join("omniroute-models.json.tmp");
        if std::fs::write(&tmp, body).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join("omniroute-models.json"));
        }
    }
}

/// Antseed's gateway (docs: antseed.com/skill.md), as Antseed Desktop and `antseed gateway start` run it on this machine:
/// the provider's own URL in `LOGINS`, and the one used unless another is set (`antseed_url`).
pub(crate) const ANTSEED: &str = "http://localhost:8379/v1";
const ANTSEED_FILE: &str = "antseed-models.json";

/// The variable, and keys.json's entry (`/login`, the desktop's Settings), naming an Antseed gateway elsewhere: one the user
/// runs on a server of theirs (`antseed gateway start --public-url`), so each device uses one wallet and Antseed's web
/// console keeps one history (the user, 2026-12-18). Each user's own: it goes with their key. Unset: `ANTSEED`.
pub const ANTSEED_URL_VAR: &str = "ANTSEED_BASE_URL";

/// keys.json's gateway as read (`ANTSEED_READ`): the file, its time then, the entry.
type GatewayRead = (Option<std::path::PathBuf>, Option<std::time::SystemTime>, Option<String>);

thread_local! {
    /// The gateway keys.json names, with the file and its time when read: `antseed_url` is asked for each of thousands of
    /// rows (`provider_of`), and the desktop's Settings may change it while a terminal runs.
    static ANTSEED_READ: std::cell::RefCell<Option<GatewayRead>> = const { std::cell::RefCell::new(None) };
}

/// Antseed's gateway in use, its API's URL: `ANTSEED_URL_VAR` from the environment, else the one saved, else this
/// machine's (`ANTSEED`). One that does not parse (`antseed_api`) is not used.
pub fn antseed_url() -> String {
    if let Some(u) = ONCE.with_borrow(|m| m.as_ref().and_then(|m| m.antseed.clone())) {
        return u;
    }
    let u = antseed_url_now();
    ONCE.with_borrow_mut(|m| if let Some(m) = m { m.antseed = Some(u.clone()); });
    u
}

fn antseed_url_now() -> String {
    let saved = || {
        if let Some(s) = SAVED.with_borrow(|s| s.as_ref().map(|v| v[ANTSEED_URL_VAR].as_str().map(String::from))) {
            return s;
        }
        let p = keys_file();
        let at = p.as_ref().and_then(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        if let Some(u) = ANTSEED_READ.with_borrow(|r| r.as_ref().filter(|r| r.0 == p && r.1 == at).map(|r| r.2.clone())) {
            return u;
        }
        let u = saved_key(ANTSEED_URL_VAR);
        ANTSEED_READ.set(Some((p, at, u.clone())));
        u
    };
    env_key(ANTSEED_URL_VAR).or_else(saved).and_then(|u| antseed_api(&u).ok()).unwrap_or_else(|| ANTSEED.into())
}

/// Whether `url` is Antseed's gateway: the one set, or this machine's. A session or a pick saved before the user set
/// another stays Antseed's (billed per call, sent on to sellers, never a free server of the user's), and runs on the one
/// set (`antseed_now`).
pub fn is_antseed(url: &str) -> bool {
    let url = url.trim_end_matches('/');
    url == ANTSEED || url == antseed_url()
}

/// The URL a run on `url` calls: the gateway set where `url` is Antseed's, else `url`.
pub fn antseed_now(url: &str) -> String {
    if is_antseed(url) { antseed_url() } else { url.to_string() }
}

/// `url` as `LOGINS` lists it: Antseed's own (`ANTSEED`) for its gateway wherever that runs, else `url` without a
/// trailing slash.
fn listed(url: &str) -> &str {
    if is_antseed(url) { ANTSEED } else if subrouter_base(url).is_some() { "https://subrouter.ai/v1" } else { url.trim_end_matches('/') }
}

/// SubRouter's address without "/v1", for a route on it. Debug builds take a stand-in for it (`TAZUNA_SUBROUTER_AT`).
pub fn subrouter_base(url: &str) -> Option<&str> {
    let b = url.trim_end_matches('/').trim_end_matches("/v1");
    let stand_in = cfg!(debug_assertions) && std::env::var("TAZUNA_SUBROUTER_AT").is_ok_and(|at| at == b);
    (b == "https://subrouter.ai" || stand_in).then_some(b)
}

/// The host of Antseed's gateway where it is not one of the user's machines: the gateway reads each call before a seller
/// does, and so may the service in front of it (boxd's proxy ends the HTTPS connection), so it is trusted as well as
/// antseed.com. None: `url` is not Antseed's, or its gateway is the user's own (this machine, their network, Tailscale).
pub fn gateway_host(url: &str) -> Option<String> {
    let gw = antseed_url();
    (is_antseed(url) && !own_machine(host_of(&gw))).then(|| host_of(&gw).to_string())
}

/// The hosts that see the code of a provider's sessions, for the trusted list: its own (`Login::host`), and for Antseed a
/// gateway elsewhere (`gateway_host`).
pub fn login_hosts(l: &Login) -> Vec<String> {
    let gw = if l.url == ANTSEED { gateway_host(ANTSEED) } else { None };
    std::iter::once(l.host().to_string()).chain(gw).collect()
}

/// Where a provider's keys are made: its page, or for Antseed the console of the gateway set.
pub fn login_page(l: &Login) -> String {
    if l.url == ANTSEED { format!("{}/console", antseed_url().trim_end_matches("/v1")) } else { l.page.into() }
}

/// An Antseed gateway's address as typed (its API's or its console's, with or without the scheme) as its API's URL:
/// https:// where none is typed. Refused: another scheme, a query, or plain http to a host that is not the user's own
/// (the key goes with every call).
pub fn antseed_api(typed: &str) -> anyhow::Result<String> {
    let t = typed.trim();
    let t = if t.contains("://") { t.to_string() } else { format!("https://{t}") };
    let (scheme, rest) = t.split_once("://").unwrap_or_default();
    let host = host_of(&t);
    if !matches!(scheme, "http" | "https") || host.is_empty() || t.contains(['?', '#', ' ', '@']) {
        anyhow::bail!("not a gateway address: type its URL, as https://gateway.example.com");
    }
    if scheme == "http" && !own_machine(host) {
        anyhow::bail!("{host} is not on your machine or network: use https://, as your key goes with every call");
    }
    let base = rest.split("/console").next().unwrap_or(rest).trim_end_matches('/');
    let base = base.strip_suffix("/v1/models").or_else(|| base.strip_suffix("/v1")).unwrap_or(base).trim_end_matches('/');
    Ok(format!("{scheme}://{base}/v1"))
}

/// Saves the Antseed gateway typed (`antseed_api`); nothing typed, or this machine's, takes the entry out. The URL now in
/// use.
pub fn save_antseed_url(typed: &str) -> anyhow::Result<String> {
    let url = if typed.trim().is_empty() { None } else { Some(antseed_api(typed)?).filter(|u| u != ANTSEED) };
    put_saved(ANTSEED_URL_VAR, url.map(Value::String))?;
    Ok(antseed_url())
}

/// Antseed's kept list taken out (its gateway changed): the next refresh reads the one set, so the picker shows what that
/// gateway lists, and nothing where it does not answer.
pub fn forget_antseed_list(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(ANTSEED_FILE));
    let _ = std::fs::remove_file(dir.join(ANTSEED_MAKERS));
}

/// Antseed's models that make pictures and those that read aloud, with who sells them (make.rs `trim_antseed`).
pub const ANTSEED_MAKERS: &str = "antseed-makers.json";

/// That list again, from the user's gateway: 1.1 MB as it comes, 130 KB as it is kept (2026-12-31). Of a kind it does not
/// answer for, an older gateway say, what was there stays.
pub fn refresh_antseed_makers() {
    let (Some(k), Ok(dir)) = (key("ANTSEED_API_KEY"), crate::labels::dir()) else { return };
    let old: Value = std::fs::read_to_string(dir.join(ANTSEED_MAKERS)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut all: Vec<Value> = vec![];
    for kind in ["image", "speech"] {
        let got = list_body(&format!("{}/models?type={kind}", antseed_url()), Some(&k), 40 << 20).ok().and_then(|b| serde_json::from_str::<Value>(&b).ok());
        let now = crate::make::trim_antseed(got.as_ref().and_then(|v| v["data"].as_array()).map_or(&[], Vec::as_slice));
        if now.is_empty() { all.extend(old["data"].as_array().into_iter().flatten().filter(|m| m["type"] == kind).cloned()) } else { all.extend(now) }
    }
    let _ = keep_list(ANTSEED_MAKERS, &serde_json::json!({"data": all}).to_string(), !all.is_empty(), "Antseed");
}

/// The model lists of the gateways (OmniRoute's, Antseed's), where the picker opens and at start. `wait`: on a thread
/// that may wait, not the screen's; else a gateway elsewhere is read on a thread of its own (the internet may take seconds
/// where this machine answers in 0.1 s) and the picker shows the list kept from before.
pub fn refresh_gateways(wait: bool) {
    refresh_omniroute();
    if wait || antseed_on_this_machine() {
        refresh_antseed();
    } else if !ANTSEED_FETCHING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        std::thread::spawn(|| {
            refresh_antseed();
            ANTSEED_FETCHING.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }
}

/// A read of Antseed's list from a gateway elsewhere under way (`refresh_gateways`): one at a time.
static ANTSEED_FETCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether Antseed's gateway set is on this machine (a loopback address), where it answers at once.
fn antseed_on_this_machine() -> bool {
    let gw = antseed_url();
    let h = host_of(&gw);
    h == "localhost" || h.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
}

/// A provider whose list comes from its gateway (`refresh_gateways`), not fetched as a keyed one: OmniRoute on this
/// machine, Antseed wherever its gateway runs.
pub fn gateway_here(l: &Login) -> bool {
    l.url == OMNIROUTE || l.url == ANTSEED
}

/// Antseed's model list into the data folder, trimmed (`trim_antseed`), at most every 5 minutes: Antseed itself refreshes
/// its sellers that often (`peerRefreshIntervalMs`), and the whole list is 2.8 MB (0.1 s from the gateway, 2026-12-18), too
/// much to read at every picker open. No key, or no gateway running: nothing (at once on this machine; a gateway elsewhere
/// gets 90 s: its 4 MB, sent as they are, took 3 to 54 s on one evening's line, 2026-12-30; the text models alone are 2.7).
pub fn refresh_antseed() {
    let Some(k) = key("ANTSEED_API_KEY") else { return };
    let Ok(dir) = crate::labels::dir() else { return };
    let fresh = std::fs::metadata(dir.join(ANTSEED_FILE)).and_then(|m| m.modified()).ok()
        .is_some_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 300));
    if fresh || antseed_on_this_machine() && !listens(&antseed_url()) {
        return;
    }
    let wait = if antseed_on_this_machine() { 3 } else { 90 };
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(wait))).build().into();
    let Ok(mut r) = http.get(&format!("{}/models?type=text", antseed_url())).header("Authorization", format!("Bearer {}", k.trim())).call() else { return };
    let Ok(body) = r.body_mut().with_config().limit(40 << 20).read_to_string() else { return };
    let Some(list) = serde_json::from_str::<Value>(&body).ok().as_ref().and_then(trim_antseed) else { return };
    let tmp = dir.join(format!("{ANTSEED_FILE}.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, list.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join(ANTSEED_FILE));
    }
}

/// Antseed's /models as tazuna keeps it: the text models on Chat Completions that may take tools (most sellers state no
/// capabilities: a model is left out only where every seller that does says it takes none; none of Claude Fable 5.2's
/// sellers state any), each with its aliases, its sellers' prices, trust score, speed, health and free calls, whether a seller says it
/// reasons, Antseed's reference price where it has one (input, output), and each seller's window. Any seller keeps the
/// smallest stated window, else the model's own. Image, video, speech and routing services stay out:
/// 505 of 934 models kept, 2.8 MB to 645 KB (2026-12-18). None: no model left.
fn trim_antseed(v: &Value) -> Option<Value> {
    const PEER: [&str; 8] = ["peerId", "displayName", "inputUsdPerMillion", "outputUsdPerMillion", "cachedInputUsdPerMillion", "effectiveReputationScore", "performance", "freeTier"];
    let copied = antseed::copied(v);
    let models: Vec<Value> = v["data"].as_array()?.iter().filter_map(|m| {
        let peers = m["peers"].as_array().filter(|p| !p.is_empty())?;
        let chat = m["supported_protocols"].as_array().is_some_and(|p| p.iter().any(|x| x == "openai-chat-completions"));
        let tools: Vec<bool> = peers.iter().filter_map(|p| p["capabilities"]["toolUse"].as_bool()).collect();
        if m["type"] != "text" || !chat || (!tools.is_empty() && !tools.contains(&true)) {
            return None;
        }
        let window = peers.iter().filter_map(|p| p["capabilities"]["contextWindow"].as_u64()).filter(|w| *w > 0).min()
            .or(m["context_length"].as_u64().filter(|w| *w > 0));
        let reasoning = peers.iter().any(|p| p["capabilities"]["reasoning"] == true);
        // (the names it is sold under, to the letter: what it was used is kept by their hashes, antseed.rs `question`)
        let services: std::collections::BTreeSet<&str> = peers.iter().filter_map(|p| p["serviceId"].as_str()).collect();
        let peers: Vec<Value> = peers.iter().map(|p| {
            let mut o: serde_json::Map<String, Value> = PEER.iter().filter(|k| !p[**k].is_null()).map(|k| (k.to_string(), p[*k].clone())).collect();
            if let Some(n) = p["peerId"].as_str().and_then(|id| copied.get(id)) {
                o.insert("performance".into(), serde_json::json!({"copied": n}));
            }
            if let Some(w) = p["capabilities"]["contextWindow"].as_u64().filter(|w| *w > 0) {
                o.insert("context_length".into(), w.into());
            }
            if let Some(s) = p["health"]["status"].as_str() {
                o.insert("health".into(), Value::String(s.into()));
            }
            Value::Object(o)
        }).collect();
        let r = &m["reference_price"];
        let reference = r["input_usd_per_million"].as_f64().zip(r["output_usd_per_million"].as_f64()).map(|(i, o)| [i, o]);
        Some(serde_json::json!({"id": m["id"], "aliases": m["aliases"], "context_length": window, "reasoning": reasoning,
            "reference_price": reference, "services": services, "peers": peers}))
    }).collect();
    (!models.is_empty()).then(|| serde_json::json!({"data": models}))
}

/// Each model id models.dev lists, with its effort levels (the trimmed catalog's fifth column: empty, "*" or the levels),
/// the first section's that names any.
fn modelsdev_levels(md: &str) -> std::collections::HashMap<&str, &str> {
    let mut out = std::collections::HashMap::new();
    for f in md.lines().filter(|l| !l.starts_with('=') && !l.starts_with('#')).map(|l| l.split('\t').collect::<Vec<_>>()) {
        let (Some(id), levels) = (f.first().copied(), f.get(4).copied().unwrap_or_default()) else { continue };
        let at = out.entry(id).or_insert(levels);
        if at.is_empty() {
            *at = levels;
        }
    }
    out
}

/// How many of models.dev's providers list each model id: the maker's own spelling is the common one (gpt-6.3-astra: OpenAI
/// and opencode, openai-gpt-63-astra: Venice alone, 2026-12-20).
fn modelsdev_counts(md: &str) -> std::collections::HashMap<&str, usize> {
    let mut out = std::collections::HashMap::new();
    for id in md.lines().filter(|l| !l.starts_with('=') && !l.starts_with('#')).filter_map(|l| l.split('\t').next()) {
        *out.entry(id).or_insert(0) += 1;
    }
    out
}

/// Antseed's models as picker rows (`trim_antseed`'s list), one a model, each run as the id models.dev knows among its
/// aliases where one is (27 of 505 on 2026-12-18; Antseed's own ids spell versions with dashes, deepseek-v4-1-flash), so its
/// window, effort levels and scores are found. The gateway picks the seller of each call (the conversation's last one first: engine.rs
/// sends the session as its affinity key) and Antseed bills each call at its seller's price, which tazuna reads from the
/// reply (`usage.estimated_cost`). Shown: "free" where a seller is free, else the cheapest seller's price for an agent's
/// call (`per_call`: mostly cached input), as input / cached / output; the route keeps the cheapest paid seller's, so a model with paid sellers is not taken
/// for a free one.
fn antseed_choices(list: &Value, md: &str, file: &Value, trusted: &impl Fn(&str) -> bool) -> Vec<Choice> {
    let l = LOGINS.iter().find(|l| l.url == ANTSEED).expect("Antseed is a provider");
    // the gateway set, and who must be trusted: antseed.com for the sellers, and a gateway elsewhere's host
    let (url, hosts) = (antseed_url(), login_hosts(l));
    let (known, listed) = (modelsdev_levels(md), modelsdev_counts(md));
    let mut rows: Vec<Choice> = list["data"].as_array().into_iter().flatten().filter_map(|m| {
        let id = m["id"].as_str()?;
        // of its names models.dev knows, the one most of its providers list (the id first on a tie): Antseed's id may be
        // one provider's own spelling, openai-gpt-63-astra (Venice's) for gpt-6.3-astra
        let model = std::iter::once(id).chain(m["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str))
            .filter(|a| known.contains_key(a))
            .fold(None, |best: Option<&str>, a| match best {
                Some(b) if listed.get(b) >= listed.get(a) => Some(b),
                _ => Some(a),
            }).unwrap_or(id);
        let peers = m["peers"].as_array()?;
        let (shown, (i, o, c), free) = antseed_prices(peers)?;
        let n = peers.len();
        let sellers = if n == 1 { "1 seller".to_string() } else { format!("{n} sellers") };
        let how = match free {
            0 => format!("the gateway picks one of {sellers} a call, billed at that seller's price (shown: the cheapest for an agent's call, mostly cached input)"),
            f if f == n => "free (free sellers limit requests)".to_string(),
            f => format!("{f} of {sellers} free (they limit requests); a call to a paid one is billed at its price"),
        };
        // a paid seller far under Antseed's own reference price may not serve the model it names: Claude Opus 5.5's
        // cheapest asked 2.5% of its reference, GPT-6.1 Sol's 0.4% (2026-12-18)
        let doubt = m["reference_price"][0].as_f64().filter(|r| *r > 0.0 && free < n && i < r / 4.0).map(|r| {
            format!("its cheapest paid seller asks {}% of Antseed's reference price ({} / {}): it may serve another model than it names",
                    per_m(i / r * 100.0), per_m(r), per_m(m["reference_price"][1].as_f64().unwrap_or(0.0)))
        }).unwrap_or_default();
        let efforts = claude_efforts(model).unwrap_or_else(|| match known.get(model) {
            Some(&"*") => LEVELS.iter().map(|e| e.to_string()).collect(),
            Some(ls) => ls.split_whitespace().map(String::from).collect(),
            None if m["reasoning"] == true => LEVELS.iter().map(|e| e.to_string()).collect(),
            None => vec![],
        });
        let state = if key(l.vars[0]).is_none() {
            State::NoKey
        } else if !hosts.iter().all(|h| trusted(h)) {
            State::Untrusted
        } else {
            State::Ready
        };
        let mut pins: Vec<Pin> = peers.iter().filter_map(|p| {
            let peer = p["peerId"].as_str().filter(|s| s.len() == 40)?;
            let price = (p["inputUsdPerMillion"].as_f64().filter(|x| price_ok(*x))?, p["outputUsdPerMillion"].as_f64().filter(|x| price_ok(*x))?);
            let perf = &p["performance"];
            Some(Pin {
                provider: p["displayName"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.trim().to_string()).unwrap_or_else(|| peer[..8].to_string()),
                key_env: l.vars[0].into(),
                price,
                state,
                cached: antseed_cached(p),
                model: format!("{peer}@{model}"),
                seller: Some(Seller {
                    peer: peer.into(),
                    trust: p["effectiveReputationScore"].as_f64(),
                    success: perf["successRate"].as_f64(),
                    first_token_ms: perf["firstTokenMsP50"].as_f64().map(|t| t.round() as u64),
                    health: p["health"].as_str().unwrap_or_default().into(),
                    window: p["context_length"].as_u64().filter(|w| *w > 0),
                }),
            })
        }).collect();
        // cheapest for an agent's call first (`per_call`: mostly cached input); at one price, the more trusted
        let cost = |p: &Pin| per_call(p.price.0, p.price.1, p.cached.unwrap_or(p.price.0));
        pins.sort_by(|a, b| cost(a).total_cmp(&cost(b)).then(a.price.0.total_cmp(&b.price.0))
            .then(b.seller.as_ref().and_then(|s| s.trust).unwrap_or(0.0).total_cmp(&a.seller.as_ref().and_then(|s| s.trust).unwrap_or(0.0))));
        Some(Choice {
            model: model.to_string(),
            label: model.to_string(),
            route: Some((url.clone(), l.vars[0].into(), route_price(i, o, c))),
            place: format!("Antseed ({sellers})"),
            efforts,
            price: if free > 0 { "free".into() } else { price_text(shown.0, shown.1, shown.2) },
            note: crate::ui::said_together([l.note, how.as_str(), doubt.as_str(), "not measured by tazuna yet: effort levels, cache and quality"]),
            stale: false,
            state,
            bench: scores(file, model).0,
            aa: scores(file, model).1,
            pins,
        })
    }).collect();
    rows.sort_by(|a, b| a.label.cmp(&b.label));
    rows
}

/// An Antseed seller's cached-input price (USD per M): the one it states, else its input price, as Antseed bills it
/// (`cachedInputUsdPerMillion ?? inputUsdPerMillion`, @antseed/node seller-request-handler.js, 2026-12-20). None: no
/// input price either.
fn antseed_cached(p: &Value) -> Option<f64> {
    p["cachedInputUsdPerMillion"].as_f64().filter(|x| price_ok(*x)).or(p["inputUsdPerMillion"].as_f64().filter(|x| price_ok(*x)))
}

/// What an agent's call costs at a price (USD per M: input, output, cached input), per million input tokens: of tazuna's
/// runs here, 98% of the input was read from the cache and output was 0.35% of the input (6,403 runs, 2026-12-20), so
/// the cached price weighs most. For ranking sellers: the cheapest by input alone can barely discount the cache
/// (GPT 6.3 Astra: Apicalypse 0.07 in, 0.059 cached; Universal AI Models 0.0693 in, 0.0046 cached).
fn per_call(input: f64, output: f64, cached: f64) -> f64 {
    per_call_at(USUAL_CACHED, input, output, cached)
}

/// The share of input tazuna's own runs read from the cache.
const USUAL_CACHED: f64 = 0.98;

/// `per_call` at a seller's own cache rate (`antseed::facts`). Against what buyers paid 387 offers in a week, 98% for all
/// was typically off by a factor of 1.73 and the seller's own rate by 1.14; its rate of the week before, by 1.34 (2026-12-29).
fn per_call_at(cached_share: f64, input: f64, output: f64, cached: f64) -> f64 {
    (1.0 - cached_share) * input + cached_share * cached + 0.0035 * output
}

/// An Antseed model's sellers' prices (USD per million: input, output, cached; cached as billed, `antseed_cached`): the
/// cheapest for an agent's call (`per_call`), the cheapest paid one (the cheapest where all are free), and how many are
/// free. None: no priced seller.
type SellerPrice = (f64, f64, Option<f64>);
fn antseed_prices(peers: &[Value]) -> Option<(SellerPrice, SellerPrice, usize)> {
    let price = |p: &Value| Some((p["inputUsdPerMillion"].as_f64().filter(|x| price_ok(*x))?, p["outputUsdPerMillion"].as_f64().filter(|x| price_ok(*x))?,
                                  antseed_cached(p)));
    let prices: Vec<SellerPrice> = peers.iter().filter_map(price).collect();
    let cost = |p: &SellerPrice| per_call(p.0, p.1, p.2.unwrap_or(p.0));
    let cheapest = |ps: &mut dyn Iterator<Item = &SellerPrice>| ps.min_by(|a, b| cost(a).total_cmp(&cost(b)).then(a.0.total_cmp(&b.0))).copied();
    let shown = cheapest(&mut prices.iter())?;
    let paid = cheapest(&mut prices.iter().filter(|p| p.0 > 0.0 || p.1 > 0.0)).unwrap_or(shown);
    Some((shown, paid, prices.iter().filter(|p| p.0 == 0.0 && p.1 == 0.0).count()))
}

/// A run on an Antseed model given by `--provider` (an entry of its gateway's /models): the price its row's route has, the
/// cheapest paid seller's (input, cached, output; cached as Antseed bills it, `antseed_cached`), and the window its sellers state
/// (`trim_antseed`); with `peer`, that seller's price. Each call is billed at Antseed's own figure anyway (engine.rs
/// `antseed_cost`). None: no priced seller (or no such seller).
pub(crate) fn antseed_listed(m: &Value, peer: Option<&str>) -> Option<((f64, f64, f64), Option<(u64, bool)>)> {
    let peers = m["peers"].as_array()?;
    let peers: Vec<Value> = peers.iter().filter(|p| peer.is_none_or(|id| p["peerId"] == id)).cloned().collect();
    let (_, (i, o, c), _) = antseed_prices(&peers)?;
    let window = trim_antseed(&serde_json::json!({"data": [m]})).and_then(|t| seller_window(&t["data"][0], peer));
    Some(((i, c.unwrap_or(i), o), window))
}

/// Only a pin fixes which seller will serve the request. Fall back to the conservative model window for Any seller,
/// an old catalog, or a seller that did not state its own limit.
fn seller_window(m: &Value, peer: Option<&str>) -> Option<(u64, bool)> {
    peer.and_then(|id| m["peers"].as_array()?.iter().find(|p| p["peerId"] == id).and_then(listed_window)).or_else(|| listed_window(m))
}

/// The window of `model` in Antseed's kept list (`trim_antseed`), found by its id or an alias.
fn antseed_window(list: &Value, model: &str) -> Option<(u64, bool)> {
    let base = unpinned(model);
    let m = list["data"].as_array()?.iter().find(|m| m["id"] == base || m["aliases"].as_array().is_some_and(|a| a.iter().any(|x| x == base)))?;
    seller_window(m, model.strip_suffix(base).and_then(|p| p.strip_suffix('@')))
}

/// Effort levels as OmniRoute spells them at the end of a model's id (agy/gemini-4-argon-high), lowest first.
const TIERS: [&str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];

/// An OmniRoute id split into the model and its level: agy/gemini-4-argon-high → (agy/gemini-4-argon, high).
pub fn tier_of(id: &str) -> Option<(&str, &str)> {
    id.rsplit_once('-').filter(|(_, t)| TIERS.contains(t))
}

/// A row on OmniRoute's endpoint.
pub fn on_omniroute(c: &Choice) -> bool {
    c.route.as_ref().is_some_and(|r| r.0 == OMNIROUTE && !model_servers::is_key(&r.1))
}

/// The id a pick runs: an OmniRoute model with levels runs as its id for that level (Gemini 4 Argon at high:
/// agy/gemini-4-argon-high); every other row as its own id.
pub fn resolve(c: &Choice, effort: &str) -> String {
    if on_omniroute(c) && c.efforts.iter().any(|e| e == effort) { format!("{}-{effort}", c.model) } else { c.model.clone() }
}

/// Whether `model` (what the session runs) is this row: its id, or one of its levels' ids on OmniRoute.
pub fn same_model(c: &Choice, model: &str) -> bool {
    c.model == model || (on_omniroute(c) && tier_of(model).is_some_and(|(base, t)| base == c.model && c.efforts.iter().any(|e| e == t)))
}

/// Whether the session's `model` runs on this row: `same_model`, or one of the row's Antseed sellers pinned (`pins`). For
/// marking the row in the pickers; a pick compares `same_model`, so picking another seller or none switches.
pub fn runs_on(c: &Choice, model: &str) -> bool {
    same_model(c, model) || (unpinned(model) != model && c.model == unpinned(model) && c.route.as_ref().is_some_and(|r| is_antseed(&r.0)))
}

/// A model's id without its reseller's prefix or spelling, as the window's `idOf` (routes.ts): "z-ai/glm-5.4", "GLM-5.4" and
/// "glm-5-4" are one id. A suffix (":free", "-fast") is another: a provider sells it as something else.
pub fn id_of(model: &str) -> String {
    let m = model.trim();
    let m = m.split_once('@').filter(|(peer, _)| peer.len() == 40 && peer.chars().all(|c| c.is_ascii_hexdigit())).map_or(m, |(_, id)| id);
    let id = m.rsplit('/').next().unwrap_or(m).to_lowercase().replace(['.', '_'], "-");
    // the maker written before the family with a dash for the slash ("zai-glm-5-3-flash"): "GLM-5.3 Flash" stood twice in
    // /model, with 2 providers and with 30 (review 55)
    const MAKERS: [(&str, &str); 14] = [("z-ai-", "glm"), ("zai-org-", "glm"), ("zai-", "glm"), ("moonshotai-", "kimi"), ("openai-", "gpt"), ("anthropic-", "claude"), ("google-", "gem"),
        ("deepseek-ai-", "deepseek"), ("x-ai-", "grok"), ("xai-", "grok"), ("meta-", "llama"), ("minimaxai-", "minimax"), ("mistralai-", "mistral"), ("xiaomi-", "mimo")];
    MAKERS.iter().find_map(|(maker, family)| id.strip_prefix(maker).filter(|r| r.starts_with(family))).map(String::from).unwrap_or(id)
}

/// A route's effort levels in a few words, as the window's `levelsText`: "effort low, high, max", "effort none, low to max"
/// (three or more in a row are a range), "no effort levels".
pub fn levels_text(levels: &[String]) -> String {
    const SCALE: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];
    let (mut out, mut i): (Vec<String>, usize) = (vec![], 0);
    while i < levels.len() {
        let at = SCALE.iter().position(|s| *s == levels[i]);
        let n = at.map_or(1, |at| levels[i..].iter().zip(&SCALE[at..]).take_while(|(l, s)| l == *s).count());
        if n >= 3 {
            out.push(format!("{} to {}", levels[i], levels[i + n - 1]));
            i += n;
        } else {
            out.push(levels[i].clone());
            i += 1;
        }
    }
    match levels.len() { 0 => "no effort levels".into(), 1 => format!("effort {} only", out[0]), _ => format!("effort {}", out.join(", ")) }
}

/// A model's name from its id: claude-opus-5-5 → Claude Opus 5.5, gemini-4-argon → Gemini 4 Argon, gpt-oss-120b →
/// GPT OSS 120B.
fn display_name(id: &str) -> String {
    let mut out: Vec<String> = vec![];
    for w in id.split('-').filter(|w| !w.is_empty()) {
        let digit = |x: &str| x.len() == 1 && x.chars().all(|c| c.is_ascii_digit());
        // 5-5 is version 5.5
        if digit(w) && out.last().is_some_and(|l| l.chars().all(|c| c.is_ascii_digit() || c == '.') && !l.is_empty()) {
            let l = out.pop().unwrap_or_default();
            out.push(format!("{l}.{w}"));
            continue;
        }
        out.push(match w {
            "gpt" | "oss" | "glm" | "ai" | "vl" | "lm" => w.to_ascii_uppercase(),
            _ if w.chars().any(|c| c.is_ascii_digit()) && w.chars().any(|c| c.is_ascii_alphabetic()) => w.to_ascii_uppercase(),
            _ => w.chars().enumerate().map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c }).collect(),
        });
    }
    out.join(" ")
}

/// Where an OmniRoute model runs, by its owner (or its id's first part): the account or service connected there.
fn omniroute_source(owner: &str) -> String {
    match owner {
        "agy" => "Antigravity CLI",
        "antigravity" => "Antigravity",
        "claude" | "cc" => "your Claude subscription, not through the claude CLI",
        "codex" | "cx" => "Codex",
        "codex-app-server" | "cxa" => "Codex app server",
        "devin-cli-agentic" | "devin-cli" | "dva" | "dv" => "Devin CLI",
        "auggie" | "aug" => "Augment",
        "cloudflare-playground" | "cfp" => "Cloudflare Playground",
        "zcode" | "zc" => "Z Code",
        "uncloseai" | "unc" => "UncloseAI",
        "github" | "gh" => "GitHub Copilot",
        "kiro" | "kr" => "Kiro",
        "cursor" | "cu" => "Cursor",
        "kimi-coding" | "kmc" => "Kimi Code",
        "combo" | "auto" => "a combo: OmniRoute picks",
        other => other,
    }.to_string()
}

/// OmniRoute's models as picker rows: the accounts and API keys the user connected there, one endpoint. One row a model,
/// named (Gemini 4 Argon), placed (OmniRoute · Antigravity CLI), its levels as efforts where OmniRoute lists one id per
/// level (agy/gemini-4-argon-high, -medium, -low): until 0.1.172 each level was a row of its own, and tazuna's effort
/// on top read "argon-high at medium" (2026-11-18). Every route shows: the user chooses (ROADMAP's decision log, 2026-11-17).
/// tazuna itself still runs Claude only through the official CLI; OmniRoute's Claude Code route (provider claude, alias
/// cc) runs the subscription through OmniRoute's own client, and its rows say so. What a call costs is OmniRoute's to know
/// (a subscription reads $0 there, an upstream API key bills): tazuna counts it as free, so the spend cap does not see it.
fn omniroute_choices(list: &Value, file: &Value, trusted: &impl Fn(&str) -> bool) -> Vec<Choice> {
    // the Claude subscription's routes, by owner and by any part of the id (OmniRoute also lists no-think/cc/claude-...)
    let claude = |m: &Value| {
        let id = m["id"].as_str().unwrap_or_default().to_ascii_lowercase();
        let owner = m["owned_by"].as_str().unwrap_or_default();
        id.split('/').any(|p| p == "cc" || p == "claude") || owner == "claude" || owner == "cc"
    };
    // each model the agent can use, by its id without a level: (owner, its levels, whether the id without one is served too)
    let mut groups: Vec<(String, String, Vec<String>, bool)> = vec![];
    for m in list["data"].as_array().into_iter().flatten() {
        let Some(id) = m["id"].as_str() else { continue };
        // an agent needs text out and tool calls: image and video models (179 of 733 on 2026-11-17) are not for it
        let other_kind = m["kind"].as_str().or(m["type"].as_str()).is_some_and(|k| !matches!(k, "chat" | "text" | "llm" | "model"))
            || m["output_modalities"].as_array().is_some_and(|o| !o.iter().any(|x| x == "text"))
            || m["capabilities"]["tool_calling"] == false;
        if other_kind {
            continue;
        }
        let owner = if claude(m) { "claude".to_string() } else { m["owned_by"].as_str().unwrap_or_default().to_string() };
        let (base, tier) = tier_of(id).map_or((id, None), |(b, t)| (b, Some(t)));
        match groups.iter_mut().find(|g| g.0 == base) {
            Some(g) => match tier {
                Some(t) => g.2.push(t.to_string()),
                None => g.3 = true,
            },
            None => groups.push((base.to_string(), owner, tier.map(String::from).into_iter().collect(), tier.is_none())),
        }
    }
    // OmniRoute lists the Claude subscription twice (cc/ and claude/, its alias and its id): one row a model
    let mut seen = std::collections::HashSet::new();
    groups.retain(|g| {
        let first = g.0.split('/').next().unwrap_or_default();
        let rest = g.0.trim_start_matches(&format!("{first}/"));
        !(g.1 == "claude" && (first == "claude" || first == "cc")) || seen.insert(rest.to_string())
    });
    let mut rows: Vec<Choice> = groups.into_iter().map(|(base, owner, mut tiers, bare)| {
        tiers.sort_by_key(|t| TIERS.iter().position(|x| x == t));
        tiers.dedup();
        // levels only where there are two: one level alone is just the model (and the id without one stays its own model)
        let levelled = tiers.len() >= 2;
        let model = if levelled || bare || tiers.is_empty() { base.clone() } else { format!("{base}-{}", tiers[0]) };
        let parts: Vec<&str> = base.split('/').collect();
        let combo = owner == "combo" || parts.first() == Some(&"auto");
        let no_think = parts.first() == Some(&"no-think");
        let source = omniroute_source(if owner.is_empty() { parts.first().copied().unwrap_or_default() } else { &owner });
        let sub = owner == "claude";
        let name = parts.last().copied().unwrap_or(&base);
        Choice {
            label: if combo { format!("auto: {name}") } else { format!("{}{}", display_name(name), if no_think { " (no thinking)" } else { "" }) },
            model,
            route: Some((OMNIROUTE.into(), "OMNIROUTE_API_KEY".into(), route_price(0.0, 0.0, None))),
            place: format!("OmniRoute ({source})"),
            efforts: if levelled { tiers } else { vec![] },
            price: "via OmniRoute".into(),
            note: if sub {
                "your Claude subscription through OmniRoute's own client, not the official claude CLI: outside Anthropic's terms for the subscription, and accounts have been suspended for it; tazuna's own Claude rows use the CLI".into()
            } else {
                "through OmniRoute on this machine: it picks the account or key behind the model; prices and quality not measured, and the spend cap does not count it".into()
            },
            stale: false,
            state: if key("OMNIROUTE_API_KEY").is_none() {
                State::NoKey
            } else if !trusted("localhost") {
                State::Untrusted
            } else {
                State::Ready
            },
            bench: scores(file, name).0,
            aa: scores(file, name).1,
            pins: vec![],
        }
    }).collect();
    // combos first (OmniRoute's own choice among the rest), then by where they run and by name
    rows.sort_by_key(|c| (!c.label.starts_with("auto: "), c.place.clone(), c.label.clone()));
    rows
}

/// CheaperInference's text models that take tools, as picker rows (a gateway: 266 of its 573 models on 2026-11-16), by
/// name, Claude's among them (it serves them on /v1/messages). Prices from its list, USD per million (strings); each model
/// with reasoning gets the effort levels. Free ones say so.
fn cheaper_choices(list: &Value, file: &Value, trusted: &impl Fn(&str) -> bool) -> Vec<Choice> {
    let listed = |m: &Value| m["features"].as_array().is_some_and(|f| f.iter().any(|x| x == "tool-use"));
    // a new version whose listing lacks "tool-use" while its family's has it: Cheaper Inference listed muse-ember-1.1 with no
    // tools and it called them like muse-ember (the user, 2026-12-08: the model was missing from the picker)
    let family = |id: &str| id.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.').trim_end_matches('-').to_string();
    let with_tools: std::collections::HashSet<String> = list["data"].as_array().into_iter().flatten().filter(|m| listed(m))
        .filter_map(|m| m["id"].as_str()).flat_map(|id| [id.to_string(), family(id)]).collect();
    let mut rows: Vec<Choice> = list["data"].as_array().into_iter().flatten().filter_map(|m| {
        let id = m["id"].as_str()?;
        let tools = listed(m) || with_tools.contains(&family(id));
        if m["type"] != "text" || !tools {
            return None;
        }
        let p = &m["pricing"];
        let usd = |k: &str| p[k].as_str().and_then(|v| v.parse::<f64>().ok()).or(p[k].as_f64());
        let (input, output) = (usd("input_per_million")?, usd("output_per_million")?);
        let free = m["is_free"] == true || (input == 0.0 && output == 0.0);
        Some(Choice {
            model: id.to_string(),
            label: id.to_string(),
            route: Some(("https://api.cheaperinference.com/v1".into(), "CHEAPER_INFERENCE_API_KEY".into(), route_price(input, output, usd("cache_read_input_per_million")))),
            place: m["provider"].as_str().filter(|p| !p.is_empty()).map_or("Cheaper Inference".into(), |p| format!("Cheaper Inference ({p})")),
            efforts: claude_efforts(id).unwrap_or_else(|| if m["capabilities"]["reasoning"] == true { LEVELS.iter().map(|e| e.to_string()).collect() } else { vec![] }),
            price: if free { "free".into() } else { price_text(input, output, usd("cache_read_input_per_million")) },
            note: "not checked yet: prices from Cheaper Inference's list; effort levels, cache and quality not measured".into(),
            stale: false,
            state: if key("CHEAPER_INFERENCE_API_KEY").is_none() {
                State::NoKey
            } else if !trusted("api.cheaperinference.com") {
                State::Untrusted
            } else {
                State::Ready
            },
            bench: scores(file, id).0,
            aa: scores(file, id).1,
            pins: vec![],
        })
    }).collect();
    rows.sort_by(|a, b| a.model.cmp(&b.model));
    rows
}

/// At start: OpenRouter's and kenari's model lists, SubRouter's price list and TokenRouter's catalog (public, no key
/// needed) into the data folder, where `/model` reads them (a slow or absent answer leaves the last copy). SubRouter's came
/// only with a release until 0.1.118: a model it added, or a provider's new price, waited for the next tazuna.
pub fn refresh_openrouter() {
    for (name, ..) in PUBLIC {
        let _ = refresh_public(name);
    }
    refresh_images();
    refresh_writers();
    if voices_wanted() { refresh_voices() }
    // (its sellers and their prices change by the hour: only for who has something made there)
    if crate::make::uses("Antseed") { refresh_antseed_makers() }
    refresh_lists(&[tokenrouter::KEY]);
    // models.dev's catalog after the price lists: a slow models.dev held them up for up to 60 s (review 11)
    refresh_modelsdev();
}

/// The providers whose list is public: its name in LOGINS, the list, its file in the data folder.
pub const PUBLIC: [(&str, &str, &str); 3] = [("OpenRouter", "https://openrouter.ai/api/v1/models", "openrouter-models.json"),
    ("Kenari", "https://kenari.id/v1/models", "kenari-models.json"), ("SubRouter", "https://subrouter.ai/api/pricing", "subrouter-pricing.json")];

/// OpenRouter's models that make pictures: its list above has only those that also write.
pub const OPENROUTER_IMAGES: &str = "openrouter-images.json";

/// Its models that write down speech, which are in neither.
pub const OPENROUTER_WRITERS: &str = "openrouter-writers.json";

/// The first of them again, for who has a key there (make.rs).
pub fn refresh_images() {
    refresh_made("https://openrouter.ai/api/v1/models?output_modalities=image", OPENROUTER_IMAGES);
}

pub fn refresh_writers() {
    refresh_made("https://openrouter.ai/api/v1/models?output_modalities=transcription", OPENROUTER_WRITERS);
}

fn refresh_made(url: &str, file: &str) {
    if key("OPENROUTER_API_KEY").is_none() {
        return;
    }
    let _ = list_body(url, None, 10 << 20).and_then(|body| keep_list(file, &body, serde_json::from_str::<Value>(&body).is_ok_and(|v| v["data"].as_array().is_some_and(|d| !d.is_empty())), host_of(url)));
}

/// OpenRouter's models that read aloud, with their voices: neither list above has them.
pub const OPENROUTER_VOICES: &str = "openrouter-voices.json";

/// Mistral's models that read aloud and those that write down speech, and the voices it has.
pub const MISTRAL_VOICES: &str = "mistral-sound.json";

/// That list again, both parts of it with the key.
pub fn refresh_mistral_voices() {
    const URL: &str = "https://api.mistral.ai/v1";
    let Some(k) = key("MISTRAL_API_KEY") else { return };
    let get = |what: &str| list_body(&format!("{URL}/{what}"), Some(&k), 10 << 20).ok().and_then(|b| serde_json::from_str::<Value>(&b).ok());
    let (Some(models), Some(voices)) = (get("models"), get("audio/voices?limit=100")) else { return };
    let v = serde_json::json!({"data": models["data"].as_array().into_iter().flatten().filter(|m| ["audio_speech", "audio_transcription", "audio_transcription_realtime"].iter().any(|c| m["capabilities"][*c] == true)).collect::<Vec<_>>(), "voices": voices["items"]});
    let _ = keep_list(MISTRAL_VOICES, &v.to_string(), v["data"].as_array().is_some_and(|d| !d.is_empty()), host_of(URL));
}

/// Whether `file` in the data folder is not there, or was fetched over a day ago.
pub fn day_old(file: &str) -> bool {
    older(file, 86_400)
}

/// The same for any number of seconds.
pub fn older(file: &str, secs: u64) -> bool {
    !crate::labels::dir().and_then(|d| Ok(std::fs::metadata(d.join(file))?.modified()?)).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < secs))
}

/// Whether that list is due: it is of use at SubRouter and Cheaper Inference too, which sell the same voices and do not name them.
pub fn voices_wanted() -> bool {
    ["OPENROUTER_API_KEY", "SUBROUTER_API_KEY", "CHEAPER_INFERENCE_API_KEY"].iter().any(|k| key(k).is_some()) && day_old(OPENROUTER_VOICES)
}

/// That list again: the prices are in one of OpenRouter's lists, what a model takes in another.
pub fn refresh_voices() {
    const PRICES: &str = "https://openrouter.ai/api/v1/models?output_modalities=speech";
    let get = |url: &str| list_body(url, None, 10 << 20).ok().and_then(|b| serde_json::from_str::<Value>(&b).ok());
    let Some(prices) = get(PRICES) else { return };
    let list = voice_list(&prices, &get("https://openrouter.ai/api/v1/audio/speech/models").unwrap_or_default());
    let _ = keep_list(OPENROUTER_VOICES, &list.to_string(), list["data"].as_array().is_some_and(|d| !d.is_empty()), host_of(PRICES));
}

/// Both in one, with what sound.rs and make.rs read of them: `in` and `out`, dollars a letter or a token (or a second), the
/// voices, the kinds of file, whether it takes directions (`how`), and the most letters at once.
fn voice_list(prices: &Value, takes: &Value) -> Value {
    let all = |v: &Value| v["data"].as_array().cloned().unwrap_or_default();
    let more = all(takes);
    serde_json::json!({"data": all(prices).iter().filter_map(|m| {
        let t = more.iter().find(|x| x["id"] == m["id"]);
        let can = t.and_then(|t| t["output_modalities"].as_array()?.iter().find(|o| o["type"] == "speech")).map(|o| o["supported_parameters"].clone()).unwrap_or_default();
        let price = |k: &str| m["pricing"][k].as_str().and_then(|p| p.parse::<f64>().ok()).or(m["pricing"][k].as_f64()).unwrap_or(0.0);
        let voices = [&m["supported_voices"], &can["voice"]["values"]].into_iter().find(|v| v.as_array().is_some_and(|a| !a.is_empty())).cloned().unwrap_or_else(|| serde_json::json!([]));
        Some(serde_json::json!({"id": m["id"].as_str()?, "name": m["name"].as_str().map(|n| n.split_once(": ").map_or(n, |n| n.1)), "in": price("prompt"), "out": price("completion"), "voices": voices, "formats": can["response_format"]["values"],
            "how": can["instructions"].is_object(), "most": t.and_then(|t| t["input_modalities"].as_array()?.iter().find_map(|i| i["max_characters"].as_u64()))}))
    }).collect::<Vec<_>>()})
}

/// One public list again (`PUBLIC`); Err: why it could not be, the copy from before staying as it is.
pub fn refresh_public(name: &str) -> Result<(), String> {
    let Some((_, url, file)) = PUBLIC.iter().find(|p| p.0 == name) else { return Ok(()) };
    let body = list_body(url, None, 40 << 20)?;
    keep_list(file, &body, serde_json::from_str::<Value>(&body).is_ok_and(|v| v["data"].as_array().is_some_and(|d| !d.is_empty())), host_of(url))
}

/// A list's text; Err says in a few words why there is none, for the picker ("couldn't reach openrouter.ai"). Asked for
/// compressed (OpenRouter's 980 KB came as 130), and given a minute to arrive once it answers: with 15 s for the whole of
/// it, a slow line never renewed OpenRouter's or SubRouter's, and nothing said so (review 33).
fn list_body(url: &str, key: Option<&str>, limit: u64) -> Result<String, String> {
    use std::io::Read;
    let secs = |n| Some(std::time::Duration::from_secs(n));
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_connect(secs(10)).timeout_recv_response(secs(20)).timeout_recv_body(secs(60)).build().into();
    let mut r = http.get(url).header("Accept-Encoding", "gzip");
    if let Some(k) = key {
        r = r.header("Authorization", format!("Bearer {}", k.trim()));
    }
    let host = host_of(url);
    let mut r = r.call().map_err(|e| list_error(&e, host))?;
    let gz = r.headers().get("content-encoding").is_some_and(|v| v == "gzip");
    let bytes = r.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| list_error(&e, host))?;
    let bad = || format!("{host} sent no models");
    if !gz {
        return String::from_utf8(bytes).map_err(|_| bad());
    }
    let data = gz_data(&bytes).ok_or_else(bad)?;
    let mut text = String::new();
    Inflate::new(data).take(limit).read_to_string(&mut text).map_err(|_| bad())?;
    Ok(text)
}

fn list_error(e: &ureq::Error, host: &str) -> String {
    match e {
        ureq::Error::StatusCode(401 | 403) => format!("{host} refused the key"),
        ureq::Error::StatusCode(n) => format!("{host} answered HTTP {n}"),
        ureq::Error::Timeout(_) => format!("{host} didn't answer in time"),
        _ => format!("couldn't reach {host}"),
    }
}

fn keep_list(file: &str, body: &str, usable: bool, host: &str) -> Result<(), String> {
    if !usable {
        return Err(format!("{host} sent no models"));
    }
    let dir = crate::labels::dir().map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{file}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, body).and_then(|()| std::fs::rename(&tmp, dir.join(file))).map_err(|e| format!("its list could not be saved: {e}"))
}

/// At start, for each provider whose list needs its key and has one set (Mortera, CheaperInference, the `Source::List`
/// ones): its model list into the data folder, where `/model` reads it (a slow or absent answer leaves the last copy).
/// The lists to fetch at start, the same rule in the terminal and the desktop app: the public catalogs (OpenRouter, kenari,
/// SubRouter's and TokenRouter's prices, the OAuth providers', OmniRoute's) only when the kept copy is over an hour old,
/// and a keyed provider's list when they are, or when it has none yet (a newly configured provider). Before 0.4.19 the
/// terminal fetched all of them at every start, about 3.7 MB, each parsed whole.
pub(crate) fn lists_to_refresh(dir: Option<&Path>, has_key: impl Fn(&str) -> bool) -> (bool, Vec<&'static Login>) {
    let stale = catalog_stale(dir);
    // (TokenRouter's is among the public ones when they are due: it was fetched twice, review 33)
    (stale, configured_keyed_lists(dir, has_key).into_iter().filter_map(|(l, cached)| (stale && l.url != tokenrouter::URL || !cached).then_some(l)).collect())
}

/// No copy of OpenRouter's list, or one over an hour old.
pub(crate) fn catalog_stale(dir: Option<&Path>) -> bool {
    dir.and_then(|d| std::fs::metadata(d.join("openrouter-models.json")).and_then(|m| m.modified()).ok())
        .is_none_or(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 3600))
}

fn keyed_lists() -> impl Iterator<Item = (&'static Login, String)> {
    LOGINS.iter().filter_map(|l| {
        let name = match l.vars[0] {
            "MORTERA_API_KEY" => "mortera-models.json".into(),
            "CHEAPER_INFERENCE_API_KEY" => "cheaperinference-models.json".into(),
            _ if l.source == Source::List => list_file(l),
            _ => return None,
        };
        Some((l, name))
    })
}

pub(crate) fn configured_keyed_lists(dir: Option<&Path>, has_key: impl Fn(&str) -> bool) -> Vec<(&'static Login, bool)> {
    keyed_lists().filter(|(l, _)| has_key(l.vars[0]))
        .map(|(l, name)| (l, dir.is_some_and(|d| d.join(name).is_file()))).collect()
}

/// Every list of a provider with a key, the public ones too, and when its copy was read (seconds; None: no copy yet): what
/// the window's picker says of each, and renews when asked.
pub(crate) fn configured_lists(dir: Option<&Path>, has_key: impl Fn(&str) -> bool) -> Vec<(&'static Login, Option<u64>)> {
    let public = PUBLIC.iter().filter_map(|(name, _, file)| Some((LOGINS.iter().find(|l| l.name == *name)?, file.to_string())));
    let read = |file: &str| std::fs::metadata(dir?.join(file)).and_then(|m| m.modified()).ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
    public.chain(keyed_lists()).filter(|(l, _)| has_key(l.vars[0])).map(|(l, file)| (l, read(&file))).collect()
}

/// One provider's list again, public or by its key; Err: why not (`list_error`).
pub fn refresh_list(l: &Login) -> Result<(), String> {
    if PUBLIC.iter().any(|p| p.0 == l.name) { refresh_public(l.name) } else { refresh_lists(l.vars).into_iter().next().unwrap_or(Ok(())) }
}

/// The model lists for configured providers, each whose variable is in `only` (all of them when empty): a key just saved
/// fetches its provider's list alone. TokenRouter's is its public catalog (model-specific APIs and pricing), read with no
/// key, so /model lists its models before one is saved; the sweep of all lists leaves it to `refresh_openrouter`.
pub fn refresh_lists(only: &[&str]) -> Vec<Result<(), String>> {
    keyed_lists().filter(|(l, _)| if only.is_empty() { l.url != tokenrouter::URL } else { only.contains(&l.vars[0]) }).filter_map(|(l, name)| {
        let host = host_of(l.url);
        let body = if l.url == tokenrouter::URL {
            list_body(tokenrouter::PRICING_URL, None, 4 << 20)
        } else {
            list_body(&format!("{}/models", l.url), Some(&key(l.vars[0])?), 20 << 20)
        };
        Some(body.and_then(|body| keep_list(&name, &body, list_ok(l, &body), host)))
    }).collect()
}

/// A list worth keeping: TokenRouter's catalog with a text model in it (an image-only or broken one would empty /model), any
/// other with models.
fn list_ok(l: &Login, body: &str) -> bool {
    serde_json::from_str::<Value>(body).is_ok_and(|v| if l.url == tokenrouter::URL {
        tokenrouter::models(&v).next().is_some()
    } else {
        v["data"].as_array().is_some_and(|d| !d.is_empty())
    })
}

/// Where a `Source::List` provider's /models is kept in the data folder.
fn list_file(l: &Login) -> String {
    format!("{}-models.json", l.name.to_lowercase().replace(' ', "-"))
}

/// models.dev's catalog (MIT), trimmed: `trim_modelsdev`'s lines for the providers in LOGINS. The built-in copy is the data
/// folder's modelsdev4.tsv as a release found it (`gzip -9n < ~/.local/share/tazuna/modelsdev4.tsv > src/modelsdev.tsv.gz`);
/// the data folder's is renewed at most once a day (`refresh_modelsdev`). modelsdev2: the window column (2026-11-27), in a
/// file of its own, since a tazuna before it reads only lines of five columns and would have lost every models.dev row.
/// modelsdev3: Claude's models too (2026-11-30), so a copy trimmed without them (an unchanged catalog keeps its copy) is
/// not read as current. modelsdev4: whether a model takes pictures (2027-01-01, see.rs), for the same reason.
const MODELSDEV_URL: &str = "https://models.dev/api.json";
pub(crate) const MODELSDEV: &str = "modelsdev4.tsv";
const MODELSDEV_BUILTIN: &[u8] = include_bytes!("modelsdev.tsv.gz");

/// A gzip file's deflate data (RFC 1952: the header and its optional fields skipped).
pub(crate) fn gz_data(b: &[u8]) -> Option<&[u8]> {
    if b.len() < 18 || b[..3] != [0x1f, 0x8b, 8] {
        return None;
    }
    let flags = b[3];
    let mut i = 10;
    if flags & 4 != 0 {
        i += 2 + u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize;
    }
    for bit in [8, 16] {
        if flags & bit != 0 {
            i += b.get(i..)?.iter().position(|&c| c == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        i += 2;
    }
    b.get(i..)
}

/// A gzip file's contents (at most 64 MB).
pub(crate) fn gunzip(b: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_with_limit(gz_data(b)?, 64 << 20).ok()
}

/// The first `most` bytes of what is packed in `b`, or as far as it unpacks; `b` itself when it is not packed after all.
pub(crate) fn gunzip_start(b: &[u8], most: usize) -> Vec<u8> {
    use std::io::Read;
    let Some(packed) = gz_data(b) else { return b.to_vec() };
    let mut out = Vec::new();
    let _ = Inflate::new(packed).take(most as u64).read_to_end(&mut out);
    out
}

/// Deflate data read as it inflates: the refresh parses models.dev's catalog from it without holding the 6.5 MB it
/// inflates to (0.1.196's refresh peaked 13 MB over the start's, review 11). A packed recording is read this way too (rec.rs).
pub(crate) struct Inflate<R> {
    from: R,
    state: Box<miniz_oxide::inflate::stream::InflateState>,
    end: bool,
}

impl<R: std::io::BufRead> Inflate<R> {
    pub(crate) fn new(from: R) -> Self {
        Inflate { from, state: miniz_oxide::inflate::stream::InflateState::new_boxed(miniz_oxide::DataFormat::Raw), end: false }
    }
}

impl<R: std::io::BufRead> std::io::Read for Inflate<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        use miniz_oxide::{MZFlush, MZStatus, inflate::stream::inflate};
        while !self.end && !out.is_empty() {
            let r = inflate(&mut self.state, self.from.fill_buf()?, out, MZFlush::None);
            self.from.consume(r.bytes_consumed);
            match r.status {
                Ok(MZStatus::StreamEnd) => self.end = true,
                Ok(_) if r.bytes_written > 0 => {}
                Ok(_) if r.bytes_consumed > 0 => continue,
                _ => return Err(std::io::Error::other("a broken or cut gzip stream")),
            }
            return Ok(r.bytes_written);
        }
        Ok(0)
    }
}

/// What the picker reads of a models.dev model; the rest of its entry is skipped as it is read.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct MdModel {
    tool_call: Value,
    reasoning: Value,
    reasoning_options: Value,
    modalities: Value,
    cost: Value,
    limit: Value,
}

/// models.dev's api.json, read from `r` as it comes: for each provider in LOGINS its lines (`model_lines`), made as soon as
/// the provider is read; the other providers are skipped unread. Holding every listed provider's models until the end
/// peaked 9 MB over the start's.
fn modelsdev_providers(r: &mut dyn std::io::Read) -> Option<std::collections::HashMap<String, String>> {
    use std::collections::{BTreeMap, HashMap};
    struct Listed(HashMap<String, String>);
    impl<'de> serde::Deserialize<'de> for Listed {
        fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct Each;
            impl<'de> serde::de::Visitor<'de> for Each {
                type Value = Listed;
                fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                    f.write_str("models.dev's providers")
                }
                fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<Listed, A::Error> {
                    #[derive(serde::Deserialize, Default)]
                    #[serde(default)]
                    struct Provider {
                        models: BTreeMap<String, MdModel>,
                    }
                    let mut out = HashMap::new();
                    while let Some(id) = m.next_key::<String>()? {
                        if LOGINS.iter().any(|l| matches!(l.source, Source::ModelsDev(x) if x == id)) {
                            out.insert(id, model_lines(&m.next_value::<Provider>()?.models));
                        } else {
                            m.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                    Ok(Listed(out))
                }
            }
            d.deserialize_map(Each)
        }
    }
    serde_json::from_reader::<_, Listed>(std::io::BufReader::new(r)).ok().map(|l| l.0)
}

/// A provider's models as `trim_modelsdev` lines: each chat model that calls tools (Claude's too since modelsdev3, for the
/// own loop on that provider's key), with its input, output and cached-input price per M (empty where none is listed, or
/// below 0 or above $1,000: not a price), its effort levels ("*": it reasons, levels not named) and its window in tokens:
/// `limit.input` with an "i" after it where listed (input alone; the output has its own budget), else `limit.context`
/// (input and output together); empty where neither is. Last whether it takes pictures (1 or 0; empty: not said).
fn model_lines(ms: &std::collections::BTreeMap<String, MdModel>) -> String {
    let mut out = String::new();
    for (m, v) in ms {
        let text = v.modalities["output"].as_array().is_none_or(|o| o.iter().any(|x| x == "text"));
        if v.tool_call != true || !text || m.contains(char::is_whitespace) {
            continue;
        }
        let n = |k: &str| v.cost[k].as_f64().filter(|x| price_ok(*x)).map(|x| x.to_string()).unwrap_or_default();
        let named: Vec<&str> = v.reasoning_options.as_array().into_iter().flatten().filter(|o| o["type"] == "effort")
            .flat_map(|o| o["values"].as_array().into_iter().flatten().filter_map(Value::as_str)).collect();
        let levels = if !named.is_empty() { named.join(" ") } else if v.reasoning == true { "*".into() } else { String::new() };
        let window = match (v.limit["input"].as_u64().filter(|w| *w > 0), v.limit["context"].as_u64().filter(|w| *w > 0)) {
            (Some(i), _) => format!("{i}i"),
            (None, Some(c)) => c.to_string(),
            _ => String::new(),
        };
        let sees = v.modalities["input"].as_array().map_or("", |i| if i.iter().any(|x| x == "image") { "1" } else { "0" });
        out.push_str(&format!("{m}\t{}\t{}\t{}\t{levels}\t{window}\t{sees}\n", n("input"), n("output"), n("cache_read")));
    }
    out
}

/// models.dev's api.json down to what the picker reads, for the providers in LOGINS: an "=id" line per provider, then its
/// `model_lines`. 6.5 MB becomes ~130 KB. None for a file that is not models.dev's (too few providers in it).
fn trim_modelsdev(r: &mut dyn std::io::Read) -> Option<String> {
    let all = modelsdev_providers(r)?;
    let mut out = String::new();
    let mut found = vec![];
    for l in LOGINS {
        let Source::ModelsDev(id) = l.source else { continue };
        let Some(lines) = all.get(id).filter(|_| !found.contains(&id)) else { continue };
        found.push(id);
        out.push_str(&format!("={id}\n{lines}"));
    }
    (found.len() >= 10).then_some(out)
}

/// A price per M tokens that can be one: none below 0 or above $1,000 (a negative one made every call earn money against
/// the caps).
fn price_ok(x: f64) -> bool {
    (0.0..=1000.0).contains(&x)
}

/// When a catalog copy was fetched (its "#at" line, Unix seconds; 0: an older copy without one).
fn fetched_at(tsv: &str) -> u64 {
    tsv.lines().take_while(|l| l.starts_with('#')).find_map(|l| l.strip_prefix("#at ")?.parse().ok()).unwrap_or(0)
}

/// The catalog /model reads: the data folder's copy where it is newer than the binary's own (after an upgrade the binary's
/// is), with every provider it lacks from the binary's (one renamed upstream vanished, review 11).
pub(crate) fn modelsdev_tsv(dir: Option<&Path>) -> String {
    let builtin = gunzip(MODELSDEV_BUILTIN).and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    let Some(cache) = dir.and_then(|d| std::fs::read_to_string(d.join(MODELSDEV)).ok()).filter(|t| fetched_at(t) > fetched_at(&builtin)) else {
        return builtin;
    };
    let have: std::collections::HashSet<&str> = cache.lines().filter(|l| l.starts_with('=')).collect();
    let mut keep = false;
    let missing: String = builtin.lines().filter(|l| {
        if l.starts_with('=') {
            keep = !have.contains(l);
        }
        keep
    }).map(|l| format!("{l}\n")).collect();
    cache + &missing
}

/// models.dev's catalog into the data folder, at most once a day, in the background: with its ETag, so an unchanged
/// catalog answers 304 and costs nothing but the request; gzipped on the wire (~650 KB for 6.5 MB), inflated as it is
/// read. A failed or odd answer leaves the last copy, and without one the built-in.
pub fn refresh_modelsdev() {
    if let Ok(dir) = crate::labels::dir() {
        refresh_modelsdev_at(MODELSDEV_URL, &dir);
    }
}

fn refresh_modelsdev_at(url: &str, dir: &Path) {
    let path = dir.join(MODELSDEV);
    let fresh = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() < 86_400);
    if fresh {
        return;
    }
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let etag = old.lines().next().and_then(|l| l.strip_prefix("#etag ")).unwrap_or_default();
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(60))).http_status_as_error(false).build().into();
    let mut req = http.get(url).header("Accept-Encoding", "gzip");
    if !etag.is_empty() {
        req = req.header("If-None-Match", etag);
    }
    let Ok(mut r) = req.call() else { return };
    match r.status().as_u16() {
        // unchanged: the copy counts as fresh for another day
        304 => {
            let _ = std::fs::File::options().append(true).open(&path).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        }
        200 => {
            let tag = r.headers().get("etag").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
            let gz = r.headers().get("content-encoding").is_some_and(|v| v == "gzip");
            let body = r.body_mut().with_config().limit(64 << 20);
            let t = if gz {
                let Ok(bytes) = body.read_to_vec() else { return };
                gz_data(&bytes).and_then(|data| trim_modelsdev(&mut Inflate::new(data)))
            } else {
                // one reader type for both: each is a parser's worth of binary
                trim_modelsdev(&mut body.reader())
            };
            let Some(t) = t else { return };
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let tmp = dir.join(format!("{MODELSDEV}.tmp"));
            if std::fs::write(&tmp, format!("#etag {tag}\n#at {now}\n{t}")).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
                // the copies before modelsdev4 (an older tazuna fetches its own again if it still runs)
                for old in ["modelsdev.tsv", "modelsdev2.tsv", "modelsdev3.tsv"] {
                    let _ = std::fs::remove_file(dir.join(old));
                }
            }
        }
        _ => {}
    }
}

/// The model servers tazuna looks for on this machine at start (OMP's local engines): name, API, the key variable a server
/// that wants one reads (none needed otherwise), and what its list must name as owner where others use the port too
/// (8080, 8000). Price 0, trusted: the code stays on this machine.
const LOCAL: [(&str, &str, &str, &str); 4] = [
    ("Ollama", "http://127.0.0.1:11434/v1", "OLLAMA_LOCAL_API_KEY", ""),
    ("LM Studio", "http://127.0.0.1:1234/v1", "LM_STUDIO_API_KEY", ""),
    ("llama.cpp", "http://127.0.0.1:8080/v1", "LLAMA_CPP_API_KEY", "llamacpp"),
    ("vLLM", "http://127.0.0.1:8000/v1", "VLLM_API_KEY", "vllm"),
];
const LOCAL_FILE: &str = "local-models.json";

/// The local servers found at start (`refresh_local`), by name.
pub fn local_running() -> Vec<String> {
    let found: Value = crate::labels::dir().ok().and_then(|d| std::fs::read_to_string(d.join(LOCAL_FILE)).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    found.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

/// A model server on this machine, by its name.
pub fn on_this_machine(name: &str) -> bool {
    LOCAL.iter().any(|l| l.0 == name)
}

/// One of the local servers' APIs (what `--data trusted` lets through: the code does not leave the machine).
pub fn local_server(url: &str) -> bool {
    LOCAL.iter().any(|l| l.1 == url.trim_end_matches('/'))
}

/// At start, in the background: which local servers answer and what they list, into the data folder (a refused port
/// answers at once; one that hangs waits 1.5 s). Rewritten each start, so a stopped server leaves the picker. True: other
/// models than before.
pub fn refresh_local() -> bool {
    let found = probe_local(&LOCAL);
    let ids = |v: &Value| v.as_object().into_iter().flatten().map(|(n, s)| (n.clone(), s["data"].as_array().into_iter().flatten().map(|m| m["id"].clone()).collect::<Vec<_>>())).collect::<Vec<_>>();
    let mut changed = false;
    if let Ok(dir) = crate::labels::dir() {
        let old: Value = std::fs::read_to_string(dir.join(LOCAL_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        changed = ids(&old) != ids(&found);
        let tmp = dir.join(format!("{LOCAL_FILE}.tmp"));
        if std::fs::write(&tmp, found.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(LOCAL_FILE));
        }
    }
    changed
}

/// Whether a program listens at `url`, an address of this computer: one that does is there at once. Windows tries a closed port
/// again for two seconds: asked for a list one after the other, the four held up the start by six where Claude cannot run, and a
/// gateway that was not running (OmniRoute's, Antseed's) every opened conversation by three (until 0.37.0). `localhost` is
/// either of its two addresses, both asked at once.
fn listens(url: &str) -> bool {
    let at = url.trim_start_matches("http://").split('/').next().unwrap_or_default();
    let all: Vec<std::net::SocketAddr> = match at.strip_prefix("localhost:") {
        Some(port) => ["127.0.0.1", "[::1]"].iter().filter_map(|h| format!("{h}:{port}").parse().ok()).collect(),
        None => at.parse().into_iter().collect(),
    };
    if all.is_empty() { return true }
    let (tx, rx) = std::sync::mpsc::channel();
    for a in all {
        let tx = tx.clone();
        std::thread::spawn(move || tx.send(std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_millis(250)).is_ok()));
    }
    drop(tx);
    rx.iter().any(|there| there)
}

/// Each of `servers` that answers with a list (and names the owner it must): {name: {url, data}}.
/// No key goes with the probe: whatever answers on those ports gets none before it is known to be the server (a server that
/// wants one is not found, and its models are set up by hand). Ollama's models that run elsewhere (a cloud model, or one
/// built FROM one: its /api/tags names a remote host or model) are left out, as not on this machine.
fn probe_local(servers: &[(&str, &str, &str, &str)]) -> Value {
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_millis(1500))).build().into();
    let get = |url: String| http.get(url).call().ok().and_then(|mut r| r.body_mut().read_to_string().ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let mut found = serde_json::Map::new();
    // (all asked at once whether anything is there, off the start's path or on it: see `listens`)
    let there: Vec<bool> = std::thread::scope(|t| servers.iter().map(|(_, url, ..)| t.spawn(|| listens(url))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap_or(false)).collect());
    for ((name, url, _, owner), _) in servers.iter().zip(there).filter(|(_, there)| *there) {
        let Some(mut v) = get(format!("{url}/models")) else { continue };
        if *name == "Ollama" {
            let tags = get(format!("{}/api/tags", url.trim_end_matches("/v1"))).unwrap_or_default();
            let remote: Vec<&str> = tags["models"].as_array().into_iter().flatten()
                .filter(|m| m["remote_host"].as_str().is_some_and(|h| !h.is_empty()) || m["remote_model"].as_str().is_some_and(|r| !r.is_empty()))
                .filter_map(|m| m["name"].as_str().or(m["model"].as_str())).collect();
            if let Some(d) = v["data"].as_array_mut() {
                d.retain(|m| !m["id"].as_str().is_some_and(|id| remote.contains(&id)));
            }
        }
        if v["data"].as_array().is_some_and(|d| !d.is_empty() && (owner.is_empty() || d.iter().any(|m| m["owned_by"] == *owner))) {
            found.insert(name.to_string(), serde_json::json!({"url": url, "data": v["data"]}));
        }
    }
    Value::Object(found)
}

/// The local servers' models as picker rows: what each lists, but Ollama's cloud models (…:cloud, …-cloud run on
/// ollama.com) and embedding models.
fn local_choices(list: &Value, file: &Value) -> Vec<Choice> {
    let mut out = vec![];
    for (name, url, var, _) in LOCAL {
        for m in list[name]["data"].as_array().into_iter().flatten() {
            let Some(id) = m["id"].as_str() else { continue };
            if id.ends_with("cloud") || id.contains("embed") {
                continue;
            }
            out.push(Choice {
                model: id.to_string(),
                label: id.to_string(),
                route: Some((url.to_string(), var.to_string(), route_price(0.0, 0.0, None))),
                place: format!("{name} on this machine"),
                efforts: vec![],
                price: "free".into(),
                note: format!("{name} on this machine: the code stays here; tools, cache and quality not measured"),
                stale: false,
                state: State::Ready,
                bench: scores(file, id).0,
                aa: scores(file, id).1,
                pins: vec![],
            });
        }
    }
    out
}

/// A sign-in's model priced by its own list (Devin's, devin.rs `catalog`): USD per million (input, cached, output); all 0
/// while the list says it is free and its promotion has not ended (the record is up to a day old); None where it lists no
/// price. The picker and the engine's receipt read this alone.
pub fn listed_price(m: &Value, now: u64) -> Option<(f64, f64, f64)> {
    if m["free"] == true && m["free_until"].as_u64().is_none_or(|t| t > now) {
        return Some((0.0, 0.0, 0.0));
    }
    let p = m["price"].as_array()?;
    Some((p.first()?.as_f64()?, p.get(1)?.as_f64()?, p.get(2)?.as_f64()?))
}

/// `listed_price` for the model of the sign-in whose variable is `var`, from its record; None for a key's route.
pub fn signed_listed(var: &str, model: &str) -> Option<(f64, f64, f64)> {
    crate::oauth::models(sign_in_of(var)?).iter().find(|m| m["id"] == model).and_then(|m| listed_price(m, crate::mcpc::now()))
}

/// A sign-in's row with what its list says it costs in the price column: "4 / 20", "free", "free until Dec 9, 07:59 UTC"
/// (the exact moment in UTC once it is a day or more away, "free for 5 h" within the day: `accounts::free_end`); where
/// the list gives no price the row stays "plan", with a credits plan's multiplier in its name ("SWE-2.1 (6x credits)",
/// as Windsurf's picker shows it). A priced row leaves the multiplier out: on Devin's quota the tokens at those prices
/// are what is billed, and effort levels at one price differ only in it (Opus 5.5 Low 35x, Max 150x, both $4 / $20).
fn priced_by_list(mut c: Choice, m: &Value, listed: Option<(f64, f64, f64)>, now: u64) -> Choice {
    match listed {
        Some((i, cached, o)) if i > 0.0 || o > 0.0 => c.price = price_text(i, o, Some(cached)),
        Some(_) => c.price = m["free_until"].as_i64().map_or_else(|| "free".into(), |end| crate::accounts::free_end(end, now as i64)),
        None => if let Some(x) = m["credits"].as_f64().filter(|x| *x > 0.0 && *x != 1.0 && c.price == "plan") {
            c.label = format!("{} ({x}x credits)", c.label);
        },
    }
    c
}

/// A row of a provider in LOGINS: the first of its key variables that holds a key, its price ("plan" on a subscription,
/// with the listed price as its reference where there is one, else 0: never a made-up one; "free" at 0, empty where none
/// is listed: the engine reads one from the provider's list, else --price sets one), the line on its terms first in the
/// note.
fn login_row(l: &Login, id: &str, price: Option<(f64, f64, Option<f64>)>, efforts: Vec<String>, file: &Value, trusted: &impl Fn(&str) -> bool) -> Choice {
    let var = l.vars.iter().copied().find(|v| key(v).is_some()).unwrap_or(l.vars[0]);
    let (route, shown, what) = match price {
        _ if l.plan => (price.map_or(route_price(0.0, 0.0, None), |(i, o, c)| route_price(i, o, c)), "plan".to_string(), format!("on your {} subscription", l.name)),
        Some((i, o, c)) => (route_price(i, o, c), if i == 0.0 && o == 0.0 { "free".into() } else { price_text(i, o, c) }, String::new()),
        None => (String::new(), String::new(), "no price listed: --price IN,CACHED,OUT (USD per M) sets one for the spend cap".into()),
    };
    let from = if matches!(l.source, Source::ModelsDev(_)) { "models.dev" } else { "its list" };
    let checked = format!("not checked yet: {}effort levels, cache and quality not measured", if l.plan { String::new() } else { format!("prices from {from}; ") });
    let name = id.rsplit('/').next().unwrap_or(id);
    Choice {
        model: id.to_string(),
        label: id.to_string(),
        route: Some((l.url.to_string(), var.to_string(), route)),
        place: l.name.to_string(),
        efforts,
        price: shown,
        note: crate::ui::said_together([l.note, &what, &checked]),
        stale: false,
        state: if key(var).is_none() {
            State::NoKey
        } else if !trusted(l.host()) {
            State::Untrusted
        } else {
            State::Ready
        },
        bench: scores(file, name).0,
        aa: scores(file, name).1,
        pins: vec![],
    }
}

/// The models.dev providers' rows from `trim_modelsdev`'s lines.
fn modelsdev_choices(tsv: &str, file: &Value, trusted: &impl Fn(&str) -> bool) -> Vec<Choice> {
    let mut out = vec![];
    let mut at: Vec<&Login> = vec![];
    for line in tsv.lines().filter(|l| !l.starts_with('#')) {
        if let Some(id) = line.strip_prefix('=') {
            at = LOGINS.iter().filter(|l| matches!(l.source, Source::ModelsDev(m) if m == id)).collect();
            continue;
        }
        let [id, input, output, cached, levels, ..] = line.split('\t').collect::<Vec<_>>()[..] else { continue };
        let n = |x: &str| x.parse::<f64>().ok().filter(|x| price_ok(*x));
        // 0 / 0 is no price listed (a gateway's router, Kilo's openrouter/auto, NanoGPT's auto-model, bills the model it
        // picks), unless the id says free; a plan's rows are "plan" whatever is listed
        let free = id.contains(":free") || id.contains("-free");
        let zero = n(input) == Some(0.0) && n(output) == Some(0.0);
        // OpenCode Zen's free models are OpenCode's own (its terms): its paid ones stay
        if (zero || free) && at.iter().any(|l| l.name == "OpenCode Zen") {
            continue;
        }
        let price = n(input).zip(n(output)).filter(|_| !zero || free).map(|(i, o)| (i, o, n(cached)));
        let efforts: Vec<String> = match levels {
            "*" => claude_efforts(id).unwrap_or_else(|| LEVELS.iter().map(|e| e.to_string()).collect()),
            l => l.split_whitespace().map(String::from).collect(),
        };
        out.extend(at.iter().map(|l| login_row(l, id, price, efforts.clone(), file, trusted)));
    }
    out
}

/// A `Source::List` provider's rows from its /models: each id, no price of its own (the engine reads the list's, if any).
fn list_choices(l: &Login, list: &Value, md: &str, file: &Value, trusted: &impl Fn(&str) -> bool) -> Vec<Choice> {
    // the effort levels of its service's models.dev catalog (`levels`): Qwen Cloud's Token Plan had none to choose, and its
    // models ran at the provider's default (the user, 2026-11-23)
    let levels = |id: &str| -> Vec<String> {
        if l.levels.is_empty() {
            return vec![];
        }
        let head = format!("={}", l.levels);
        let listed = md.lines().skip_while(|x| *x != head).skip(1).take_while(|x| !x.starts_with('='))
            .find_map(|x| x.split('\t').collect::<Vec<_>>().get(..5).filter(|f| f[0] == id).map(|f| f[4].to_string()));
        match listed.as_deref() {
            None | Some("*") => LEVELS.iter().map(|e| e.to_string()).collect(),
            Some(ls) => ls.split_whitespace().map(String::from).collect(),
        }
    };
    list["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str())
        // chat models only: a plan's list also holds image, video and voice models (Qwen Cloud's: wan3.0-video, qwen-audio-…)
        .filter(|id| { let id = id.to_lowercase(); !["embed", "image", "video", "audio", "tts", "asr", "realtime", "rerank", "t2v", "i2v", "r2v"].iter().any(|w| id.contains(w)) })
        .map(|id| login_row(l, id, l.price, levels(id), file, trusted)).collect()
}

/// A model's input window in tokens, for the own loop's share of it and auto-compaction: models.dev's for the provider at
/// `url` (its own section), else the entry in the provider's model list as tazuna keeps it (OpenRouter, Kenari, OmniRoute,
/// Mortera, CheaperInference and the `Source::List` providers), else the largest models.dev lists for the id anywhere (a
/// small one would compact early: OpenRouter's llama-3.3-70b read 12,288 from another provider's section against its
/// 131,072, review of 2026-11-27); None for a server on this machine (its own setting decides: engine.rs `own_window`) or
/// where none is listed.
pub fn context_window(url: &str, model: &str) -> Option<(u64, bool)> {
    let url = url.trim_end_matches('/');
    let host = url.split("://").nth(1).unwrap_or(url);
    // Antseed's gateway is here, but its models are the sellers': their windows, from its list or models.dev
    if !is_antseed(url) && (local_server(url) || ["localhost", "127.", "[::1]", "0.0.0.0"].iter().any(|h| host.starts_with(h))) {
        return None;
    }
    let dir = crate::labels::dir().ok();
    let own = LOGINS.iter().find_map(|l| match l.source { Source::ModelsDev(id) if l.url == url => Some(id), _ => None });
    let (mine, largest) = window_in(&modelsdev_tsv(dir.as_deref()), own, model);
    let kept = || {
        let list: Value = serde_json::from_str(&std::fs::read_to_string(dir.as_ref()?.join(kept_list(url)?)).ok()?).ok()?;
        if is_antseed(url) {
            return antseed_window(&list, model);
        }
        list["data"].as_array()?.iter().find(|m| m["id"] == model).and_then(listed_window)
    };
    // a sign-in whose list names each model's window (Devin's): that, before models.dev knows its ids
    let signed = || LOGINS.iter().filter(|l| !l.sign_in().is_empty() && l.url == url)
        .find_map(|l| crate::oauth::models(l).iter().find(|m| m["id"] == model)?["window"].as_u64().map(|w| (w, false)));
    mine.or_else(signed).or_else(kept).or(largest)
}

/// The window models.dev gives `model` in the section `own`, and the largest it gives it in any section; each with whether
/// it counts input alone.
fn window_in(tsv: &str, own: Option<&str>, model: &str) -> (Option<(u64, bool)>, Option<(u64, bool)>) {
    let (mut section, mut mine, mut largest) = ("", None, None::<(u64, bool)>);
    for line in tsv.lines() {
        if let Some(s) = line.strip_prefix('=') {
            section = s;
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        let Some(w) = f.get(5).filter(|_| f[0] == model).and_then(|w| Some((w.trim_end_matches('i').parse::<u64>().ok()?, w.ends_with('i')))) else { continue };
        if Some(section) == own {
            mine = Some(w);
        }
        if largest.is_none_or(|l| w.0 > l.0) {
            largest = Some(w);
        }
    }
    (mine, largest)
}

/// The model's window from a provider's model list entry, and whether it counts input alone: an input cap where one is
/// named (`max_input_tokens`: OmniRoute, Anthropic), else a whole context: OpenRouter's `context_length` (and its top
/// provider's), others' `context_window`, Mistral's `max_context_length`, vLLM's `max_model_len`. A llama.cpp-style
/// server's `meta.n_ctx` comes before those: what it was started with, where a length beside it can be the model's most.
pub fn listed_window(m: &Value) -> Option<(u64, bool)> {
    if let Some(n) = m["max_input_tokens"].as_u64().filter(|n| *n > 0) {
        return Some((n, true));
    }
    [&m["meta"]["n_ctx"], &m["context_length"], &m["top_provider"]["context_length"], &m["context_window"], &m["max_context_length"], &m["max_model_len"]]
        .iter().find_map(|v| v.as_u64().filter(|n| *n > 0)).map(|n| (n, false))
}

/// Where tazuna keeps the model list of the provider at `url` in the data folder (`refresh_openrouter`,
/// `refresh_omniroute`, `refresh_lists`); None for one it keeps none of.
pub(crate) fn kept_list(url: &str) -> Option<String> {
    let url = listed(url);
    if let Some((_, name)) = keyed_lists().find(|(l, _)| l.url == url) {
        return Some(name);
    }
    [("https://openrouter.ai/api/v1", "openrouter-models.json"), ("https://kenari.id/v1", "kenari-models.json"), (OMNIROUTE, "omniroute-models.json"), (ANTSEED, ANTSEED_FILE)]
        .iter().find(|(u, _)| *u == url).map(|(_, n)| n.to_string())
}

/// The API a provider's models all take ("chat", "responses", "messages"), by its URL; None: by the model's name.
pub fn api_of(url: &str) -> Option<&'static str> {
    let url = listed(url);
    if local_server(url) {
        return Some("chat");
    }
    LOGINS.iter().find(|l| l.url == url && !l.api.is_empty()).map(|l| l.api)
}

/// The provider a row's route belongs to, by its URL and key variable (Fireworks and Fire Pass share a URL).
pub fn login_of(c: &Choice) -> Option<&'static Login> {
    let (url, var, _) = c.route.as_ref()?;
    if model_servers::is_key(var) { None } else { login_at(url, var) }
}

/// The provider whose API and key these are: by URL and key variable (MiniMax Plan and MiniMax share a URL, Fire Pass and
/// Fireworks), else by URL alone.
/// Whether the plan pays at `url`: every provider tazuna knows there is a plan (Qwen Cloud's Token Plan). Its model list
/// names no prices, and a headless run on it was refused for the spend cap's sake until 0.3.6 (the bench passed
/// `--price 0,0,0`).
pub fn plan_pays_at(url: &str) -> bool {
    let url = url.trim_end_matches('/');
    let mut at = LOGINS.iter().filter(|l| l.url == url).peekable();
    at.peek().is_some() && at.all(|l| l.plan)
}

fn login_at(url: &str, var: &str) -> Option<&'static Login> {
    let url = listed(url);
    LOGINS.iter().find(|l| l.url == url && l.vars.contains(&var)).or_else(|| LOGINS.iter().find(|l| l.url == url))
}

/// The other checked providers of the route `key_env` belongs to, cheapest first, as `TAZUNA_ROUTES` ("url key-env; ...",
/// only keys that are set): a live own-loop session goes on there when its provider refuses or fails. SubRouter keeps a
/// route's calls on one provider and does not forward a refusal: a6aa's content filter refused "when were you developed"
/// twice and the session just failed, while znu in the same route answered (2026-11-05).
pub fn fallbacks(routes: &Path, key_env: &str) -> String {
    let file: Value = std::fs::read_to_string(routes).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for r in file["routes"].as_object().into_iter().flatten().map(|(_, r)| r) {
        let pins: Vec<(f64, &str)> = r["pinned"].as_object().into_iter().flatten()
            .filter_map(|(_, p)| Some((p["price"][0].as_f64().unwrap_or(0.0), p["key_env"].as_str()?))).collect();
        if r["key_env"].as_str() != Some(key_env) && !pins.iter().any(|(_, k)| *k == key_env) {
            continue;
        }
        let url = r["url"].as_str().unwrap_or_default();
        let mut others: Vec<(f64, &str)> = pins.into_iter().filter(|(_, k)| *k != key_env && key(k).is_some()).collect();
        others.sort_by(|a, b| a.0.total_cmp(&b.0));
        return others.iter().map(|(_, k)| format!("{url} {k}")).collect::<Vec<_>>().join("; ");
    }
    String::new()
}

/// SubRouter's balance in USD, read with an API key (SUBROUTER_API_KEY, else any route key; none set: nothing is
/// sent), never the account login. Its billing endpoints count in the unit its public status names: on 2026-11-02 that
/// was CNY at 6.8 to the dollar ((granted - used) / 6.8 matched the account page to the cent); by 2026-11-21 it was USD
/// (`quota_display_type`), and the same division showed $0.046 for the user's $0.32. So the status decides, and without
/// it the value stands as the endpoints give it.
pub fn subrouter_balance() -> Option<f64> {
    let key = key("SUBROUTER_API_KEY")
        .or_else(|| std::env::vars().find(|(k, _)| k.starts_with("SUBROUTER_ROUTE_") && k.ends_with("_KEY")).map(|(_, v)| v))?;
    newapi_balance("https://subrouter.ai", &key)
}

/// What is left on a new-api gateway (SubRouter, TokenRouter) at `host`, in USD, with the key `key`: its billing endpoints
/// as SubRouter's above. A key without a limit reads 100000000 there (new-api's placeholder for "unlimited"): no reading,
/// not a balance (TokenRouter, 2026-11-26).
pub fn newapi_balance(host: &str, key: &str) -> Option<f64> {
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(10))).build().into();
    let get = |path: &str| -> Option<Value> {
        let mut r = http.get(format!("{host}{path}")).header("Authorization", format!("Bearer {}", key.trim())).call().ok()?;
        serde_json::from_str(&r.body_mut().read_to_string().ok()?).ok()
    };
    newapi_left(&get("/v1/dashboard/billing/subscription")?, &get("/v1/dashboard/billing/usage")?, &get("/api/status").unwrap_or_default())
}

/// What SubRouter has charged the account so far, in USD: the usage part of `newapi_balance`, which an unlimited key has
/// too. Its unit is read once (`in_usd`).
pub fn subrouter_used(base: &str, key: &str) -> Option<f64> {
    static STATUS: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(4))).build().into();
    let get = |path: &str, key: Option<&str>| -> Option<Value> {
        let r = http.get(format!("{base}{path}"));
        let mut r = if let Some(k) = key { r.header("Authorization", format!("Bearer {}", k.trim())) } else { r }.call().ok()?;
        serde_json::from_str(&r.body_mut().read_to_string().ok()?).ok()
    };
    let used = get("/v1/dashboard/billing/usage", Some(key))?["total_usage"].as_f64()? / 100.0;
    let status = match STATUS.get() {
        Some(s) => s,
        None => {
            let s = get("/api/status", None)?;
            STATUS.get_or_init(|| s)
        }
    };
    Some(in_usd(used, status))
}

/// A model's lowest and highest price (input, cached, output, per token) among SubRouter's providers that state one per
/// token, from its kept list. None: not listed, or its providers all ask the same.
pub fn subrouter_range(model: &str) -> Option<[(f64, f64, f64); 2]> {
    price_range(&subrouter_list()?, model).filter(|[low, high]| low != high)
}

/// The lowest price there, which a call is counted at (its `/models` states none).
pub fn subrouter_price(model: &str) -> Option<(f64, f64, f64)> {
    price_range(&subrouter_list()?, model).map(|r| r[0])
}

fn subrouter_list() -> Option<String> {
    std::fs::read_to_string(crate::labels::dir().ok()?.join("subrouter-pricing.json")).ok()
}

fn price_range(list: &str, model: &str) -> Option<[(f64, f64, f64); 2]> {
    #[derive(serde::Deserialize)]
    struct List { data: Vec<Model> }
    #[derive(serde::Deserialize)]
    struct Model { #[serde(default)] model_name: String, #[serde(default)] provider_prices: Option<Vec<Offer>> }
    #[derive(serde::Deserialize)]
    struct Offer { input_price: Option<f64>, output_price: Option<f64>, cache_read_price: Option<f64> }
    let list: List = serde_json::from_str(list).ok()?;
    let offers: Vec<(f64, f64, f64)> = list.data.into_iter().find(|m| m.model_name == model)?.provider_prices?.into_iter().filter_map(|p| {
        let (i, o) = (p.input_price?, p.output_price?);
        // no cache price: read at the input's
        (i > 0.0 || o > 0.0).then(|| (i / 1e6, p.cache_read_price.filter(|c| *c > 0.0).unwrap_or(i) / 1e6, o / 1e6))
    }).collect();
    let of = |f: fn(f64, f64) -> f64| offers.iter().copied().reduce(|a, b| (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2)));
    Some([of(f64::min)?, of(f64::max)?])
}

/// The balance from new-api's subscription (`hard_limit_usd`), usage (`total_usage`, in cents) and status.
fn newapi_left(sub: &Value, usage: &Value, status: &Value) -> Option<f64> {
    let granted = sub["hard_limit_usd"].as_f64().filter(|g| *g < 1e7)?;
    Some(in_usd(granted - usage["total_usage"].as_f64()? / 100.0, status))
}

/// A SubRouter billing figure in dollars, by the unit its status (`/api/status`) says the figures are in.
fn in_usd(v: f64, status: &Value) -> f64 {
    let d = if status["data"].is_object() { &status["data"] } else { status };
    match (d["quota_display_type"].as_str(), d["usd_exchange_rate"].as_f64()) {
        (Some("CNY"), Some(rate)) if rate > 0.0 => v / rate,
        _ => v,
    }
}

/// The key tazuna makes and keeps in a user's SubRouter account (`tazuna subrouter --manage`).
const MANAGED_NAME: &str = "tazuna (managed)";

fn managed_file() -> Option<std::path::PathBuf> {
    crate::platform::home().map(|h| h.join(".config/tazuna/subrouter-key"))
}

/// The managed key's value, when tazuna made one.
pub fn managed_key() -> Option<String> {
    read_settings(&managed_file()?).map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

/// Keys saved in tazuna (`/model`: enter on a provider without one), by variable name, readable by the user only.
fn keys_file() -> Option<std::path::PathBuf> {
    // tests: a file of their own, never the machine's keys
    #[cfg(test)]
    return KEYS_AT.with_borrow(|k| k.clone()).or_else(|| Some(std::env::temp_dir().join(format!("tazuna-no-keys-{}.json", std::process::id()))));
    #[cfg(not(test))]
    crate::platform::home().map(|h| h.join(".config/tazuna/keys.json"))
}

#[cfg(test)]
thread_local! {
    /// Tests: the keys file they read and write.
    pub(crate) static KEYS_AT: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Saves a provider's key under its variable name (a file that does not parse is left alone: an error, not a reset).
pub fn save_key(var: &str, value: &str) -> anyhow::Result<std::path::PathBuf> {
    put_saved(var, Some(value.trim().into()))
}

/// Why keys.json cannot be read, when it is there and cannot: no key saved in it is used then.
pub fn keys_unreadable() -> Option<String> {
    crate::mcpc::read_object(&keys_file()?).err().map(|e| format!("{e:#}"))
}

/// What a typed text has that no key has: an address, a space or a line break inside, a character no request header
/// takes. None: it may be one.
pub fn not_a_key(typed: &str) -> Option<&'static str> {
    let t = typed.trim();
    if t.starts_with("http://") || t.starts_with("https://") {
        Some("that is an address, not a key")
    } else if t.contains(char::is_whitespace) {
        Some("a key has no spaces in it")
    } else if !t.chars().all(|c| c.is_ascii_graphic()) {
        Some("a key has only plain letters, digits and signs")
    } else {
        None
    }
}

/// What a provider says to a key before it is saved (`try_key`).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Tried {
    /// It knows the key: refused without one, answered with it.
    Accepted,
    /// It does not know it: HTTP 401, or a 400 that names the key.
    Refused,
    /// It says nothing either way: a list anyone may read, another error, no answer.
    Unsaid,
    /// No answer at all (offline, too slow).
    Silent,
}

/// Asks `l`'s model list with `key` (a free request, never a model call), at most 6 seconds: only a clear no is a no.
/// 9 of 11 providers answered a made-up key with 401 on 2026-12-22; OpenRouter's list is public, so its /key is asked, and
/// xAI says it with a 400. Where the list answers, it is asked once more without the key: refused then, the key is good.
pub fn try_key(l: &Login, key: &str) -> Tried {
    let base = l.url.to_string();
    // the checks' stand-in for every provider (desktop/review/pickers.py): never in a release
    #[cfg(debug_assertions)]
    let base = std::env::var("TAZUNA_TRY_KEY_AT").unwrap_or(base);
    let url = format!("{base}/{}", if l.name == "OpenRouter" { "key" } else { "models" });
    try_key_at(&url, l.api == "messages", key)
}

fn try_key_at(url: &str, messages: bool, key: &str) -> Tried {
    let secs = |n| Some(std::time::Duration::from_secs(n));
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_connect(secs(3)).timeout_recv_response(secs(3)).timeout_recv_body(secs(1)).http_status_as_error(false)
        .max_redirects(0).max_redirects_will_error(false).build().into(); // (the key goes to the provider alone: engine.rs `calls`)
    let ask = |key: Option<&str>| {
        let mut r = http.get(url);
        if messages {
            r = r.header("anthropic-version", "2023-06-01");
        }
        if let Some(k) = key {
            r = if messages { r.header("x-api-key", k.trim()) } else { r.header("Authorization", format!("Bearer {}", k.trim())) };
        }
        r.call()
    };
    let mut r = match ask(Some(key)) {
        Ok(r) => r,
        Err(_) => return Tried::Silent,
    };
    match r.status().as_u16() {
        401 => Tried::Refused,
        400 => {
            let said = r.body_mut().with_config().limit(4096).read_to_string().unwrap_or_default().to_lowercase();
            if said.contains("api key") || said.contains("api_key") || said.contains("apikey") { Tried::Refused } else { Tried::Unsaid }
        }
        200..=299 => match ask(None) {
            Ok(r) if matches!(r.status().as_u16(), 401 | 403) => Tried::Accepted,
            _ => Tried::Unsaid,
        },
        _ => Tried::Unsaid,
    }
}

/// Whether `l`'s key is one saved here that can be taken out (not a sign-in, not only the environment's).
pub fn saved_here(l: &Login) -> bool {
    l.sign_in().is_empty() && l.vars.iter().any(|v| saved_key(v).is_some())
}

/// `l`'s saved key out of keys.json. The variables another provider still reads stay with it.
pub fn forget_key(l: &Login) -> anyhow::Result<()> {
    l.vars.iter().try_for_each(|v| put_saved(v, None).map(|_| ()))
}

/// An entry of keys.json set, or taken out with None (a file that does not parse is left alone: an error, not a reset).
fn put_saved(var: &str, value: Option<Value>) -> anyhow::Result<std::path::PathBuf> {
    let p = keys_file().ok_or_else(|| anyhow::anyhow!("HOME not set"))?;
    let mut v: Value = match std::fs::read_to_string(&p) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| anyhow::anyhow!("{} does not parse ({e}): fix or remove it", p.display()))?,
        Err(_) => serde_json::json!({}),
    };
    let Some(m) = v.as_object_mut() else { anyhow::bail!("{} is not a JSON object: fix or remove it", p.display()) };
    match value {
        Some(value) => m.insert(var.to_string(), value),
        None => m.remove(var),
    };
    crate::mcpc::write_private(&p, &v)?;
    SAVED.set(None);
    ANTSEED_READ.set(None);
    Ok(p)
}

fn saved_keys() -> Value {
    keys_file().map(|p| (*read_settings_json(&p)).clone()).unwrap_or_default()
}

thread_local! {
    /// keys.json as `catalog` read it once for all its rows (some 3,000 since 0.1.196, each asking `key`); None outside it.
    static SAVED: std::cell::RefCell<Option<Value>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn saved_key(var: &str) -> Option<String> {
    let of = |v: &Value| v[var].as_str().map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
    SAVED.with_borrow(|s| s.as_ref().map(of)).unwrap_or_else(|| of(&saved_keys()))
}

fn env_key(var: &str) -> Option<String> {
    // tests: an environment of their own where they set one
    #[cfg(test)]
    if let Some(v) = ENV_AT.with_borrow(|e| e.as_ref().map(|e| e.iter().find(|(k, _)| k == var).map(|(_, v)| v.clone()))) {
        return v;
    }
    std::env::var(var).ok().filter(|k| !k.trim().is_empty())
}

/// A variable of tazuna's environment (in tests the stand-in's where one is set): oauth.rs reads GOOGLE_CLOUD_PROJECT so.
pub(crate) fn env_var(var: &str) -> Option<String> {
    env_key(var)
}

#[cfg(test)]
thread_local! {
    /// Tests: the environment `env_key` reads instead of the process's (None: the process's).
    pub(crate) static ENV_AT: std::cell::RefCell<Option<Vec<(String, String)>>> = const { std::cell::RefCell::new(None) };
}

/// The first of these variables set in this process's environment: what `/login` saves for every folder when the user
/// types nothing.
pub fn env_value(vars: &[&str]) -> Option<String> {
    vars.iter().find_map(|v| env_key(v))
}

/// The user's own key for a variable: the environment's, else the one saved in tazuna.
fn own_key(var: &str) -> Option<String> {
    env_key(var).or_else(|| saved_key(var))
}

/// Mistral's two keys on one API: an API key (per token) and a Vibe CLI key (the Vibe plan).
const MISTRAL_PAIR: [&str; 2] = ["MISTRAL_API_KEY", "MISTRAL_VIBE_API_KEY"];
/// keys.json's mark on a Vibe key kept from before the split whose kind the user has not said yet (a new API key was saved
/// over the shared one): unused until they do.
const VIBE_UNCONFIRMED: &str = "MISTRAL_VIBE_API_KEY_UNCONFIRMED";

/// What tazuna does not know about Mistral's keys. Until 0.1.198 /login saved a Mistral key under both variables, and a
/// key does not say whether it bills per token or the Vibe plan: tazuna never shows a price that may be wrong (a paid key
/// shown as the plan's hides spend), so an unsure key is used by neither provider until the user says which it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MistralUnsure {
    /// The same key for both (in keys.json, or the environment's against a saved one).
    Pair,
    /// The shared key, kept under Mistral Vibe once a new API key replaced it under Mistral.
    OldVibe,
}

#[inline(never)]
pub fn mistral_unsure() -> Option<MistralUnsure> {
    let same = |a: Option<String>, b: Option<String>| a.is_some() && a == b;
    let [api, vibe] = MISTRAL_PAIR;
    if same(own_key(api), own_key(vibe)) || same(saved_key(api), saved_key(vibe)) {
        Some(MistralUnsure::Pair)
    } else if saved_key(vibe).is_some() && SAVED.with_borrow(|s| s.as_ref().map(|v| v[VIBE_UNCONFIRMED] == true)).unwrap_or_else(|| saved_keys()[VIBE_UNCONFIRMED] == true) {
        Some(MistralUnsure::OldVibe)
    } else {
        None
    }
}

/// The other provider of Mistral's pair, for a login of it.
#[inline(never)]
pub fn mistral_other(l: &Login) -> Option<&'static Login> {
    let other = MISTRAL_PAIR.iter().find(|v| l.vars.contains(v) && l.vars.len() == 1).and_then(|v| MISTRAL_PAIR.iter().find(|o| *o != v))?;
    LOGINS.iter().find(|o| o.vars == [*other])
}

/// What was typed on Mistral's or Mistral Vibe's row, against the other's key.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Typed {
    Nothing,
    /// The other provider's key.
    Theirs,
    New,
}

#[inline(never)]
pub fn mistral_typed(l: &Login, typed: &str) -> Typed {
    let theirs = mistral_other(l).and_then(|o| own_key(o.vars[0]));
    match typed.trim() {
        "" => Typed::Nothing,
        t if theirs.as_deref() == Some(t) => Typed::Theirs,
        _ => Typed::New,
    }
}

/// The other provider's key typed on this row where that cannot be meant: saved, it would make the pair unsure and leave
/// both rows greyed after "saved". The reason, said on the row.
#[inline(never)]
pub fn mistral_refuses(l: &Login, before: Option<MistralUnsure>, typed: Typed) -> Option<String> {
    let other = mistral_other(l)?;
    (typed == Typed::Theirs && (before.is_none() || before == Some(MistralUnsure::OldVibe) && l.plan)).then(|| format!("this key is {}'s \
        already: if it is {}, replace or remove it under {} first", other.name, if l.plan { "a Vibe key" } else { "an API key" }, other.name))
}

/// After a key was saved (or, with nothing typed, kept) on Mistral's or Mistral Vibe's row while `before` was unsure: what
/// follows, and what to tell the user on that row. No key goes without the user seeing it there, and never so that a paid
/// key would show as the plan's:
/// - the shared key kept (nothing typed, or typed again): it is this provider's; the other's saved copy goes;
/// - a new key for Mistral Vibe: the shared one stays under Mistral, per token (over-counting is the safe side);
/// - a new key for Mistral: the shared one stays under Mistral Vibe, unused until the user says it is a Vibe key;
/// - that kept key: confirmed on Mistral Vibe's row with nothing typed, replaced by a new one, or typed on Mistral's row
///   as its API key.
#[inline(never)]
pub fn settle_mistral(l: &Login, before: Option<MistralUnsure>, typed: Typed) -> anyhow::Result<Option<String>> {
    let (Some(other), Some(before)) = (mistral_other(l), before) else { return Ok(None) };
    use {MistralUnsure::*, Typed::*};
    let said = match (before, typed, l.plan) {
        (Pair, Nothing | Theirs, _) => {
            put_saved(other.vars[0], None)?;
            put_saved(VIBE_UNCONFIRMED, None)?;
            format!("the key saved for both is {}'s now ({}), no longer {}'s", l.name, if l.plan { "the Vibe plan pays" } else { "billed per token" }, other.name)
        }
        (Pair, New, true) => "saved; the key that was saved for both stays under Mistral, billed per token: replace it there if it is not an API key".into(),
        (Pair, New, false) => {
            put_saved(VIBE_UNCONFIRMED, Some(Value::Bool(true)))?;
            "saved; the key that was saved for both stays under Mistral Vibe, unused until you say whether it is your Vibe key".into()
        }
        (OldVibe, Nothing | New, true) => {
            put_saved(VIBE_UNCONFIRMED, None)?;
            if typed == Nothing { "the key from before is your Vibe key".into() } else { "saved in place of the key from before".into() }
        }
        (OldVibe, Theirs, false) => {
            remove_old_vibe()?;
            "the key from before is Mistral's now, billed per token, no longer Mistral Vibe's".into()
        }
        _ => return Ok(None),
    };
    // the environment's copy is the user's to change
    if mistral_unsure() == Some(Pair) {
        return Ok(Some(format!("{} in your environment holds the same key as {}: unset it there, or neither uses it", other.vars[0], l.vars[0])));
    }
    Ok(Some(said))
}

/// Mistral Vibe's key kept from before taken out (its row's "Remove"), with its mark.
#[inline(never)]
pub fn remove_old_vibe() -> anyhow::Result<()> {
    put_saved(MISTRAL_PAIR[1], None)?;
    put_saved(VIBE_UNCONFIRMED, None)?;
    Ok(())
}

/// A line for Mistral's row where its key may be a Vibe key the old help sent there: MISTRAL_API_KEY in the environment,
/// MISTRAL_VIBE_API_KEY unset.
#[inline(never)]
pub fn key_hint(l: &Login) -> Option<&'static str> {
    (l.vars == [MISTRAL_PAIR[0]] && env_key(MISTRAL_PAIR[0]).is_some() && own_key(MISTRAL_PAIR[1]).is_none() && mistral_unsure().is_none())
        .then_some("MISTRAL_API_KEY in your environment bills per token here; if it is a Vibe key, set MISTRAL_VIBE_API_KEY instead")
}

/// The key a route's variable names: the environment's, else one saved in tazuna, else for SUBROUTER_API_KEY tazuna's
/// managed key. Saved and managed keys never go into tazuna's environment, where every child (claude, the agent's
/// commands) would inherit them; only the own loop's engine gets its key, and takes it out of its environment before any
/// tool runs.
pub fn key(var: &str) -> Option<String> {
    // a sign-in: a stand-in while signed in (the engine reads the token itself, never from its environment)
    if let Some(l) = sign_in_of(var) {
        return crate::oauth::signed_in(l).then(|| "signed-in".to_string());
    }
    if MISTRAL_PAIR.contains(&var) && match mistral_unsure() {
        Some(MistralUnsure::Pair) => true,
        Some(MistralUnsure::OldVibe) => var == MISTRAL_PAIR[1],
        None => false,
    } {
        return None;
    }
    own_key(var).or_else(|| (var == "SUBROUTER_API_KEY").then(managed_key).flatten())
        // a local server that wants no key gets a stand-in (the engine sends one)
        .or_else(|| LOCAL.iter().any(|l| l.2 == var).then(|| "local".to_string()))
}

/// A provider `/login` offers: its name, the key's variables, its API (whose host sees the code), where keys are made, an
/// example of a key's start, where its models come from, the API its models take, and a line on its terms where they put
/// the account at risk. An API key for all but the sign-ins (`sign_in`, oauth.rs).
pub struct Login {
    pub name: &'static str,
    /// The variables its routes read the key from (the first is the usual one): a login saves it under each.
    pub vars: &'static [&'static str],
    /// The API's base URL, to which tazuna adds /chat/completions, /responses or /messages.
    pub url: &'static str,
    pub page: &'static str,
    pub place: &'static str,
    pub example: &'static str,
    pub source: Source,
    /// "chat", "responses", "messages", (a Google sign-in) "gemini" or (Devin's, devin.rs) "devin": the API every model there takes; empty: by the
    /// model's name (claude- Messages, gpt- Responses, the rest Chat Completions), as before 0.1.196.
    pub api: &'static str,
    /// The provider's own terms in one line, where using it from tazuna can cost the user the plan or the account; shown on
    /// its row in /model, /login and the desktop. Empty: nothing to weigh.
    pub note: &'static str,
    /// A subscription: its models show "plan" and cost the $1 cap nothing.
    pub plan: bool,
    /// For a provider whose models come from its /models (no levels there): the models.dev catalog of the same service
    /// whose effort levels its models take, by id; an id that catalog lacks gets every level (the engine steps a refused
    /// one down). Empty: no effort to choose, as before.
    pub levels: &'static str,
    /// What every model there costs (USD per million: input, output, cached input), for a `Source::List` provider whose
    /// /models lists none and whose page states one price for all (Caffeine). None: no price, as before.
    pub price: Option<(f64, f64, Option<f64>)>,
    /// Who sees the code where that is not the API's host, as the trusted list names it: a gateway on this machine that
    /// sends each call on to someone else (Antseed's sellers: "antseed.com"), so trusting it is not trusting this machine
    /// (OmniRoute, a local server) and the reverse. Empty: the API's host.
    pub sees: &'static str,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    /// tazuna's own list for it (SubRouter's routes, Mortera's, OpenRouter's... above).
    Own,
    /// models.dev's catalog under this id: the built-in snapshot, renewed once a day (`refresh_modelsdev`).
    ModelsDev(&'static str),
    /// The provider's /models with the key, read at start: ids without prices (the engine reads one from it if it has one).
    List,
    /// A sign-in instead of a key (oauth.rs: "chatgpt", "copilot", "xai", "gemini", "antigravity", "devin", "windsurf"): its models from its record. Its one variable only
    /// names the route and never holds a token. One whose note warns needs that warning confirmed once before its first
    /// sign-in.
    SignIn(&'static str),
}

impl Login {
    /// The sign-in's id (`Source::SignIn`); empty for a key.
    pub fn sign_in(&self) -> &'static str {
        if let Source::SignIn(id) = self.source { id } else { "" }
    }

    /// The host that sees the code: the API's, or the one a gateway here sends it on to (`sees`).
    pub fn host(&self) -> &'static str {
        if self.sees.is_empty() { host_of(self.url) } else { self.sees }
    }

    /// Its note says the account (or the plan, the key) may be at risk, or that the provider may refuse tazuna: shown in the
    /// warn colour, the other notes quietly.
    pub fn warns(&self) -> bool {
        ["at risk", "own risk", "refuse", "suspended", "blocked", "revoked"].iter().any(|w| self.note.contains(w))
    }
}

const P: Login = Login { name: "", vars: &[], url: "", page: "", place: "its dashboard (API keys)", example: "", source: Source::List, api: "chat", note: "", plan: false, levels: "", price: None, sees: "" };
const OWN: Login = Login { source: Source::Own, api: "", ..P };
use Source::ModelsDev as Md;

/// The providers, each once (OMP's list, 2026-11-22, but its logins: Claude runs through the claude CLI, and ChatGPT,
/// Copilot, Gemini CLI, Qwen and the other OAuth plans are decided apart). Region variants with their own URL and key
/// are providers of their own; a China region's key variable ends in _CN_ where the provider names one variable for both.
/// URLs from the providers' docs (2026-11-22), else as OMP and models.dev both have them.
pub const LOGINS: &[Login] = &[
    Login { name: "SubRouter", vars: &["SUBROUTER_API_KEY"], url: "https://subrouter.ai/v1", page: "https://subrouter.ai/console/keys",
            place: "SubRouter's console", example: "sk-...", ..OWN },
    Login { name: "Mortera", vars: &["MORTERA_API_KEY"], url: "https://mortera.cloud/v1", page: "https://mortera.cloud",
            place: "your Mortera dashboard", ..OWN },
    Login { name: "OpenRouter", vars: &["OPENROUTER_API_KEY"], url: "https://openrouter.ai/api/v1", page: "https://openrouter.ai/keys",
            place: "your OpenRouter account", example: "sk-or-v1-...", ..OWN },
    Login { name: "Kenari", vars: &["KENARI_API_KEY"], url: "https://kenari.id/v1", page: "https://kenari.id/login?next=/keys",
            place: "your kenari dashboard (Keys)", ..OWN },
    // TokenRouter publishes no privacy policy or terms (its /api/privacy-policy and /api/user-agreement answer empty,
    // 2026-11-25) and advertises caching with "result reuse" over upstreams it does not name: untrusted, so the code goes
    // there only once the user allows its host
    Login { name: "TokenRouter", vars: &[tokenrouter::KEY], url: tokenrouter::URL, page: "https://www.tokenrouter.com/console/token",
            place: "TokenRouter's console (API Keys)", example: "sk-...", api: "", ..P },
    // one API, two ways to pay (2026-11-22): an API key bills per token, a key made under Code › Vibe CLI bills the Vibe
    // plan's usage, so the picker says which; a user's routes read the Vibe key from MISTRAL_VIBE_API_KEY (2026-11-10).
    // Mistral's docs read the two allowances as one until its mail of 2026-12-01: from then a non-Mistral client's calls are
    // meant for the account's free API allowance, and tazuna's metadata (0.1.252) is an undocumented way back, so the Vibe
    // row warns (2026-12-01)
    Login { name: "Mistral", vars: &["MISTRAL_API_KEY"], url: "https://api.mistral.ai/v1", page: "https://console.mistral.ai/api-keys",
            place: "Mistral's console (API keys)", ..OWN },
    Login { name: "Mistral Vibe", vars: &["MISTRAL_VIBE_API_KEY"], url: "https://api.mistral.ai/v1", page: "https://chat.mistral.ai/code/extensions",
            place: "Le Chat's Code › Extensions page (click Advanced > to show the Vibe API key)", plan: true,
            note: "Since 2026-12-01 Mistral counts other clients' calls as API use: tazuna may break its terms, and the plan may be at risk", ..OWN },
    // the own loop's first provider (2026-10-09); its list needs the key, so its models show once one is saved (2026-11-16)
    Login { name: "Cheaper Inference", vars: &["CHEAPER_INFERENCE_API_KEY"], url: "https://api.cheaperinference.com/v1",
            page: "https://platform.cheaperinference.com/dashboard", place: "your Cheaper Inference dashboard (API keys)", ..OWN },
    // a gateway on this machine (2026-11-17): the accounts and keys connected there behind one endpoint
    Login { name: "OmniRoute", vars: &["OMNIROUTE_API_KEY"], url: OMNIROUTE, page: "http://localhost:20128",
            place: "your OmniRoute dashboard (Endpoints)", ..OWN },
    // Antseed's gateway on this machine, or one the user runs elsewhere (`antseed_url`; 2026-12-18): a peer-to-peer market
    // whose sellers each serve some models; each call goes to the seller its routing picks, and that seller sees the code,
    // so it is trusted as antseed.com. Chat Completions for every model: the gateway refuses the x-api-key header tazuna's
    // Messages calls carry (its docs, 2026-12-18)
    Login { name: "Antseed", vars: &["ANTSEED_API_KEY"], url: ANTSEED, page: "http://localhost:8379/console",
            place: "Antseed Desktop (API keys) or its gateway's console (Keys)", example: "antseed_...", api: "chat", sees: "antseed.com",
            note: "each call goes to a seller on the Antseed network, who sees the code: anyone can sell there (trust scores rate them)", ..OWN },
    // the model makers' own APIs. Anthropic's on an API key, billed per token (2026-11-30); the subscription stays on the
    // claude CLI
    Login { name: "Anthropic", vars: &["ANTHROPIC_API_KEY"], url: "https://api.anthropic.com/v1", page: "https://console.anthropic.com/settings/keys",
            place: "the Claude Console (API keys)", example: "sk-ant-...", api: "messages", source: Md("anthropic"), ..P },
    Login { name: "DeepSeek", vars: &["DEEPSEEK_API_KEY"], url: "https://api.deepseek.com", page: "https://platform.deepseek.com/api_keys",
            place: "DeepSeek's platform (API keys)", example: "sk-...", source: Md("deepseek"), ..P },
    Login { name: "Moonshot", vars: &["MOONSHOT_API_KEY"], url: "https://api.moonshot.ai/v1", page: "https://platform.moonshot.ai/console/api-keys",
            place: "Moonshot's platform (API keys)", example: "sk-...", source: Md("moonshotai"), ..P },
    // Kimi's coding subscription: api.kimi.ai abroad, api.kimi.com in China (Kimi Code's models page, 2026-11-22)
    Login { name: "Kimi Code", vars: &["KIMI_API_KEY"], url: "https://api.kimi.ai/coding/v1", page: "https://www.kimi.com/code",
            place: "your Kimi Code membership (API keys)", source: Md("kimi-code-plan-global"), plan: true,
            note: "Kimi may refuse tazuna as a client (it named its listed coding agents in 2025): check before buying the plan", ..P },
    Login { name: "Kimi Code China", vars: &["KIMI_CN_API_KEY"], url: "https://api.kimi.com/coding/v1", page: "https://www.kimi.com/code",
            place: "your Kimi Code membership (API keys)", source: Md("kimi-code-plan-cn"), plan: true,
            note: "Kimi may refuse tazuna as a client (it named its listed coding agents in 2025): check before buying the plan", ..P },
    Login { name: "Z.ai", vars: &["ZAI_API_KEY"], url: "https://api.z.ai/api/paas/v4", page: "https://z.ai/manage-apikey/apikey-list",
            place: "Z.ai's API keys page", source: Md("zai"), ..P },
    // the same key as pay-as-you-go: the endpoint decides what it bills
    Login { name: "Z.ai Coding Plan", vars: &["ZAI_API_KEY"], url: "https://api.z.ai/api/coding/paas/v4", page: "https://z.ai/manage-apikey/apikey-list",
            place: "Z.ai's API keys page", source: Md("zai-coding-plan"), plan: true,
            note: "Z.ai allows the Coding Plan only in its listed tools and tazuna is not listed: the account may be at risk", ..P },
    Login { name: "Zhipu Coding Plan", vars: &["ZHIPU_API_KEY"], url: "https://open.bigmodel.cn/api/coding/paas/v4",
            page: "https://bigmodel.cn/usercenter/proj-mgmt/apikeys", place: "BigModel's API keys page", source: Md("zhipuai-coding-plan"), plan: true,
            note: "Zhipu allows the Coding Plan only in its listed tools and tazuna is not listed: the account may be at risk", ..P },
    // MiniMax's own advice: its Anthropic API (thinking kept across tool calls); China's host is api.minimax.cn
    Login { name: "MiniMax", vars: &["MINIMAX_API_KEY"], url: "https://api.minimax.io/anthropic/v1", page: "https://platform.minimax.io/user-center/basic-information/interface-key",
            place: "MiniMax's platform (API keys)", api: "messages", source: Md("minimax"), ..P },
    Login { name: "MiniMax China", vars: &["MINIMAX_CN_API_KEY"], url: "https://api.minimax.cn/anthropic/v1", page: "https://platform.minimax.cn",
            place: "MiniMax's China platform (API keys)", api: "messages", source: Md("minimax-cn"), ..P },
    // a plan key of its own ("cannot be used interchangeably" with pay-as-you-go); OMP's variable names
    Login { name: "MiniMax Plan", vars: &["MINIMAX_CODE_API_KEY"], url: "https://api.minimax.io/anthropic/v1", page: "https://platform.minimax.io/user-center/basic-information/interface-key",
            place: "MiniMax's platform (your plan's key)", api: "messages", source: Md("minimax-coding-plan"), plan: true, ..P },
    Login { name: "MiniMax Plan China", vars: &["MINIMAX_CODE_CN_API_KEY"], url: "https://api.minimax.cn/anthropic/v1", page: "https://platform.minimax.cn",
            place: "MiniMax's China platform (your plan's key)", api: "messages", source: Md("minimax-cn-coding-plan"), plan: true, ..P },
    // Model Studio: keys are per region ("They cannot be used across regions")
    Login { name: "Alibaba Model Studio", vars: &["DASHSCOPE_API_KEY"], url: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
            page: "https://modelstudio.console.alibabacloud.com/?tab=playground#/api-key", place: "Model Studio's console (Singapore, API keys)",
            example: "sk-...", source: Md("alibaba"), ..P },
    Login { name: "Alibaba Model Studio China", vars: &["DASHSCOPE_CN_API_KEY"], url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
            page: "https://bailian.console.aliyun.com/?tab=model#/api-key", place: "Bailian's console (Beijing, API keys)", example: "sk-...",
            source: Md("alibaba-cn"), ..P },
    // Alibaba Cloud Model Studio's Coding Plan, sold in Alibaba's console (Qwen Cloud sells its Token Plan: below)
    Login { name: "Alibaba Coding Plan", vars: &["ALIBABA_CODING_PLAN_API_KEY"], url: "https://coding-intl.dashscope.aliyuncs.com/v1",
            page: "https://modelstudio.console.alibabacloud.com/?tab=coding-plan", place: "Model Studio's Coding Plan page",
            example: "sk-sp-...", source: Md("alibaba-coding-plan"), plan: true,
            note: "Alibaba allows the Coding Plan only for interactive use in coding tools, never scripts or benchmarks; it may refuse tazuna", ..P },
    Login { name: "Alibaba Coding Plan China", vars: &["ALIBABA_CODING_PLAN_CN_API_KEY"], url: "https://coding.dashscope.aliyuncs.com/v1",
            page: "https://bailian.console.aliyun.com/?tab=coding-plan", place: "Bailian's Coding Plan page", example: "sk-sp-...",
            source: Md("alibaba-coding-plan-cn"), plan: true,
            note: "Alibaba allows the Coding Plan only for interactive use in coding tools, never scripts or benchmarks; it may refuse tazuna", ..P },
    Login { name: "Alibaba Token Plan", vars: &["ALIBABA_TOKEN_PLAN_API_KEY", "BAILIAN_TOKEN_PLAN_API_KEY"],
            url: "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1", page: "https://modelstudio.console.alibabacloud.com/?tab=token-plan",
            place: "Model Studio's Token Plan page", example: "sk-sp-...", source: Md("alibaba-token-plan"), plan: true,
            note: "Alibaba allows the Token Plan only for interactive use, not scripts or app backends: the key may be suspended", ..P },
    Login { name: "Alibaba Token Plan China", vars: &["ALIBABA_TOKEN_PLAN_CN_API_KEY"], url: "https://token-plan.cn-beijing.maas.aliyuncs.com/compatible-mode/v1",
            page: "https://bailian.console.aliyun.com/?tab=token-plan", place: "Bailian's Token Plan page", example: "sk-sp-...",
            source: Md("alibaba-token-plan-cn"), plan: true,
            note: "Alibaba allows the Token Plan only for interactive use, not scripts or app backends: the key may be suspended", ..P },
    // xAI: Responses is "the recommended way", Chat Completions a legacy endpoint
    // Qwen Cloud (home.qwencloud.com), Qwen's own console apart from Alibaba's: its Token Plan, Singapore only, keys sk-sp-.
    // Its /models is the plan's own list (22 models on 2026-11-23: qwen4-max, qwen3.8-max, DeepSeek, GLM…); the user's key
    // had been saved as Alibaba's Coding Plan, whose list is public, old, and not the plan's (the user, 2026-11-23)
    Login { name: "Qwen Cloud Token Plan", vars: &["QWENCLOUD_TOKEN_PLAN_API_KEY"], url: "https://token-plan.maas.qwencloudapi.com/compatible-mode/v1",
            page: "https://home.qwencloud.com/api-keys?region=ap-southeast-1", place: "Qwen Cloud's API keys page (Token Plan, Singapore)",
            example: "sk-sp-...", plan: true, levels: "alibaba-token-plan",
            note: "Qwen Cloud allows the Token Plan only for interactive use in coding tools, not scripts or app backends: the key may be suspended", ..P },
    // Caffeine Inference (caffeine.ai/inference, 2026-11-24; the user has its credits): a key of its own on
    // inference.caffeine.ai, Chat Completions, Messages and Responses at the same /v1, one model id (`router`) that picks the
    // model; $0.2 in, $0.05 cached, $0.5 out per million, one price for all (its page). It may train on anonymised prompts
    // and sends them on to OpenRouter and Databricks (its privacy policy), so it is not trusted until the user says so.
    Login { name: "Caffeine", vars: &["CAFFEINE_API_KEY"], url: "https://inference.caffeine.ai/v1", page: "https://caffeine.ai/inference/api-keys",
            place: "Caffeine Inference's API keys page", price: Some((0.2, 0.5, Some(0.05))), ..P },
    Login { name: "xAI", vars: &["XAI_API_KEY"], url: "https://api.x.ai/v1", page: "https://console.x.ai/team/default/api-keys",
            place: "the xAI console (API keys)", example: "xai-...", api: "responses", source: Md("xai"), ..P },
    Login { name: "OpenAI", vars: &["OPENAI_API_KEY"], url: "https://api.openai.com/v1", page: "https://platform.openai.com/api-keys",
            place: "OpenAI's platform (API keys)", example: "sk-...", api: "responses", source: Md("openai"), ..P },
    // Gemini's OpenAI-compatible endpoint (Chat Completions with tools; no Responses)
    Login { name: "Google Gemini", vars: &["GEMINI_API_KEY"], url: "https://generativelanguage.googleapis.com/v1beta/openai",
            page: "https://aistudio.google.com/apikey", place: "Google AI Studio (API keys)", example: "AIza...", source: Md("google"), ..P },
    Login { name: "Meta", vars: &["META_API_KEY"], url: "https://api.meta.ai/v1", page: "https://developer.meta.com/ai/",
            place: "Meta's Model API dashboard", api: "responses", source: Md("meta"), ..P },
    Login { name: "Xiaomi MiMo", vars: &["XIAOMI_API_KEY"], url: "https://api.xiaomimimo.com/v1", page: "https://platform.xiaomimimo.com",
            place: "Xiaomi MiMo's platform (API keys)", source: Md("xiaomi"), ..P },
    Login { name: "Xiaomi Token Plan", vars: &["XIAOMI_TOKEN_PLAN_SGP_API_KEY"], url: "https://token-plan-sgp.xiaomimimo.com/v1",
            page: "https://platform.xiaomimimo.com/console/plan-manage", place: "Xiaomi MiMo's plan page (Singapore key)", example: "tp-...",
            source: Md("xiaomi-token-plan-sgp"), plan: true,
            note: "Xiaomi allows the Token Plan only in coding tools, not scripts or backends: the key may be blocked", ..P },
    Login { name: "Xiaomi Token Plan Europe", vars: &["XIAOMI_TOKEN_PLAN_AMS_API_KEY"], url: "https://token-plan-ams.xiaomimimo.com/v1",
            page: "https://platform.xiaomimimo.com/console/plan-manage", place: "Xiaomi MiMo's plan page (Europe key)", example: "tp-...",
            source: Md("xiaomi-token-plan-ams"), plan: true,
            note: "Xiaomi allows the Token Plan only in coding tools, not scripts or backends: the key may be blocked", ..P },
    Login { name: "Xiaomi Token Plan China", vars: &["XIAOMI_TOKEN_PLAN_CN_API_KEY"], url: "https://token-plan-cn.xiaomimimo.com/v1",
            page: "https://platform.xiaomimimo.com/console/plan-manage", place: "Xiaomi MiMo's plan page (China key)", example: "tp-...",
            source: Md("xiaomi-token-plan-cn"), plan: true,
            note: "Xiaomi allows the Token Plan only in coding tools, not scripts or backends: the key may be blocked", ..P },
    Login { name: "StepFun", vars: &["STEPFUN_API_KEY"], url: "https://api.stepfun.ai/v1", page: "https://platform.stepfun.ai/interface-key",
            place: "StepFun's platform (API keys)", source: Md("stepfun"), ..P },
    Login { name: "Inception", vars: &["INCEPTION_API_KEY"], url: "https://api.inceptionlabs.ai/v1", page: "https://platform.inceptionlabs.ai/dashboard/api-keys",
            place: "Inception's dashboard (API keys)", source: Md("inception"), ..P },
    Login { name: "Sakana AI", vars: &["SAKANA_API_KEY"], url: "https://api.sakana.ai/v1", page: "https://console.sakana.ai/api-keys",
            place: "Sakana AI's console (API keys)", source: Md("sakana"), ..P },
    // hosts of open models
    Login { name: "Groq", vars: &["GROQ_API_KEY"], url: "https://api.groq.com/openai/v1", page: "https://console.groq.com/keys",
            place: "the Groq console (API keys)", example: "gsk_...", source: Md("groq"), ..P },
    Login { name: "Cerebras", vars: &["CEREBRAS_API_KEY"], url: "https://api.cerebras.ai/v1", page: "https://cloud.cerebras.ai/platform/",
            place: "the Cerebras cloud console (API keys)", example: "csk-...", source: Md("cerebras"), ..P },
    Login { name: "SambaNova", vars: &["SAMBANOVA_API_KEY"], url: "https://api.sambanova.ai/v1", page: "https://cloud.sambanova.ai/apis",
            place: "SambaNova Cloud (APIs)", source: Md("sambanova"), ..P },
    Login { name: "Together", vars: &["TOGETHER_API_KEY"], url: "https://api.together.ai/v1", page: "https://api.together.ai/settings/api-keys",
            place: "Together's settings (API keys)", source: Md("togetherai"), ..P },
    Login { name: "Fireworks", vars: &["FIREWORKS_API_KEY"], url: "https://api.fireworks.ai/inference/v1", page: "https://app.fireworks.ai/settings/users/api-keys",
            place: "Fireworks' settings (API keys)", example: "fw_...", source: Md("fireworks-ai"), ..P },
    Login { name: "Fire Pass", vars: &["FIREPASS_API_KEY"], url: "https://api.fireworks.ai/inference/v1", page: "https://app.fireworks.ai/settings/users/api-keys",
            place: "Fireworks' settings (a Fire Pass key)", example: "fpk_...", plan: true,
            note: "Fireworks allows Fire Pass for personal coding with agent tools, not production work: the pass may be revoked", ..P },
    Login { name: "DeepInfra", vars: &["DEEPINFRA_API_KEY"], url: "https://api.deepinfra.com/v1/openai", page: "https://deepinfra.com/dash/api_keys",
            place: "DeepInfra's dashboard (API keys)", source: Md("deepinfra"), ..P },
    Login { name: "Novita", vars: &["NOVITA_API_KEY"], url: "https://api.novita.ai/openai", page: "https://novita.ai/settings/key-management",
            place: "Novita's settings (key management)", source: Md("novita-ai"), ..P },
    Login { name: "SiliconFlow", vars: &["SILICONFLOW_API_KEY"], url: "https://api.siliconflow.com/v1", page: "https://cloud.siliconflow.com/account/ak",
            place: "SiliconFlow's console (API keys)", example: "sk-...", source: Md("siliconflow"), ..P },
    Login { name: "SiliconFlow China", vars: &["SILICONFLOW_CN_API_KEY"], url: "https://api.siliconflow.cn/v1", page: "https://cloud.siliconflow.cn/account/ak",
            place: "SiliconFlow's China console (API keys)", example: "sk-...", source: Md("siliconflow-cn"), ..P },
    Login { name: "Chutes", vars: &["CHUTES_API_KEY"], url: "https://llm.chutes.ai/v1", page: "https://chutes.ai/app/settings/api-keys",
            place: "Chutes' settings (API keys)", example: "cpk_...",  source: Md("chutes"),
            note: "Chutes' terms: interactive and low-volume use, not large automated runs", ..P },
    Login { name: "Baseten", vars: &["BASETEN_API_KEY"], url: "https://inference.baseten.co/v1", page: "https://app.baseten.co/settings/api_keys",
            place: "Baseten's settings (API keys)", source: Md("baseten"), ..P },
    Login { name: "Hugging Face", vars: &["HF_TOKEN", "HUGGINGFACE_HUB_TOKEN"], url: "https://router.huggingface.co/v1", page: "https://huggingface.co/settings/tokens",
            place: "Hugging Face's settings (a token that may call Inference Providers)", example: "hf_...", source: Md("huggingface"), ..P },
    Login { name: "NVIDIA", vars: &["NVIDIA_API_KEY"], url: "https://integrate.api.nvidia.com/v1", page: "https://build.nvidia.com/settings/api-keys",
            place: "NVIDIA's build site (API keys)", example: "nvapi-...", source: Md("nvidia"), ..P },
    Login { name: "Scaleway", vars: &["SCW_SECRET_KEY"], url: "https://api.scaleway.ai/v1", page: "https://console.scaleway.com/iam/api-keys",
            place: "Scaleway's console (its secret key)", source: Md("scaleway"), ..P },
    Login { name: "Modular", vars: &["MODULAR_API_KEY"], url: "https://api.modular.com/v1", page: "https://console.modular.com/api_keys",
            place: "the Modular console (API keys)", source: Md("modular"), ..P },
    Login { name: "GMI Cloud", vars: &["GMI_API_KEY"], url: "https://api.gmi-serving.com/v1", page: "https://console.gmicloud.ai",
            place: "the GMI Cloud console", source: Md("gmicloud"), ..P },
    Login { name: "ai&", vars: &["AIAND_API_KEY"], url: "https://api.aiand.com/v1", page: "https://console.aiand.com/api-keys",
            place: "the ai& console (API keys)", source: Md("aiand"), ..P },
    Login { name: "CoralBricks", vars: &["CORAL_API_KEY"], url: "https://inference.coralbricks.ai/v1", page: "https://www.coralbricks.ai/api-keys",
            place: "CoralBricks' dashboard (API keys)", example: "cb_...", source: Md("coralbricks"), ..P },
    Login { name: "Abliteration", vars: &["ABLITERATION_API_KEY", "ABLIT_KEY"], url: "https://api.abliteration.ai/v1", page: "https://abliteration.ai/console",
            place: "the Abliteration console", example: "ak_...", source: Md("abliteration-ai"), ..P },
    Login { name: "Venice", vars: &["VENICE_API_KEY"], url: "https://api.venice.ai/api/v1", page: "https://venice.ai/settings/api",
            place: "Venice's settings (API)", source: Md("venice"), ..P },
    Login { name: "Wafer", vars: &["WAFER_SERVERLESS_API_KEY"], url: "https://pass.wafer.ai/v1", page: "https://app.wafer.ai",
            place: "the Wafer dashboard (API keys)", example: "wfr_...", source: Md("wafer.ai"), ..P },
    Login { name: "Ollama Cloud", vars: &["OLLAMA_API_KEY"], url: "https://ollama.com/v1", page: "https://ollama.com/settings/keys",
            place: "your ollama.com settings (keys)", source: Md("ollama-cloud"), ..P },
    Login { name: "Synthetic", vars: &["SYNTHETIC_API_KEY"], url: "https://api.synthetic.new/openai/v1", page: "https://synthetic.new",
            place: "your Synthetic account (API keys)", source: Md("synthetic"), ..P },
    Login { name: "Umans Coding Plan", vars: &["UMANS_AI_CODING_PLAN_API_KEY"], url: "https://api.code.umans.ai/v1", page: "https://app.umans.ai",
            place: "the Umans dashboard (API keys)", example: "sk-...", source: Md("umans-ai-coding-plan"), plan: true, ..P },
    // sign-ins (oauth.rs, 2026-11-22): a plan's own login instead of a key; their models are never picked by tazuna on its
    // own. ChatGPT is OpenAI's own flow for open-source apps; the others send another app's identity (the user chose them
    // opt-in, behind the warning in their note, confirmed once). Claude's login is never one (the claude CLI only), nor Qwen's
    // (its free tier ended 2026-04-15)
    Login { name: "ChatGPT", vars: &["TAZUNA_SIGNIN_CHATGPT"], url: "https://api.openai.com/v1", page: "https://chatgpt.com/settings/usage",
            place: "ChatGPT's settings (Usage)", api: "responses", plan: true, source: Source::SignIn("chatgpt"),
            note: "OpenAI's own sign-in for open-source apps: requests use your ChatGPT plan (manage usage in ChatGPT's settings)", ..P },
    Login { name: "GitHub Copilot", vars: &["TAZUNA_SIGNIN_COPILOT"], url: "https://api.githubcopilot.com", page: "https://github.com/settings/copilot",
            place: "GitHub's Copilot settings", api: "chat", plan: true, source: Source::SignIn("copilot"),
            note: "tazuna signs in as OpenCode's GitHub app and calls Copilot as Copilot CLI. Whether GitHub's terms allow this, or GitHub acts on accounts for it, is unclear. Use at your own risk.", ..P },
    Login { name: "SuperGrok", vars: &["TAZUNA_SIGNIN_XAI"], url: "https://api.x.ai/v1", page: "https://grok.com",
            place: "your Grok account", api: "responses", plan: true, source: Source::SignIn("xai"),
            note: "tazuna signs in as xAI's Grok CLI. Whether xAI's terms allow this, or xAI acts on accounts for it, is unclear. Use at your own risk.", ..P },
    // Google's: Gemini CLI's terms call using its login from other tools a violation that may suspend or end the account
    // (github.com/google-gemini/gemini-cli docs/resources/tos-privacy.md; Roo Code removed this login at Google's request,
    // 2025-06-28, Roo PR #5223); Antigravity's forbid third-party sign-in, and Google suspended accounts that used it (omp
    // paused its own Antigravity login for that, omp #18341). Their wire is Gemini's own in Code Assist's envelope
    // (engine.rs `Api::Gemini`)
    Login { name: "Gemini CLI", vars: &["TAZUNA_SIGNIN_GEMINI"], url: "https://cloudcode-pa.googleapis.com", page: "https://myaccount.google.com/connections",
            place: "your Google account (connections)", api: "gemini", plan: true, source: Source::SignIn("gemini"),
            note: "Google's terms forbid using this login outside Gemini CLI, and Google may suspend or end the account for it. tazuna signs in as Gemini CLI. Use at your own risk.", ..P },
    Login { name: "Antigravity", vars: &["TAZUNA_SIGNIN_ANTIGRAVITY"], url: "https://daily-cloudcode-pa.googleapis.com", page: "https://myaccount.google.com/connections",
            place: "your Google account (connections)", api: "gemini", plan: true, source: Source::SignIn("antigravity"),
            note: "Google's terms forbid signing in to Antigravity from other tools, and Google has suspended accounts that did. tazuna signs in as Antigravity: you do this at your own risk.", ..P },
    // Devin (Cognition): Codeium's server as the Devin CLI calls it (Connect and protobuf, devin.rs), with the official
    // Devin CLI's stored key (`devin auth login`; read at each use, never copied), or for a Windsurf (Enterprise) account
    // Windsurf's browser sign-in for a key of tazuna's own. Its terms bar using Devin to build competing products, which
    // tazuna is; the user chose both opt-in behind the warning (2026-12-01)
    Login { name: "Devin", vars: &["TAZUNA_SIGNIN_DEVIN"], url: crate::devin::API, page: "https://app.devin.ai",
            place: "your Devin account", api: "devin", plan: true, source: Source::SignIn("devin"),
            note: "tazuna reuses the Devin CLI's stored key and signs in as the Devin CLI. Cognition may suspend the account; its terms forbid using Devin to build competing products. Use at your own risk.", ..P },
    Login { name: "Windsurf", vars: &["TAZUNA_SIGNIN_WINDSURF"], url: crate::devin::API, page: "https://windsurf.com/subscription/usage",
            place: "your Windsurf account (usage)", api: "devin", plan: true, source: Source::SignIn("windsurf"),
            note: "For Windsurf (Enterprise) accounts. tazuna signs in as the Devin CLI. Cognition may suspend the account, and its terms forbid using Devin to build competing products. Use at your own risk.", ..P },
    // gateways: many makers' models behind one key (Claude's among them, on the gateway's key)
    Login { name: "Vercel AI Gateway", vars: &["AI_GATEWAY_API_KEY"], url: "https://ai-gateway.vercel.sh/v1", page: "https://vercel.com/d?to=%2F%5Bteam%5D%2F%7E%2Fai-gateway%2Fapi-keys",
            place: "Vercel's dashboard (AI Gateway, API keys)", example: "vck_...", source: Md("vercel"), ..P },
    Login { name: "NanoGPT", vars: &["NANO_GPT_API_KEY"], url: "https://nano-gpt.com/api/v1", page: "https://nano-gpt.com/api",
            place: "NanoGPT's API page", source: Md("nano-gpt"), ..P },
    Login { name: "AIML API", vars: &["AIMLAPI_API_KEY"], url: "https://api.aimlapi.com/v1", page: "https://aimlapi.com/app/keys",
            place: "AIML API's dashboard (keys)", source: Md("aimlapi"), ..P },
    Login { name: "ZenMux", vars: &["ZENMUX_API_KEY"], url: "https://zenmux.ai/api/v1", page: "https://zenmux.ai/settings/keys",
            place: "ZenMux's settings (keys)", example: "sk-...", source: Md("zenmux"), ..P },
    Login { name: "Kilo Gateway", vars: &["KILO_API_KEY"], url: "https://api.kilo.ai/api/gateway", page: "https://app.kilo.ai",
            place: "your Kilo account (API keys)", source: Md("kilo"), ..P },
    // Responses for GPT, Chat Completions for the rest, by the model's name
    Login { name: "OpenCode Zen", vars: &["OPENCODE_API_KEY"], url: "https://opencode.ai/inference/openai/v1", page: "https://opencode.ai/auth",
            place: "the OpenCode console (API keys)", example: "sk-...", source: Md("opencode"), api: "",
            note: "OpenCode's terms keep Zen's free models for OpenCode itself; its paid models work from other tools", ..P },
    Login { name: "OpenCode Go", vars: &["OPENCODE_API_KEY"], url: "https://opencode.ai/inference/go/openai/v1", page: "https://opencode.ai/auth",
            place: "the OpenCode console (API keys)", example: "sk-...", source: Md("opencode-go"), api: "",
            note: "OpenCode Go asks coding agents for a session header tazuna does not send; OpenCode watches its traffic for abuse", ..P },
    Login { name: "ClinePass", vars: &["CLINE_API_KEY"], url: "https://api.cline.bot/api/v1", page: "https://app.cline.bot/dashboard/account",
            place: "the Cline dashboard (Settings › API Keys)", example: "sk_...", source: Md("cline-pass"), ..P },
    Login { name: "Command Code", vars: &["COMMAND_CODE_API_KEY"], url: "https://api.commandcode.ai/provider/v1", page: "https://commandcode.ai/studio",
            place: "Command Code Studio (Provider API keys)", example: "user_...", source: Md("commandcode"), api: "", ..P },
    Login { name: "Charm Hyper", vars: &["CHARM_HYPER_API_KEY", "HYPER_API_KEY"], url: "https://hyper.charm.land/v1", page: "https://hyper.charm.land/",
            place: "the Charm Hyper dashboard", example: "sk-hyper-...", source: Md("hyper"), ..P },
    // not in models.dev: their models from their own /models once the key is set
    Login { name: "Qianfan", vars: &["QIANFAN_API_KEY"], url: "https://qianfan.baidubce.com/v2", page: "https://console.bce.baidu.com/qianfan/ais/console/apiKey",
            place: "Baidu Qianfan's console (API keys)", example: "bce-v3/ALTAK-...", ..P },
    Login { name: "Helmcode", vars: &["HELMCODE_API_KEY"], url: "https://api.helmcode.com/v1", page: "https://cloud.helmcode.com",
            place: "the Helmcode dashboard", example: "sk-...", ..P },
    Login { name: "Otari", vars: &["OTARI_API_KEY"], url: "https://api.otari.ai/api/v1", page: "https://app.otari.ai/settings/api-keys",
            place: "Otari's settings (API keys)", example: "tk_...", ..P },
    Login { name: "Yolo-Auto", vars: &["YOLO_AUTO_API_KEY"], url: "https://yolo-auto.com/v1", page: "https://yolo-auto.com/app",
            place: "the Yolo-Auto app", example: "yolo_...", ..P },
    Login { name: "SingularityAPI", vars: &["SINGULARITYAPI_DEV_API_KEY"], url: "https://api.singularityapi.dev/v1", page: "https://app.singularityapi.dev",
            place: "the SingularityAPI dashboard", example: "sk-sapi-...", ..P },
    Login { name: "SingularityAPI Lanes", vars: &["SINGULARITYAPI_TECH_API_KEY"], url: "https://api.singularityapi.tech/v1", page: "https://app.singularityapi.tech/compute/billing",
            place: "the SingularityAPI lanes dashboard (a booked slot)", example: "sk-...", ..P },
];

/// The key variables of the route this process runs on (engine.rs `connect`, the fallbacks' too): out of the agent's
/// commands as well.
static IN_USE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Marks a key variable as the one this process's model runs on (`provider_key_vars` strips it).
pub fn strip_too(var: &str) {
    if let Ok(mut v) = IN_USE.lock() {
        v.push(var.to_string());
    }
}

/// Environment variables that hold model providers' keys: tazuna's own providers' (the logins before 0.1.196), every
/// `SUBROUTER_...` variable, the key variables the routes name, and the key of the route in use (`strip_too`). The agent's
/// commands never need them, and one that printed the environment sent them to the model (`env | grep` in a DeepSeek chat
/// showed SUBROUTER_*_KEY, 2026-11-16), so they are taken out of what the agent's commands see. A user's other variables
/// stay, provider keys among them: OPENAI_API_KEY, HF_TOKEN or SCW_SECRET_KEY are what their tests and tools read (0.1.196
/// stripped every login's, review 11). TAZUNA_KEEP_KEYS keeps them all (a project whose own code reads one).
pub fn provider_key_vars() -> Vec<String> {
    strip_list(&IN_USE.lock().map(|v| v.clone()).unwrap_or_default())
}

fn strip_list(in_use: &[String]) -> Vec<String> {
    if std::env::var_os("TAZUNA_KEEP_KEYS").is_some() {
        return vec![];
    }
    let mut v: Vec<String> = LOGINS.iter().filter(|l| l.source == Source::Own).flat_map(|l| l.vars.iter().map(|s| s.to_string())).collect();
    v.extend(in_use.iter().cloned());
    v.push("EXA_API_KEY".into()); // the own loop's web search (mcpc.rs `web_search`)
    v.extend(std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).filter(|k| k.starts_with("SUBROUTER_")));
    // every "key_env" in routes.json, at any depth (a route's own and its pinned providers')
    if let Some(routes) = crate::labels::dir().ok().and_then(|d| std::fs::read_to_string(d.join("routes.json")).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        let mut todo = vec![&routes];
        while let Some(x) = todo.pop() {
            match x {
                Value::Object(m) => {
                    v.extend(m.get("key_env").and_then(Value::as_str).map(String::from));
                    todo.extend(m.values());
                }
                Value::Array(a) => todo.extend(a.iter()),
                _ => {}
            }
        }
    }
    v.retain(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    v.sort();
    v.dedup();
    v
}

/// The sign-in whose route variable this is (`Login::sign_in`).
pub fn sign_in_of(var: &str) -> Option<&'static Login> {
    LOGINS.iter().find(|l| !l.sign_in().is_empty() && l.vars[0] == var)
}

/// Where a provider's key comes from, for `/login`'s list; empty: none.
pub fn key_source(vars: &[&str]) -> &'static str {
    if let Some(l) = vars.first().and_then(|v| sign_in_of(v)) {
        return match (crate::oauth::signed_in(l), crate::oauth::plan_declined(l)) {
            (false, _) => "",
            (true, false) => "signed in",
            (true, true) => "signed in, plan use not allowed",
        };
    }
    if vars.len() == 1 && MISTRAL_PAIR.contains(&vars[0]) {
        match (mistral_unsure(), vars[0] == MISTRAL_PAIR[0]) {
            (Some(MistralUnsure::Pair), true) => return "same key as Mistral Vibe: is it an API key?",
            (Some(MistralUnsure::Pair), false) => return "same key as Mistral: is it a Vibe key?",
            (Some(MistralUnsure::OldVibe), false) => return "kept from before: is it your Vibe key?",
            _ => {}
        }
    }
    // a variable set in one terminal is seen by tazuna started there only (a Mistral key showed in one folder's terminal
    // and not another's, 2026-11-12): /login saves it for every folder
    if vars.iter().any(|v| env_key(v).is_some()) && !vars.iter().any(|v| saved_key(v).is_some()) {
        "key in this terminal only"
    } else if vars.iter().any(|v| env_key(v).is_some()) {
        "key in the environment"
    } else if vars.iter().any(|v| saved_key(v).is_some()) {
        "logged in"
    } else if vars.contains(&"SUBROUTER_API_KEY") && managed_key().is_some() {
        "managed key (tazuna subrouter --manage)"
    } else {
        ""
    }
}

/// True when SUBROUTER_API_KEY means tazuna's managed key (the user set no key of their own), so tazuna chose its
/// providers.
pub fn key_is_managed() -> bool {
    managed_key().is_some_and(|m| own_key("SUBROUTER_API_KEY").is_none_or(|k| k == m))
}

/// SubRouter's account API with the account's access token (~/.subrouter-account: SUBROUTER_ACCESS_TOKEN=,
/// SUBROUTER_USER_ID=). Used for the user's keys only.
struct Account {
    token: String,
    user: String,
    http: ureq::Agent,
}

impl Account {
    fn load() -> anyhow::Result<Account> {
        use anyhow::Context;
        let path = crate::platform::home().context("HOME")?.join(".subrouter-account");
        let how = format!("{}: needs SUBROUTER_ACCESS_TOKEN=... and SUBROUTER_USER_ID=... (SubRouter: your profile, \
            security, access token; the user id is beside it)", path.display());
        let acct = std::fs::read_to_string(&path).context(how.clone())?;
        let get = |k: &str| acct.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix('=').map(|v| v.trim().to_string())).filter(|v| !v.is_empty());
        let (Some(token), Some(user)) = (get("SUBROUTER_ACCESS_TOKEN"), get("SUBROUTER_USER_ID")) else { anyhow::bail!(how) };
        let http = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(30))).http_status_as_error(false).build().into();
        Ok(Account { token, user, http })
    }

    fn api(&self, method: &str, path: &str, body: Option<&Value>) -> anyhow::Result<Value> {
        use anyhow::Context;
        let url = format!("https://subrouter.ai{path}");
        let (auth, user) = (format!("Bearer {}", self.token), self.user.as_str());
        let mut resp = match (method, body) {
            ("PUT" | "POST", Some(b)) => {
                let r = if method == "PUT" { self.http.put(&url) } else { self.http.post(&url) };
                r.header("Authorization", &auth).header("New-Api-User", user).header("Content-Type", "application/json").send(&b.to_string())?
            }
            ("DELETE", _) => self.http.delete(&url).header("Authorization", &auth).header("New-Api-User", user).call()?,
            _ => self.http.get(&url).header("Authorization", &auth).header("New-Api-User", user).call()?,
        };
        let d: Value = serde_json::from_str(&resp.body_mut().read_to_string()?).with_context(|| format!("{path}: not JSON"))?;
        if d["success"] != true {
            anyhow::bail!("{path}: {}", d["message"].as_str().unwrap_or("refused"));
        }
        Ok(d["data"].clone())
    }

    /// Every key of the account (id and name), every page: the user's own account had 141 (bench keys) and its main key
    /// was on page 2.
    fn keys(&self) -> anyhow::Result<Vec<Value>> {
        let mut all = Vec::new();
        for p in 1.. {
            let page = self.api("GET", &format!("/api/token/?p={p}&page_size=100"), None)?;
            let got: Vec<Value> = page["items"].as_array().or(page.as_array()).cloned().unwrap_or_default();
            let last = got.len() < 100;
            all.extend(got);
            if last {
                break;
            }
        }
        Ok(all)
    }

    /// Sets the per-model provider lists on a key (`replace`: only these lists, else added to the key's own) and the
    /// shared pools a list names; nothing else on the key changes.
    fn set_lists(&self, key: &mut Value, lists: &serde_json::Map<String, Value>, replace: bool) -> anyhow::Result<usize> {
        let mut map: serde_json::Map<String, Value> =
            if replace { Default::default() } else { key["subrouter_model_providers"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default() };
        map.extend(lists.clone());
        key["subrouter_model_providers"] = Value::String(Value::Object(map.clone()).to_string());
        // the shared OpenAI pools serve a key only when it allows them
        let shared = map.values().flat_map(|v| v.as_array().cloned().unwrap_or_default()).any(|p| p.as_str().is_some_and(|p| p.starts_with("shared-")));
        if shared && key["include_shared_subscriptions"] != true {
            key["include_shared_subscriptions"] = Value::Bool(true);
            println!("(allowing shared subscription pools on the key: some lists name them)");
        }
        self.api("PUT", "/api/token/", Some(key))?;
        Ok(map.len())
    }
}

/// `tazuna subrouter [--apply | --manage]`: each checked model's providers, and two ways to use them. A key holds a provider
/// list per model (`subrouter_model_providers`) and SubRouter keeps each model's calls on its list, while models without
/// one go anywhere (bench/onekey.py, 2026-11-06): on a key with no list for DeepSeek every call of a bench run went to a
/// provider that cached 11% of the input, against 99% on the checked ones (2026-11-09).
/// - `--manage`: tazuna makes a key of its own in the account ("tazuna (managed)"), or renews it, with exactly the
///   checked lists, and keeps its value in ~/.config/tazuna/subrouter-key; it is used when SUBROUTER_API_KEY is not set.
/// - `--apply`: the lists go onto the user's own key in SUBROUTER_API_KEY, beside its own; nothing else on it changes
///   (its flat provider list, filled, limits every model: 503s for the rest, so it is left as it is).
pub fn subrouter_cli(args: &[String]) -> anyhow::Result<()> {
    use anyhow::Context;
    let (file, _) = routes_file(&crate::labels::dir()?.join("routes.json"));
    let mut lists = serde_json::Map::new();
    for (name, r) in file["routes"].as_object().into_iter().flatten() {
        if name.contains('@') || !r["url"].as_str().unwrap_or_default().contains("subrouter.ai") {
            continue;
        }
        let ps = r["providers"].as_array().cloned().unwrap_or_default();
        let shown: Vec<&str> = ps.iter().filter_map(Value::as_str).collect();
        println!("{:28} {}", r["model"].as_str().unwrap_or(name), shown.join(", "));
        lists.insert(r["model"].as_str().unwrap_or(name).to_string(), Value::Array(ps));
    }
    let manage = args.iter().any(|a| a == "--manage");
    if !manage && !args.iter().any(|a| a == "--apply") {
        println!("\nThese are the providers tazuna's checks passed for each model. Two ways to use them:\n\
                  - tazuna subrouter --manage: tazuna makes a key in your SubRouter account with exactly these lists and \
                  keeps it current when you run it again (needs your account's access token in ~/.subrouter-account: \
                  SUBROUTER_ACCESS_TOKEN=..., SUBROUTER_USER_ID=...). New to SubRouter: this one.\n\
                  - your own key in SUBROUTER_API_KEY: you choose its providers (https://subrouter.ai/console/keys, edit the \
                  key, smart routing per model). tazuna subrouter --apply puts these lists on it for you. A model with no \
                  list on the key can go to any provider, also ones that serve another model or barely cache.");
        return Ok(());
    }
    let acct = Account::load()?;
    if manage {
        println!("\ntazuna makes (or renews) the key \"{MANAGED_NAME}\" in your SubRouter account: each checked model's calls go only to \
                  the providers above, which served the real model, cached well and answered in tazuna's checks. Other models \
                  work too, where SubRouter picks the provider. The key has no spend cap of its own: your balance is the \
                  limit, and tazuna stops a task at $1. Your other keys are not touched. Your own choice instead: a key you \
                  set up yourself in SUBROUTER_API_KEY, which always wins over this one.");
        let find = |acct: &Account| -> anyhow::Result<Option<u64>> {
            Ok(acct.keys()?.iter().find(|k| k["name"] == MANAGED_NAME).and_then(|k| k["id"].as_u64()))
        };
        let id = match find(&acct)? {
            Some(id) => id,
            None => {
                acct.api("POST", "/api/token/", Some(&serde_json::json!({"name": MANAGED_NAME, "expired_time": -1, "unlimited_quota": true,
                    "model_limits_enabled": false, "model_limits": "", "subrouter_model_providers": "{}", "subrouter_providers": "",
                    "include_cache_hit_rate": true})))?;
                find(&acct)?.context("SubRouter did not keep the new key")?
            }
        };
        let mut key = acct.api("GET", &format!("/api/token/{id}"), None)?;
        let n = acct.set_lists(&mut key, &lists, true)?;
        let value = format!("sk-{}", key["key"].as_str().context("SubRouter did not show the key")?.trim_start_matches("sk-"));
        let path = managed_file().context("HOME")?;
        crate::platform::private_dir(path.parent().context("no folder")?, true)?;
        std::io::Write::write_all(&mut crate::platform::private_file(&path, false)?, value.as_bytes())?;
        println!("\nready: \"{MANAGED_NAME}\" with {n} checked models, kept in {} (readable by you only). tazuna uses it whenever \
                  SUBROUTER_API_KEY is not set. Run this again after `tazuna update` to bring new checks in.", path.display());
        if own_key("SUBROUTER_API_KEY").is_some_and(|k| k != value) {
            println!("note: SUBROUTER_API_KEY is set (or saved in tazuna) to another key, and it wins: remove it to use the managed key");
        }
        return Ok(());
    }
    let mine = own_key("SUBROUTER_API_KEY").context("SUBROUTER_API_KEY: the key to set the providers on")?;
    let mine = mine.trim().trim_start_matches("sk-");
    let mut key = None;
    for k in acct.keys()? {
        let Some(id) = k["id"].as_u64() else { continue };
        let k = acct.api("GET", &format!("/api/token/{id}"), None)?;
        if k["key"].as_str() == Some(mine) {
            key = Some(k);
            break;
        }
    }
    let mut key = key.context("SUBROUTER_API_KEY is not a key of this account")?;
    let n = acct.set_lists(&mut key, &lists, false)?;
    println!("\nset on your key \"{}\": {n} models; other models and settings unchanged", key["name"].as_str().unwrap_or("?"));
    if key["subrouter_providers"].as_str().is_some_and(|s| !s.trim().is_empty()) {
        println!("note: the key also has a flat provider list ({}), which limits every model to those; left as it is",
                 key["subrouter_providers"].as_str().unwrap_or_default());
    }
    Ok(())
}

/// The effort a row starts at: the session's own when it is that model, else `claude_start` on Claude, the provider's "default"
/// where it lists one (Groq's Qwen: "none default", which started at none: no thinking), and the model's high (its default
/// where it has few levels) on a route. A level the row does not list: the nearest it has (`nearest_level`).
pub fn start_effort(c: &Choice, current_model: &str, current_effort: &str) -> usize {
    let pick = if same_model(c, current_model) {
        current_effort
    } else if c.route.as_ref().is_some_and(|r| model_servers::is_key(&r.1)) {
        model_servers::DEFAULT_EFFORT
    } else if c.route.is_none() {
        claude_start(&c.model)
    } else if on_omniroute(c) {
        "medium"
    } else if claude_efforts(&c.model).is_some() {
        // a provider's Claude: Anthropic's default for it, Opus 5.6 at tazuna's own
        let id = c.model.rsplit('/').next().unwrap_or(&c.model);
        if claude_start(id) == "low" { "low" } else { claude_levels(id).1 }
    } else if c.efforts.iter().any(|e| e == "default") {
        "default"
    } else {
        "high"
    };
    c.efforts.iter().position(|e| e == pick).or_else(|| nearest_level(&c.efforts, pick)).unwrap_or(0)
}

/// `effort` where `levels` lack it: the highest below it, else the lowest that thinks. It was the first listed, which is
/// "none" on many routes: GLM and DeepSeek at medium, moved to a reseller that lists none, low, high and max, stopped
/// thinking without a word (review 33).
pub fn nearest_level(levels: &[String], effort: &str) -> Option<usize> {
    level_at_or_below(levels, effort).or_else(|| levels.iter().position(|l| !matches!(l.as_str(), "none" | "off")))
}

/// The effort last chosen by hand on each provider's model, by `effort_key`: a switch away and back starts at it again
/// (DeepSeek at max, a look at GLM, and it was back at high; review 33). Claude's goes along between its models instead.
pub type Efforts = std::collections::BTreeMap<String, String>;
pub const EFFORTS_FILE: &str = "route-efforts.json";

pub fn effort_key(url: &str, var: &str, model: &str) -> String {
    let model = if url == OMNIROUTE { tier_of(model).map_or(model, |(base, _)| base) } else { unpinned(model) };
    format!("{model}|{url}|{var}")
}

/// The efforts kept in the data folder (none in tests: they must not read the user's).
pub fn efforts_kept() -> Efforts {
    if cfg!(test) { Efforts::new() } else { crate::labels::dir().map(|d| read_efforts(&d)).unwrap_or_default() }
}

pub fn read_efforts(dir: &Path) -> Efforts {
    std::fs::read_to_string(dir.join(EFFORTS_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// `effort` among a Claude model's levels, else the highest it has below it, as claude itself steps down (Opus 4.6 has no
/// xhigh: high). None: no level at or below it, or not one of Claude's.
pub fn level_at_or_below(levels: &[String], effort: &str) -> Option<usize> {
    let rank = |e: &str| LEVELS.iter().position(|l| *l == e);
    let want = rank(effort)?;
    levels.iter().enumerate().filter_map(|(i, l)| rank(l).filter(|r| *r <= want).map(|r| (r, i))).max().map(|(_, i)| i)
}

/// The row a Claude conversation goes on with: the model it ran on, where claude lists it and can run; a dated or `[1m]` id
/// (`--model`) is its model's row under that id.
pub fn claude_row(cs: &[Choice], model: &str) -> Option<Choice> {
    let claude = |c: &&Choice| c.route.is_none() && c.state == State::Ready;
    cs.iter().filter(claude).find(|c| c.model == model).cloned().or_else(|| {
        let c = cs.iter().filter(claude).find(|c| known_claude(model) && model.starts_with(&c.model))?;
        Some(Choice { model: model.to_string(), ..c.clone() })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_has_one_id_however_its_maker_is_written() {
        // "GLM-5.3 Flash" stood twice in /model: two providers write the maker with a dash (review 55)
        for m in ["glm-5.3-flash", "GLM-5.3-Flash", "z-ai/glm-5.3-flash", "zai-glm-5-3-flash", "z-ai-glm-5.3-flash", "zai-org-GLM-5.3-Flash", "zai-org/GLM-5.3-Flash"] {
            assert_eq!(id_of(m), "glm-5-3-flash", "{m}");
        }
        assert_eq!([id_of("openai-gpt-oss-120b"), id_of("anthropic-claude-opus-5.6"), id_of("moonshotai-kimi-k2.5"), id_of("deepseek-ai-DeepSeek-V4")], ["gpt-oss-120b", "claude-opus-5-6", "kimi-k2-5", "deepseek-v4"].map(String::from));
        // a maker's name that is the model's own stays, and a suffix is another model
        assert_eq!([id_of("openai-whisper"), id_of("meta-prompt-7b"), id_of("google-t5"), id_of("glm-5.3-flash:free")], ["openai-whisper", "meta-prompt-7b", "google-t5", "glm-5-3-flash:free"].map(String::from));
    }

    /// A plan's address runs with no price listed (the plan pays); an address that is not all plans, or unknown, does not.
    /// A key as it is typed and as a provider answers it: what cannot be one is told before anything is sent; only a clear
    /// no counts as refused, and only a list that is closed without the key says it is good.
    #[test]
    fn subrouters_price_runs_from_the_cheapest_to_the_dearest_provider() {
        let offer = |i: f64, c: f64, o: f64| serde_json::json!({"input_price": i, "cache_read_price": c, "output_price": o});
        let list = serde_json::json!({"data": [
            {"model_name": "other"}, {"model_name": "one", "provider_prices": [offer(1.0, 0.1, 2.0)]}, {"model_name": "none", "provider_prices": null},
            {"model_name": "m", "provider_prices": [offer(2.0, 0.0, 3.0), offer(1.0, 0.2, 9.0), offer(0.0, 0.0, 0.0), {"input_price": null}]},
        ]}).to_string();
        let per_m = |p: (f64, f64, f64)| [p.0, p.1, p.2].map(|x| (x * 1e9).round() / 1e3);
        // free ones and ones without a price aside; no cache price is the input's
        assert_eq!(super::price_range(&list, "m").unwrap().map(per_m), [[1.0, 0.2, 3.0], [2.0, 2.0, 9.0]]);
        assert_eq!(super::price_range(&list, "one").unwrap().map(per_m), [[1.0, 0.1, 2.0]; 2], "one price: no spread");
        assert!(["none", "other", "not there"].iter().all(|m| super::price_range(&list, m).is_none()), "no price");
        assert!(super::price_range("not json", "m").is_none());
    }

    #[test]
    fn a_key_is_tried_before_it_is_saved() {
        use super::{Tried, not_a_key, try_key_at};
        use std::io::{Read, Write};
        for bad in ["my deepseek key", "https://example.com/keys", "sk-one\nsk-two", "sk-\u{201c}x\u{201d}"] {
            assert!(not_a_key(bad).is_some(), "{bad:?}");
        }
        for good in ["sk-ant-api03-x_y-Z==", "  gsk_stand-in\n", "a.b:c/d+e", ""] {
            assert_eq!(not_a_key(good), None, "{good:?}");
        }
        // a server that answers by whether the request carries a key: (with it, without it, body)
        let ask = |with: u16, without: u16, body: &'static str, messages: bool| {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/v1/models", l.local_addr().unwrap());
            std::thread::spawn(move || {
                for s in l.incoming().take(2) {
                    let (mut s, mut b) = (s.unwrap(), [0u8; 4096]);
                    let n = s.read(&mut b).unwrap_or(0);
                    let head = String::from_utf8_lossy(&b[..n]).to_lowercase();
                    let keyed = head.contains(if messages { "x-api-key: sk-stand-in" } else { "authorization: bearer sk-stand-in" });
                    let _ = write!(s, "HTTP/1.1 {} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", if keyed { with } else { without }, body.len());
                }
            });
            try_key_at(&url, messages, " sk-stand-in ")
        };
        assert_eq!(ask(401, 401, "", false), Tried::Refused);
        assert_eq!(ask(200, 401, "{}", false), Tried::Accepted);
        assert_eq!(ask(200, 401, "{}", true), Tried::Accepted, "Anthropic's header");
        assert_eq!(ask(200, 200, "{}", false), Tried::Unsaid, "a list anyone may read");
        assert_eq!(ask(400, 400, "{\"error\":\"Incorrect API key provided\"}", false), Tried::Refused);
        assert_eq!(ask(400, 400, "{\"error\":\"bad request\"}", false), Tried::Unsaid);
        for other in [403, 404, 429, 500] {
            assert_eq!(ask(other, 401, "", false), Tried::Unsaid, "{other} is no word on the key");
        }
        assert_eq!(try_key_at("http://127.0.0.1:9/v1/models", false, "sk-stand-in"), Tried::Silent);
    }

    #[test]
    fn the_plan_pays_where_every_provider_there_is_a_plan() {
        assert!(plan_pays_at("https://token-plan.maas.qwencloudapi.com/compatible-mode/v1/"));
        let paid = LOGINS.iter().find(|l| !l.plan).unwrap();
        assert!(!plan_pays_at(paid.url), "{}", paid.url);
        assert!(!plan_pays_at("https://example.invalid/v1"));
    }

    /// A second variable that is always set, standing in for a key beside PATH: HOME on Unix, USERPROFILE on Windows, which
    /// has no HOME on GitHub's runners (the tests that used HOME failed there, 2026-11-08).
    const SET: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };

    #[test]
    fn modelsdev_trims_to_tool_models_and_lists_them_by_provider() {
        // models.dev's shape: every provider tazuna lists, one plain model each, and the cases that matter
        let mut all = serde_json::Map::new();
        for l in LOGINS {
            if let Source::ModelsDev(id) = l.source {
                all.insert(id.into(), serde_json::json!({"id": id, "env": ["X"], "models": {"plain": {"tool_call": true, "reasoning": false,
                    "modalities": {"input": ["text"], "output": ["text"]}, "cost": {"input": 1, "output": 2}}}}));
            }
        }
        all["deepseek"]["models"] = serde_json::json!({
            "deepseek-flash": {"tool_call": true, "reasoning": true, "reasoning_options": [{"type": "toggle"}, {"type": "effort", "values": ["low", "high", "max"]}],
                "modalities": {"input": ["text", "image"], "output": ["text"]}, "cost": {"input": 0.15, "output": 0.6, "cache_read": 0.003}, "limit": {"context": 1_000_000, "output": 384_000}},
            "thinker": {"tool_call": true, "reasoning": true, "cost": {"input": 0, "output": 0}, "limit": {"context": 400_000, "input": 272_000}},
            "thinker:free": {"tool_call": true, "reasoning": true, "cost": {"input": 0, "output": 0}},
            "minus": {"tool_call": true, "cost": {"input": -1, "output": -1}},
            "absurd": {"tool_call": true, "cost": {"input": 5000, "output": 2}},
            "no-price": {"tool_call": true},
            "no-tools": {"tool_call": false, "cost": {"input": 1, "output": 1}},
            "painter": {"tool_call": true, "modalities": {"output": ["image"]}, "cost": {"input": 1, "output": 1}}});
        // Claude on a gateway's key (2026-11-30): its rows, the gateway's price, Claude's levels from adaptive thinking on
        all["vercel"]["models"]["anthropic/claude-fable-5-2"] = serde_json::json!({"tool_call": true, "reasoning": true, "cost": {"input": 5, "output": 25}});
        all["vercel"]["models"]["anthropic/claude-sonnet-4-5"] = serde_json::json!({"tool_call": true, "reasoning": true, "cost": {"input": 3, "output": 15}});
        // OpenCode Zen's free models are OpenCode's own: left out, its paid one stays
        all["opencode"]["models"]["big-pickle"] = serde_json::json!({"tool_call": true, "cost": {"input": 0, "output": 0}});
        all["opencode"]["models"]["glm-5-free"] = serde_json::json!({"tool_call": true, "cost": {"input": 0, "output": 0}});
        all.insert("not-listed".into(), serde_json::json!({"models": {"x": {"tool_call": true}}}));
        let tsv = trim_modelsdev(&mut Value::Object(all).to_string().as_bytes()).expect("a models.dev file");
        // the last columns: the input window (`limit.input` where listed, else `limit.context`), and whether it takes pictures
        assert!(tsv.contains("=deepseek\nabsurd\t\t2\t\t\t\t\ndeepseek-flash\t0.15\t0.6\t0.003\tlow high max\t1000000\t1\nminus\t\t\t\t\t\t\nno-price\t\t\t\t\t\t\nthinker\t0\t0\t\t*\t272000i\t\nthinker:free\t0\t0\t\t*\t\t\n=moonshotai\nplain\t1\t2\t\t\t\t0\n"),
                "below 0 or above $1,000 is no price: {tsv}");
        // the window: the provider's own section's, and the largest any section gives (never the first one found: sections
        // disagree, OpenRouter's llama-3.3-70b read 12,288 from another's); none for a server on this machine
        assert_eq!(window_in(&tsv, Some("deepseek"), "deepseek-flash"), (Some((1_000_000, false)), Some((1_000_000, false))));
        assert_eq!((window_in(&tsv, None, "thinker"), window_in(&tsv, None, "thinker:free"), window_in(&tsv, None, "nowhere")), ((None, Some((272_000, true))), (None, None), (None, None)), "input alone: marked");
        let conflict = "=a\nm\t1\t2\t\t\t12288\n=b\nm\t1\t2\t\t\t131072\n=c\nm\t1\t2\t\t\t65536\n";
        assert_eq!((window_in(conflict, Some("c"), "m"), window_in(conflict, None, "m")), ((Some((65_536, false)), Some((131_072, false))), (None, Some((131_072, false)))), "the provider's own, else the largest");
        assert_eq!(window_in("=a\nm\t1\t2\t\t\n", Some("a"), "m"), (None, None), "a line from before the column");
        assert_eq!(context_window("http://127.0.0.1:8093/v1", "deepseek-flash"), None);
        // the lists tazuna keeps: OpenRouter's own, a keyed one, none for a provider it keeps none of
        assert_eq!((kept_list("https://openrouter.ai/api/v1").as_deref(), kept_list("https://subrouter.ai/v1")), (Some("openrouter-models.json"), None));
        assert!(LOGINS.iter().any(|l| l.source == Source::List && kept_list(l.url).is_some()));
        assert_eq!(listed_window(&serde_json::json!({"id": "x", "context_length": 131072, "top_provider": {"context_length": 32768}})), Some((131_072, false)));
        assert_eq!(listed_window(&serde_json::json!({"max_input_tokens": 272000, "context_length": 400000})), Some((272_000, true)), "an input cap first, as input alone");
        assert_eq!((listed_window(&serde_json::json!({"max_context_length": 128000})), listed_window(&serde_json::json!({"context_length": null}))), (Some((128_000, false)), None));
        assert!(!tsv.contains("painter") && !tsv.contains("no-tools") && !tsv.contains("not-listed"));
        assert!(trim_modelsdev(&mut r#"{"deepseek": {"models": {}}}"#.as_bytes()).is_none(), "a file with too few providers is not models.dev's");
        let rows = modelsdev_choices(&format!("#etag W/\"x\"\n{tsv}"), &serde_json::json!({}), &|h: &str| h == "api.deepseek.com");
        let ds: Vec<&Choice> = rows.iter().filter(|c| c.place == "DeepSeek").collect();
        assert_eq!(ds.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["absurd", "deepseek-flash", "minus", "no-price", "thinker", "thinker:free"]);
        let (f, r) = (ds[1], ds[1].route.as_ref().unwrap());
        assert_eq!((r.0.as_str(), r.1.as_str(), r.2.as_str(), f.price.as_str()), ("https://api.deepseek.com", "DEEPSEEK_API_KEY", "0.15,0.003,0.6", "0.15 / 0.003 / 0.6"));
        assert_eq!((f.efforts.join(","), ds[3].efforts.len(), ds[4].efforts.len()), ("low,high,max".into(), 0, 5), "levels as listed; reasoning alone: all five");
        // no price listed (none, below 0, above $1,000, or 0 / 0 on a model not marked free: a router's price is the model it
        // picks): the list's, else --price, and the caps apply; a model marked free is free
        for c in [ds[0], ds[2], ds[3], ds[4]] {
            assert!(c.price.is_empty() && c.route.as_ref().unwrap().2.is_empty() && c.note.contains("--price"), "{}: no price, not free: {c:?}", c.model);
        }
        assert_eq!((ds[5].price.as_str(), ds[5].route.as_ref().unwrap().2.as_str()), ("free", "0,0,0"));
        // a copy written before these checks reads the same: a negative or absurd price is none at parse time too
        let old = modelsdev_choices("=deepseek\nneg\t-1\t-2\t\t\nhuge\t1\t2000\t\t\n", &serde_json::json!({}), &|_: &str| true);
        assert!(old.len() == 2 && old.iter().all(|c| c.price.is_empty() && c.route.as_ref().unwrap().2.is_empty()), "{old:?}");
        let vercel: Vec<&Choice> = rows.iter().filter(|c| c.place == "Vercel AI Gateway").collect();
        let fable = vercel.iter().find(|c| c.model == "anthropic/claude-fable-5-2").expect("Claude on a gateway");
        assert_eq!((fable.price.as_str(), fable.route.as_ref().unwrap().2.as_str(), fable.efforts.len(), provider_of(fable).as_str()), ("5 / – / 25", "5,0.5,25", 5, "Vercel AI Gateway"));
        assert_eq!(fable.efforts[start_effort(fable, "", "")], "high", "Anthropic's default for Fable");
        assert!(vercel.iter().find(|c| c.model == "anthropic/claude-sonnet-4-5").unwrap().efforts.is_empty(), "no effort before adaptive thinking (4.6)");
        let zen: Vec<&str> = rows.iter().filter(|c| c.place == "OpenCode Zen").map(|c| c.model.as_str()).collect();
        assert_eq!(zen, ["plain"]);
        assert_eq!((provider_of(f).as_str(), f.state), ("DeepSeek", if key("DEEPSEEK_API_KEY").is_some() { State::Ready } else { State::NoKey }));
        // a plan: "plan", nothing for the cap, its terms first in the note; the same model under each provider that lists it.
        // Its listed price stays as the reference a run is shown at, as plan money (the user, 2026-11-25)
        let plan = rows.iter().find(|c| c.place == "Alibaba Coding Plan").unwrap();
        assert_eq!((plan.price.as_str(), plan.route.as_ref().unwrap().2.as_str(), plan.route.as_ref().unwrap().0.as_str()), ("plan", "1,0.1,2", "https://coding-intl.dashscope.aliyuncs.com/v1"));
        // most plan catalogs list 0: no reference, so plan and no money, never a price from elsewhere
        let none = modelsdev_choices("=alibaba-coding-plan\nqwen-coder\t0\t0\t\t\n", &serde_json::json!({}), &|_: &str| true);
        assert!(!none.is_empty() && none.iter().all(|c| c.price == "plan" && c.route.as_ref().unwrap().2 == "0,0,0"), "{none:?}");
        assert!(plan.note.starts_with("Alibaba allows the Coding Plan only for interactive use"), "{}", plan.note);
        assert!(login_of(plan).is_some_and(|l| plan.note.starts_with(l.note)), "{}", plan.note);
        let n = LOGINS.iter().filter(|l| matches!(l.source, Source::ModelsDev(_))).count();
        assert_eq!(rows.iter().filter(|c| c.model == "plain").count(), n - 1, "every models.dev provider but DeepSeek's own fixture");
    }

    #[test]
    fn the_built_in_catalog_is_small_and_reads() {
        // the snapshot in the binary: gzipped (~21 KB for ~60 providers), and gunzip reads a header with a file name too
        assert!(MODELSDEV_BUILTIN.len() < 40_000, "{} bytes", MODELSDEV_BUILTIN.len());
        let tsv = String::from_utf8(gunzip(MODELSDEV_BUILTIN).unwrap()).unwrap();
        let rows = modelsdev_choices(&tsv, &serde_json::json!({}), &|_: &str| true);
        assert!(rows.len() > 1000 && tsv.lines().filter(|l| l.starts_with('=')).count() >= 50, "{} rows", rows.len());
        // Claude on providers' keys since modelsdev3 (2026-11-30): Anthropic's own API among them, on Messages
        let anthropic: Vec<&Choice> = rows.iter().filter(|c| c.place == "Anthropic").collect();
        assert!(anthropic.iter().any(|c| c.model == "claude-opus-5-5" && !c.price.is_empty() && c.efforts.len() == 5), "{anthropic:?}");
        assert_eq!(api_of("https://api.anthropic.com/v1"), Some("messages"));
        let mut named = vec![0x1f, 0x8b, 8, 8, 0, 0, 0, 0, 0, 3];
        named.extend(b"modelsdev.tsv\0");
        named.extend(&MODELSDEV_BUILTIN[10..]);
        assert_eq!(gunzip(&named).unwrap(), tsv.as_bytes());
        assert!(gunzip(b"not gzip at all, but long enough").is_none());
        // every provider once by name; each URL with a host; the region variants apart
        let mut names: Vec<&str> = LOGINS.iter().map(|l| l.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), LOGINS.len());
        assert!(LOGINS.iter().all(|l| l.host().contains('.') || l.host() == "localhost") && LOGINS.iter().all(|l| !l.vars.is_empty()));
        let url = |n: &str| LOGINS.iter().find(|l| l.name == n).unwrap().url;
        assert_eq!([url("Z.ai"), url("Z.ai Coding Plan"), url("Alibaba Token Plan China"), url("Kimi Code")],
                   ["https://api.z.ai/api/paas/v4", "https://api.z.ai/api/coding/paas/v4", "https://token-plan.cn-beijing.maas.aliyuncs.com/compatible-mode/v1", "https://api.kimi.ai/coding/v1"]);
    }

    #[test]
    fn a_cached_catalog_counts_only_when_newer_than_the_binarys() {
        let dir = std::env::temp_dir().join(format!("tazuna-mdcache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let builtin = String::from_utf8(gunzip(MODELSDEV_BUILTIN).unwrap()).unwrap();
        let at = fetched_at(&builtin);
        assert!(at > 1_790_000_000, "the binary's snapshot says when it was fetched: {at}");
        assert_eq!(modelsdev_tsv(Some(&dir)), builtin, "no copy: the binary's");
        let section = |t: &str, id: &str| t.split(&format!("={id}\n")).nth(1).map(|r| r.split("\n=").next().unwrap_or_default().to_string());
        // a copy from before this binary (an upgrade): the binary's own, newer catalog
        std::fs::write(dir.join(MODELSDEV), format!("#etag W/\"o\"\n#at {}\n=deepseek\nold-model\t1\t2\t\t\n", at - 1)).unwrap();
        assert_eq!(modelsdev_tsv(Some(&dir)), builtin);
        std::fs::write(dir.join(MODELSDEV), "#etag W/\"o\"\n=deepseek\nold-model\t1\t2\t\t\n").unwrap();
        assert_eq!(modelsdev_tsv(Some(&dir)), builtin, "a copy without a date is older");
        // a newer copy: its providers as it has them, and each it lacks (renamed upstream) from the binary's
        std::fs::write(dir.join(MODELSDEV), format!("#etag W/\"n\"\n#at {}\n=deepseek\nnew-model\t1\t2\t\t\n", at + 1)).unwrap();
        let t = modelsdev_tsv(Some(&dir));
        assert_eq!(section(&t, "deepseek").as_deref(), Some("new-model\t1\t2\t\t"), "the copy's own providers as it has them");
        assert_eq!(t.matches("=deepseek\n").count(), 1);
        assert_eq!(section(&t, "moonshotai"), section(&builtin, "moonshotai"), "a provider the copy lacks, from the binary's");
        let rows = modelsdev_choices(&t, &serde_json::json!({}), &|_: &str| true);
        assert!(rows.iter().any(|c| c.model == "new-model") && rows.iter().any(|c| c.place == "Moonshot"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_start_of_something_packed() {
        let text = "a page ".repeat(10_000).into_bytes();
        let mut gz = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
        gz.extend(miniz_oxide::deflate::compress_to_vec(&text, 6));
        gz.extend([0; 8]);
        assert_eq!(super::gunzip_start(&gz, 1 << 20), text);
        assert_eq!(super::gunzip_start(&gz, 1000), text[..1000], "no more than asked for, however much it unpacks to");
        let half = super::gunzip_start(&gz[..gz.len() / 2], 1 << 20);
        assert!(!half.is_empty() && text.starts_with(&half), "cut off");
        assert_eq!(super::gunzip_start(b"<html>not packed</html>", 1000), b"<html>not packed</html>");
    }

    /// The built-in catalog anew, for a release or a new column: `TAZUNA_MODELSDEV_OUT=DIR cargo test -- --ignored
    /// the_builtin_catalog_anew`, then `gzip -9n < DIR/modelsdev4.tsv > src/modelsdev.tsv.gz`.
    #[test]
    #[ignore = "fetches models.dev"]
    fn the_builtin_catalog_anew() {
        let dir = std::path::PathBuf::from(std::env::var("TAZUNA_MODELSDEV_OUT").expect("TAZUNA_MODELSDEV_OUT"));
        refresh_modelsdev_at(MODELSDEV_URL, &dir);
        assert!(fetched_at(&std::fs::read_to_string(dir.join(MODELSDEV)).unwrap()) > 0);
    }

    #[test]
    fn the_catalog_refresh_keeps_a_good_copy() {
        use std::io::{Read, Write};
        // a stub models.dev, answering each request in turn; it hands back what each request said
        let mut all = serde_json::Map::new();
        for l in LOGINS {
            if let Source::ModelsDev(id) = l.source {
                all.insert(id.into(), serde_json::json!({"models": {"m": {"tool_call": true, "cost": {"input": 1, "output": 2}}}}));
            }
        }
        all.insert("unlisted".into(), serde_json::json!({"models": {"x": {"tool_call": true}}}));
        let body = Value::Object(all).to_string();
        let mut gz = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
        gz.extend(miniz_oxide::deflate::compress_to_vec(body.as_bytes(), 6));
        gz.extend([0; 8]);
        let ok = |etag: &str, gzip: bool, b: Vec<u8>| format!("HTTP/1.1 200 OK\r\nETag: {etag}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n",
            if gzip { "Content-Encoding: gzip\r\n" } else { "" }, b.len()).into_bytes().into_iter().chain(b).collect::<Vec<u8>>();
        let answers = vec![ok("W/\"1\"", true, gz.clone()), b"HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".to_vec(),
            b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
            ok("W/\"2\"", false, b"<html>not json</html>".to_vec()), ok("W/\"3\"", true, gz[..gz.len() / 2].to_vec()), ok("W/\"4\"", false, body.into_bytes())];
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api.json", server.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for (c, answer) in server.incoming().zip(answers) {
                let mut c = c.unwrap();
                let mut req = vec![];
                let mut buf = [0u8; 1024];
                while !req.ends_with(b"\r\n\r\n") {
                    let n = c.read(&mut buf).unwrap();
                    req.extend(&buf[..n]);
                }
                let _ = c.write_all(&answer);
                tx.send(String::from_utf8_lossy(&req).to_lowercase()).unwrap();
            }
        });
        let dir = std::env::temp_dir().join(format!("tazuna-mdrefresh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // the copies from before modelsdev3 (five columns; no Claude): gone once the new one is written
        std::fs::write(dir.join("modelsdev.tsv"), "#at 1\n=deepseek\nold\t1\t2\t\t\n").unwrap();
        std::fs::write(dir.join("modelsdev2.tsv"), "#at 1\n=deepseek\nold\t1\t2\t\t\t\n").unwrap();
        std::fs::write(dir.join("modelsdev3.tsv"), "#at 1\n=deepseek\nold\t1\t2\t\t\t\n").unwrap();
        let file = dir.join(MODELSDEV);
        let stale = || std::fs::File::options().append(true).open(&file).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 86_400)).unwrap();
        let read = || std::fs::read_to_string(&file).unwrap();
        // 200, gzipped: inflated as it is read, trimmed to the listed providers, with its ETag and the time it came
        refresh_modelsdev_at(&url, &dir);
        let req = rx.recv().unwrap();
        assert!(req.contains("accept-encoding: gzip") && !req.contains("if-none-match"), "{req}");
        let first = read();
        assert!(first.starts_with("#etag W/\"1\"\n#at ") && first.contains("\n=deepseek\nm\t1\t2\t\t\t\t\n") && !first.contains("unlisted"), "{first}");
        assert!(fetched_at(&first) + 60 > std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs());
        assert!(["modelsdev.tsv", "modelsdev2.tsv", "modelsdev3.tsv"].iter().all(|f| !dir.join(f).exists()), "the old copies left");
        // fresh (under a day): no request at all
        refresh_modelsdev_at(&url, &dir);
        // a day on: asked with its ETag; 304 keeps the copy and makes it fresh again
        stale();
        refresh_modelsdev_at(&url, &dir);
        assert!(rx.recv().unwrap().contains("if-none-match: w/\"1\""), "the ETag goes with the request");
        assert_eq!(read(), first);
        assert!(std::fs::metadata(&file).unwrap().modified().unwrap().elapsed().unwrap().as_secs() < 60, "fresh for another day");
        // failures leave the copy: a 500, a page that is not models.dev's, a cut gzip stream
        for _ in 0..3 {
            stale();
            refresh_modelsdev_at(&url, &dir);
            rx.recv().unwrap();
            assert_eq!(read(), first);
        }
        // and a plain (not gzipped) answer reads as it comes
        stale();
        refresh_modelsdev_at(&url, &dir);
        rx.recv().unwrap();
        assert!(read().starts_with("#etag W/\"4\"\n#at ") && read().contains("\n=deepseek\nm\t1\t2\t\t\t\t\n"));
        assert!(rx.try_recv().is_err(), "one request each, none when fresh");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mistral_api_and_vibe_are_two_providers_and_a_key_saved_for_both_is_used_by_neither_until_the_user_says() {
        // an environment of the test's own (the machine's may hold a Mistral key) and a keys file of its own
        ENV_AT.set(Some(vec![]));
        let dir = std::env::temp_dir().join(format!("tazuna-mistral-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        KEYS_AT.set(Some(dir.join("keys.json")));
        let by = |n: &str| LOGINS.iter().find(|l| l.name == n).unwrap();
        let (api, vibe) = (by("Mistral"), by("Mistral Vibe"));
        // one API, told apart by the key's variable: the run log, the receipt and resume name the right one
        let url = "https://api.mistral.ai/v1";
        assert_eq!((provider_name(url, "MISTRAL_API_KEY"), provider_name(url, "MISTRAL_VIBE_API_KEY")), ("Mistral".to_string(), "Mistral Vibe".to_string()));
        assert_eq!(paid_to(url, "MISTRAL_VIBE_API_KEY").as_deref(), Some("Mistral Vibe"));
        assert!(!api.plan && vibe.plan && api_of(url).is_none());
        assert!(on_plan(url, "MISTRAL_VIBE_API_KEY") && !on_plan(url, "MISTRAL_API_KEY"), "the engine and the run log tell them apart by the key");
        assert_eq!((mistral_other(api).unwrap().name, mistral_other(vibe).unwrap().name), ("Mistral Vibe", "Mistral"));
        // the shipped routes: per token on the API key, and each again on the Vibe key as "plan" ($0 against the cap) with
        // the API's price as its reference (the user, 2026-11-25); a user's own route on the Vibe key stands instead of its
        // copy, as "plan" too
        let routes = dir.join("routes.json");
        std::fs::write(&routes, r#"{"routes": {"codestral-2508@mistral": {"url": "https://api.mistral.ai/v1", "key_env": "MISTRAL_API_KEY", "model": "codestral-2508", "price": [0.3, 0.9]},
            "glm-5.3@mistral": {"url": "https://api.mistral.ai/v1", "key_env": "MISTRAL_API_KEY", "model": "glm-5.3", "price": [1.4, 4.4]},
            "glm-5.3@vibe": {"url": "https://api.mistral.ai/v1", "key_env": "MISTRAL_VIBE_API_KEY", "model": "glm-5.3", "price": [1.4, 4.4]}}}"#).unwrap();
        let rows = |cs: &[Choice], var: &str| cs.iter().filter(|c| c.route.as_ref().is_some_and(|r| r.1 == var)).map(|c| (c.model.clone(), c.price.clone(), c.route.as_ref().unwrap().2.clone(), c.state)).collect::<Vec<_>>();
        save_key("MISTRAL_API_KEY", "k-api").unwrap();
        save_key("MISTRAL_VIBE_API_KEY", "k-vibe").unwrap();
        let cs = catalog(&routes, |_| true, &KeyModels::new(), u64::MAX / 2);
        assert_eq!(rows(&cs, "MISTRAL_API_KEY"), [("codestral-2508".to_string(), "0.3 / – / 0.9".to_string(), "0.3,0.03,0.9".to_string(), State::Ready),
            ("glm-5.3".to_string(), "1.4 / – / 4.4".to_string(), "1.4,0.14,4.4".to_string(), State::Ready)]);
        assert_eq!(rows(&cs, "MISTRAL_VIBE_API_KEY"), [("glm-5.3".to_string(), "plan".to_string(), "1.4,0.14,4.4".to_string(), State::Ready),
            ("codestral-2508".to_string(), "plan".to_string(), "0.3,0.03,0.9".to_string(), State::Ready)]);
        let names: Vec<String> = providers(&cs).into_iter().map(|p| p.0).collect();
        assert!(names.iter().position(|n| n == "Mistral").unwrap() + 1 == names.iter().position(|n| n == "Mistral Vibe").unwrap(), "{names:?}");
        // before 0.1.198 /login saved a Mistral key under both: an API key or a Vibe key, the key does not say, so neither
        // provider uses it and no row shows a price that may be wrong; its row asks which it is
        save_key("MISTRAL_VIBE_API_KEY", "k-api").unwrap();
        assert!(mistral_unsure() == Some(MistralUnsure::Pair) && key("MISTRAL_API_KEY").is_none() && key("MISTRAL_VIBE_API_KEY").is_none());
        assert_eq!((key_source(api.vars), key_source(vibe.vars)), ("same key as Mistral Vibe: is it an API key?", "same key as Mistral: is it a Vibe key?"));
        let cs = catalog(&routes, |_| true, &KeyModels::new(), u64::MAX / 2);
        assert!(cs.iter().filter(|c| c.route.as_ref().is_some_and(|r| r.0 == url)).all(|c| c.state == State::NoKey));
        let why = cs.iter().find(|c| c.route.as_ref().is_some_and(|r| r.1 == "MISTRAL_VIBE_API_KEY")).and_then(why_not).unwrap();
        assert!(why.contains("cannot tell whether it bills per token or the Vibe plan") && why.contains("/login, Mistral Vibe"), "{why}");
        // an environment's API key does not hide a pair saved in keys.json (the paid key would show as the plan's)
        ENV_AT.set(Some(vec![("MISTRAL_API_KEY".into(), "k-env".into())]));
        assert!(mistral_unsure() == Some(MistralUnsure::Pair) && key("MISTRAL_VIBE_API_KEY").is_none());
        ENV_AT.set(Some(vec![]));
        // the shared key kept (nothing typed) on Mistral Vibe's row: it is the Vibe key, and Mistral's copy goes
        assert_eq!(mistral_typed(vibe, ""), Typed::Nothing);
        assert!(settle_mistral(vibe, Some(MistralUnsure::Pair), Typed::Nothing).unwrap().unwrap().contains("Mistral Vibe's now"));
        assert!(mistral_unsure().is_none() && key("MISTRAL_VIBE_API_KEY").as_deref() == Some("k-api") && key("MISTRAL_API_KEY").is_none());
        // the other's key typed where it cannot be meant: refused, so both rows are never greyed after "saved"
        assert_eq!(mistral_typed(api, "k-api"), Typed::Theirs);
        assert!(mistral_refuses(api, None, Typed::Theirs).unwrap().contains("this key is Mistral Vibe's already"));
        assert!(mistral_refuses(api, None, Typed::New).is_none() && mistral_refuses(by("DeepSeek"), None, Typed::Theirs).is_none());
        // a new Vibe key while the pair was shared: the shared one stays under Mistral, per token (the safe side), nothing
        // removed
        save_key("MISTRAL_API_KEY", "k-api").unwrap();
        save_key("MISTRAL_VIBE_API_KEY", "k-vibe").unwrap();
        assert!(settle_mistral(vibe, Some(MistralUnsure::Pair), Typed::New).unwrap().unwrap().contains("stays under Mistral, billed per token"));
        assert!(key("MISTRAL_API_KEY").as_deref() == Some("k-api") && key("MISTRAL_VIBE_API_KEY").as_deref() == Some("k-vibe"));
        // a new API key while the pair was shared: the shared one stays under Mistral Vibe, unused until the user says
        save_key("MISTRAL_VIBE_API_KEY", "k-old").unwrap();
        save_key("MISTRAL_API_KEY", "k-new").unwrap();
        assert!(settle_mistral(api, Some(MistralUnsure::Pair), Typed::New).unwrap().unwrap().contains("unused until you say"));
        assert!(mistral_unsure() == Some(MistralUnsure::OldVibe) && key("MISTRAL_API_KEY").as_deref() == Some("k-new") && key("MISTRAL_VIBE_API_KEY").is_none());
        assert_eq!(key_source(vibe.vars), "kept from before: is it your Vibe key?");
        assert!(mistral_refuses(vibe, Some(MistralUnsure::OldVibe), mistral_typed(vibe, "k-new")).is_some(), "Mistral's key is not the Vibe key");
        // ...then confirmed on Mistral Vibe's row (nothing typed)
        assert!(settle_mistral(vibe, Some(MistralUnsure::OldVibe), Typed::Nothing).unwrap().unwrap().contains("is your Vibe key"));
        assert!(mistral_unsure().is_none() && key("MISTRAL_VIBE_API_KEY").as_deref() == Some("k-old"));
        // or removed from its row; or typed on Mistral's row as its API key
        put_saved(VIBE_UNCONFIRMED, Some(Value::Bool(true))).unwrap();
        remove_old_vibe().unwrap();
        assert!(mistral_unsure().is_none() && key("MISTRAL_VIBE_API_KEY").is_none());
        save_key("MISTRAL_VIBE_API_KEY", "k-old").unwrap();
        put_saved(VIBE_UNCONFIRMED, Some(Value::Bool(true))).unwrap();
        assert_eq!(mistral_typed(api, "k-old"), Typed::Theirs);
        save_key("MISTRAL_API_KEY", "k-old").unwrap();
        assert!(settle_mistral(api, Some(MistralUnsure::OldVibe), Typed::Theirs).unwrap().unwrap().contains("Mistral's now"));
        assert!(mistral_unsure().is_none() && key("MISTRAL_API_KEY").as_deref() == Some("k-old") && key("MISTRAL_VIBE_API_KEY").is_none());
        assert!(settle_mistral(api, None, Typed::Nothing).unwrap().is_none() && settle_mistral(by("DeepSeek"), Some(MistralUnsure::Pair), Typed::Nothing).unwrap().is_none(), "nothing unsure, nothing changed");
        // a key in the environment under MISTRAL_API_KEY may be a Vibe key the old help sent there: said on Mistral's row
        ENV_AT.set(Some(vec![("MISTRAL_API_KEY".into(), "k-env".into())]));
        put_saved("MISTRAL_API_KEY", None).unwrap();
        assert!(key_hint(api).unwrap().contains("set MISTRAL_VIBE_API_KEY instead") && key_hint(vibe).is_none());
        ENV_AT.set(None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join("keys.json")).unwrap().permissions().mode() & 0o777, 0o600);
        }
        KEYS_AT.set(None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn each_provider_takes_its_documented_api() {
        assert_eq!([api_of("https://api.x.ai/v1"), api_of("https://api.openai.com/v1"), api_of("https://api.minimax.io/anthropic/v1/"), api_of("https://api.deepseek.com"),
                    api_of("https://opencode.ai/inference/openai/v1"), api_of("http://127.0.0.1:11434/v1"), api_of("https://subrouter.ai/v1")],
                   [Some("responses"), Some("responses"), Some("messages"), Some("chat"), None, Some("chat"), None],
                   "OpenCode, Command Code and tazuna's own providers: by the model's name, as before");
    }

    #[test]
    fn devins_rows_show_its_lists_prices_free_until_its_promotions_end_and_credits_only_without_a_price() {
        let devin = LOGINS.iter().find(|l| l.name == "Devin").unwrap();
        // Devin's catalog rows (devin.rs `catalog`); now 2026-12-01 12:00 UTC, in UTC
        let (now, end) = (1_796_126_400, 1_796_803_199);
        let rows = [serde_json::json!({"id": "swe-2-1", "name": "SWE-2.1", "free": true, "free_until": end, "credits": 6.0}),
                    serde_json::json!({"id": "swe-2-1-low-lightning", "name": "SWE-2.1 Ultrafast Low", "price": [5.0, 0.5, 25.0], "credits": 60.0}),
                    serde_json::json!({"id": "free-1", "name": "Always", "free": true, "credits": 1.0}),
                    serde_json::json!({"id": "old", "name": "Credits only", "credits": 6.0}),
                    serde_json::json!({"id": "one", "name": "One", "credits": 1.0})];
        let row = |m: &Value, now: u64| {
            let listed = listed_price(m, now);
            let c = Choice { label: m["name"].as_str().unwrap().to_string(),
                             ..login_row(devin, m["id"].as_str().unwrap(), listed.map(|(i, c, o)| (i, o, Some(c))), vec![], &serde_json::json!({}), &|_: &str| true) };
            let c = priced_by_list(c, m, listed, now);
            (c.label, c.price, c.route.unwrap().2)
        };
        let s = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(rows.iter().map(|m| row(m, now)).collect::<Vec<_>>(), [
            s("SWE-2.1", "free until Dec 9, 07:59 UTC", "0,0,0"),
            s("SWE-2.1 Ultrafast Low", "5 / 0.5 / 25", "5,0.5,25"),
            s("Always", "free", "0,0,0"),
            s("Credits only (6x credits)", "plan", "0,0,0"),
            s("One", "plan", "0,0,0")]);
        // the exact moment in UTC at a day or more (the end is 2026-12-09 07:59:59 UTC), within the day the countdown;
        // after it, no price: plan with credits
        assert_eq!(row(&rows[0], end as u64 - 3 * 86_400).1, "free until Dec 9, 07:59 UTC");
        assert_eq!(row(&rows[0], end as u64 - 86_400 - 60).1, "free until Dec 9, 07:59 UTC");
        assert_eq!(row(&rows[0], end as u64 - 86_400 + 60).1, "free for 23 h 59 min");
        assert_eq!(row(&rows[0], end as u64 - 12_000).1, "free for 3 h 20 min");
        assert_eq!(row(&rows[0], end as u64 - 300).1, "free for 5 min");
        assert_eq!(row(&rows[0], end as u64 + 1), s("SWE-2.1 (6x credits)", "plan", "0,0,0"));
        assert_eq!(listed_price(&rows[0], end as u64 + 1), None);
        // ended, but priced: its price again
        assert_eq!(listed_price(&serde_json::json!({"free": true, "free_until": 5, "price": [1.0, 0.1, 2.0]}), 10), Some((1.0, 0.1, 2.0)));
        assert_eq!(listed_price(&serde_json::json!({"price": [1.0, 0.1]}), 10), None, "a cut price is none");
    }

    #[test]
    fn caffeines_router_carries_the_price_its_page_states() {
        let caffeine = LOGINS.iter().find(|l| l.name == "Caffeine").unwrap();
        assert_eq!((caffeine.url, caffeine.vars[0], api_of(caffeine.url)), ("https://inference.caffeine.ai/v1", "CAFFEINE_API_KEY", Some("chat")));
        let list = serde_json::json!({"data": [{"id": "router"}]});
        let rows = list_choices(caffeine, &list, "", &serde_json::json!({}), &|_: &str| false);
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!((r.model.as_str(), r.place.as_str(), r.route.as_ref().unwrap().2.as_str()), ("router", "Caffeine", "0.2,0.05,0.5"));
        assert!(!r.price.is_empty() && !r.note.contains("no price listed"), "{} {}", r.price, r.note);
        assert!(matches!(r.state, State::NoKey | State::Untrusted), "not trusted until the user says so: {:?}", r.state);
    }

    #[test]
    fn a_listed_plan_takes_its_services_effort_levels() {
        let qwen = LOGINS.iter().find(|l| l.name == "Qwen Cloud Token Plan").unwrap();
        let md = "=alibaba\nqwen3.8-max\t2\t6\t0.25\tlow\n=alibaba-token-plan\nqwen3.8-max\t0\t0\t0\tlow medium xhigh\ndeepseek-v4.1-flash\t0\t0\t0\tlow high max\nqwen3.7-max\t0\t0\t0\t*\n";
        let list = serde_json::json!({"data": [{"id": "qwen3.8-max"}, {"id": "deepseek-v4.1-flash"}, {"id": "qwen3.7-max"}, {"id": "qwen4-max"}, {"id": "wan3.0-video"}]});
        let rows = list_choices(qwen, &list, md, &serde_json::json!({}), &|_: &str| true);
        let e = |id: &str| rows.iter().find(|c| c.model == id).map(|c| c.efforts.join(" "));
        assert_eq!(e("qwen3.8-max").as_deref(), Some("low medium xhigh"), "its own catalog's, not another's");
        assert_eq!(e("deepseek-v4.1-flash").as_deref(), Some("low high max"));
        assert_eq!(e("qwen3.7-max").map(|x| x.split(' ').count()), Some(LEVELS.len()));
        assert_eq!(e("qwen4-max").map(|x| x.split(' ').count()), Some(LEVELS.len()), "a model the catalog lacks: every level");
        assert_eq!(e("wan3.0-video"), None, "no video model in the picker");
        let other = LOGINS.iter().find(|l| l.source == Source::List && l.levels.is_empty()).unwrap();
        assert!(list_choices(other, &list, md, &serde_json::json!({}), &|_: &str| true).iter().all(|c| c.efforts.is_empty()), "the others as before");
    }

    #[test]
    fn the_discretion_notes_sit_on_the_providers_whose_terms_need_them() {
        let note = |n: &str| LOGINS.iter().find(|l| l.name == n).unwrap().note;
        assert!(note("Alibaba Coding Plan").contains("interactive use in coding tools") && note("Alibaba Coding Plan").contains("benchmarks"));
        assert!(note("Z.ai Coding Plan").contains("tazuna is not listed") && note("Z.ai Coding Plan").contains("at risk"));
        for n in ["Alibaba Coding Plan China", "Alibaba Token Plan", "Qwen Cloud Token Plan", "Zhipu Coding Plan", "Kimi Code", "Xiaomi Token Plan", "Fire Pass", "Chutes", "OpenCode Go", "OpenCode Zen"] {
            assert!(!note(n).is_empty(), "{n}");
        }
        for n in ["DeepSeek", "Z.ai", "MiniMax", "Groq", "OpenAI", "SubRouter", "Umans Coding Plan", "ClinePass", "Mistral"] {
            assert!(note(n).is_empty(), "{n}: no note where none is needed");
        }
        // a sign-in's is the warning confirmed before it: up to two short sentences and "Use at your own risk."
        assert!(LOGINS.iter().all(|l| l.note.len() < if l.sign_in().is_empty() { 130 } else { 190 } && !l.note.contains('\n')), "one short line each");
        // Kimi may refuse a client that is not its listed coding agents (403, 2025): said before the plan is bought
        assert!(note("Kimi Code").contains("may refuse tazuna") && note("Kimi Code").contains("before buying"));
        // the warn colour only where the account may be at risk or the provider may refuse tazuna (review 11, UI-1)
        let warns = |n: &str| LOGINS.iter().find(|l| l.name == n).unwrap().warns();
        assert!(["Z.ai Coding Plan", "Zhipu Coding Plan", "Alibaba Coding Plan", "Kimi Code", "Alibaba Token Plan", "Qwen Cloud Token Plan", "Xiaomi Token Plan", "Fire Pass", "Mistral Vibe"].iter().all(|n| warns(n)));
        assert!(!["Chutes", "OpenCode Go", "OpenCode Zen", "DeepSeek"].iter().any(|n| warns(n)));
        // Mistral's mail of 2026-12-01 sends other clients' use of a Vibe key to the account's free API allowance and keeps
        // the Vibe allowance for its own tools; tazuna's metadata is the undocumented way back, so the Vibe row says so and
        // the per token row beside it, the same API and host, does not
        assert!(note("Mistral Vibe").contains("2026-12-01") && note("Mistral Vibe").contains("its terms") && note("Mistral Vibe").contains("at risk"));
        // the provider's row in /model and the desktop picker read it through login_of
        let row = Choice { model: "glm-5".into(), label: "glm-5".into(), route: Some(("https://api.z.ai/api/coding/paas/v4".into(), "ZAI_API_KEY".into(), "0,0,0".into())),
            place: String::new(), efforts: vec![], price: "plan".into(), note: String::new(), stale: false, state: State::Ready, bench: String::new(), aa: String::new(), pins: vec![] };
        assert_eq!((login_of(&row).unwrap().name, provider_of(&row).as_str()), ("Z.ai Coding Plan", "Z.ai Coding Plan"));
        let mut paygo = row.clone();
        paygo.route = Some(("https://api.z.ai/api/paas/v4".into(), "ZAI_API_KEY".into(), "1,0.1,2".into()));
        assert_eq!((provider_of(&paygo).as_str(), login_of(&paygo).unwrap().note), ("Z.ai", ""), "the same key, another endpoint");
    }

    /// A gateway of the user's that is not running is known at once, on Windows too: a closed port there is tried for two
    /// seconds, and what a conversation was asked meanwhile waited. `localhost` is there on either of its addresses.
    #[test]
    fn who_does_not_listen_holds_nobody_up() {
        use std::net::TcpListener;
        let port = |l: &TcpListener| l.local_addr().unwrap().port();
        let closed = port(&TcpListener::bind("127.0.0.1:0").unwrap());
        let began = std::time::Instant::now();
        assert!(!listens(&format!("http://localhost:{closed}/v1")) && !listens(&format!("http://127.0.0.1:{closed}/v1")));
        assert!(began.elapsed() < std::time::Duration::from_millis(1500), "{:?}", began.elapsed());
        for at in ["127.0.0.1:0", "[::1]:0"] {
            // (a machine without IPv6 has only the first)
            let Ok(l) = TcpListener::bind(at) else { continue };
            assert!(listens(&format!("http://localhost:{}/v1", port(&l))), "{at}");
        }
        assert!(listens("https://gateway.example/v1") && listens("http://box.example:80/v1"), "one elsewhere is asked itself");
    }

    #[test]
    fn local_servers_are_found_by_their_lists() {
        use std::io::{Read, Write};
        // a stub answering /v1/models and /api/tags as Ollama does, one on another port that is not llama.cpp, and a closed
        // port; each stub keeps the requests it saw
        let stub = |models: &'static str, tags: &'static str| {
            let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/v1", server.local_addr().unwrap());
            let seen = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
            let log = seen.clone();
            std::thread::spawn(move || {
                for c in server.incoming().take(3) {
                    let mut c = c.unwrap();
                    let mut buf = [0u8; 4096];
                    let n = c.read(&mut buf).unwrap();
                    if n == 0 { continue } // (asked whether it is there)
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let body = if req.starts_with("GET /api/tags ") { tags } else { models };
                    log.lock().unwrap().push_str(&req);
                    let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
                }
            });
            (url, seen)
        };
        // my-coder is built FROM a cloud model: /v1/models lists it like a local one, /api/tags names its remote host
        let (ollama, asked) = stub(r#"{"object":"list","data":[{"id":"qwen3-coder:30b","owned_by":"library"},{"id":"gpt-oss:120b-cloud","owned_by":"library"},{"id":"nomic-embed-text:latest","owned_by":"library"},{"id":"glm-4.6:cloud","owned_by":"library"},{"id":"my-coder:latest","owned_by":"library"}]}"#,
            r#"{"models":[{"name":"qwen3-coder:30b","model":"qwen3-coder:30b"},{"name":"my-coder:latest","model":"my-coder:latest","remote_model":"glm-4.6","remote_host":"https://ollama.com:443"}]}"#);
        let (other, _) = stub(r#"{"data":[{"id":"gpt-6","owned_by":"openai"}]}"#, "{}");
        let closed = || -> &'static str { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); Box::leak(format!("http://{}/v1", l.local_addr().unwrap()).into_boxed_str()) };
        let t = std::time::Instant::now();
        // a key variable that is set (HOME): the probe still sends no key to whatever answers on the port
        let found = probe_local(&[("Ollama", Box::leak(ollama.into_boxed_str()), SET, ""),
                                  ("llama.cpp", Box::leak(other.into_boxed_str()), SET, "llamacpp"),
                                  ("vLLM", closed(), "TAZUNA_TEST_NO_SUCH_KEY", "vllm"), ("LM Studio", closed(), SET, ""), ("A third", closed(), SET, "")]);
        assert!(t.elapsed() < std::time::Duration::from_secs(1), "no waiting on closed ports: {:?}", t.elapsed());
        assert_eq!(found.as_object().unwrap().keys().collect::<Vec<_>>(), ["Ollama"], "a gateway on llama.cpp's port is not llama.cpp");
        let asked = asked.lock().unwrap().to_lowercase();
        assert!(asked.contains("get /v1/models ") && asked.contains("get /api/tags ") && !asked.contains("authorization"), "{asked}");
        // the rows: Ollama's real models on its fixed address, free, ready and trusted without a key; its cloud models (by
        // name or by /api/tags) and embedders left out (they run on ollama.com, or do not chat)
        let rows = local_choices(&found, &serde_json::json!({}));
        assert_eq!(rows.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["qwen3-coder:30b"]);
        let r = rows[0].route.as_ref().unwrap();
        assert_eq!((r.0.as_str(), r.2.as_str(), rows[0].price.as_str(), rows[0].state, provider_of(&rows[0]).as_str()),
                   ("http://127.0.0.1:11434/v1", "0,0,0", "free", State::Ready, "Ollama"));
        assert!(key(&r.1).is_some() && local_server(&r.0) && paid_to(&r.0, "").is_none() && api_of(&r.0) == Some("chat"));
    }

    #[test]
    fn a_row_starts_at_its_providers_default_level() {
        // Groq's Qwen lists "none default": it started at none (no thinking); a row with high starts there, as before
        let row = |levels: &[&str]| Choice { model: "qwen/qwen3.6-27b".into(), label: String::new(), route: Some(("https://api.groq.com/openai/v1".into(), "GROQ_API_KEY".into(), String::new())),
            place: String::new(), efforts: levels.iter().map(|e| e.to_string()).collect(), price: String::new(), note: String::new(), stale: false, state: State::Ready,
            bench: String::new(), aa: String::new(), pins: vec![] };
        assert_eq!([start_effort(&row(&["none", "default"]), "claude-opus-5-5", "medium"), start_effort(&row(&["none", "low", "high"]), "claude-opus-5-5", "medium"),
                    start_effort(&row(&["none", "default"]), "qwen/qwen3.6-27b", "none")], [1, 2, 0], "the session's own level on its own model");
    }

    #[test]
    fn the_providers_with_a_key_come_first() {
        let row = |url: &str, var: &str, state: State| Choice { model: "m".into(), label: "m".into(), route: Some((url.into(), var.into(), String::new())), place: String::new(),
            efforts: vec![], price: String::new(), note: String::new(), stale: false, state, bench: String::new(), aa: String::new(), pins: vec![] };
        let mut claude = row("", "", State::Ready);
        claude.route = None;
        let cs = [row("https://subrouter.ai/v1", "SUBROUTER_API_KEY", State::NoKey), row("https://api.groq.com/openai/v1", "GROQ_API_KEY", State::NoKey),
                  row("https://api.deepseek.com", "DEEPSEEK_API_KEY", State::Untrusted), claude, row("http://127.0.0.1:11434/v1", "OLLAMA_LOCAL_API_KEY", State::Ready),
                  row("https://mortera.cloud/v1", "MORTERA_API_KEY", State::Ready)];
        assert_eq!(providers(&cs).iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["Claude", "Mortera", "DeepSeek", "Ollama", "SubRouter", "Groq"]);
    }

    #[test]
    fn the_agents_commands_keep_the_users_own_keys() {
        // a default Claude session: tazuna's own providers' keys leave the agent's commands, a user's generic ones stay
        // (their tests and tools read them; 0.1.196 stripped every login's)
        let v = strip_list(&[]);
        for k in ["OPENAI_API_KEY", "HF_TOKEN", "HUGGINGFACE_HUB_TOKEN", "SCW_SECRET_KEY", "GEMINI_API_KEY", "NVIDIA_API_KEY", "AI_GATEWAY_API_KEY", "GROQ_API_KEY"] {
            assert!(!v.iter().any(|x| x == k), "{k} taken from the user's commands");
        }
        for k in ["SUBROUTER_API_KEY", "MORTERA_API_KEY", "OPENROUTER_API_KEY", "KENARI_API_KEY", "MISTRAL_VIBE_API_KEY", "CHEAPER_INFERENCE_API_KEY", "OMNIROUTE_API_KEY", "EXA_API_KEY"] {
            assert!(v.iter().any(|x| x == k), "{k}: stripped as before");
        }
        // an own-loop session on Scaleway: its key leaves too, the others stay
        let v = strip_list(&["SCW_SECRET_KEY".into()]);
        assert!(v.iter().any(|x| x == "SCW_SECRET_KEY") && !v.iter().any(|x| x == "OPENAI_API_KEY") && !v.iter().any(|x| x == "HF_TOKEN"));
        // the engine marks its own (engine.rs `connect`), and the agent's commands lose it
        strip_too("TAZUNA_TEST_ROUTE_IN_USE_KEY");
        assert!(provider_key_vars().iter().any(|x| x == "TAZUNA_TEST_ROUTE_IN_USE_KEY"));
    }

    #[test]
    fn a_receipt_names_who_was_paid_or_nobody() {
        assert_eq!(paid_to("https://subrouter.ai/v1", "").as_deref(), Some("SubRouter"));
        assert_eq!(paid_to("https://api.example.com/v1", "").as_deref(), Some("api.example.com"));
        // providers sharing a URL are told apart by the key: a plan's run is the plan's in the run log and the receipt
        assert_eq!([paid_to("https://api.minimax.io/anthropic/v1", "MINIMAX_CODE_API_KEY"), paid_to("https://api.minimax.io/anthropic/v1", "MINIMAX_API_KEY"),
                    paid_to("https://api.fireworks.ai/inference/v1", "FIREPASS_API_KEY"), paid_to("https://api.fireworks.ai/inference/v1/", "FIREWORKS_API_KEY")].map(Option::unwrap),
                   ["MiniMax Plan", "MiniMax", "Fire Pass", "Fireworks"]);
        assert!(paid_to(OMNIROUTE, "").is_none() && paid_to("http://localhost:8080/v1", "").is_none() && paid_to("http://192.168.1.20:8080/v1", "").is_none());
        // the user's own machines pay nobody: by address (IPv6 in its brackets too), by a local name, by a bare name
        for own in ["http://127.0.0.1:11434/v1", "http://10.0.0.5/v1", "http://172.20.1.1:8000/v1", "http://169.254.3.4/v1", "http://100.100.20.3:8080/v1", "http://[::1]:8080/v1",
            "http://[fd12:3456::1]/v1", "http://[fe80::1]:1234/v1", "http://[::ffff:192.168.1.2]/v1", "http://gpu-box.local:11434/v1", "http://nas.lan/v1", "http://host.docker.internal:8080/v1",
            "http://gpu-box:11434/v1", "http://user:pw@localhost:1/v1", "http://0.0.0.0:8000/v1"] {
            assert!(paid_to(own, "").is_none(), "{own}");
        }
        // an address out on the internet is somebody's
        assert!(paid_to("http://8.8.8.8/v1", "").is_some() && paid_to("http://[2001:4860::1]/v1", "").is_some() && paid_to("https://user@api.example.com:443/v1?x=1", "").as_deref() == Some("api.example.com"));
        assert_eq!((host_of("http://[::1]:8080/v1"), host_of("https://a.b:1/x"), host_of("a.b/x")), ("::1", "a.b", "a.b"));
    }

    #[test]
    fn a_tailscale_name_is_the_users_own_machine() {
        // like its 100.64/10 addresses: a machine on the user's tailnet pays nobody
        assert!(paid_to("http://gpu.tail1234.ts.net:11434/v1", "").is_none() && paid_to("http://100.101.1.2:11434/v1", "").is_none());
        assert_eq!(paid_to("https://ts.net.example.com/v1", "").as_deref(), Some("ts.net.example.com"));
    }

    #[test]
    fn a_claude_run_is_on_the_plan_only_when_nothing_says_otherwise() {
        let run = |key: Option<&str>, env: &[&str]| claude_payer(key, |k| env.contains(&k));
        assert_eq!(run(Some("none"), &[]), (true, None), "the subscription's login");
        assert_eq!(run(None, &[]), (true, None), "a recording whose init does not say");
        assert_eq!(run(Some("ANTHROPIC_API_KEY"), &[]), (false, Some("Anthropic API")));
        assert_eq!(run(None, &["ANTHROPIC_API_KEY"]), (false, Some("Anthropic API")), "a claude that does not say, with a key set");
        // claude says "none" under Bedrock, Vertex and a gateway too
        assert_eq!(run(Some("none"), &["CLAUDE_CODE_USE_BEDROCK"]), (false, Some("Bedrock")));
        assert_eq!(run(Some("none"), &["CLAUDE_CODE_USE_VERTEX"]), (false, Some("Vertex")));
        assert_eq!(run(Some("none"), &["ANTHROPIC_AUTH_TOKEN"]), (false, None), "a gateway: billed, to someone not known");
        assert_eq!(run(Some("ANTHROPIC_API_KEY"), &["ANTHROPIC_BASE_URL"]), (false, None), "the key goes to the gateway, not to Anthropic");
    }

    #[test]
    fn a_route_falls_back_to_its_other_providers() {
        let f = std::env::temp_dir().join(format!("tazuna-fallbacks-{}.json", std::process::id()));
        std::fs::write(&f, r#"{"routes": {"m": {"url": "https://subrouter.ai/v1", "key_env": "ROUTE_KEY",
            "pinned": {"a6aa": {"key_env": "PATH", "price": [0.012, 0.048]}, "znu": {"key_env": "HOME", "price": [0.0118, 0.047]},
                       "gone": {"key_env": "TAZUNA_TEST_NO_SUCH_KEY", "price": [0.001, 0.01]}}}}}"#.replace("HOME", SET)).unwrap();
        assert_eq!(fallbacks(&f, "ROUTE_KEY"), format!("https://subrouter.ai/v1 {SET}; https://subrouter.ai/v1 PATH"), "cheapest first, unset keys left out");
        assert_eq!(fallbacks(&f, "PATH"), format!("https://subrouter.ai/v1 {SET}"), "a pinned provider falls back to the others");
        assert_eq!(fallbacks(&f, "OTHER"), "");
        std::fs::remove_file(&f).ok();
    }

    #[test]
    fn a_route_can_name_its_cached_price() {
        assert_eq!(route_price(0.3, 1.2, Some(0.007)), "0.3,0.007,1.2", "Mistral's DeepSeek: cached at 2.3%");
        assert_eq!(route_price(0.02, 0.08, None), "0.02,0.002,0.08", "otherwise a tenth of input");
    }

    #[test]
    fn the_price_column_names_the_cached_price() {
        assert_eq!(price_text(0.0693, 0.396, Some(0.0046)), "0.0693 / 0.0046 / 0.396");
        assert_eq!(price_text(5.0, 25.0, None), "5 / – / 25", "not listed: no made-up price");
    }

    /// Antseed's sellers ranked by what an agent's call costs (mostly cached input), not by input alone: GPT 6.3 Astra's
    /// sellers on 2026-12-20, where the cheapest by input barely discounts the cache. A seller that states no cached price
    /// is billed its input price for it (Antseed's own default) and ranks so.
    #[test]
    fn antseed_sellers_rank_by_an_agents_call_not_input_alone() {
        let peer = |id: char, name: &str, i: f64, o: f64, c: Option<f64>| {
            let mut p = serde_json::json!({"peerId": id.to_string().repeat(40), "displayName": name, "inputUsdPerMillion": i, "outputUsdPerMillion": o});
            if let Some(c) = c {
                p["cachedInputUsdPerMillion"] = c.into();
            }
            p
        };
        let peers = [peer('a', "Apicalypse", 0.07, 0.40, Some(0.059)), peer('b', "Universal AI Models", 0.0693, 0.396, Some(0.0046)),
                     peer('c', "sunshine", 0.08, 0.45, Some(0.01)), peer('d', "Unstated", 0.05, 0.30, None)];
        let (shown, paid, free) = antseed_prices(&peers).unwrap();
        assert_eq!((shown, paid, free), ((0.0693, 0.396, Some(0.0046)), (0.0693, 0.396, Some(0.0046)), 0),
                   "Universal AI Models, not Unstated (cheapest input, cache at 0.05) nor Apicalypse (cache at 0.059)");
        let list = serde_json::json!({"data": [{"id": "gpt-6.3-astra", "aliases": [], "peers": peers}]});
        ENV_AT.set(Some(vec![("ANTSEED_API_KEY".into(), "antseed_test".into())]));
        KEYS_AT.set(Some(std::env::temp_dir().join("tazuna-antseed-no-keys-file.json")));
        let rows = antseed_choices(&list, "", &serde_json::json!({}), &|h: &str| h == "antseed.com");
        ENV_AT.set(None);
        assert_eq!(rows[0].price, "0.0693 / 0.0046 / 0.396");
        assert_eq!(rows[0].route.as_ref().unwrap().2, "0.0693,0.0046,0.396");
        assert_eq!(rows[0].pins.iter().map(|p| p.provider.as_str()).collect::<Vec<_>>(), ["Universal AI Models", "sunshine", "Unstated", "Apicalypse"]);
        assert_eq!(rows[0].pins[2].cached, Some(0.05), "unstated: billed at its input price");
        assert_eq!(pinned(&rows[0], 3).price, "0.05 / 0.05 / 0.3");
    }

    #[test]
    fn without_routes_json_the_built_in_routes_use_the_one_key() {
        let cs = catalog(Path::new("/nonexistent/routes.json"), |_| true, &KeyModels::new(), u64::MAX / 2);
        let ds = cs.iter().find(|c| c.model == "deepseek-v4.1-flash-1017").expect("DeepSeek is built in");
        assert_eq!(ds.route.as_ref().unwrap().1, "SUBROUTER_API_KEY");
        assert!(ds.note.contains("tazuna subrouter") && !ds.stale, "{}", ds.note);
        assert_eq!(ds.efforts, ["off", "high", "max"]);
        // a new install lists what the bench's machines list (0.1.77; four SubRouter models until then): Mistral's routes
        // on Mistral's usual key variable (each again on the Vibe plan's, as "plan"), never stale, and SubRouter's other
        // models; nothing on a private host
        let mistral: Vec<&Choice> = cs.iter().filter(|c| c.place == "api.mistral.ai").collect();
        let on = |var: &str| mistral.iter().filter(|c| c.route.as_ref().unwrap().1 == var).count();
        assert!(on("MISTRAL_API_KEY") > 0 && on("MISTRAL_API_KEY") == on("MISTRAL_VIBE_API_KEY") && on("MISTRAL_API_KEY") * 2 == mistral.len());
        assert!(mistral.iter().all(|c| !c.stale && !c.note.contains("tazuna subrouter") && (c.price == "plan") == (c.route.as_ref().unwrap().1 == "MISTRAL_VIBE_API_KEY")));
        assert!(cs.iter().filter(|c| c.place.starts_with("SubRouter")).count() > 10, "SubRouter's catalog ships");
        assert!(cs.iter().all(|c| c.route.as_ref().is_none_or(|r| !host_of(&r.0).starts_with(|ch: char| ch.is_ascii_digit()) && host_of(&r.0) != "localhost")));
        // the subscription's rows as they were: Claude's models on the claude CLI, nothing else without a route
        let sub: Vec<&Choice> = cs.iter().filter(|c| c.route.is_none()).collect();
        assert!(sub.iter().map(|c| c.model.as_str()).eq(CLAUDE.iter().map(|(m, _)| *m)) && sub.iter().all(|c| c.place == "Claude subscription" && c.price == "plan"));
        // SubRouter's other models once each (one spelling: the list has "claude-opus-5.5" beside "claude-opus-5-5"), its
        // Claude among them as SubRouter's rows (2026-11-30)
        let rest: Vec<&Choice> = cs.iter().filter(|c| c.note.starts_with("unchecked")).collect();
        assert!(rest.iter().all(|c| c.place.starts_with("SubRouter") && c.route.as_ref().is_some_and(|r| r.1 == "SUBROUTER_API_KEY")));
        let mut more: Vec<String> = rest.iter().map(|c| slug(c.model.strip_prefix("anthropic/").unwrap_or(&c.model))).collect();
        let n = more.len();
        more.sort();
        more.dedup();
        assert_eq!(more.len(), n);
    }

    #[test]
    fn one_row_per_model_and_what_the_key_may_use() {
        let f = std::env::temp_dir().join(format!("tazuna-keymodels-{}.json", std::process::id()));
        // PATH stands in for a key variable that is set
        std::fs::write(&f, r#"{"routes": {"gpt-x": {"url": "https://subrouter.ai/v1", "key_env": "PATH", "price": [1, 2], "vetted_at": 0}},
            "catalog": {"claude-opus-5.5": {"price": [5, 25], "providers": 3}, "DeepSeek-V4-Flash-0731": {"price": [0.1, 0.4], "providers": 2},
                        "deepseek-v4-flash-0731": {"price": [0.1, 0.4], "providers": 4}, "glm-5.3": {"price": [0.2, 0.8], "providers": 5},
                        "anthropic/claude-opus-5.5": {"price": [5, 25], "providers": 1, "category": "chat"},
                        "anthropic/claude-haiku-5.5": {"price": [1, 5], "providers": 1, "category": "chat", "messages": false},
                        "claude-haiku-5.5": {"price": [1, 5], "providers": 2, "category": "chat", "messages": true},
                        "claude-sonnet-4-5": {"price": [3, 15], "providers": 1, "category": "chat", "messages": false}},
            "aa": {"claude-opus-5-5": 70, "deepseek-v4-flash-0731": 50, "glm-5-3": 45}}"#).unwrap();
        let none = KeyModels::new();
        let own = |c: &Choice| login_of(c).is_none_or(|l| l.source == Source::Own);
        let cs: Vec<Choice> = catalog(&f, |_| true, &none, 0).into_iter().filter(|c| c.route.is_some() && c.place != "Mortera" && own(c)).collect();
        // SubRouter's Claude as SubRouter's rows (2026-11-30), one row a model (the lower-case, unprefixed spelling), not one
        // a `claude-` id would reach only on Chat Completions (it goes on Messages)
        assert_eq!(cs.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["gpt-x", "claude-opus-5.5", "deepseek-v4-flash-0731", "glm-5.3", "claude-haiku-5.5"]);
        let opus = &cs[1];
        assert_eq!((opus.place.as_str(), opus.price.as_str(), opus.efforts.len(), provider_of(opus).as_str()), ("SubRouter, 3 providers", "from 5 / – / 25", 5, "SubRouter"));
        assert_eq!(opus.efforts[start_effort(opus, "claude-opus-5-5", "high")], "medium", "the subscription's Opus is another row");
        assert_eq!(cs[0].state, State::Ready, "a key not looked up is not held against a model");
        let keys = |ms: &[&str]| KeyModels::from([("PATH".to_string(), ms.iter().map(|m| m.to_string()).collect())]);
        let route = |k: &KeyModels| catalog(&f, |_| true, k, 0).into_iter().find(|c| c.model == "gpt-x").unwrap();
        let off = route(&keys(&["glm-5.3"]));
        assert_eq!(off.state, State::NotOnKey);
        assert!(why_not(&off).unwrap().contains("does not let PATH use gpt-x"), "{:?}", why_not(&off));
        assert_eq!(route(&keys(&["gpt-x"])).state, State::Ready);
        // the reasons name what to do
        let mut c = cs[3].clone();
        c.state = State::NoKey;
        let why = why_not(&c).unwrap();
        assert!(why.contains("tazuna subrouter --manage") && why.contains("/login, or set SUBROUTER_API_KEY"), "both ways: {why}");
        c.state = State::Untrusted;
        let why = why_not(&c).unwrap();
        assert!(why.contains("add the line subrouter.ai to") && why.contains("trusted-providers"), "{why}");
        c.state = State::Unchecked;
        assert_eq!(why_not(&c), None);
        std::fs::remove_file(&f).ok();
    }

    fn catalog_claude_row() -> Choice {
        Choice { model: "claude-opus-5-5".into(), label: "Opus 5.5".into(), route: None, place: "Claude subscription".into(), efforts: vec![],
                 price: "plan".into(), note: String::new(), stale: false, state: State::Ready, bench: String::new(), aa: String::new(), pins: vec![] }
    }

    #[test]
    fn a_provider_shows_by_its_name_not_its_host() {
        let row = |url: &str| Choice { model: "m".into(), label: "m".into(), route: Some((url.into(), "K".into(), "0,0,0".into())), place: String::new(),
            efforts: vec![], price: String::new(), note: String::new(), stale: false, state: State::Ready, bench: String::new(), aa: String::new(), pins: vec![] };
        assert_eq!(provider_of(&row("https://api.cheaperinference.com/v1")), "Cheaper Inference");
        assert_eq!(provider_of(&row("https://kenari.id/v1")), "Kenari");
    }

    #[test]
    fn cheaperinference_rows_are_its_text_models_with_tools() {
        let list = serde_json::json!({"data": [
            {"id": "deepseek-v4.1-flash", "type": "text", "provider": "DeepSeek", "features": ["reasoning", "tool-use"], "capabilities": {"reasoning": true},
             "pricing": {"input_per_million": "0.150000", "cache_read_input_per_million": "0.003", "output_per_million": "0.600000"}},
            {"id": "no-tools", "type": "text", "features": ["reasoning"], "capabilities": {}, "pricing": {"input_per_million": "1", "output_per_million": "2"}},
            {"id": "claude-opus-5-5", "type": "text", "features": ["tool-use"], "capabilities": {}, "pricing": {"input_per_million": "5", "output_per_million": "25"}},
            {"id": "an-embedder", "type": "embedding", "features": ["tool-use"], "capabilities": {}, "pricing": {"input_per_million": "0.01", "output_per_million": "0"}},
            {"id": "glyph-cluster", "type": "text", "is_free": true, "features": ["tool-use"], "capabilities": {}, "pricing": {"input_per_million": "0", "output_per_million": "0"}},
            // a new version listed without tools, its family with them (muse-ember-1.1, 2026-12-08)
            {"id": "glyph-cluster-1.1", "type": "text", "is_free": true, "features": ["reasoning"], "capabilities": {}, "pricing": {"input_per_million": "0", "output_per_million": "0"}},
            {"id": "no-tools-2", "type": "text", "features": [], "capabilities": {}, "pricing": {"input_per_million": "1", "output_per_million": "2"}}]});
        let omni = serde_json::json!({"data": [{"id": "auto/thrifty", "owned_by": "combo"}, {"id": "antigravity/gemini-3-pro", "owned_by": "antigravity"},
            {"id": "cc/claude-opus-5-5", "owned_by": "claude"}, {"id": "glm/glm-5.2", "owned_by": "glm"}, {"id": "openai/text-embedding-4", "owned_by": "openai", "kind": "embedding"},
            {"id": "no-think/cc/claude-opus-5", "owned_by": "x"}, {"id": "aihorde/flux", "owned_by": "aihorde", "output_modalities": ["image"]},
            {"id": "dva/old", "owned_by": "dva", "capabilities": {"tool_calling": false}}]});
        let ids = |l: &Value| omniroute_choices(l, &serde_json::json!({}), &|_: &str| true).into_iter().map(|c| c.model).collect::<Vec<_>>();
        assert_eq!(ids(&omni), ["auto/thrifty", "antigravity/gemini-3-pro", "glm/glm-5.2", "no-think/cc/claude-opus-5", "cc/claude-opus-5-5"],
            "every route the agent can use (the user chooses), not the image, embedding or tool-less ones");
        let all = omniroute_choices(&omni, &serde_json::json!({}), &|_: &str| true);
        assert!(all.iter().filter(|c| c.place.contains("Claude subscription")).map(|c| c.model.as_str()).eq(["no-think/cc/claude-opus-5", "cc/claude-opus-5-5"]),
            "the subscription's routes say what they are");
        // one row a model, its levels as efforts, named and placed (a level each was a row until 0.1.172)
        let levels = serde_json::json!({"data": [{"id": "agy/gemini-4-argon-high", "owned_by": "agy"}, {"id": "agy/gemini-4-argon-low", "owned_by": "agy"},
            {"id": "agy/gemini-4-argon-medium", "owned_by": "agy"}, {"id": "cc/claude-opus-5-5", "owned_by": "claude"}, {"id": "claude/claude-opus-5-5", "owned_by": "claude"},
            {"id": "agy/gpt-oss-120b-medium", "owned_by": "agy"}]});
        let rows = omniroute_choices(&levels, &serde_json::json!({}), &|_: &str| true);
        let argon = rows.iter().find(|c| c.model == "agy/gemini-4-argon").unwrap();
        assert_eq!((argon.label.as_str(), argon.place.as_str(), argon.efforts.join(",")), ("Gemini 4 Argon", "OmniRoute (Antigravity CLI)", "low,medium,high".into()));
        assert_eq!((resolve(argon, "high").as_str(), same_model(argon, "agy/gemini-4-argon-low"), same_model(argon, "agy/gemini-4-argonx")), ("agy/gemini-4-argon-high", true, false));
        assert_eq!(rows.iter().filter(|c| c.label == "Claude Opus 5.5").count(), 1, "cc/ and claude/ are one route");
        let gpt = rows.iter().find(|c| c.label == "GPT OSS 120B").unwrap();
        assert!(gpt.model == "agy/gpt-oss-120b-medium" && gpt.efforts.is_empty(), "a model with one level runs as listed");
        let row = &all[1];
        assert_eq!((provider_of(row).as_str(), row.route.as_ref().unwrap().0.as_str()), ("OmniRoute", "http://localhost:20128/v1"));
        let rows = cheaper_choices(&list, &serde_json::json!({}), &|h: &str| h == "api.cheaperinference.com");
        assert_eq!(rows.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["claude-opus-5-5", "deepseek-v4.1-flash", "glyph-cluster", "glyph-cluster-1.1"],
            "text models with tools, Claude's too, and a new version of one; no family with tools, no row");
        let r = &rows[1];
        assert_eq!((r.route.as_ref().unwrap().0.as_str(), r.route.as_ref().unwrap().2.as_str()), ("https://api.cheaperinference.com/v1", "0.15,0.003,0.6"));
        assert_eq!((r.place.as_str(), r.efforts.len(), rows[2].price.as_str(), rows[2].efforts.len()), ("Cheaper Inference (DeepSeek)", 5, "free", 0));
        // Claude on its key: its price, Claude's levels where the list names none, its place
        let c = &rows[0];
        assert_eq!((c.route.as_ref().unwrap().2.as_str(), c.price.as_str(), c.efforts.len(), provider_of(c).as_str()), ("5,0.5,25", "5 / – / 25", 5, "Cheaper Inference"));
    }

    #[test]
    fn kenari_rows_free_first_with_each_models_efforts() {
        let m = |id: &str, free: bool, tools: bool, levels: serde_json::Value| serde_json::json!({"id": id, "name": id.to_uppercase(), "endpoints": ["chat"], "tool_call": tools,
            "supported_reasoning_levels": levels, "pricing": {"free": free, "input": if free { serde_json::Value::Null } else { serde_json::json!(3_250_000_000.0) }, "output": if free { serde_json::Value::Null } else { serde_json::json!(6_000_000_000.0) }, "cache_read": null}});
        let list = serde_json::json!({"data": [m("deepseek-v4-1-flash", false, true, serde_json::json!(["low", "high", "max"])), m("hy4:free", true, true, serde_json::json!(null)),
            m("no-tools:free", true, false, serde_json::json!(null)), m("claude-fable-5", false, true, serde_json::json!(null)),
            serde_json::json!({"id": "kokoro-tts", "endpoints": ["speech"], "tool_call": false, "pricing": {"free": true, "input": 0.0, "output": 0.0}})]});
        let rows = kenari_choices(&list, &serde_json::json!({}), &|h: &str| h == "kenari.id");
        assert_eq!(rows.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["hy4:free", "deepseek-v4-1-flash", "claude-fable-5"], "chat models with tools, free first, Claude billed by kenari too");
        assert_eq!(rows[1].efforts, ["low", "high", "max"]);
        assert!(rows[0].efforts.is_empty() && rows[0].price == "free" && rows[0].note.contains("50 a day"));
        assert_eq!(rows[1].route.as_ref().unwrap().0, "https://kenari.id/v1");
        assert!(rows[1].price.starts_with("0.199"), "Rp 3,250 per 1M at Rp 16,300 a dollar: {}", rows[1].price);
    }

    #[test]
    fn openrouter_rows_newest_free_first_then_newest_paid() {
        let m = |id: &str, created: i64, price: &str, params: &[&str]| serde_json::json!({"id": id, "created": created,
            "pricing": {"prompt": price, "completion": price}, "supported_parameters": params});
        let list = serde_json::json!({"data": [
            m("old/paid", 100, "0.000001", &["tools"]), m("new/paid", 300, "0.000002", &["tools", "reasoning"]),
            m("old/free:free", 50, "0", &["tools"]), m("new/free:free", 200, "0", &["tools"]),
            m("anthropic/claude-fable-5.2", 400, "0.000008", &["tools"]), m("new/paid:batch", 300, "0.000001", &["tools"]),
            m("chat/only", 500, "0.000001", &["temperature"]), m("anthropic/claude-fable-5.2:batch", 400, "0.000004", &["tools"])]});
        let rows = openrouter_choices(&list, &serde_json::json!({}), &|h: &str| h == "openrouter.ai");
        assert_eq!(rows.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["new/free:free", "old/free:free", "anthropic/claude-fable-5.2", "new/paid", "old/paid"],
                   "free first, newest first within each; Claude too, no batch copies, no model without tools");
        assert_eq!((rows[3].price.as_str(), rows[3].efforts.len(), rows[4].efforts.len()), ("2 / – / 2", 5, 0));
        assert!(rows[0].note.contains("rate-limited") && rows[3].note.starts_with("not checked yet"));
        // Claude on OpenRouter's key: its price, Claude's levels (the list names none here), placed as OpenRouter's
        assert_eq!((rows[2].price.as_str(), rows[2].efforts.len(), rows[2].place.as_str()), ("8 / – / 8", 5, "OpenRouter"));
        assert_eq!(provider_of(&rows[0]), "OpenRouter");
    }

    #[test]
    fn openrouter_rows_take_each_models_listed_effort_levels() {
        let m = |id: &str, reasoning: serde_json::Value| serde_json::json!({"id": id, "pricing": {"prompt": "0.000001", "completion": "0.000001"},
            "supported_parameters": ["tools", "reasoning"], "reasoning": reasoning});
        let list = serde_json::json!({"data": [
            m("deepseek/deepseek-v4.1-flash", serde_json::json!({"supported_efforts": ["max", "high", "low", "none"], "default_effort": "high"})),
            m("z-ai/glm-5.3", serde_json::json!({"supported_efforts": ["high", "low", "max", "high"]})),
            m("odd/unknown-level", serde_json::json!({"supported_efforts": ["high", "turbo"]})),
            m("plain/reasoner", serde_json::json!(null))]});
        let rows = openrouter_choices(&list, &serde_json::json!({}), &|h: &str| h == "openrouter.ai");
        let efforts = |id: &str| rows.iter().find(|c| c.model == id).unwrap().efforts.clone();
        assert_eq!(efforts("deepseek/deepseek-v4.1-flash"), ["none", "low", "high", "max"], "lowest first, `none` kept");
        assert_eq!(efforts("z-ai/glm-5.3"), ["low", "high", "max"], "no duplicates");
        assert_eq!(efforts("odd/unknown-level"), LEVELS, "a level we do not know: all five, as before");
        assert_eq!(efforts("plain/reasoner"), LEVELS, "no list: all five, as before");
    }

    #[test]
    fn subrouter_price_list_gives_cheapest_prices_and_chat_models() {
        let list = serde_json::json!({"data": [
            {"model_name": "kimi-k4", "supported_endpoint_types": ["openai"], "provider_prices": [
                {"input_price": 0.5, "output_price": 2.0}, {"input_price": 0.3, "output_price": 2.5}]},
            {"model_name": "seadance-3", "supported_endpoint_types": ["openai", "openai-video"], "provider_prices": [{"input_price": 1, "output_price": 1}]},
            {"model_name": "no-provider", "supported_endpoint_types": ["openai"], "provider_prices": []}]});
        let c = super::subrouter_catalog(&list).unwrap();
        assert_eq!(c["kimi-k4"], serde_json::json!({"price": [0.3, 2.0], "providers": 2, "category": "chat", "messages": false}), "each price at its cheapest provider");
        assert_eq!(c["seadance-3"]["category"], "other", "a video model is not listed as chat");
        assert!(c.get("no-provider").is_none(), "a model nobody serves is left out");
        assert!(super::subrouter_catalog(&serde_json::json!({"data": []})).is_none());
    }

    /// A provider that bills by a formula or by the call is listed at 0 per token: that is no price (review 33).
    #[test]
    fn a_subrouter_provider_without_a_token_price_does_not_make_a_model_free() {
        let p = |mode: &str, i: f64, o: f64| serde_json::json!({"billing_mode": mode, "is_per_call": mode == "per_call", "input_price": i, "output_price": o});
        let m = |name: &str, ps: &[serde_json::Value]| serde_json::json!({"model_name": name, "supported_endpoint_types": ["openai"], "provider_prices": ps});
        let list = serde_json::json!({"data": [m("formula-among", &[p("tiered_expr", 0.0, 0.0), p("ratio", 0.2, 0.8), p("tiered_expr", 0.1, 0.9)]), m("formula-only", &[p("tiered_expr", 0.0, 0.0)]),
            m("per-call", &[p("per_call", 0.0, 0.0)]), m("free", &[p("ratio", 0.0, 0.0)]), m("free-among", &[p("ratio", 0.0, 0.0), p("ratio", 0.3, 1.0)])]});
        let c = super::subrouter_catalog(&list).unwrap();
        let price = |n: &str| c.get(n).map(|m| (m["price"][0].as_f64().unwrap(), m["price"][1].as_f64().unwrap()));
        assert_eq!(["formula-among", "formula-only", "per-call", "free", "free-among"].map(price), [Some((0.1, 0.8)), None, None, Some((0.0, 0.0)), Some((0.3, 1.0))]);
        // in the picker: where several may answer, the price says it is where theirs start
        let dir = std::env::temp_dir().join(format!("tazuna-subrouter-from-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("subrouter-pricing.json"), list.to_string()).unwrap();
        let cs = super::catalog(&dir.join("routes.json"), |_| true, &super::KeyModels::new(), 0);
        let row = |n: &str| cs.iter().find(|c| c.model == n && c.route.as_ref().is_some_and(|r| r.1 == "SUBROUTER_API_KEY")).map(|c| c.price.clone());
        assert_eq!(["formula-among", "formula-only", "free", "free-among"].map(row), [Some("from 0.1 / – / 0.8".into()), None, Some("0 / – / 0".into()), Some("from 0.3 / – / 1".into())]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn openrouters_routers_are_not_free() {
        let list = serde_json::json!({"data": [{"id": "openrouter/auto", "pricing": {"prompt": "-1", "completion": "-1"}, "supported_parameters": ["tools"]},
            {"id": "openrouter/free", "pricing": {"prompt": "0", "completion": "0"}, "supported_parameters": ["tools"]}]});
        let rows = super::openrouter_choices(&list, &serde_json::Value::Null, &|_: &str| true);
        assert_eq!(rows.iter().map(|c| (c.model.as_str(), c.price.as_str(), c.route.as_ref().unwrap().2.as_str())).collect::<Vec<_>>(),
            [("openrouter/free", "0 / – / 0", "0,0,0"), ("openrouter/auto", "varies", "")]);
    }

    #[test]
    fn a_level_a_route_lacks_is_the_nearest_that_thinks() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let near = |v: &[&str], e: &str| super::nearest_level(&l(v), e).map(|i| v[i].to_string());
        assert_eq!(near(&["none", "low", "high", "max"], "medium").as_deref(), Some("low"));
        assert_eq!(near(&["none", "low", "medium", "xhigh"], "high").as_deref(), Some("medium"));
        assert_eq!(near(&["high", "max"], "low").as_deref(), Some("high"));
        assert_eq!(near(&["none", "minimal"], "high").as_deref(), Some("minimal"));
        assert_eq!(near(&["none"], "high"), None);
    }

    /// Why a list could not be read, in the picker's few words, from a real answer or none.
    #[test]
    fn a_list_that_fails_says_why() {
        use std::io::{Read, Write};
        let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/models", s.local_addr().unwrap());
        let host = super::host_of(&url).to_string();
        let t = std::thread::spawn(move || for status in ["401 Unauthorized", "503 Service Unavailable", "200 OK"] {
            let (mut c, _) = s.accept().unwrap();
            let _ = c.read(&mut [0; 2048]);
            let _ = write!(c, "HTTP/1.1 {status}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}");
        });
        let got = [(); 3].map(|()| super::list_body(&url, Some("k"), 1000));
        t.join().unwrap();
        assert_eq!(got, [Err(format!("{host} refused the key")), Err(format!("{host} answered HTTP 503")), Ok("{}".into())]);
        assert_eq!(super::list_body(&url, None, 1000), Err(format!("couldn't reach {host}")), "nobody there now");
        assert_eq!(super::keep_list("never.json", "{}", false, "x.example"), Err("x.example sent no models".into()));
    }

    #[test]
    fn configured_keyed_lists_are_independent_of_the_public_catalog() {
        let dir = std::env::temp_dir().join(format!("tazuna-keyed-lists-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("openrouter-models.json"), r#"{"data":[]}"#).unwrap();
        let mortera_only = |var: &str| var == "MORTERA_API_KEY";
        let status = || configured_keyed_lists(Some(&dir), mortera_only).into_iter().map(|(l, cached)| (l.name, cached)).collect::<Vec<_>>();
        assert_eq!(status(), [("Mortera", false)]);
        assert!(configured_keyed_lists(Some(&dir), |_| false).is_empty());
        std::fs::write(dir.join("mortera-models.json"), r#"{"data":[{"id":"model"}]}"#).unwrap();
        assert_eq!(status(), [("Mortera", true)]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_start_fetches_the_catalogs_only_when_over_an_hour_old() {
        let dir = std::env::temp_dir().join(format!("tazuna-lists-at-start-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mortera = |var: &str| var == "MORTERA_API_KEY";
        let names = |(stale, lists): (bool, Vec<&'static Login>)| (stale, lists.into_iter().map(|l| l.name).collect::<Vec<_>>());
        assert_eq!(names(lists_to_refresh(None, mortera)), (true, vec!["Mortera"]), "no data folder: everything");
        assert_eq!(names(lists_to_refresh(Some(&dir), mortera)), (true, vec!["Mortera"]), "no copy yet: everything");
        let catalog = dir.join("openrouter-models.json");
        std::fs::write(&catalog, r#"{"data":[]}"#).unwrap();
        assert_eq!(names(lists_to_refresh(Some(&dir), mortera)), (false, vec!["Mortera"]), "a fresh catalog, a keyed list never loaded");
        std::fs::write(dir.join("mortera-models.json"), r#"{"data":[{"id":"model"}]}"#).unwrap();
        assert_eq!(names(lists_to_refresh(Some(&dir), mortera)), (false, vec![]), "both fresh: nothing");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3601);
        std::fs::File::options().append(true).open(&catalog).unwrap().set_modified(old).unwrap();
        assert_eq!(names(lists_to_refresh(Some(&dir), mortera)), (true, vec!["Mortera"]), "over an hour: everything again");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mortera_rows_are_its_text_models() {
        let list = serde_json::json!({"data": [
            {"id": "deepseek-v4.1-flash-1017-uncensored", "architecture": {"output_modalities": ["text"]}, "pricing": {"payg_per_1m_idr": {"in": 391, "out": 1630, "cache": 39}}},
            {"id": "muse-spark-1.3", "pricing": {"price_per_1m_idr": {"in": 1630, "out": 3260}}},
            {"id": "gpt-image-2", "architecture": {"output_modalities": ["image"]}, "pricing": {"payg_per_1m_idr": {"in": 1, "out": 1}}},
            {"id": "claude-opus-5-5", "pricing": {"payg_per_1m_idr": {"in": 1, "out": 1}}},
            {"id": "text-embedding-3-large", "pricing": {"payg_per_1m_idr": {"in": 1, "out": 1}}},
            {"id": "no-price"}]});
        let rows = mortera_choices(&list, &serde_json::json!({}), &|h: &str| h == "mortera.cloud");
        assert_eq!(rows.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["claude-opus-5-5", "deepseek-v4.1-flash-1017-uncensored", "muse-spark-1.3"]);
        // Claude on Mortera's key is Mortera's row (2026-11-30), after the subscription's in /model's providers
        let order: Vec<String> = providers(&[rows[0].clone(), catalog_claude_row()]).into_iter().map(|(n, _)| n).collect();
        assert_eq!(order, ["Claude", "Mortera"], "Claude first in /model's providers");
        assert_eq!((rows[0].place.as_str(), rows[0].price.as_str(), rows[0].efforts.len()), ("Mortera", "0.0000613 / – / 0.0000613", 5));
        let r = rows[2].route.as_ref().unwrap();
        assert_eq!((r.0.as_str(), r.1.as_str(), r.2.as_str()), ("https://mortera.cloud/v1", "MORTERA_API_KEY", "0.1,0.01,0.2"), "rupiah at 16,300 to the dollar");
        assert!(rows[1].note.starts_with("not checked yet"));
        // both names of the price field (renamed 2026-11-21: every model had left /model)
        assert!(rows[2].price.contains('/'), "a row priced from `price_per_1m_idr`");
    }

    #[test]
    fn mortera_rows_take_each_models_listed_effort_levels() {
        let m = |id: &str, efforts: serde_json::Value| serde_json::json!({"id": id, "pricing": {"payg_per_1m_idr": {"in": 1, "out": 1}}, "reasoning_efforts": efforts});
        let list = serde_json::json!({"data": [
            m("deepseek-v4.1-flash", serde_json::json!(["none", "low", "high", "max"])),
            m("deepseek-v4.1-flash-ultrafast", serde_json::json!(["max", "low", "high"])),
            m("claude-opus-5-5", serde_json::json!(["high"])),
            m("unlisted", serde_json::json!(null))]});
        let rows = mortera_choices(&list, &serde_json::json!({}), &|h: &str| h == "mortera.cloud");
        let efforts = |id: &str| rows.iter().find(|c| c.model == id).unwrap().efforts.clone();
        assert_eq!(efforts("deepseek-v4.1-flash"), ["none", "low", "high", "max"]);
        assert_eq!(efforts("deepseek-v4.1-flash-ultrafast"), ["low", "high", "max"], "each version its own, lowest first");
        assert_eq!(efforts("claude-opus-5-5"), LEVELS, "Claude keeps Claude's levels");
        assert_eq!(efforts("unlisted"), LEVELS, "no list: all five, as before");
    }

    #[test]
    fn subrouter_balance_is_in_the_unit_its_status_names() {
        let usd = serde_json::json!({"data": {"quota_display_type": "USD", "usd_exchange_rate": 6.8}});
        let cny = serde_json::json!({"data": {"quota_display_type": "CNY", "usd_exchange_rate": 6.8}});
        assert!((in_usd(0.315, &usd) - 0.315).abs() < 1e-9, "the user's $0.32 read as $0.046 with the old division");
        assert!((in_usd(6.8, &cny) - 1.0).abs() < 1e-9);
        assert!((in_usd(0.315, &serde_json::json!(null)) - 0.315).abs() < 1e-9, "no status: as the endpoints give it");
        let used = serde_json::json!({"object": "list", "total_usage": 68.5});
        assert!((newapi_left(&serde_json::json!({"object": "billing_subscription", "hard_limit_usd": 1.0}), &used, &usd).unwrap() - 0.315).abs() < 1e-9);
        assert_eq!(newapi_left(&serde_json::json!({"hard_limit_usd": 100000000.0}), &used, &usd), None, "an unlimited key's placeholder is no balance");
    }

    /// claude 2.1.354's `initialize` answer, trimmed (2026-12-21): "default" and "opus" are one model, older ones are
    /// "overflow".
    fn claude_init_answer() -> Value {
        let all = ["low", "medium", "high", "xhigh", "max"];
        serde_json::json!({"claude_code_version": "2.1.354", "models": [
            {"value": "default", "resolvedModel": "claude-opus-5-6", "displayName": "Default (recommended)", "supportsEffort": true, "supportedEffortLevels": all},
            {"value": "opus", "resolvedModel": "claude-opus-5-6", "displayName": "Opus 5.6", "supportsEffort": true, "supportedEffortLevels": all},
            {"value": "fable", "resolvedModel": "claude-fable-5-2", "displayName": "Fable 5.2", "supportsEffort": true, "supportedEffortLevels": all},
            {"value": "sonnet", "resolvedModel": "claude-sonnet-5-6", "displayName": "Sonnet 5.6", "supportsEffort": true, "supportedEffortLevels": all},
            {"value": "sonnet[1m]", "resolvedModel": "claude-sonnet-5-6[1m]", "displayName": "Sonnet 5.6 (1M)", "supportsEffort": true},
            {"value": "haiku", "resolvedModel": "claude-haiku-5-5", "displayName": "Haiku 5.5", "supportsEffort": true, "supportedEffortLevels": ["low", "high"]},
            {"value": "claude-opus-5-5", "resolvedModel": "claude-opus-5-5", "displayName": "Opus 5.5", "overflow": true, "supportsEffort": true, "supportedEffortLevels": all},
            {"value": "claude-sonnet-5-5", "resolvedModel": "claude-sonnet-5-5", "displayName": "Sonnet 5.5", "overflow": true, "supportsEffort": true, "supportedEffortLevels": all},
            {"value": "claude-haiku-4-5-20251001", "resolvedModel": "claude-haiku-4-5-20251001", "displayName": "Haiku 4.5", "overflow": true},
            {"value": "claude-opus-4-6", "resolvedModel": "claude-opus-4-6", "displayName": "Opus 4.6", "overflow": true, "supportsEffort": true, "supportedEffortLevels": ["low", "medium", "high", "max"]}]})
    }

    #[test]
    fn claude_models_come_from_the_installed_claude() {
        let l = claude_list(&claude_init_answer()).unwrap();
        assert_eq!(l.rows.iter().map(|(id, label, _)| (id.as_str(), label.as_str())).collect::<Vec<_>>(),
            [("claude-opus-5-6", "Opus 5.6"), ("claude-sonnet-5-6", "Sonnet 5.6"), ("claude-haiku-5-5", "Haiku 5.5"), ("claude-fable-5-2", "Fable 5.2"),
             ("claude-opus-5-5", "Opus 5.5"), ("claude-opus-4-6", "Opus 4.6"), ("claude-sonnet-5-5", "Sonnet 5.5"), ("claude-haiku-4-5-20251001", "Haiku 4.5")],
            "each model once, by its family's name, in the picker's order; no [1m] id; then the older ones claude lists apart, all of them");
        assert_eq!(l.rows[2].2, ["low", "high"], "the levels claude names");
        assert_eq!(l.rows[5].2, ["low", "medium", "high", "max"]);
        assert!(l.rows[7].2.is_empty(), "none where claude names no effort for a model before adaptive thinking (Haiku 4.5)");
        assert_eq!(l.version, "2.1.354");
        assert!(claude_list(&serde_json::json!({"models": [{"value": "default", "resolvedModel": "gpt-x"}]})).is_none(), "no Claude model: the built-in list");
        // the picker takes the list kept beside routes.json: a model newer than the built-in four is there the day claude
        // lists it (Opus and Sonnet 5.6 were missing on theirs, 2026-12-21)
        let dir = std::env::temp_dir().join(format!("tazuna-claude-models-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let routes = dir.join("routes.json");
        let sub = |cs: Vec<Choice>| cs.into_iter().filter(|c| c.route.is_none()).map(|c| (c.model, c.label, c.efforts.len())).collect::<Vec<_>>();
        assert_eq!(sub(catalog(&routes, |_| true, &KeyModels::new(), 0)).iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), CLAUDE.map(|c| c.0), "nothing read yet");
        let mut init = claude_init_answer();
        init["models"].as_array_mut().unwrap().push(serde_json::json!({"value": "claude-opus-5-7", "resolvedModel": "claude-opus-5-7", "displayName": "Opus 5.7"}));
        let l = claude_list(&init).unwrap();
        std::fs::write(dir.join("claude-models.json"), serde_json::json!({"claude": "mark", "at": 1, "version": l.version,
            "models": l.rows.iter().map(|(id, label, efforts)| serde_json::json!({"id": id, "label": label, "efforts": efforts})).collect::<Vec<_>>()}).to_string()).unwrap();
        // a new model claude names no levels for: all five from adaptive thinking
        assert_eq!(sub(catalog(&routes, |_| true, &KeyModels::new(), 0)), [("claude-opus-5-6".into(), "Opus 5.6".into(), 5), ("claude-opus-5-7".into(), "Opus 5.7".into(), 5),
            ("claude-sonnet-5-6".into(), "Sonnet 5.6".into(), 5), ("claude-haiku-5-5".into(), "Haiku 5.5".into(), 2), ("claude-fable-5-2".into(), "Fable 5.2".into(), 5),
            ("claude-opus-5-5".into(), "Opus 5.5".into(), 5), ("claude-opus-4-6".into(), "Opus 4.6".into(), 4), ("claude-sonnet-5-5".into(), "Sonnet 5.5".into(), 5),
            ("claude-haiku-4-5-20251001".into(), "Haiku 4.5".into(), 0)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_opus_5_6_starts_at_low() {
        assert_eq!(["claude-opus-5-6", "claude-opus-5-6[1m]", "claude-opus-5-6-20261218", "anthropic/claude-opus-5.6"].map(claude_start), ["low"; 4]);
        assert_eq!(["claude-opus-5-5", "claude-opus-5-60", "claude-opus-6-0", "claude-sonnet-5-6", "opus", "deepseek-v4.1-flash"].map(claude_start), ["medium"; 6]);
    }

    #[test]
    fn a_session_starts_on_opus_5_6_where_claude_has_it() {
        let list = |ids: &[&str]| ClaudeModels { version: String::new(), rows: ids.iter().map(|id| (id.to_string(), String::new(), vec![])).collect() };
        assert_eq!([start_model_in(None), start_model_in(Some(&list(&["claude-opus-5-6", "claude-opus-5-5"]))), start_model_in(Some(&list(&["claude-opus-5-5", "claude-haiku-5-5"])))],
            ["claude-opus-5-6", "claude-opus-5-6", "claude-opus-5-5"]);
    }

    #[test]
    fn claude_levels_default_as_anthropic_says() {
        let default = |m: &str| claude_levels(m).1;
        assert_eq!(["claude-opus-5-6", "claude-haiku-5-5", "claude-sonnet-5-6", "claude-sonnet-6-0", "claude-sonnet-5-6[1m]"].map(default), ["medium"; 5]);
        assert_eq!(["claude-sonnet-5-5", "claude-sonnet-4-5-20250929", "claude-fable-5-2", "sonnet"].map(default), ["high"; 4], "a family name keeps its default");
        // the built-in list knows dated and [1m] ids of its models, not a longer version
        assert!(["claude-opus-5-6", "claude-haiku-5-5-20261001", "claude-sonnet-5-6[1m]"].iter().all(|m| known_claude(m)));
        assert!(!["claude-opus-5-60", "claude-opus-6-0", "claude-opus-5-5"].iter().any(|m| known_claude(m)));
        assert_eq!(["claude-opus-6-0", "claude-opus-5-60", "claude-saga-1", "claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-4-5-20251001", "claude-opus-5-6"].map(new_claude),
            [true, true, true, false, false, false, false], "an older one of a family is no news");
    }

    #[test]
    fn lists_claude_then_checked_routes_with_their_state() {
        let dir = std::env::temp_dir().join(format!("tazuna-models-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("routes.json");
        std::fs::write(&f, r#"{"routes": {
            "deepseek-v4.1-flash-1017": {"url": "https://subrouter.ai/v1", "key_env": "TAZUNA_TEST_NO_SUCH_KEY", "providers": ["lingai"],
                "price": [0.022, 0.088], "cached": 81, "efforts": ["high", "max"], "vetted_at": 1000000},
            "deepseek-v4.1-flash-1017@fast": {"model": "deepseek-v4.1-flash-1017", "url": "https://subrouter.ai/v1", "key_env": "PATH",
                "providers": ["lingai"], "price": [0.022, 0.088], "cached": 89, "efforts": ["high", "max"], "vetted_at": 1000000},
            "gpt-6.1-sol": {"url": "https://subrouter.ai/v1", "key_env": "PATH", "providers": ["kriora", "shared-openai-pro-50"],
                "price": [0.0387, 0.1935], "cached": 91, "efforts": ["low", "high", "xhigh", "max"], "vetted_at": 1000000,
                "pinned": {"shared-openai-pro-50": {"key_env": "TAZUNA_TEST_NO_SUCH_KEY", "price": [0.05, 0.25]},
                           "kriora": {"key_env": "HOME", "price": [0.0387, 0.1935]}}}}}"#.replace("HOME", SET)).unwrap();
        let now = 1000000 + 9 * 86_400;
        let mut d: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        d["catalog"] = serde_json::json!({"glm-5.3": {"price": [0.1, 0.4], "providers": 3}, "seadance-video": {"price": [1, 1], "providers": 1},
                                          "gpt-6.1-sol": {"price": [0.03, 0.2], "providers": 40},
                                          "kimi-k3": {"price": [0.5, 2], "providers": 2, "category": "chat"},
                                          "flux-pro": {"price": [1, 1], "providers": 1, "category": "image"}});
        d["aa"] = serde_json::json!({"glm-5-3": 41.0, "gpt-6-1-sol": 54.5});
        d["bench"] = serde_json::json!({"gpt-6.1-sol": {"judge": 6.6, "runs": 51, "minutes": 19}});
        std::fs::write(&f, d.to_string()).unwrap();
        let c: Vec<Choice> = catalog(&f, |h| h == "subrouter.ai", &KeyModels::new(), now).into_iter()
            .filter(|c| c.place != "Mortera" && login_of(c).is_none_or(|l| l.source == Source::Own)).collect();
        assert_eq!(c.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
                   ["Opus 5.6", "Sonnet 5.6", "Haiku 5.5", "Fable 5.2", "deepseek-v4.1-flash-1017", "deepseek-v4.1-flash-1017 (fast)", "gpt-6.1-sol", "glm-5.3", "kimi-k3"],
                   "routed models once; then every chat model, scored ones first (no image or video model)");
        assert_eq!((c[6].bench.as_str(), c[6].aa.as_str(), c[6].price.as_str()), ("6.6 (51)", "54", "0.0387 / – / 0.194"));
        assert_eq!((c[7].route.as_ref().unwrap().1.as_str(), c[7].price.as_str()), ("SUBROUTER_API_KEY", "from 0.1 / – / 0.4"));
        assert_eq!([0.01296, 0.02206, 1.17647, 0.003, 12.5, 120.0].map(per_m), ["0.013", "0.0221", "1.18", "0.003", "12.5", "120"]);
        let c: Vec<Choice> = c.into_iter().filter(|c| c.label != "glm-5.3").collect();
        assert_eq!((c[5].model.as_str(), c[5].place.as_str()), ("deepseek-v4.1-flash-1017", "SubRouter (lingai)"));
        let c: Vec<Choice> = c.into_iter().filter(|c| !c.label.ends_with("(fast)")).collect();
        assert!(c[0].route.is_none() && c[0].state == State::Ready);
        assert_eq!(c[4].state, State::NoKey, "no key in the environment");
        assert_eq!((c[5].state, c[5].stale), (State::Ready, true), "key set (PATH stands in), host trusted, checked 9 days ago");
        assert_eq!(c[4].efforts, ["high", "max"], "only the levels that differ");
        assert_eq!(c[5].efforts, ["low", "high", "xhigh", "max"], "Sol: its four levels that differ");
        assert_eq!(c[5].route.as_ref().unwrap().2, "0.0387,0.00387,0.1935");
        assert_eq!(catalog(&f, |_| false, &KeyModels::new(), now)[5].state, State::Untrusted);
        assert_eq!(c[4].efforts[start_effort(&c[4], "claude-opus-5-5", "medium")], "high");
        assert_eq!(c[0].efforts[start_effort(&c[0], "claude-opus-5-6", "xhigh")], "xhigh");
        // a Claude conversation's own row: a dated or [1m] id under that id, another version's never
        assert_eq!(["claude-opus-5-6", "claude-opus-5-6[1m]", "claude-haiku-5-5-20261001", "claude-opus-5-60", "claude-opus-5-5", "opus", "gpt-6.1-sol", ""].map(|m| claude_row(&c, m).map(|c| c.model)),
            [Some("claude-opus-5-6".to_string()), Some("claude-opus-5-6[1m]".into()), Some("claude-haiku-5-5-20261001".into()), None, None, None, None, None]);
        let at = |l: &[&str], e| level_at_or_below(&l.iter().map(|l| l.to_string()).collect::<Vec<_>>(), e).map(|i| l[i].to_string());
        assert_eq!([at(&LEVELS, "xhigh"), at(&["low", "medium", "high", "max"], "xhigh"), at(&["max", "high"], "max"), at(&["high"], "low"), at(&[], "high"), at(&LEVELS, ""), at(&LEVELS, "default")],
            [Some("xhigh".into()), Some("high".into()), Some("max".into()), None, None, None, None]);
        // pinning: the cheapest provider first, its own key and price; a pinned key that is not set says so
        assert_eq!(c[5].pins.iter().map(|p| p.provider.as_str()).collect::<Vec<_>>(), ["kriora", "shared-openai-pro-50"]);
        assert!(pinned(&c[5], 0).place.ends_with("tab pins one") && pinned(&c[5], 0).route == c[5].route);
        let k = pinned(&c[5], 1);
        assert_eq!((k.label.as_str(), k.route.as_ref().unwrap().1.as_str(), k.state), ("gpt-6.1-sol (kriora)", SET, State::Ready));
        let s = pinned(&c[5], 2);
        assert_eq!((s.price.as_str(), s.route.as_ref().unwrap().2.as_str(), s.state), ("0.05 / – / 0.25", "0.05,0.005,0.25", State::NoKey));
        assert_eq!(pinned(&c[4], 1).label, c[4].label, "no pins: the route as it is");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn antseed_rows_come_from_its_sellers_and_its_code_goes_to_them_not_to_this_machine() {
        // its /models as the gateway answers it (2026-12-18), cut down: sellers state capabilities or not
        let [aa, bb, cc, dd, ee] = ['a', 'b', 'c', 'd', 'e'].map(|c| c.to_string().repeat(40));
        let raw = serde_json::json!({"data": [
            {"id": "deepseek-v4-1-flash", "type": "text", "aliases": ["deepseek-v4-1-flash", "deepseek-v4.1-flash"], "supported_protocols": ["openai-chat-completions"],
             "reference_price": {"input_usd_per_million": 0.05, "output_usd_per_million": 0.48, "cached_input_usd_per_million": 0.018}, "peers": [
                {"peerId": aa, "displayName": "Forge", "inputUsdPerMillion": 0, "outputUsdPerMillion": 0, "cachedInputUsdPerMillion": 0, "effectiveReputationScore": 81.4,
                 "performance": {"successRate": 1, "tokensPerSecondP50": 180}, "health": {"status": "healthy", "checkedAt": 1}, "freeTier": {"base": {"maxRequestsPerIp": 20}}, "provider": "x", "serviceId": "deepseek-v4.1-flash",
                 "capabilities": {"contextWindow": 1048576, "toolUse": true, "reasoning": true}},
                {"peerId": bb, "displayName": "Best", "inputUsdPerMillion": 0.0029, "outputUsdPerMillion": 0.0177, "cachedInputUsdPerMillion": 0.0007, "capabilities": {"contextWindow": 1000000}},
                {"peerId": cc, "displayName": "Cent", "inputUsdPerMillion": 0.015, "outputUsdPerMillion": 0.06, "capabilities": null}]},
            {"id": "claude-fable-5-2", "type": "text", "aliases": ["claude-fable-5-2"], "supported_protocols": ["anthropic-messages", "openai-chat-completions"], "peers": [
                {"peerId": dd, "displayName": "Fab", "inputUsdPerMillion": 2, "outputUsdPerMillion": 10, "capabilities": null},
                {"peerId": ee, "displayName": "Fab2", "inputUsdPerMillion": 1.5, "outputUsdPerMillion": 12}]},
            {"id": "no-tools-llm", "type": "text", "supported_protocols": ["openai-chat-completions"], "peers": [{"peerId": "ff", "inputUsdPerMillion": 1, "outputUsdPerMillion": 1, "capabilities": {"toolUse": false}}]},
            {"id": "messages-only", "type": "text", "supported_protocols": ["anthropic-messages"], "peers": [{"peerId": "gg", "inputUsdPerMillion": 1, "outputUsdPerMillion": 1}]},
            {"id": "flux-image", "type": "image", "supported_protocols": ["openai-images"], "peers": [{"peerId": "hh"}]},
            {"id": "nobody-sells", "type": "text", "supported_protocols": ["openai-chat-completions"], "peers": []}]});
        // kept: text models on Chat Completions that may take tools, the window the smallest a seller states
        let kept = trim_antseed(&raw).unwrap();
        let ms = kept["data"].as_array().unwrap();
        assert_eq!(ms.iter().map(|m| m["id"].as_str().unwrap()).collect::<Vec<_>>(), ["deepseek-v4-1-flash", "claude-fable-5-2"],
            "no image model, none that only speaks Messages, none whose sellers say no tools, none without a seller; unstated is kept");
        assert_eq!((ms[0]["context_length"].as_u64(), ms[0]["reasoning"].as_bool(), ms[1]["context_length"].is_null()), (Some(1_000_000), Some(true), true));
        assert_eq!((&ms[0]["reference_price"], &ms[1]["reference_price"]), (&serde_json::json!([0.05, 0.48]), &Value::Null));
        assert_eq!(ms[0]["peers"][0], serde_json::json!({"peerId": aa, "displayName": "Forge", "inputUsdPerMillion": 0, "outputUsdPerMillion": 0,
            "cachedInputUsdPerMillion": 0, "effectiveReputationScore": 81.4, "performance": {"successRate": 1, "tokensPerSecondP50": 180}, "freeTier": {"base": {"maxRequestsPerIp": 20}}, "context_length": 1048576, "health": "healthy"}));
        assert_eq!(ms[0]["services"], serde_json::json!(["deepseek-v4.1-flash"]));
        assert!(trim_antseed(&serde_json::json!({"data": [raw["data"][4]]})).is_none(), "nothing for an agent: no list (the last copy stays)");
        // --provider on its gateway: the row's price (the cheapest paid seller's), its sellers' window
        assert_eq!(antseed_listed(&raw["data"][0], None), Some(((0.0029, 0.0007, 0.0177), Some((1_000_000, false)))));
        assert_eq!(antseed_listed(&raw["data"][1], None), Some(((1.5, 1.5, 12.0), None)), "cached at the input price where unstated, as Antseed bills it");
        assert_eq!(antseed_listed(&raw["data"][5], None), None);
        // a pinned seller: its own price, free where it is; none for a seller the model does not have
        assert_eq!(antseed_listed(&raw["data"][0], Some(&cc)), Some(((0.015, 0.015, 0.06), Some((1_000_000, false)))));
        assert_eq!(antseed_listed(&raw["data"][0], Some(&aa)), Some(((0.0, 0.0, 0.0), Some((1_048_576, false)))), "--provider: the pinned seller's window");
        assert_eq!(antseed_listed(&raw["data"][0], Some(&dd)), None);
        assert_eq!((antseed_window(&kept, "deepseek-v4.1-flash"), antseed_window(&kept, "deepseek-v4-1-flash"), antseed_window(&kept, "kimi-k3")),
                   (Some((1_000_000, false)), Some((1_000_000, false)), None), "by its id or an alias");
        assert_eq!(antseed_window(&kept, &format!("{aa}@deepseek-v4.1-flash")), Some((1_048_576, false)), "a pin by alias gets the seller's larger window");
        assert_eq!(antseed_window(&kept, &format!("{bb}@deepseek-v4-1-flash")), Some((1_000_000, false)));
        assert_eq!(antseed_window(&kept, &format!("{cc}@deepseek-v4.1-flash")), Some((1_000_000, false)), "unknown seller window: conservative fallback");
        let mut old = kept.clone();
        old["data"][0]["peers"][0].as_object_mut().unwrap().remove("context_length");
        assert_eq!(antseed_window(&old, &format!("{aa}@deepseek-v4.1-flash")), Some((1_000_000, false)), "pre-upgrade catalog");
        assert_eq!((unpinned(&format!("{bb}@deepseek-v4.1-flash")), unpinned("deepseek-v4.1-flash-1017@fast"), unpinned("x@y")),
                   ("deepseek-v4.1-flash", "deepseek-v4.1-flash-1017@fast", "x@y"), "only a 40-digit peer id is a seller");
        // rows: the id models.dev knows, its levels; "free" shown where a seller is, the route on the cheapest paid one
        let md = "=deepseek\ndeepseek-v4.1-flash\t0.05\t0.48\t0.018\thigh max\t1000000\n";
        ENV_AT.set(Some(vec![("ANTSEED_API_KEY".into(), "antseed_test".into())]));
        KEYS_AT.set(Some(std::env::temp_dir().join("tazuna-antseed-no-keys-file.json")));
        let rows = antseed_choices(&kept, md, &serde_json::json!({}), &|h: &str| h == "antseed.com");
        let ds = &rows[1];
        assert_eq!((ds.model.as_str(), ds.efforts.join(" "), ds.price.as_str(), ds.place.as_str()), ("deepseek-v4.1-flash", "high max".into(), "free", "Antseed (3 sellers)"));
        assert_eq!(ds.route, Some((ANTSEED.to_string(), "ANTSEED_API_KEY".to_string(), "0.0029,0.0007,0.0177".to_string())), "never taken for a free model");
        assert!(ds.note.contains("1 of 3 sellers free") && ds.note.contains("who sees the code") && ds.state == State::Ready, "{}", ds.note);
        assert!(ds.note.contains("its cheapest paid seller asks 5.8% of Antseed's reference price (0.05 / 0.48): it may serve another model"), "{}", ds.note);
        // its sellers, each pinned by its id on the same key: free first, then by price; what Antseed says of each
        assert_eq!(ds.pins.iter().map(|p| (p.provider.as_str(), p.model.clone())).collect::<Vec<_>>(),
                   [("Forge", format!("{aa}@deepseek-v4.1-flash")), ("Best", format!("{bb}@deepseek-v4.1-flash")), ("Cent", format!("{cc}@deepseek-v4.1-flash"))]);
        assert!(ds.pins.iter().all(|p| p.key_env == "ANTSEED_API_KEY" && p.state == State::Ready));
        let auto = pinned(ds, 0);
        assert!(auto.place.ends_with("tab pins a seller") && auto.model == ds.model && auto.route == ds.route);
        let forge = pinned(ds, 1);
        assert_eq!((forge.model.clone(), forge.label.as_str(), forge.price.as_str(), forge.route.as_ref().unwrap().2.as_str()),
                   (format!("{aa}@deepseek-v4.1-flash"), "deepseek-v4.1-flash (Forge)", "free", "0,0,0"));
        assert_eq!(forge.place, "Antseed, Forge only (1.05M context, 100% success, trust 81; pinned; tab: next)");
        let cent = pinned(ds, 3);
        assert_eq!((cent.price.as_str(), cent.route.as_ref().unwrap().2.as_str(), cent.place.as_str()), ("0.015 / 0.015 / 0.06", "0.015,0.015,0.06", "Antseed, Cent only (pinned; tab: next)"));
        assert_eq!((pin_of(ds, &cent.model), pin_of(ds, &ds.model), pin_of(ds, "")), (Some(3), None, None));
        assert_eq!(Seller { first_token_ms: Some(840), health: "degraded".into(), ..Seller::default() }.said(), "0.8 s first token, degraded");
        let fable = &rows[0];
        assert_eq!((fable.model.as_str(), fable.price.clone(), fable.route.as_ref().unwrap().2.as_str()), ("claude-fable-5-2", "1.5 / 1.5 / 12".to_string(), "1.5,1.5,12"),
                   "not in models.dev: its own id; a cached price unstated is the input price, as Antseed bills it");
        assert_eq!(fable.efforts, claude_efforts("claude-fable-5-2").unwrap_or_default());
        assert!(fable.note.contains("one of 2 sellers a call") && !fable.note.contains("reference price"), "no reference, no doubt: {}", fable.note);
        // trusting this machine is not trusting Antseed's sellers, and no key is no key
        assert!(antseed_choices(&kept, md, &serde_json::json!({}), &|h: &str| h == "localhost").iter().all(|c| c.state == State::Untrusted));
        ENV_AT.set(Some(vec![]));
        assert!(antseed_choices(&kept, md, &serde_json::json!({}), &|_: &str| true).iter().all(|c| c.state == State::NoKey));
        ENV_AT.set(None);
        KEYS_AT.set(None);
        // its code goes to the sellers (trusted as antseed.com), each call pays one, on Chat Completions
        let l = LOGINS.iter().find(|l| l.name == "Antseed").unwrap();
        assert_eq!((l.host(), seen_by(ANTSEED), seen_by(&format!("{ANTSEED}/")), seen_by(OMNIROUTE), seen_by("https://api.example.com/v1")),
                   ("antseed.com", "antseed.com", "antseed.com", "localhost", "api.example.com"));
        assert_eq!((paid_to(ANTSEED, "ANTSEED_API_KEY").as_deref(), paid_to(OMNIROUTE, ""), provider_name(ANTSEED, "ANTSEED_API_KEY").as_str()), (Some("Antseed"), None, "Antseed"));
        assert_eq!((api_of(ANTSEED), kept_list(ANTSEED).as_deref(), gateway_here(l)), (Some("chat"), Some(ANTSEED_FILE), true));
        assert_eq!(modelsdev_levels("=a\nm\t1\t2\t\t\t9\n=b\nm\t1\t2\t\thigh max\t9\nn\t1\t2\t\t*\t9\n").into_iter().collect::<std::collections::BTreeMap<_, _>>(),
                   [("m", "high max"), ("n", "*")].into_iter().collect(), "the first section that names levels");
    }

    #[test]
    fn an_antseed_row_runs_as_the_name_most_of_models_dev_lists_not_one_providers_spelling() {
        // Antseed's id is Venice's spelling (2026-12-20); its alias is OpenAI's, which more providers list
        let peer = serde_json::json!([{"peerId": "a".repeat(40), "displayName": "Forge", "inputUsdPerMillion": 1, "outputUsdPerMillion": 8}]);
        let kept = serde_json::json!({"data": [
            {"id": "openai-gpt-63-astra", "aliases": ["openai-gpt-63-astra", "gpt-6.3-astra"], "peers": peer},
            {"id": "glm-5-3", "aliases": ["glm-5.3", "zai/glm-5.3"], "peers": peer},
            {"id": "kimi-k3", "aliases": ["kimi-k3"], "peers": peer}]});
        let md = "=openai\ngpt-6.3-astra\t1\t8\t\t\t9\n=opencode\ngpt-6.3-astra\t1\t8\t\t\t9\nglm-5.3\t1\t2\t\t\t9\n\
                  =venice\nopenai-gpt-63-astra\t1\t8\t\t\t9\nzai/glm-5.3\t1\t2\t\t\t9\n";
        KEYS_AT.set(Some(std::env::temp_dir().join("tazuna-antseed-no-keys-file.json")));
        ENV_AT.set(Some(vec![]));
        let rows = antseed_choices(&kept, md, &serde_json::json!({}), &|_: &str| true);
        assert_eq!(rows.iter().map(|r| r.model.as_str()).collect::<Vec<_>>(), ["glm-5.3", "gpt-6.3-astra", "kimi-k3"],
                   "the most listed of its known names; on a tie the first (the id, then the aliases in order); none known: its id");
        assert_eq!(rows[1].pins[0].model, format!("{}@gpt-6.3-astra", "a".repeat(40)));
        assert_eq!(modelsdev_counts(md).get("gpt-6.3-astra"), Some(&2));
        ENV_AT.set(None);
        KEYS_AT.set(None);
    }

    #[test]
    fn an_antseed_gateway_elsewhere_is_antseed_and_its_host_must_be_trusted_too() {
        const GW: &str = "https://gw.example.com/v1";
        // the address as typed: its API's or its console's, with or without the scheme
        for t in ["https://gw.example.com", "gw.example.com", " https://gw.example.com/ ", "https://gw.example.com/console",
                  "https://gw.example.com/console/keys", "https://gw.example.com/v1/", "https://gw.example.com/v1/models"] {
            assert_eq!(antseed_api(t).unwrap(), GW, "{t}");
        }
        // plain http only to the user's own machines (the key goes with every call)
        assert_eq!((antseed_api("http://192.168.1.20:8379").unwrap(), antseed_api("http://pc.tail1234.ts.net:8379/").unwrap()),
                   ("http://192.168.1.20:8379/v1".to_string(), "http://pc.tail1234.ts.net:8379/v1".to_string()));
        for bad in ["http://gw.example.com", "ftp://gw.example.com", "https://", "https://u:p@gw.example.com", "https://gw.example.com/?a=1"] {
            assert!(antseed_api(bad).is_err(), "{bad}");
        }
        let dir = std::env::temp_dir().join(format!("tazuna-antseed-gw-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        std::fs::create_dir_all(&dir).unwrap();
        KEYS_AT.set(Some(dir.join("keys.json")));
        ENV_AT.set(Some(vec![("ANTSEED_API_KEY".into(), "antseed_test".into())]));
        // none set: this machine's, which needs no trust of its own
        assert_eq!((antseed_url(), gateway_host(ANTSEED)), (ANTSEED.to_string(), None));
        assert_eq!(save_antseed_url("gw.example.com/console").unwrap(), GW);
        // set: Antseed's wherever it runs, and this machine's address too (a session from before goes on at the one set)
        for url in [GW, &format!("{GW}/"), ANTSEED] {
            assert!(is_antseed(url), "{url}");
            assert_eq!((antseed_now(url), seen_by(url), gateway_host(url).as_deref()), (GW.to_string(), "antseed.com", Some("gw.example.com")), "{url}");
            assert_eq!((paid_to(url, "ANTSEED_API_KEY").as_deref(), provider_name(url, "ANTSEED_API_KEY").as_str(), api_of(url), kept_list(url).as_deref()),
                       (Some("Antseed"), "Antseed", Some("chat"), Some(ANTSEED_FILE)), "{url}");
        }
        assert!(!is_antseed("https://api.example.com/v1") && gateway_host("https://api.example.com/v1").is_none());
        assert_eq!(antseed_now("https://api.example.com/v1"), "https://api.example.com/v1");
        let l = LOGINS.iter().find(|l| l.name == "Antseed").unwrap();
        assert_eq!((login_hosts(l), login_page(l)), (vec!["antseed.com".to_string(), "gw.example.com".into()], "https://gw.example.com/console".to_string()));
        // its rows call it, and are ready only once both hosts are trusted; why not says both
        let kept = serde_json::json!({"data": [{"id": "glm-5.3-flash", "aliases": [], "context_length": 200000, "reasoning": false, "reference_price": null,
            "peers": [{"peerId": "a".repeat(40), "displayName": "Forge", "inputUsdPerMillion": 0.1, "outputUsdPerMillion": 0.4}]}]});
        let rows = antseed_choices(&kept, "", &serde_json::json!({}), &|h: &str| h == "antseed.com");
        assert_eq!((rows[0].route.as_ref().map(|r| r.0.as_str()), rows[0].state), (Some(GW), State::Untrusted));
        assert!(why_not(&rows[0]).unwrap().contains("the code would go to antseed.com and gw.example.com"), "{:?}", why_not(&rows[0]));
        let rows = antseed_choices(&kept, "", &serde_json::json!({}), &|h: &str| ["antseed.com", "gw.example.com"].contains(&h));
        assert_eq!(rows[0].state, State::Ready);
        assert!(runs_on(&rows[0], &format!("{}@glm-5.3-flash", "a".repeat(40))));
        // the environment's wins over the one saved; one that does not parse is not used
        ENV_AT.set(Some(vec![(ANTSEED_URL_VAR.into(), "http://10.0.0.5:8379".into())]));
        assert_eq!((antseed_url(), gateway_host(ANTSEED)), ("http://10.0.0.5:8379/v1".to_string(), None), "on the user's network: nothing more to trust");
        ENV_AT.set(Some(vec![(ANTSEED_URL_VAR.into(), "http://gw.example.com".into())]));
        assert_eq!(antseed_url(), ANTSEED);
        ENV_AT.set(Some(vec![]));
        // this machine's again (nothing typed, or its address): the entry goes
        assert_eq!(save_antseed_url("http://localhost:8379").unwrap(), ANTSEED);
        assert!(saved_keys().get(ANTSEED_URL_VAR).is_none());
        assert!(!is_antseed(GW), "no longer the gateway");
        save_antseed_url(GW).unwrap();
        assert_eq!((save_antseed_url("").unwrap(), antseed_url()), (ANTSEED.to_string(), ANTSEED.to_string()));
        assert!(save_antseed_url("http://gw.example.com").is_err() && antseed_url() == ANTSEED, "refused: nothing saved");
        ENV_AT.set(None);
        KEYS_AT.set(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_lists_of_voices_become_one() {
        let prices = serde_json::json!({"data": [{"id": "a/one", "name": "A: One", "supported_voices": ["x"], "pricing": {"prompt": "0.000015", "completion": "0"}}, {"id": "b/two", "name": "Two", "supported_voices": null, "pricing": {"completion": "0.0025"}}, {"name": "no id"}]});
        let takes = serde_json::json!({"data": [{"id": "b/two", "input_modalities": [{"type": "text", "max_characters": 3000}], "output_modalities": [{"type": "speech", "supported_parameters": {"voice": {"type": "enum", "values": ["y"]}, "response_format": {"type": "enum", "values": ["mp3"]}, "instructions": {"type": "string"}}}]}]});
        assert_eq!(voice_list(&prices, &takes), serde_json::json!({"data": [{"id": "a/one", "name": "One", "in": 0.000015, "out": 0.0, "voices": ["x"], "formats": null, "how": false, "most": null}, {"id": "b/two", "name": "Two", "in": 0.0, "out": 0.0025, "voices": ["y"], "formats": ["mp3"], "how": true, "most": 3000}]}));
        assert_eq!(voice_list(&Value::Null, &takes), serde_json::json!({"data": []}));
    }
}
