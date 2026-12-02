//! Devin for the own loop (2026-12-01, the user's call): the account's models on Codeium's server (Windsurf's, which Devin
//! runs on), through its Connect protocol and protobuf messages, as the Devin CLI calls them. Two sign-ins (oauth.rs):
//! Devin's reuses the official Devin CLI's stored key (`cli_credentials`, read at each use, never copied; 2026-12-01, the
//! user's call), and Windsurf's own in the browser (Windsurf Enterprise accounts) exchanges its code for an API key tazuna
//! keeps in its own record. Requests carry the Devin CLI's client identity (the installed CLI's version where there is
//! one), so both are opt-in behind their row's warning like the other identity logins.
//! Message layouts (field numbers and names), the client identity and the request flow as omp (oh-my-pi 19.2.1, MIT,
//! github.com/can1357/oh-my-pi: packages/catalog/src/wire/devin*.ts, packages/ai/src/providers/devin.ts) has them,
//! reimplemented here.
//! - The conversation stays in Chat Completions' shape in the engine: turned into a GetChatMessageRequest for each call
//!   (`Wire::request`), its streamed deltas back into a Chat Completions reply (`read_reply`).
//! - A call: GetUserJwt with the key (kept while the JWT holds), AssignModel first for a router model, then GetChatMessage
//!   as a Connect server stream of length-prefixed frames, the last one a JSON trailer that may carry an error.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::{io::Read, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering}, time::Duration};

pub const API: &str = "https://server.codeium.com";
pub const SIGN_IN: &str = "https://windsurf.com/editor/signin";
const CHAT: &str = "/exa.api_server_pb.ApiServerService/GetChatMessage";
const ASSIGN: &str = "/exa.api_server_pb.ApiServerService/AssignModel";
const MODELS: &str = "/exa.api_server_pb.ApiServerService/GetCliModelConfigs";
const JWT: &str = "/exa.auth_pb.AuthService/GetUserJwt";
const STATUS: &str = "/exa.seat_management_pb.SeatManagementService/GetUserStatus";
const EXCHANGE: &str = "/exa.seat_management_pb.SeatManagementService/ExchangePKCEAuthorizationCode";
/// The Devin CLI's version omp pins, sent where no Devin CLI is installed (an empty model list says it went stale).
const VERSION: &str = "3000.12.57";
/// The servers the Devin CLI's stored sign-in may name (omp's list): the key goes to no other.
const CLI_SERVERS: [&str; 2] = ["server.codeium.com", "server.enterprise.windsurf.com"];
/// How to get the Devin CLI, as the CLI's own installer hint has it.
pub const CLI_INSTALL: &str = if cfg!(windows) { "irm https://cli.devin.ai/install.ps1 | iex" } else { "curl -fsSL https://cli.devin.ai/install.sh | bash" };
pub const CLI_SIGNED_OUT: &str = "the Devin CLI is not signed in on this machine: run `devin auth login`, then retry";
const SESSION: &str = "devin-session-token$";
/// A Connect frame's largest payload, as omp caps it.
const FRAME_CAP: usize = 16 << 20;
/// A history this large refused as an "internal error" before any output is too long for the model (omp's reading).
const LONG_HISTORY: usize = 512 << 10;

/// A protobuf message being written: zero scalars left out (proto3), fields by the schema's numbers.
#[derive(Default)]
pub(crate) struct Pb(pub(crate) Vec<u8>);

impl Pb {
    fn varint(&mut self, mut v: u64) {
        while v >= 0x80 {
            self.0.push(v as u8 | 0x80);
            v >>= 7;
        }
        self.0.push(v as u8);
    }

    fn key(&mut self, no: u32, wire: u64) {
        self.varint(u64::from(no) << 3 | wire);
    }

    pub(crate) fn uint(mut self, no: u32, v: u64) -> Pb {
        if v != 0 {
            self.key(no, 0);
            self.varint(v);
        }
        self
    }

    pub(crate) fn bytes(mut self, no: u32, b: &[u8]) -> Pb {
        if !b.is_empty() {
            self.key(no, 2);
            self.varint(b.len() as u64);
            self.0.extend_from_slice(b);
        }
        self
    }

    pub(crate) fn str(self, no: u32, s: &str) -> Pb {
        self.bytes(no, s.as_bytes())
    }

    /// A message field: written even when empty (it is set, unlike a zero scalar).
    pub(crate) fn msg(mut self, no: u32, m: Pb) -> Pb {
        self.key(no, 2);
        self.varint(m.0.len() as u64);
        self.0.extend(m.0);
        self
    }

    fn double(mut self, no: u32, v: f64) -> Pb {
        if v != 0.0 {
            self.key(no, 1);
            self.0.extend(v.to_le_bytes());
        }
        self
    }

    /// A repeated enum, packed (as protobuf-es writes it).
    fn packed(self, no: u32, vs: &[u64]) -> Pb {
        let mut p = Pb::default();
        vs.iter().for_each(|v| p.varint(*v));
        self.bytes(no, &p.0)
    }
}

/// A protobuf message read: each field's number and value, a number (varint or fixed) or bytes (a string or a message).
pub(crate) struct Fields<'a>(Vec<(u32, Val<'a>)>);

#[derive(Clone, Copy)]
enum Val<'a> {
    N(u64),
    B(&'a [u8]),
}

pub(crate) fn read(b: &[u8]) -> Result<Fields<'_>> {
    let (mut out, mut i) = (vec![], 0);
    let varint = |i: &mut usize| -> Result<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let x = *b.get(*i).context("a cut protobuf message")?;
            *i += 1;
            v |= u64::from(x & 0x7f) << shift;
            if x < 0x80 {
                return Ok(v);
            }
        }
        bail!("a protobuf varint too long")
    };
    let take = |i: &mut usize, n: usize| -> Result<&[u8]> {
        let s = b.get(*i..i.checked_add(n).context("a cut protobuf message")?).context("a cut protobuf message")?;
        *i += n;
        Ok(s)
    };
    while i < b.len() {
        let k = varint(&mut i)?;
        let v = match k & 7 {
            0 => Val::N(varint(&mut i)?),
            1 => Val::N(u64::from_le_bytes(take(&mut i, 8)?.try_into()?)),
            2 => {
                let n = varint(&mut i)? as usize;
                Val::B(take(&mut i, n)?)
            }
            5 => Val::N(u64::from(u32::from_le_bytes(take(&mut i, 4)?.try_into()?))),
            w => bail!("protobuf wire type {w}"),
        };
        out.push(((k >> 3) as u32, v));
    }
    Ok(Fields(out))
}

impl<'a> Fields<'a> {
    fn last(&self, no: u32) -> Option<Val<'a>> {
        self.0.iter().rev().find(|f| f.0 == no).map(|f| f.1)
    }

    pub(crate) fn n(&self, no: u32) -> u64 {
        match self.last(no) {
            Some(Val::N(v)) => v,
            _ => 0,
        }
    }

    pub(crate) fn s(&self, no: u32) -> &'a str {
        match self.last(no) {
            Some(Val::B(b)) => std::str::from_utf8(b).unwrap_or_default(),
            _ => "",
        }
    }

    pub(crate) fn m(&self, no: u32) -> Option<Fields<'a>> {
        match self.last(no) {
            Some(Val::B(b)) => read(b).ok(),
            _ => None,
        }
    }

    /// A repeated message field's messages.
    pub(crate) fn all(&self, no: u32) -> Vec<Fields<'a>> {
        self.0.iter().filter(|f| f.0 == no).filter_map(|f| if let Val::B(b) = f.1 { read(b).ok() } else { None }).collect()
    }

    fn count(&self, no: u32) -> usize {
        self.0.iter().filter(|f| f.0 == no).count()
    }

    fn f32(&self, no: u32) -> f32 {
        f32::from_bits(self.n(no) as u32)
    }
}

/// A Connect frame: flags (1 compressed, 2 the stream's end), the payload's length (big-endian), the payload.
pub(crate) fn frame(flags: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![flags];
    f.extend((payload.len() as u32).to_be_bytes());
    f.extend_from_slice(payload);
    f
}

/// 16 bytes as a UUID (version 4 bits set): a random one, or one made from a hash.
fn uuid(b: &[u8]) -> String {
    let mut b: [u8; 16] = b[..16].try_into().unwrap_or_default();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// The Devin CLI's client identity on Codeium's server; the model list asks as the CLI's agent core ("chisel") with the
/// displays it shows, as omp does. A Devin session token (a JWT) goes with its prefix, as the CLI sends it.
fn metadata(key: &str, jwt: &str, catalog: bool) -> Pb {
    let key = key.trim();
    let key = if key.split('.').count() == 3 && !key.starts_with(SESSION) { format!("{SESSION}{key}") } else { key.to_string() };
    let (ide, version) = if catalog { ("chisel", "0.0.0-dev") } else { ("devin-cli", version()) };
    // ponytail: "darwin" on every system, as omp sends it (known to work); the real OS if the server starts to check it
    let m = Pb::default().str(1, ide).str(2, version).str(3, &key).str(4, "en").str(5, "darwin").str(7, version).str(12, "chisel").str(21, jwt);
    // MODEL_ROUTER and QUICK_REVIEW, the displays the CLI shows
    if catalog { m.packed(30, &[3, 4]) } else { m.str(28, "chisel") }
}

/// The Devin CLI's version for its identity: the installed CLI's (`devin --version`, read once per process), else the
/// pinned one. Tests never start the user's devin.
fn version() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| {
        let out = if cfg!(test) { None } else {
            std::process::Command::new(cli_program()).arg("--version").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()
        };
        version_in(out.filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).as_deref())
    })
}

/// "devin 3000.15.14 (cfa79668e1a5)" as "3000.15.14"; anything else (no CLI, another answer) as the pinned version.
fn version_in(out: Option<&str>) -> String {
    out.and_then(|o| o.trim().strip_prefix("devin ")?.split_whitespace().next())
        .filter(|v| v.contains('.') && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        .map_or_else(|| VERSION.to_string(), String::from)
}

#[cfg(test)]
thread_local! {
    /// Tests: a folder standing in for the Devin CLI's (its devin/credentials.toml, a stand-in program `devin-cli`); none
    /// by default, so no test reads the machine's credentials or starts its devin.
    pub(crate) static CLI_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The Devin CLI's program: `devin` on PATH.
pub(crate) fn cli_program() -> PathBuf {
    #[cfg(test)]
    return CLI_DIR.with_borrow(|d| d.as_ref().map(|d| d.join("devin-cli"))).unwrap_or_else(|| "tazuna-test-no-devin".into());
    #[cfg(not(test))]
    "devin".into()
}

/// The Devin CLI's sign-in as its credentials.toml keeps it: the API key and the server it belongs to.
pub struct Cli {
    pub key: String,
    /// "https://" and one of `CLI_SERVERS`.
    pub server: String,
}

/// Where the Devin CLI keeps credentials.toml, in omp's order: %APPDATA% (Windows), $XDG_DATA_HOME, ~/.local/share,
/// ~/Library/Application Support (not Windows); each once.
fn cli_paths(windows: bool, env: impl Fn(&str) -> Option<String>, home: &Path) -> Vec<PathBuf> {
    let dirs = [if windows { env("APPDATA") } else { None }, env("XDG_DATA_HOME")].into_iter().flatten().filter(|d| !d.is_empty()).map(PathBuf::from)
        .chain([home.join(".local").join("share")]).chain((!windows).then(|| home.join("Library").join("Application Support")));
    let mut out: Vec<PathBuf> = vec![];
    for p in dirs.map(|d| d.join("devin").join("credentials.toml")) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// The Devin CLI's sign-in, read now (never kept, so a `devin auth login` or `logout` there is followed). None: no
/// credentials.toml, or one without a key (`devin auth login` mends both); an error for one tazuna cannot read or use.
pub fn cli_credentials() -> Result<Option<Cli>> {
    #[cfg(test)]
    let paths: Vec<PathBuf> = CLI_DIR.with_borrow(|d| d.iter().map(|d| d.join("devin").join("credentials.toml")).collect());
    #[cfg(not(test))]
    let paths = crate::platform::home().map(|h| cli_paths(cfg!(windows), |k| std::env::var(k).ok(), &h)).unwrap_or_default();
    for p in &paths {
        match std::fs::read_to_string(p) {
            Ok(t) => return parse_cli(&t).with_context(|| format!("Devin: the Devin CLI's credentials at {}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e).with_context(|| format!("Devin: cannot read the Devin CLI's credentials at {}", p.display())),
        }
    }
    Ok(None)
}

/// credentials.toml's top-level strings (`key = "value"`, all the CLI writes; tables and other values are passed by). No
/// key: None. A server other than Codeium's two: refused, the key never goes there.
fn parse_cli(text: &str) -> Result<Option<Cli>> {
    let get = |name: &str| text.lines().map(str::trim).take_while(|l| !l.starts_with('[')).find_map(|l| {
        let (k, v) = l.split_once('=')?;
        if k.trim().trim_matches(['"', '\'']) == name { toml_str(v.trim()) } else { None }
    });
    let Some(key) = get("windsurf_api_key").map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) else { return Ok(None) };
    let server = match get("api_server_url").map(|s| s.trim().trim_end_matches('/').to_string()).filter(|s| !s.is_empty()) {
        None => API.to_string(),
        Some(url) if CLI_SERVERS.iter().any(|h| url == format!("https://{h}")) => url,
        Some(url) => bail!("they name the API server \"{url}\", which tazuna sends no key to (only https://{})", CLI_SERVERS.join(", https://")),
    };
    Ok(Some(Cli { key, server }))
}

/// A TOML string: basic ("...", JSON's escapes) or literal ('...'); a comment after it is passed by.
fn toml_str(v: &str) -> Option<String> {
    match v.strip_prefix('\'') {
        Some(rest) => rest.split_once('\'').map(|x| x.0.to_string()),
        None => serde_json::Deserializer::from_str(v).into_iter::<String>().next()?.ok(),
    }
}

/// A Connect error in a few words, never a key: a unary call's body (`{"code", "message"}`) or another body's start.
fn error_text(status: u16, b: &[u8]) -> String {
    let v: Value = serde_json::from_slice(b).unwrap_or_default();
    let e = if v["error"].is_object() { &v["error"] } else { &v };
    match (e["code"].as_str(), e["message"].as_str()) {
        (None, None) => format!("HTTP {status}: {}", String::from_utf8_lossy(b).chars().take(200).collect::<String>()),
        (code, msg) => format!("HTTP {status}: {}: {}", code.unwrap_or("unknown"), msg.unwrap_or_default().chars().take(300).collect::<String>()),
    }
}

/// A unary Connect call: the message POSTed as protobuf, the answer's bytes (a refusal as `error_text`).
fn unary(base: &str, path: &str, body: Pb) -> Result<Vec<u8>> {
    let mut r = crate::mcpc::short_agent().post(format!("{base}{path}")).header("Content-Type", "application/proto")
        .header("Connect-Protocol-Version", "1").header("Accept", "*/*").send(&body.0[..])?;
    let status = r.status().as_u16();
    let gzip = r.headers().get("content-encoding").is_some_and(|v| v.as_bytes() == b"gzip");
    let b = r.body_mut().with_config().limit(FRAME_CAP as u64).read_to_vec()?;
    if status != 200 {
        bail!("{}", error_text(status, &b));
    }
    if gzip { crate::models::gunzip(&b).context("Devin's answer does not inflate") } else { Ok(b) }
}

/// The browser sign-in's code for an API key (ExchangePKCEAuthorizationCode); a "gsk-" key goes without its "g", as omp
/// takes it.
pub fn exchange(base: &str, code: &str, verifier: &str) -> Result<String> {
    let b = unary(base, EXCHANGE, Pb::default().str(1, code).str(2, verifier))?;
    let key = read(&b)?.s(1).trim().to_string();
    if key.is_empty() {
        bail!("Windsurf's code exchange returned no API key");
    }
    Ok(if key.starts_with("gsk-") { key[1..].to_string() } else { key })
}

/// The account's email (GetUserStatus), for the sign-in's message.
pub fn email(base: &str, key: &str) -> Option<String> {
    let b = unary(base, STATUS, Pb::default().msg(1, metadata(key, "", false))).ok()?;
    Some(read(&b).ok()?.m(1)?.s(7).trim().to_string()).filter(|e| !e.is_empty())
}

/// The plan's use as GetUserStatus tells it, the numbers Devin's own app shows (2026-12-01; the fields as omp's
/// usage/devin.ts reads them). `windows`: the quota's "daily" and "weekly", and a credits plan's "prompt credits", "flow
/// credits", "flex credits", each % used and when it resets (seconds since 1970, 0 when not told); `extra`: the balance
/// (USD) use past the quota is billed from ("Extra usage balance" in the Devin CLI), below zero once spent past it.
#[derive(Debug, PartialEq)]
pub struct Usage {
    pub windows: Vec<(&'static str, f64, i64)>,
    pub extra: f64,
}

/// The plan's use (GetUserStatus with the key alone: no user JWT); a refusal as `unary` says it.
pub fn usage(base: &str, key: &str) -> Result<Usage> {
    parse_usage(&unary(base, STATUS, Pb::default().msg(1, metadata(key, "", false)))?)
}

/// GetUserStatusResponse: `user_status` (1) { `plan_status` (13) }, `plan_info` (2), else the plan status's own (1).
/// PlanStatus: `plan_end` (3, a Timestamp), credits used, prompt (6), flow (5), flex (7); `daily_quota_remaining_percent`
/// (14), `weekly_quota_remaining_percent` (15), `overage_balance_micros` (16), `daily_quota_reset_at_unix` (17),
/// `weekly_quota_reset_at_unix` (18). PlanInfo: monthly prompt (12), flow (13) and flex (14) credits (-1 unlimited),
/// `billing_strategy` (35; 2 QUOTA), `hide_daily_quota` (36), `hide_weekly_quota` (37). A quota window shows where the plan
/// does not hide it and it has a reset or the plan bills by quota (omp's rule); credits where they have a limit, until the
/// plan's period ends.
fn parse_usage(b: &[u8]) -> Result<Usage> {
    let r = read(b)?;
    let s = r.m(1).and_then(|u| u.m(13)).context("Devin's user status has no plan status")?;
    let info = r.m(2).or_else(|| s.m(1));
    let info_n = |no| info.as_ref().map_or(0, |i| i.n(no) as i32 as i64);
    let int = |no| s.n(no) as i32 as i64;
    let end = s.m(3).map_or(0, |t| t.n(1) as i64);
    let quota = [("daily", 14, 17, 36), ("weekly", 15, 18, 37)].into_iter()
        .filter(|w| info_n(w.3) == 0 && (s.n(w.2) as i64 > 0 || info_n(35) == 2))
        .map(|(name, left, reset, _)| (name, 100.0 - int(left).clamp(0, 100) as f64, s.n(reset) as i64));
    let credits = [("prompt credits", 6, 12), ("flow credits", 5, 13), ("flex credits", 7, 14)].into_iter()
        .filter(|c| info_n(c.2) > 0).map(|(name, used, limit)| (name, int(used).max(0) as f64 / info_n(limit) as f64 * 100.0, end));
    Ok(Usage { windows: quota.chain(credits).collect(), extra: s.n(16) as i64 as f64 / 1e6 })
}

/// The account's models (GetCliModelConfigs) as a sign-in's record keeps them; none when the list does not answer.
pub fn models(base: &str, key: &str) -> Vec<Value> {
    unary(base, MODELS, Pb::default().msg(1, metadata(key, "", true))).ok().and_then(|b| catalog(&b).ok()).unwrap_or_default()
}

/// GetCliModelConfigsResponse's configs as rows: `{"id", "name", "api": "devin", "window", "max_out"}`, and "router" (asked
/// through AssignModel first), "parallel" (takes parallel tool calls) where they apply. Left out as omp leaves them out:
/// disabled ones, quick-review ones, a fusion model's sidekick half; and those without tool calls, which the own loop needs.
/// Each config is a model of its own (its effort fixed in it, its label says which), so there are no levels to pick.
/// Its price (ClientModelConfig, 2026-12-01): `model_dimensions` (32) "Input", "Cached input", "Output" in USD per "1M
/// tokens", what a Devin plan's quota (BillingStrategy QUOTA) and its overage are metered at, as "price" [in, cached,
/// out]; `model_cost_tier` (24) FREE as "free", with `promo_status` (19)'s end while it is active as "free_until" (seconds;
/// SWE-2.1's promotion lists no dimensions); `credit_multiplier` (3), what a message costs on a credits plan, as "credits".
fn catalog(b: &[u8]) -> Result<Vec<Value>> {
    let (mut out, mut seen) = (vec![], std::collections::HashSet::new());
    for c in read(b)?.all(1) {
        let (id, info) = (c.s(22).trim(), c.m(23));
        let n = |no: u32| info.as_ref().map_or(0, |i| i.n(no));
        let features = info.as_ref().and_then(|i| i.m(6));
        let sidekick = id.starts_with("fusion-") && id.find("-sidekick-").is_some_and(|i| i > "fusion-".len());
        if c.n(4) != 0 || n(22) == 4 || id.is_empty() || sidekick || features.as_ref().is_some_and(|f| f.n(12) == 0) || !seen.insert(id.to_string()) {
            continue;
        }
        let name = Some(c.s(1).trim()).filter(|l| !l.is_empty()).unwrap_or(id);
        // float32 on the wire: 0.1 reads 0.10000000149
        let even = |x: f32| (f64::from(x) * 1e6).round() / 1e6;
        let window = [c.n(18), n(4)].into_iter().find(|w| *w > 0 && *w < 1 << 31).unwrap_or(200_000);
        let mut row = json!({"id": id, "name": name, "api": "devin", "window": window, "max_out": Some(n(13)).filter(|m| *m > 0 && *m < 1 << 31).unwrap_or(64_000),
                             "credits": even(c.f32(3))});
        let dims = c.all(32);
        let usd = |label: &str| dims.iter().find(|d| d.s(1) == label && d.n(6) == 1 && d.s(3) == "1M tokens").map(|d| even(d.f32(2)));
        if let (Some(i), Some(o)) = (usd("Input"), usd("Output")) {
            row["price"] = json!([i, usd("Cached input").unwrap_or(i), o]);
        }
        if c.n(24) == 4 {
            row["free"] = json!(true);
            if let Some(end) = c.m(19).filter(|p| p.n(1) != 0).and_then(|p| p.m(2)).map(|t| t.n(1)).filter(|t| *t > 0) {
                row["free_until"] = json!(end);
            }
        }
        // a router with harnesses of its own is called as a model (omp)
        if (n(22) == 3 || n(25) != 0) && info.as_ref().is_none_or(|i| i.count(20) == 0) {
            row["router"] = json!(true);
        }
        if features.as_ref().is_some_and(|f| f.n(21) != 0) {
            row["parallel"] = json!(true);
        }
        out.push(row);
    }
    Ok(out)
}

/// A call's message text: a string, or its text parts joined.
fn text(c: &Value) -> String {
    c.as_str().map(String::from).unwrap_or_else(|| c.as_array().into_iter().flatten().filter_map(|p| p["text"].as_str()).collect())
}

/// A conversation on Devin, for the engine: its id on the server, the user JWT while it holds, and what each reply with
/// tool calls came with that the next requests send back (its message id, thinking and signature), by its first call.
pub struct Wire {
    model: String,
    row: Value,
    cascade: String,
    /// The user JWT, the API server GetUserJwt named (empty: the sign-in's), when to ask again.
    jwt: Option<(String, String, u64)>,
    kept: std::collections::HashMap<String, Value>,
    /// The model uid the last request asked for (an assigned one for a router).
    asked: String,
}

impl Wire {
    /// `row`: the model's row in the sign-in's record (`catalog`).
    pub fn new(model: &str, row: Value) -> Wire {
        Wire { model: model.into(), row, cascade: uuid(&crate::platform::random::<16>()), jwt: None, kept: Default::default(), asked: String::new() }
    }

    /// A refused JWT is asked for again; whether there was one.
    pub fn forget_jwt(&mut self) -> bool {
        self.jwt.take().is_some()
    }

    /// The request for one call on the server at `base`: its URL, the Connect-framed GetChatMessageRequest, and the size of
    /// its history before the latest user turn (for an overflow refused as an internal error).
    pub fn request(&mut self, base: &str, key: &str, body: &Value) -> Result<(String, Vec<u8>, usize)> {
        let now = crate::mcpc::now();
        if self.jwt.as_ref().is_none_or(|j| j.2 <= now) {
            let f = unary(base, JWT, Pb::default().msg(1, metadata(key, "", false)))?;
            let f = read(&f)?;
            let jwt = f.s(1).to_string();
            if jwt.is_empty() {
                bail!("Devin: GetUserJwt returned no user JWT");
            }
            // another API server only on Codeium's or Windsurf's hosts over https: the key goes there
            let server = f.s(2).trim().trim_end_matches('/');
            let ours = server.starts_with("https://") && [".codeium.com", ".windsurf.com"].iter().any(|h| crate::models::host_of(server).ends_with(h));
            // kept until a minute before it runs out; one that names no end is asked again each call, as omp asks
            let exp = jwt.split('.').nth(1).and_then(|p| crate::oauth::unb64url(p).ok()).and_then(|p| serde_json::from_slice::<Value>(&p).ok()).and_then(|c| c["exp"].as_u64());
            self.jwt = Some((jwt, if ours { server.to_string() } else { String::new() }, exp.map_or(now, |e| e.saturating_sub(60))));
        }
        let (jwt, server) = self.jwt.clone().map(|j| (j.0, j.1)).unwrap_or_default();
        let server = if server.is_empty() { base.to_string() } else { server };
        let msgs = body["messages"].as_array().cloned().unwrap_or_default();
        let user = |m: &Value, id: &str| Pb::default().str(1, id).uint(2, 1).str(3, &text(&m["content"]));
        // a router: the model it assigns for this turn, from the latest user turn (AssignModel)
        let assigned = if self.row["router"] == true {
            let last = msgs.iter().rev().find(|m| m["role"] == "user").map_or_else(Pb::default, |m| user(m, ""));
            let b = unary(&server, ASSIGN, Pb::default().msg(1, metadata(key, "", false)).str(2, &self.model).str(3, &self.cascade).msg(5, last))?;
            let a = read(&b)?.m(1).filter(|a| !a.s(1).is_empty() && !a.s(2).is_empty()).context("Devin's router assigned no model")?;
            Some((a.s(1).to_string(), a.s(2).to_string()))
        } else {
            None
        };
        self.asked = assigned.as_ref().map_or(self.model.clone(), |a| a.1.clone());
        let system = msgs.first().filter(|m| m["role"] == "system").map(|m| text(&m["content"])).unwrap_or_default();
        let start = usize::from(msgs.first().is_some_and(|m| m["role"] == "system"));
        // each turn's id: the reply's own where kept, else one made from the conversation, its place and its role (stable
        // from call to call, as omp makes them)
        let id = |i: usize, role: &str| uuid(&crate::mcpc::sha256(format!("{}\0{i}\0{role}", self.cascade).as_bytes()));
        let mut prompts: Vec<(bool, Pb)> = vec![];
        for (i, m) in msgs.iter().enumerate().skip(start) {
            prompts.push(match m["role"].as_str() {
                Some("assistant") => {
                    let calls = m["tool_calls"].as_array().cloned().unwrap_or_default();
                    let kept = calls.first().and_then(|c| c["id"].as_str()).and_then(|c| self.kept.get(c)).cloned().unwrap_or_default();
                    let thinking = m["reasoning_content"].as_str().or(kept["thinking"].as_str()).unwrap_or_default();
                    let said = text(&m["content"]);
                    if said.is_empty() && thinking.is_empty() && calls.is_empty() {
                        continue;
                    }
                    let mut p = Pb::default().str(1, kept["id"].as_str().filter(|s| !s.is_empty()).unwrap_or(&id(i, "assistant"))).uint(2, 2).str(3, &said)
                        .str(11, thinking).str(12, kept["signature"].as_str().unwrap_or_default()).str(18, kept["type"].as_str().unwrap_or_default())
                        .str(22, kept["model"].as_str().unwrap_or_default());
                    for c in &calls {
                        let args = &c["function"]["arguments"];
                        let args = args.as_str().map_or_else(|| args.to_string(), String::from);
                        p = p.msg(6, Pb::default().str(1, c["id"].as_str().unwrap_or_default()).str(2, c["function"]["name"].as_str().unwrap_or_default()).str(3, &args));
                    }
                    (false, p)
                }
                Some("tool") => {
                    let call = m["tool_call_id"].as_str().unwrap_or_default();
                    (false, Pb::default().str(1, &id(i, &format!("tool\0{call}"))).uint(2, 4).str(3, &text(&m["content"])).str(7, call))
                }
                // a user turn, or tazuna's own note as a system message later on
                _ => (true, user(m, &id(i, "user"))),
            });
        }
        let latest = prompts.iter().rev().take_while(|p| p.0).count();
        let history: usize = prompts[..prompts.len() - latest].iter().map(|p| p.1.0.len()).sum();
        let max = body["max_tokens"].as_u64().or(body["max_completion_tokens"].as_u64()).or(self.row["max_out"].as_u64()).unwrap_or(64_000);
        // one completion, its output cap, temperature 1, top-k 40, top-p 0.95 (as a float, as omp sends it)
        let config = Pb::default().uint(1, 1).uint(2, max).uint(3, 400).double(5, 1.0).uint(7, 40).double(8, f64::from(0.95f32));
        let mut req = Pb::default().msg(1, metadata(key, &jwt, false)).str(2, &system);
        for (_, p) in prompts {
            req = req.msg(3, p);
        }
        // a Cascade request in the default planner mode, tools chosen by the model, the system prompt cached
        req = req.uint(7, 5).msg(8, config).uint(11, u64::from(self.row["parallel"] != true)).msg(12, Pb::default().str(1, "auto"))
            .msg(13, Pb::default().uint(1, 1)).str(16, &self.cascade).uint(20, 1).str(21, &self.asked).str(22, &uuid(&crate::platform::random::<16>()));
        for t in body["tools"].as_array().into_iter().flatten() {
            let f = &t["function"];
            let schema = if f["parameters"].is_object() { f["parameters"].to_string() } else { r#"{"type":"object","properties":{}}"#.into() };
            req = req.msg(10, Pb::default().str(1, f["name"].as_str().unwrap_or_default()).str(2, f["description"].as_str().unwrap_or_default()).str(3, &schema));
        }
        if let Some((jwt, _)) = &assigned {
            req = req.str(26, jwt);
        }
        Ok((format!("{server}{CHAT}"), frame(0, &req.0), history))
    }

    /// A reply's message id, thinking and signature taken out of it (`read_reply` put them there) and kept by its first call.
    pub fn keep(&mut self, mut r: Value) -> Value {
        let m = &mut r["choices"][0]["message"];
        let signed = m.as_object_mut().and_then(|o| o.remove("devin_signed"));
        if let (Some(mut s), Some(first)) = (signed, m["tool_calls"][0]["id"].as_str().map(String::from)) {
            s["thinking"] = m["reasoning_content"].clone();
            if s["model"].as_str().is_none_or(str::is_empty) {
                s["model"] = json!(self.asked);
            }
            self.kept.insert(first, s);
        }
        r
    }
}

/// A refusal of the key or the JWT.
pub fn unauthenticated(t: &str) -> bool {
    t.contains("unauthenticated") || t.starts_with("HTTP 401")
}

/// A failure a wait may mend: the network, the server busy or failing (Connect's unavailable, internal, unknown,
/// deadline_exceeded; HTTP 429 and 5xx).
/// Minutes until a free model's rate limit lets calls through again, as Devin's refusal says it ("resource_exhausted:
/// Reached free model rate limit. Please switch to a different model. Your limit will reset in 2 minutes (at 14:01 UTC).",
/// SWE-2.1 on 2026-12-02: 1 to 6 minutes); None for any other refusal.
pub fn free_limit_reset(t: &str) -> Option<u64> {
    if !t.contains("resource_exhausted") || !t.contains("free model rate limit") {
        return None;
    }
    let n: u64 = t.split("reset in ").nth(1)?.split_whitespace().next()?.parse().ok()?;
    Some(n.clamp(1, 15))
}

pub fn passing(e: &anyhow::Error) -> bool {
    if e.downcast_ref::<ureq::Error>().is_some() || e.downcast_ref::<std::io::Error>().is_some() {
        return true;
    }
    let t = format!("{e:#}");
    ["unavailable", "internal", "unknown", "deadline_exceeded"].iter().any(|c| t.starts_with(&format!("Devin: {c}:")))
        || t.starts_with("HTTP 429") || t.starts_with("HTTP 5")
}

/// One GetChatMessage call: the request POSTed as a Connect stream, its reply read as it comes (`read_reply`).
pub fn stream(http: &ureq::Agent, url: &str, payload: &[u8], history: usize, out: &mut dyn FnMut(&'static str, &str), cancel: &AtomicBool) -> Result<Value> {
    // as the Devin CLI's Connect client sends it; a reply's start within 3 minutes, the whole of it within 15
    let mut r = http.post(url).config().timeout_recv_response(Some(Duration::from_secs(180))).timeout_global(Some(Duration::from_secs(900))).build()
        .header("Content-Type", "application/connect+proto").header("Connect-Protocol-Version", "1").header("Connect-Accept-Encoding", "gzip")
        .header("Accept-Encoding", "identity").header("User-Agent", "connect-go/1.18.1 (go1.26.3)").send(payload)?;
    let status = r.status().as_u16();
    let body = r.body_mut().with_config().limit(1 << 30);
    if status != 200 {
        bail!("{}", error_text(status, &body.read_to_vec()?));
    }
    read_reply(body.reader(), history, out, cancel)
}

/// A GetChatMessage stream read frame by frame: its text and thinking to `out` as they come, tool calls pieced together
/// (an id named once, arguments sent whole each time or piece by piece), the usage, then the end frame's trailer (an
/// error there is the call's). The reply in Chat Completions' shape; its message id and signature ride along for
/// `Wire::keep`.
pub fn read_reply(mut r: impl Read, history: usize, out: &mut dyn FnMut(&'static str, &str), cancel: &AtomicBool) -> Result<Value> {
    let (mut said, mut thinking, mut sig, mut sig_type, mut id, mut model) = (String::new(), String::new(), String::new(), String::new(), String::new(), String::new());
    let (mut calls, mut last, mut stop, mut usage) = (Vec::<[String; 3]>::new(), None::<usize>, 0u64, None::<[u64; 4]>);
    loop {
        if cancel.load(Ordering::Relaxed) {
            bail!("stopped");
        }
        let mut head = [0u8; 5];
        if let Err(e) = r.read_exact(&mut head) {
            if e.kind() == std::io::ErrorKind::UnexpectedEof {
                bail!("Devin: unavailable: the stream ended before its end frame");
            }
            return Err(e.into());
        }
        let len = u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize;
        if len > FRAME_CAP {
            bail!("Devin: a Connect frame of {len} bytes, over the {} MB cap", FRAME_CAP >> 20);
        }
        let mut p = vec![0; len];
        r.read_exact(&mut p)?;
        if head[0] & 1 != 0 {
            p = crate::models::gunzip(&p).context("Devin: a compressed frame that does not inflate")?;
        }
        if head[0] & 2 != 0 {
            let v: Value = serde_json::from_slice(&p).unwrap_or_default();
            if let Some(e) = v.get("error").filter(|e| e.is_object()) {
                let (code, msg) = (e["code"].as_str().unwrap_or("unknown"), e["message"].as_str().unwrap_or_default());
                let long = said.is_empty() && thinking.is_empty() && calls.is_empty() && code == "invalid_argument"
                    && msg.to_lowercase().contains("internal error") && history >= LONG_HISTORY;
                bail!("Devin: {code}: {}{}", msg.chars().take(300).collect::<String>(), if long { " (context_length_exceeded: the history is too long for the model)" } else { "" });
            }
            break;
        }
        let f = read(&p)?;
        if id.is_empty() {
            id = f.s(1).to_string();
        }
        if !f.s(23).is_empty() {
            model = f.s(23).to_string();
        }
        for (kind, piece, all) in [("thinking", f.s(9), &mut thinking), ("text", f.s(3), &mut said)] {
            if !piece.is_empty() {
                all.push_str(piece);
                out(kind, piece);
            }
        }
        sig.push_str(f.s(10));
        if !f.s(21).is_empty() {
            sig_type = f.s(21).to_string();
        }
        for c in f.all(6) {
            let i = match (c.s(1), last) {
                ("", Some(i)) => i,
                ("", None) => continue,
                (cid, _) => calls.iter().position(|x| x[0] == cid).unwrap_or_else(|| {
                    calls.push([cid.to_string(), String::new(), String::new()]);
                    calls.len() - 1
                }),
            };
            last = Some(i);
            if !c.s(2).is_empty() {
                calls[i][1] = c.s(2).to_string();
            }
            let args = c.s(3);
            if args.starts_with(calls[i][2].as_str()) {
                calls[i][2] = args.to_string();
            } else {
                calls[i][2].push_str(args);
            }
        }
        if f.n(5) != 0 {
            stop = f.n(5);
        }
        if let Some(u) = f.m(7) {
            usage = Some([u.n(2), u.n(3), u.n(4), u.n(5)]);
        }
    }
    let mut message = json!({"role": "assistant", "content": said});
    if !calls.is_empty() {
        message["tool_calls"] = calls.iter().map(|[id, name, args]| json!({"id": id, "type": "function",
            "function": {"name": name, "arguments": if args.trim().is_empty() { "{}" } else { args.as_str() }}})).collect();
        message["devin_signed"] = json!({"id": id, "signature": sig, "type": sig_type, "model": model});
    }
    if !thinking.is_empty() {
        message["reasoning_content"] = json!(thinking);
    }
    // MAX_TOKENS is 3
    let finish = if !calls.is_empty() { "tool_calls" } else if stop == 3 { "length" } else { "stop" };
    let mut reply = json!({"choices": [{"message": message, "finish_reason": finish}]});
    // Devin's input leaves out cache reads and writes, as Anthropic's does
    if let Some([input, output, written, cached]) = usage {
        reply["usage"] = json!({"prompt_tokens": input + written + cached, "completion_tokens": output, "prompt_tokens_details": {"cached_tokens": cached}});
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_free_models_rate_limit_says_when_it_lifts() {
        let t = "Devin: resource_exhausted: Reached free model rate limit. Please switch to a different model. Your limit will reset in 2 minutes (at 14:01 UTC).";
        assert_eq!(super::free_limit_reset(t), Some(2));
        assert_eq!(super::free_limit_reset(&t.replace("2 minutes", "1 minute")), Some(1));
        assert_eq!(super::free_limit_reset(&t.replace("2 minutes", "45 minutes")), Some(15), "never more than 15");
        assert_eq!(super::free_limit_reset("Devin: resource_exhausted: monthly quota used up"), None, "a used-up quota is not waited out");
        assert_eq!(super::free_limit_reset("Devin: unavailable: busy"), None);
    }

    use super::*;
    use crate::oauth::tests::stand_in_bytes;

    /// A float field (fixed32), which tazuna only reads.
    fn float(mut p: Pb, no: u32, v: f32) -> Pb {
        p.key(no, 5);
        p.0.extend(v.to_le_bytes());
        p
    }

    #[test]
    fn the_devin_clis_credentials_are_found_where_each_system_keeps_them_and_read_with_their_server() {
        let home = Path::new("/home/u");
        let at = |d: &Path| d.join("devin").join("credentials.toml");
        let env = |xdg: &'static str| move |k: &str| match k {
            "APPDATA" => Some("/appdata".to_string()),
            "XDG_DATA_HOME" => Some(xdg.to_string()),
            _ => None,
        };
        let (share, library) = (home.join(".local").join("share"), home.join("Library").join("Application Support"));
        assert_eq!(cli_paths(false, env("/xdg"), home), [at(Path::new("/xdg")), at(&share), at(&library)], "macOS and Linux: no %APPDATA%");
        assert_eq!(cli_paths(true, env("/xdg"), home), [at(Path::new("/appdata")), at(Path::new("/xdg")), at(&share)], "Windows: no Library");
        assert_eq!(cli_paths(false, env(""), home), [at(&share), at(&library)], "an empty XDG_DATA_HOME passed by");
        assert_eq!(cli_paths(false, env("/home/u/.local/share"), home), [at(&share), at(&library)], "each once");
        // the CLI's file: its key trimmed, its server where it is one of Codeium's two, a table's keys passed by
        let c = parse_cli("windsurf_api_key = \" sk-1 \" # the key\napi_server_url = \"https://server.enterprise.windsurf.com/\"\ndevin_webapp_host = \"app.devin.ai\"\n").unwrap().unwrap();
        assert_eq!((c.key.as_str(), c.server.as_str()), ("sk-1", "https://server.enterprise.windsurf.com"));
        let c = parse_cli("'windsurf_api_key' = 'sk-\\2'\n").unwrap().unwrap();
        assert_eq!((c.key.as_str(), c.server.as_str()), ("sk-\\2", API), "a literal string; no server named: Codeium's");
        assert_eq!(parse_cli("windsurf_api_key = \"a\\\"b\"").unwrap().unwrap().key, "a\"b");
        for none in ["", "api_server_url = \"https://server.codeium.com\"", "windsurf_api_key = \"  \"", "[auth]\nwindsurf_api_key = \"sk-1\"", "windsurf_api_key = 12"] {
            assert!(parse_cli(none).unwrap().is_none(), "no key: {none}");
        }
        for bad in ["https://evil.example.com", "http://server.codeium.com", "https://server.codeium.com.evil.example.com", "https://server.codeium.com/x", "https://u@server.codeium.com"] {
            let e = format!("{:#}", parse_cli(&format!("windsurf_api_key = \"sk-1\"\napi_server_url = \"{bad}\"")).err().unwrap());
            assert!(e.contains(bad) && e.contains("sends no key to") && !e.contains("sk-1"), "{e}");
        }
        // read now from the stand-in's folder: none, a file, one that cannot be read
        let dir = std::env::temp_dir().join(format!("tazuna-devin-cli-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("devin")).unwrap();
        CLI_DIR.set(Some(dir.clone()));
        assert!(cli_credentials().unwrap().is_none());
        std::fs::write(at(&dir), "windsurf_api_key = \"sk-1\"\n").unwrap();
        assert_eq!(cli_credentials().unwrap().unwrap().key, "sk-1");
        std::fs::remove_file(at(&dir)).unwrap();
        std::fs::create_dir(at(&dir)).unwrap();
        assert!(format!("{:#}", cli_credentials().err().unwrap()).contains("cannot read the Devin CLI's credentials"));
        CLI_DIR.set(None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_identity_takes_the_installed_devin_clis_version_else_the_pinned_one() {
        assert_eq!(version_in(Some("devin 3000.15.14 (cfa79668e1a5)\n")), "3000.15.14");
        for other in [None, Some(""), Some("zsh: command not found: devin"), Some("devin"), Some("devin x.y (z)"), Some("devin 3000 (z)")] {
            assert_eq!(version_in(other), VERSION, "{other:?}");
        }
        // tests never start the user's devin: the pinned version, in the requests' identity
        assert_eq!(version(), VERSION);
        let m = metadata("sk-1", "", false).0;
        let m = read(&m).unwrap();
        assert_eq!((m.s(1), m.s(2), m.s(7)), ("devin-cli", VERSION, VERSION));
    }

    /// The account's catalog with the Devin CLI's stored key on this machine, once: how many models it lists (never the key).
    /// `cargo test --release devin_cli_catalog_live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn devin_cli_catalog_live() {
        let paths = cli_paths(cfg!(windows), |k| std::env::var(k).ok(), &crate::platform::home().unwrap());
        let text = paths.iter().find_map(|p| std::fs::read_to_string(p).ok()).expect("no Devin CLI credentials on this machine");
        let c = parse_cli(&text).unwrap().expect("no windsurf_api_key");
        let b = unary(&c.server, MODELS, Pb::default().msg(1, metadata(&c.key, "", true))).map_err(|e| anyhow::anyhow!(format!("{e:#}").replace(&c.key, "<key>"))).unwrap();
        let rows = catalog(&b).unwrap();
        // the key taken for a user JWT too (no model call), as each chat call asks for one
        let jwt = unary(&c.server, JWT, Pb::default().msg(1, metadata(&c.key, "", false))).is_ok_and(|b| read(&b).is_ok_and(|f| !f.s(1).is_empty()));
        println!("{}: {} models ({} configs listed), a user JWT: {jwt}: {}", c.server, rows.len(), read(&b).unwrap().all(1).len(),
            rows.iter().filter_map(|r| r["id"].as_str()).collect::<Vec<_>>().join(", "));
        // a few models' prices as the picker reads them (USD per M in / cached / out, free and until when, credits)
        for id in ["swe-2-1", "swe-2-1-max-lightning", "swe-2-flash-medium", "claude-opus-5-5-medium", "gpt-6-sol-medium"] {
            let Some(r) = rows.iter().find(|r| r["id"] == id) else { println!("{id}: not listed"); continue };
            println!("{}: price {} free {} until {} credits {} -> {:?}", r["name"], r["price"], r["free"], r["free_until"], r["credits"],
                crate::models::listed_price(r, crate::mcpc::now()));
        }
        assert!(!rows.is_empty() && jwt && rows.iter().any(|r| r["price"].is_array()));
    }

    /// The plan's use with the Devin CLI's stored key on this machine, once: the decoded numbers (never the key, nor the
    /// account's email). `cargo test --release devin_usage_live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn devin_usage_live() {
        let paths = cli_paths(cfg!(windows), |k| std::env::var(k).ok(), &crate::platform::home().unwrap());
        let text = paths.iter().find_map(|p| std::fs::read_to_string(p).ok()).expect("no Devin CLI credentials on this machine");
        let c = parse_cli(&text).unwrap().expect("no windsurf_api_key");
        let b = unary(&c.server, STATUS, Pb::default().msg(1, metadata(&c.key, "", false))).map_err(|e| anyhow::anyhow!(format!("{e:#}").replace(&c.key, "<key>"))).unwrap();
        // every number the plan status and plan info hold, by field (strings left out but the plan's name)
        let r = read(&b).unwrap();
        let nums = |f: &Fields| f.0.iter().filter_map(|(no, v)| if let Val::N(n) = v { Some(format!("{no}={}", *n as i64)) } else { None }).collect::<Vec<_>>().join(" ");
        let s = r.m(1).and_then(|u| u.m(13)).unwrap();
        println!("plan status: {}", nums(&s));
        if let Some(i) = r.m(2).or_else(|| s.m(1)) {
            println!("plan info: {} (plan name {:?})", nums(&i), i.s(2));
        }
        let u = parse_usage(&b).unwrap();
        let now = crate::mcpc::now() as i64;
        for (name, used, reset) in &u.windows {
            println!("{name}: {used}% used, resets at {reset} ({})", crate::accounts::when(*reset, now, crate::accounts::local_offset(now).unwrap_or(0)));
        }
        println!("extra usage balance: ${:.6}", u.extra);
        assert!(!u.windows.is_empty());
    }

    #[test]
    fn the_plans_use_reads_from_its_user_status() {
        // a Max plan as Devin answered on 2026-12-01 (the numbers its plan status and plan info held; the email a stand-in):
        // unlimited prompt credits (-1), the daily quota hidden, 20% of the week left, $0.098686 of extra usage spent
        let neg = |v: i64| v as u64;
        let status = Pb::default().uint(8, neg(-1)).uint(14, 100).uint(15, 20).uint(16, neg(-98_686)).uint(17, 1_796_198_400).uint(18, 1_796_544_000);
        let info = Pb::default().uint(1, 17).str(2, "Max").uint(12, neg(-1)).uint(34, 1).uint(35, 2).uint(36, 1);
        let max = Pb::default().msg(1, Pb::default().str(3, "someone").str(7, "someone@example.com").msg(13, status)).msg(2, info);
        assert_eq!(parse_usage(&max.0).unwrap(), Usage { windows: vec![("weekly", 80.0, 1_796_544_000)], extra: -0.098_686 });
        // a credits plan: its plan info inside the plan status, 125 of 500 prompt credits used until the period's end; no
        // quota windows (credits billing, no resets), unlimited flow credits left out
        let info = Pb::default().uint(12, 50_000).uint(13, neg(-1)).uint(35, 1);
        let status = Pb::default().msg(1, info).msg(3, Pb::default().uint(1, 1_798_000_000)).uint(6, 12_500).uint(5, 40).uint(15, 30);
        let credits = Pb::default().msg(1, Pb::default().msg(13, status));
        assert_eq!(parse_usage(&credits.0).unwrap(), Usage { windows: vec![("prompt credits", 25.0, 1_798_000_000)], extra: 0.0 });
        // a quota plan's window with nothing left: proto3 leaves the 0 out, so it reads as full; over 100% left as 100%
        let full = Pb::default().msg(1, Pb::default().msg(13, Pb::default().uint(14, 250))).msg(2, Pb::default().uint(35, 2));
        assert_eq!(parse_usage(&full.0).unwrap().windows, [("daily", 0.0, 0), ("weekly", 100.0, 0)]);
        assert!(parse_usage(&Pb::default().msg(1, Pb::default().str(7, "x")).0).is_err(), "no plan status");
        assert!(parse_usage(&[0x0a, 5]).is_err(), "cut");
    }

    #[test]
    fn protobuf_fields_go_out_and_come_back_by_their_numbers() {
        // ExchangePKCEAuthorizationCodeRequest {1 authorizationCode, 2 codeVerifier}, byte for byte
        assert_eq!(Pb::default().str(1, "c1").str(2, "v1").0, [0x0a, 2, b'c', b'1', 0x12, 2, b'v', b'1']);
        // a varint over a byte, a zero left out, an empty message kept, a field number over 15, a packed enum
        assert_eq!(Pb::default().uint(2, 300).uint(3, 0).0, [0x10, 0xac, 0x02]);
        assert_eq!(Pb::default().msg(12, Pb::default()).0, [0x62, 0]);
        assert_eq!(Pb::default().str(22, "x").0, [0xb2, 0x01, 1, b'x']);
        assert_eq!(Pb::default().packed(30, &[3, 4]).0, [0xf2, 0x01, 2, 3, 4]);
        let b = float(Pb::default().uint(1, u64::MAX).double(5, 1.0).str(7, "é"), 3, 2.5).msg(6, Pb::default().str(1, "id").str(2, "bash"));
        let f = read(&b.0).unwrap();
        assert_eq!((f.n(1), f64::from_bits(f.n(5)), f.s(7), f.f32(3)), (u64::MAX, 1.0, "é", 2.5));
        let call = f.m(6).unwrap();
        assert_eq!((call.s(1), call.s(2), f.n(9), f.s(9), f.m(9).is_none()), ("id", "bash", 0, "", true));
        assert!(read(&[0x0a, 5, b'a']).is_err() && read(&[0x80]).is_err() && read(&[0x0b]).is_err(), "cut, unended varint, unknown wire type");
        assert_eq!(frame(2, b"{}"), [2, 0, 0, 0, 2, b'{', b'}']);
    }

    /// GetChatMessageResponse frames as Devin streams them.
    fn reply_frames() -> Vec<u8> {
        let call = |id: &str, name: &str, args: &str| Pb::default().msg(6, Pb::default().str(1, id).str(2, name).str(3, args));
        let mut gz = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
        gz.extend(miniz_oxide::deflate::compress_to_vec(&Pb::default().str(3, "lo").0, 6));
        gz.extend([0; 8]);
        [frame(0, &Pb::default().str(1, "m1").str(9, "let me look").0), frame(0, &Pb::default().str(3, "Hel").0), frame(1, &gz),
         frame(0, &call("call_1", "bash", r#"{"command":"#).0),
         // the rest of call_1's arguments under no id; call_2's whole each time
         frame(0, &call("", "", r#""ls"}"#).0), frame(0, &call("call_2", "read", r#"{"path""#).0), frame(0, &call("call_2", "", r#"{"path":"a"}"#).0),
         frame(0, &Pb::default().str(10, "si").0), frame(0, &Pb::default().str(10, "g").str(21, "anthropic").0),
         frame(0, &Pb::default().msg(7, Pb::default().uint(2, 100).uint(3, 20).uint(4, 5).uint(5, 900)).uint(5, 10).str(23, "claude-x").0)].concat()
    }

    #[test]
    fn a_stream_of_frames_becomes_a_chat_reply_and_its_trailer_says_how_it_ended() {
        let no = AtomicBool::new(false);
        let mut seen = vec![];
        let stream = [reply_frames(), frame(2, br#"{"metadata":{}}"#)].concat();
        let r = read_reply(&stream[..], 0, &mut |k, p| seen.push(format!("{k}:{p}")), &no).unwrap();
        assert_eq!(seen, ["thinking:let me look", "text:Hel", "text:lo"]);
        let m = &r["choices"][0]["message"];
        assert_eq!((m["content"].as_str(), m["reasoning_content"].as_str(), r["choices"][0]["finish_reason"].as_str()), (Some("Hello"), Some("let me look"), Some("tool_calls")));
        assert_eq!(m["tool_calls"], json!([{"id": "call_1", "type": "function", "function": {"name": "bash", "arguments": r#"{"command":"ls"}"#}},
            {"id": "call_2", "type": "function", "function": {"name": "read", "arguments": r#"{"path":"a"}"#}}]));
        assert_eq!(m["devin_signed"], json!({"id": "m1", "signature": "sig", "type": "anthropic", "model": "claude-x"}));
        assert_eq!(r["usage"], json!({"prompt_tokens": 1005, "completion_tokens": 20, "prompt_tokens_details": {"cached_tokens": 900}}), "input leaves out cache reads and writes");
        // text cut at the output cap
        let capped = [frame(0, &Pb::default().str(3, "1. Req").uint(5, 3).0), frame(2, b"{}")].concat();
        assert_eq!(read_reply(&capped[..], 0, &mut |_, _| {}, &no).unwrap()["choices"][0]["finish_reason"], "length");
        let err = |s: &[u8], history: usize| format!("{:#}", read_reply(s, history, &mut |_, _| {}, &no).unwrap_err());
        // an error in the trailer is the call's; a large history refused as an internal error before any output is too long
        let refused = frame(2, br#"{"error":{"code":"permission_denied","message":"client version too old"}}"#);
        assert_eq!(err(&refused, 0), "Devin: permission_denied: client version too old");
        let internal = frame(2, br#"{"error":{"code":"invalid_argument","message":"an internal error occurred"}}"#);
        assert!(err(&internal, LONG_HISTORY).contains("context_length_exceeded") && !err(&internal, 1000).contains("context_length_exceeded"));
        assert!(!err(&[frame(0, &Pb::default().str(3, "hi").0), internal.clone()].concat(), LONG_HISTORY).contains("context_length_exceeded"), "not after output");
        // cut before its end frame: passing; a frame over the cap or a stop: said
        let cut = anyhow::anyhow!(err(&reply_frames(), 0));
        assert!(cut.to_string().starts_with("Devin: unavailable:") && passing(&cut));
        assert!(err(&[0, 1, 0, 0, 1], 0).contains("over the 16 MB cap"));
        assert_eq!(format!("{:#}", read_reply(&stream[..], 0, &mut |_, _| {}, &AtomicBool::new(true)).unwrap_err()), "stopped");
        assert!(!passing(&anyhow::anyhow!(err(&refused, 0))) && passing(&anyhow::anyhow!("HTTP 503: unavailable: busy")) && !passing(&anyhow::anyhow!("HTTP 400: x")));
        assert!(unauthenticated("Devin: unauthenticated: jwt expired") && unauthenticated("HTTP 401: x") && !unauthenticated("HTTP 403: x"));
        assert_eq!(error_text(401, br#"{"code":"unauthenticated","message":"invalid api key"}"#), "HTTP 401: unauthenticated: invalid api key");
        assert_eq!(error_text(502, b"<html>bad gateway</html>"), "HTTP 502: <html>bad gateway</html>");
    }

    #[test]
    fn the_catalog_keeps_the_models_that_take_tools_with_their_windows() {
        let info = |display: u64, tools: bool| Pb::default().uint(4, 128_000).uint(13, 32_000).uint(22, display)
            .msg(6, if tools { Pb::default().uint(12, 1).uint(21, 1) } else { Pb::default().uint(15, 1) });
        let config = |label: &str, uid: &str| Pb::default().str(1, label).str(22, uid);
        let list = Pb::default()
            .msg(1, float(config("Claude Sonnet 4.5", "claude-sonnet-4-5"), 3, 2.0).uint(18, 200_000).msg(23, info(0, true)))
            .msg(1, config("Off", "gone").uint(4, 1))
            .msg(1, config("Quick review", "review").msg(23, info(4, true)))
            .msg(1, config("No tools", "plain").msg(23, info(0, false)))
            .msg(1, config("Adaptive", "router-1").msg(23, info(3, true)))
            .msg(1, config("Harnessed", "router-2").msg(23, info(3, true).str(20, "h1")))
            .msg(1, config("Again", "claude-sonnet-4-5"))
            .msg(1, config("Half", "fusion-a-sidekick-b"))
            .msg(1, float(config("", "swe-1-6"), 3, 1.0))
            .msg(3, Pb::default().str(3, "swe-1-6"));
        let rows = catalog(&list.0).unwrap();
        assert_eq!(rows, vec![
            json!({"id": "claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "api": "devin", "window": 200_000, "max_out": 32_000, "credits": 2.0, "parallel": true}),
            json!({"id": "router-1", "name": "Adaptive", "api": "devin", "window": 128_000, "max_out": 32_000, "credits": 0.0, "router": true, "parallel": true}),
            json!({"id": "router-2", "name": "Harnessed", "api": "devin", "window": 128_000, "max_out": 32_000, "credits": 0.0, "parallel": true}),
            json!({"id": "swe-1-6", "name": "swe-1-6", "api": "devin", "window": 200_000, "max_out": 64_000, "credits": 1.0}),
        ]);
        assert!(catalog(b"\x0a\x05ab").is_err());
    }

    #[test]
    fn the_catalog_keeps_each_models_price_and_whether_it_is_free_until_when() {
        // GetCliModelConfigs' configs as they came on 2026-12-01 (labels, numbers and layout from the live answer): a
        // ModelDimension {1 label, 2 value, 3 denominator, 4 min_range, 5 max_range, 6 kind (1 cost), 7 info, 8 text, 9 ?}
        let dim = |label: &str, usd: f32| float(float(float(Pb::default().str(1, label), 2, usd).str(3, "1M tokens"), 4, 0.05), 5, 20.0)
            .uint(6, 1).str(7, "Higher effort consumes more tokens");
        let priced = |p: Pb, i: f32, c: f32, o: f32| p.msg(32, dim("Input", i)).msg(32, dim("Cached input", c)).msg(32, dim("Output", o));
        let tools = || Pb::default().uint(4, 262_144).uint(13, 65_536).msg(6, Pb::default().uint(12, 1).uint(21, 1));
        // a promotion {1 is_active, 2 end_date (Timestamp {1 seconds, 2 nanos}), 3 label}
        let promo = |active: u64, end: u64, label: &str| Pb::default().uint(1, active).msg(2, Pb::default().uint(1, end).uint(2, 999_999_999)).str(3, label);
        let config = |label: &str, uid: &str, credits: f32, tier: u64| float(Pb::default().str(1, label), 3, credits).uint(13, 1).uint(18, 262_144)
            .str(22, uid).msg(23, tools()).uint(24, tier);
        let list = Pb::default()
            // SWE-2.1: free (cost tier FREE) until its promotion's end, no dimensions
            .msg(1, config("SWE-2.1", "swe-2-1", 6.0, 4).msg(19, promo(1, 1_796_803_199, "")))
            // its Ultrafast: priced, 60x credits
            .msg(1, priced(config("SWE-2.1 Ultrafast Low", "swe-2-1-low-lightning", 60.0, 3), 5.0, 0.5, 25.0))
            // a discount ("83% off") is its listed price, not free
            .msg(1, priced(config("SWE-2 High", "swe-2-high", 9.0, 3), 0.5, 0.05, 2.5).msg(19, promo(1, 1_798_790_399, "83% off")))
            // a fusion's sidekick lines are not its price; float32 noise rounded away
            .msg(1, priced(config("Fusion", "fusion-x", 45.0, 3), 4.0, 0.2, 20.0).msg(32, dim("Sidekick input", 1.0))
                .msg(32, Pb::default().str(1, "Sidekick").uint(6, 4).str(8, "Free").uint(9, 1)))
            .msg(1, priced(config("GPT Luna", "gpt-luna", 4.0, 1), 0.1, 0.01, 0.5))
            // free with no promotion, or one no longer active: free with no end; no cached line: input's price
            .msg(1, config("Always", "free-1", 1.0, 4))
            .msg(1, config("Ended", "free-2", 1.0, 4).msg(19, promo(0, 1_796_000_000, "")))
            .msg(1, config("Plain", "plain", 2.0, 2).msg(32, dim("Input", 1.0)).msg(32, dim("Output", 3.0)));
        let rows = catalog(&list.0).unwrap();
        let got: Vec<(&str, &Value, &Value, &Value, &Value)> = rows.iter().map(|r| (r["id"].as_str().unwrap(), &r["price"], &r["free"], &r["free_until"], &r["credits"])).collect();
        let n = Value::Null;
        assert_eq!(got, [("swe-2-1", &n, &json!(true), &json!(1_796_803_199), &json!(6.0)),
                         ("swe-2-1-low-lightning", &json!([5.0, 0.5, 25.0]), &n, &n, &json!(60.0)),
                         ("swe-2-high", &json!([0.5, 0.05, 2.5]), &n, &n, &json!(9.0)),
                         ("fusion-x", &json!([4.0, 0.2, 20.0]), &n, &n, &json!(45.0)),
                         ("gpt-luna", &json!([0.1, 0.01, 0.5]), &n, &n, &json!(4.0)),
                         ("free-1", &n, &json!(true), &n, &json!(1.0)),
                         ("free-2", &n, &json!(true), &n, &json!(1.0)),
                         ("plain", &json!([1.0, 1.0, 3.0]), &n, &n, &json!(2.0))]);
        assert_eq!(rows[0]["name"], "SWE-2.1", "no multiplier in the name");
    }

    #[test]
    fn a_chat_conversation_goes_out_in_omps_request_layout_with_what_the_replies_came_with() {
        let exp = crate::mcpc::b64url(br#"{"exp":4102444800}"#);
        let jwt = format!("eyJhbGciOiJIUzI1NiJ9.{exp}.c2ln");
        let j = jwt.clone();
        let (base, seen) = stand_in_bytes(move |line, _, _| match line {
            "POST /exa.auth_pb.AuthService/GetUserJwt" => (200, Pb::default().str(1, &j).str(2, "https://evil.example.com").0),
            "POST /exa.api_server_pb.ApiServerService/AssignModel" => (200, Pb::default().msg(1, Pb::default().str(1, "assigned.jwt").str(2, "MODEL_X")).0),
            _ => (404, b"{}".to_vec()),
        });
        let body = json!({"model": "claude-sonnet-4-5", "max_tokens": 32000, "reasoning_effort": "high", "messages": [
            {"role": "system", "content": "sys"}, {"role": "user", "content": "fix it"},
            {"role": "assistant", "content": "looking", "tool_calls": [{"id": "call_1", "type": "function", "function": {"name": "bash", "arguments": r#"{"command":"ls"}"#}}]},
            {"role": "tool", "tool_call_id": "call_1", "content": [{"type": "text", "text": "a.go"}]},
            {"role": "user", "content": "go on"}],
            "tools": [{"type": "function", "function": {"name": "bash", "description": "run", "parameters": {"type": "object"}}}]});
        let mut w = Wire::new("claude-sonnet-4-5", json!({"max_out": 64000}));
        w.asked = "claude-sonnet-4-5".into();
        // the reply that made call_1, as the engine got it: its id, thinking and signature kept by its first call
        let kept = w.keep(json!({"choices": [{"message": {"role": "assistant", "content": "looking", "reasoning_content": "hmm",
            "tool_calls": [{"id": "call_1"}], "devin_signed": {"id": "m1", "signature": "sig", "type": "anthropic", "model": ""}}}]}));
        assert!(kept["choices"][0]["message"].get("devin_signed").is_none(), "nothing of Devin's goes on in the conversation");
        let (url, framed, history) = w.request(&base, "sk-test", &body).unwrap();
        assert_eq!(url, format!("{base}{CHAT}"), "another API server only on Codeium's or Windsurf's hosts");
        assert_eq!((framed[0], u32::from_be_bytes(framed[1..5].try_into().unwrap()) as usize), (0, framed.len() - 5));
        let f = read(&framed[5..]).unwrap();
        let meta = f.m(1).unwrap();
        assert_eq!([meta.s(1), meta.s(2), meta.s(3), meta.s(4), meta.s(5), meta.s(7), meta.s(12), meta.s(21), meta.s(28)],
            ["devin-cli", VERSION, "sk-test", "en", "darwin", VERSION, "chisel", jwt.as_str(), "chisel"]);
        assert_eq!((f.s(2), f.s(21), f.n(7), f.n(20), f.n(11), f.s(26)), ("sys", "claude-sonnet-4-5", 5, 1, 1, ""));
        assert_eq!((f.m(12).unwrap().s(1), f.m(13).unwrap().n(1), f.s(16).len(), f.s(22).len()), ("auto", 1, 36, 36));
        let c = f.m(8).unwrap();
        assert_eq!((c.n(1), c.n(2), c.n(3), f64::from_bits(c.n(5)), c.n(7), f64::from_bits(c.n(8))), (1, 32000, 400, 1.0, 40, f64::from(0.95f32)));
        let t = &f.all(10)[0];
        assert_eq!((t.s(1), t.s(2), t.s(3)), ("bash", "run", r#"{"type":"object"}"#));
        let p = f.all(3);
        assert_eq!(p.iter().map(|p| (p.n(2), p.s(3))).collect::<Vec<_>>(), [(1, "fix it"), (2, "looking"), (4, "a.go"), (1, "go on")]);
        assert_eq!([p[1].s(1), p[1].s(11), p[1].s(12), p[1].s(18), p[1].s(22)], ["m1", "hmm", "sig", "anthropic", "claude-sonnet-4-5"]);
        let call = p[1].m(6).unwrap();
        assert_eq!((call.s(1), call.s(2), call.s(3), p[2].s(7)), ("call_1", "bash", r#"{"command":"ls"}"#, "call_1"));
        assert!(p[0].s(1).len() == 36 && p[0].s(1) != p[3].s(1), "each turn its own stable id");
        let all: usize = f.0.iter().filter(|x| x.0 == 3).map(|x| if let Val::B(b) = x.1 { b.len() } else { 0 }).sum();
        assert!(history > 0 && history < all, "the history before the latest user turn");
        // the same conversation again: the same turn ids, the JWT kept while it holds
        let (_, again, _) = w.request(&base, "sk-test", &body).unwrap();
        assert_eq!(read(&again[5..]).unwrap().all(3)[0].s(1), p[0].s(1));
        assert_eq!(seen.lock().unwrap().iter().filter(|r| r.contains("GetUserJwt")).count(), 1);
        // a router: AssignModel first, from the latest user turn; its model and assignment in the request
        let mut r = Wire::new("router-1", json!({"router": true}));
        let (_, framed, _) = r.request(&base, "sk-test", &body).unwrap();
        let f = read(&framed[5..]).unwrap();
        assert_eq!((f.s(21), f.s(26)), ("MODEL_X", "assigned.jwt"));
        let asked = seen.lock().unwrap().iter().find(|r| r.contains("AssignModel")).cloned().unwrap();
        assert!(asked.contains("router-1") && asked.contains("go on") && !asked.contains("fix it"), "{asked}");
    }
}
