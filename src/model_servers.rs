//! User-added OpenAI-compatible servers. One private record per exact base URL, shared by the desktop and /model.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::{BTreeMap, HashSet}, path::{Path, PathBuf}, time::Duration};

const PREFIX: &str = "TAZUNA_MODEL_SERVER_";
const EFFORT_FIELD: &str = "reasoning_effort_levels";
const EFFORTS: [&str; 9] = ["none", "off", "on", "minimal", "low", "medium", "high", "xhigh", "max"];
pub(crate) const DEFAULT_EFFORT: &str = "default";
pub(crate) const NO_EFFORTS: &str = "This model uses the server default. If it supports effort levels but does not advertise them, set a fallback under Add model server… → Edit → Advanced.";

#[derive(Deserialize, Serialize)]
pub(crate) struct Server {
    pub name: String,
    pub url: String,
    pub key: String,
    pub models: Vec<String>,
    #[serde(default)]
    efforts: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    model_efforts: BTreeMap<String, Vec<String>>,
}

/// Accept a root URL or an explicit API path (including reverse proxies). Never accept credentials in the URL.
fn base_url(input: &str) -> Result<String> {
    let invalid = || anyhow::anyhow!("Enter an http:// or https:// model server URL, without credentials, a query or a fragment.");
    let input = input.trim();
    if input.len() > 2048 || input.contains(['@', '?', '#', '\\']) || input.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid());
    }
    let u: ureq::http::Uri = input.parse().map_err(|_| invalid())?;
    let scheme = u.scheme_str().filter(|s| matches!(*s, "http" | "https")).ok_or_else(invalid)?;
    let a = u.authority().ok_or_else(invalid)?;
    let h = a.host();
    let valid_host = if let Some(h) = h.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        h.parse::<std::net::Ipv6Addr>().is_ok()
    } else {
        !h.is_empty() && h.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
    };
    if !valid_host || (a.as_str() != h && a.port_u16().is_none_or(|p| p == 0)) {
        return Err(invalid());
    }
    let path = u.path().trim_end_matches('/');
    let path = if path.is_empty() { "/v1" } else { path };
    Ok(format!("{scheme}://{}{path}", a.as_str().to_ascii_lowercase()))
}

pub(crate) fn is_key(var: &str) -> bool {
    var.strip_prefix(PREFIX).is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b)))
}

pub(crate) fn key_var(url: &str) -> String {
    let hash = ring::digest::digest(&ring::digest::SHA256, url.as_bytes());
    format!("{PREFIX}{}", hash.as_ref().iter().map(|b| format!("{b:02X}")).collect::<String>())
}

fn folder(base: &Path) -> PathBuf {
    base.join("model-servers")
}

fn record(base: &Path, var: &str) -> PathBuf {
    folder(base).join(format!("{var}.json"))
}

fn load(base: &Path, var: &str) -> Option<Server> {
    if !is_key(var) {
        return None;
    }
    let s: Server = serde_json::from_slice(&std::fs::read(record(base, var)).ok()?).ok()?;
    (base_url(&s.url).as_deref().ok() == Some(s.url.as_str()) && key_var(&s.url) == var).then_some(s)
}

pub(crate) fn get(var: &str) -> Option<Server> {
    load(&crate::labels::dir().ok()?, var)
}

impl Server {
    /// The server as pickers, receipts and the usage page name it: "This Mac (127.0.0.1:8080)", its name and where it is
    /// (the address without its scheme or API path; the whole URL is in the desktop picker's tooltip). It read
    /// "This Mac · http://127.0.0.1:8080/v1": no middle dots (the user, 2026-12-08).
    pub(crate) fn label(&self) -> String {
        let at = self.url.split_once("://").map_or(self.url.as_str(), |(_, rest)| rest).split('/').next().unwrap_or_default();
        if at.is_empty() || at.eq_ignore_ascii_case(&self.name) { self.name.clone() } else { format!("{} ({at})", self.name) }
    }

    fn levels(&self, model: &str) -> &[String] {
        self.model_efforts.get(model).unwrap_or(&self.efforts)
    }

    pub(crate) fn effort_choices(&self, model: &str) -> Vec<String> {
        std::iter::once(DEFAULT_EFFORT.to_string()).chain(self.levels(model).iter().cloned()).collect()
    }

    pub(crate) fn sends_effort(&self, model: &str, effort: &str) -> bool {
        self.levels(model).iter().any(|e| e == effort)
    }

    pub(crate) fn check_effort(&self, model: &str, effort: &str) -> Result<()> {
        if effort.is_empty() || effort == DEFAULT_EFFORT || self.sends_effort(model, effort) {
            return Ok(());
        }
        if self.levels(model).is_empty() {
            bail!("{NO_EFFORTS}");
        }
        bail!("{model} on {} takes {}.", self.name, self.effort_choices(model).join(", "));
    }
}

pub(crate) fn at(url: &str) -> Option<Server> {
    let url = url.trim_end_matches('/');
    get(&key_var(url)).filter(|s| s.url == url)
}

pub(crate) fn saved(base: &Path) -> Vec<Server> {
    let mut servers: Vec<_> = std::fs::read_dir(folder(base)).into_iter().flatten().flatten()
        .filter_map(|e| load(base, e.file_name().to_str()?.strip_suffix(".json")?)).collect();
    servers.sort_by(|a, b| a.name.cmp(&b.name).then(a.url.cmp(&b.url)));
    servers
}

pub(crate) fn summaries(base: &Path) -> Vec<Value> {
    saved(base).iter().map(|s| json!({"name": s.name, "url": s.url, "count": s.models.len(), "has_key": !s.key.is_empty(), "efforts": s.efforts})).collect()
}

/// Advertised values are wire values, so only manual input is trimmed or folded to lowercase.
pub(crate) fn parse_efforts(value: &Value, manual: bool) -> Option<Vec<String>> {
    let mut picked = [false; EFFORTS.len()];
    for v in value.as_array()? {
        let e = v.as_str()?;
        let i = EFFORTS.iter().position(|l| if manual { l.eq_ignore_ascii_case(e.trim()) } else { *l == e })?;
        picked[i] = true;
    }
    Some(EFFORTS.iter().zip(picked).filter(|(_, yes)| *yes).map(|(e, _)| e.to_string()).collect())
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 512 && !id.chars().any(|c| c.is_control() || c.is_whitespace()) && !id.starts_with("--")
}

/// The user expressly chose this URL. Do not use a proxy or follow a redirect to a different destination.
pub(crate) fn http(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().proxy(None).max_redirects(0).timeout_connect(Some(Duration::from_secs(4)))
        .timeout_global(Some(timeout)).http_status_as_error(false).build().into()
}

/// The server's model list, as `GET /models` answers it.
fn list(url: &str, key: &str, timeout: Duration) -> Result<Value> {
    let http = http(timeout);
    let mut req = http.get(format!("{url}/models"));
    if !key.is_empty() {
        req = req.header("Authorization", format!("Bearer {key}"));
    }
    let mut r = req.call().map_err(|_| anyhow::anyhow!("Could not reach {url}. Check that the server is running and reachable, or enter a model ID manually."))?;
    if matches!(r.status().as_u16(), 401 | 403) {
        bail!("The server did not accept the API key (HTTP {}). Check the key and try again.", r.status().as_u16());
    }
    if !r.status().is_success() {
        bail!("The model list returned HTTP {}. Check the API base URL or enter a model ID manually.", r.status().as_u16());
    }
    let text = r.body_mut().with_config().limit(1 << 20).read_to_string().unwrap_or_default();
    serde_json::from_str(&text).ok().filter(|l: &Value| l["data"].is_array())
        .context("The server did not return an OpenAI-compatible model list. Enter a model ID manually.")
}

/// The context `model` runs with on the server, as its list says now (models.rs `listed_window`); None: it lists none.
/// The server's start decides it, so each session reads it and the saved record keeps none. Err: no list to read it from.
pub(crate) fn window(url: &str, key: &str, model: &str) -> Result<Option<(u64, bool)>> {
    let list = list(url, key, Duration::from_secs(2))?;
    Ok(list["data"].as_array().into_iter().flatten().find(|m| m["id"] == model).and_then(crate::models::listed_window))
}

fn discover(url: &str, key: &str) -> Result<(Vec<String>, BTreeMap<String, Vec<String>>)> {
    let list = list(url, key, Duration::from_secs(5))?;
    let mut seen = HashSet::new();
    let mut models = Vec::new();
    let mut model_efforts = BTreeMap::new();
    for m in list["data"].as_array().into_iter().flatten() {
        let Some(id) = m["id"].as_str().filter(|id| valid_id(id) && seen.insert(*id)) else { continue };
        models.push(id.to_string());
        // Surplus Intelligence names them under `reasoning.supported_efforts` instead (2026-12-16).
        let advertised = if m[EFFORT_FIELD].is_null() { &m["reasoning"]["supported_efforts"] } else { &m[EFFORT_FIELD] };
        if let Some(levels) = parse_efforts(advertised, false) {
            model_efforts.insert(id.to_string(), levels);
        }
        if models.len() == 300 { break; }
    }
    if models.is_empty() {
        bail!("The server did not list any models. Enter a model ID manually.");
    }
    Ok((models, model_efforts))
}

/// Add or replace an endpoint. Leave `model` out to keep the saved list, or pass an empty string to refresh it.
/// A failed probe leaves the record untouched. Supplying an ID bypasses /models.
pub(crate) fn save(base: &Path, cmd: &Value) -> Result<usize> {
    let text = |field| cmd[field].as_str().unwrap_or_default().trim();
    let name = text("name");
    if name.is_empty() || name.len() > 120 || name.chars().any(char::is_control) {
        bail!("Give the model server a name (up to 120 characters, on one line).");
    }
    let url = base_url(text("url"))?;
    let var = key_var(&url);
    let prev = load(base, &var);
    // An existing key stays on this exact endpoint unless the user explicitly replaces or clears it.
    let key = match cmd["key"].as_str() {
        Some(k) => k.trim().to_string(),
        None => prev.as_ref().map(|s| s.key.clone()).unwrap_or_default(),
    };
    if key.len() > 8192 || key.bytes().any(|b| !(33..=126).contains(&b)) {
        bail!("The API key must be a single token without spaces.");
    }
    let efforts = match cmd.get("efforts") {
        Some(v) => parse_efforts(v, true).with_context(|| format!("Effort levels must be drawn from: {}. Leave the fallback blank to use automatic detection only.", EFFORTS.join(", ")))?,
        None => prev.as_ref().map(|s| s.efforts.clone()).unwrap_or_default(),
    };
    let (models, model_efforts) = match (cmd.get("model"), prev) {
        (None, Some(s)) => (s.models, s.model_efforts),
        (None, None) => discover(&url, &key)?,
        (Some(v), _) => match v.as_str().map(str::trim) {
            Some("") => discover(&url, &key)?,
            Some(id) if valid_id(id) => (vec![id.to_string()], BTreeMap::new()),
            _ => bail!("Enter one model ID without spaces, as the server expects it."),
        },
    };
    let s = Server { name: name.into(), url, key, models, efforts, model_efforts };
    crate::mcpc::write_private(&record(base, &var), &serde_json::to_value(&s)?).context("Could not save the model server")?;
    Ok(s.models.len())
}

pub(crate) fn remove(base: &Path, url: &str) -> Result<()> {
    let var = key_var(&base_url(url)?);
    std::fs::remove_file(record(base, &var)).context("Could not remove the saved model server")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{BufRead, BufReader, Write}, net::TcpListener};

    fn home() -> PathBuf {
        let id = u64::from_ne_bytes(crate::platform::random());
        std::env::temp_dir().join(format!("tazuna-model-servers-{}-{id}", std::process::id()))
    }

    fn mock(status: &str, headers: &str, body: &str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/proxy/v1", listener.local_addr().unwrap());
        let reply = format!("HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let request = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut request = String::new();
            for line in BufReader::new(&stream).lines().map_while(Result::ok).take_while(|s| !s.is_empty()) {
                request.push_str(&line);
                request.push('\n');
            }
            stream.write_all(reply.as_bytes()).unwrap();
            request
        });
        (url, request)
    }

    #[test]
    fn model_server_accepts_loopback_lan_and_proxy_urls() {
        for (input, want) in [(" http://127.0.0.1:8080/ ", "http://127.0.0.1:8080/v1"),
            ("http://GPU-Box.lan:1234/v1/", "http://gpu-box.lan:1234/v1"), ("http://[::1]:11434", "http://[::1]:11434/v1"),
            ("http://[fd00::1]/", "http://[fd00::1]/v1"), ("https://box.example/inference/openai/v1", "https://box.example/inference/openai/v1")] {
            assert_eq!(base_url(input).unwrap(), want);
        }
        for url in ["localhost:8080", "", "file:///tmp/x", "http:///v1", "http://user:secret@pc/v1", "http://pc/v1?secret=abc",
            "http://pc/v1#bad", "http://p c/v1", "http://pc\\evil", "http://pc:99999", "http://pc:0", "http://pc:", "http://pc:nope", "http://pc%20evil"] {
            let error = base_url(url).unwrap_err().to_string();
            assert!(!error.contains("secret"), "{url}");
        }
    }

    #[test]
    fn model_server_discovery_saves_and_labels_all_unique_models_without_exposing_keys() {
        let (url, request) = mock("200 OK", "", r#"{"data":[{"id":"gpt-oss:20b"},{"id":"gpt-oss:20b"},{"id":"alt/model"},{"id":""},{"id":" bad"},{}]}"#);
        let base = home();
        assert_eq!(save(&base, &json!({"name":"PC", "url": url, "key":"key-for-pc"})).unwrap(), 2);
        let req = request.join().unwrap().to_lowercase();
        assert!(req.starts_with("get /proxy/v1/models http/1.1\n") && req.contains("authorization: bearer key-for-pc\n"), "{req}");
        let var = key_var(&url);
        assert_eq!(load(&base, &var).unwrap().models, ["gpt-oss:20b", "alt/model"]);
        assert_eq!(summaries(&base), vec![json!({"name":"PC", "url":url, "count":2, "has_key":true, "efforts":[]})]);
        // its name and where it is, no scheme, path or middle dot: "PC (127.0.0.1:port)"
        let at = url.split_once("://").unwrap().1.split('/').next().unwrap().to_string();
        assert_eq!(load(&base, &var).unwrap().label(), format!("PC ({at})"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(record(&base, &var)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// The context size as servers list it: vLLM's and llama.cpp's fields, what the server was started with before the
    /// model's most; none listed or another model is an answer, no list is not.
    #[test]
    fn model_server_says_its_context_size() {
        for (body, want) in [
            (r#"{"data":[{"id":"other","context_length":8192},{"id":"nano","meta":{"n_ctx":65536},"context_length":65536}]}"#, Some((65_536, false))),
            (r#"{"data":[{"id":"nano","meta":{"n_ctx":32768,"n_ctx_train":262144},"context_length":262144}]}"#, Some((32_768, false))),
            (r#"{"data":[{"id":"nano","max_model_len":16384}]}"#, Some((16_384, false))),
            (r#"{"data":[{"id":"nano","meta":{"n_ctx_train":262144}}]}"#, None),
            (r#"{"data":[{"id":"nano","meta":null}]}"#, None),
            (r#"{"data":[{"id":"other","context_length":8192}]}"#, None),
        ] {
            let (url, request) = mock("200 OK", "", body);
            assert_eq!(window(&url, "key-for-pc", "nano").unwrap(), want, "{body}");
            let req = request.join().unwrap().to_lowercase();
            assert!(req.starts_with("get /proxy/v1/models http/1.1\n") && req.contains("authorization: bearer key-for-pc\n"), "{req}");
        }
        for (status, body) in [("503 Service Unavailable", r#"{"error":"Loading model"}"#), ("401 Unauthorized", ""), ("404 Not Found", ""), ("200 OK", "<html>"), ("200 OK", "{}")] {
            let (url, request) = mock(status, "", body);
            assert!(window(&url, "", "nano").is_err(), "{status} {body}");
            assert!(!request.join().unwrap().to_lowercase().contains("authorization:"));
        }
        assert!(window("http://127.0.0.1:1/v1", "", "nano").is_err(), "a server that is off");
        // one that takes the connection and never answers holds a session's start for two seconds, no longer
        let hangs = TcpListener::bind("127.0.0.1:0").unwrap();
        let began = std::time::Instant::now();
        assert!(window(&format!("http://{}/v1", hangs.local_addr().unwrap()), "", "nano").is_err());
        assert!(began.elapsed() < Duration::from_secs(4), "{:?}", began.elapsed());
    }

    #[test]
    fn model_server_errors_leave_the_old_record_alone_and_allow_manual_entry() {
        let base = home();
        for (status, headers, body, want) in [("401 Unauthorized", "", "", "did not accept the API key"),
            ("404 Not Found", "", "", "HTTP 404"), ("200 OK", "", "<html>", "OpenAI-compatible model list"),
            ("200 OK", "", "{\"data\":[]}", "did not list any models"),
            ("307 Temporary Redirect", "Location: http://127.0.0.1:1/\r\n", "", "HTTP 307")] {
            let (url, request) = mock(status, headers, body);
            let var = key_var(&url);
            save(&base, &json!({"name":"Box", "url":url, "model":"one", "key":"keep-this"})).unwrap();
            let e = save(&base, &json!({"name":"Changed", "url":url, "key":"not-accepted", "model":"", "efforts":["low"]})).unwrap_err().to_string();
            assert!(e.contains(want) && !e.contains("not-accepted"), "{e}");
            let old = load(&base, &var).unwrap();
            assert_eq!((old.name.as_str(), old.key.as_str(), old.models.as_slice()), ("Box", "keep-this", &["one".to_string()][..]));
            assert_eq!(old.effort_choices("one"), ["default"]);
            let req = request.join().unwrap();
            assert!(req.starts_with("GET /proxy/v1/models "), "{req}");
        }
        let (url, request) = mock("200 OK", "", r#"{"data":[{"id":"one"}]}"#);
        assert_eq!(save(&base, &json!({"name":"No key", "url":url})).unwrap(), 1);
        assert!(!request.join().unwrap().to_lowercase().contains("authorization:"));
        assert!(save(&base, &json!({"name":"", "url":url, "model":"ok"})).is_err());
        assert!(save(&base, &json!({"name":"Box", "url":url, "model":"has spaces"})).is_err());
        assert!(save(&base, &json!({"name":"Box", "url":url, "model":"ok", "key":"x\r\ny"})).is_err());
        assert!(save(&base, &json!({"name":"No key", "url":url, "model":""})).unwrap_err().to_string().contains("Could not reach"));
        assert_eq!(load(&base, &key_var(&url)).unwrap().models, ["one"], "offline refresh keeps the saved models");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn model_server_effort_fallback_preserves_legacy_settings_and_the_model_list() {
        let base = home();
        let url = crate::models::OMNIROUTE;
        let var = key_var(url);
        let model = "claude-local-high";
        // Older records have no capabilities. They still load, and Default sends no override.
        crate::mcpc::write_private(&record(&base, &var), &json!({"name":"Box", "url":url, "key":"keep", "models":[model,"other"]})).unwrap();
        let server = || load(&base, &var).unwrap();
        assert_eq!(server().effort_choices(model), ["default"]);
        assert!(server().check_effort(model, "high").unwrap_err().to_string().contains("server default"));
        assert!(server().check_effort(model, "").is_ok());

        // No model ID means no discovery, even when the server is unreachable or has no /models endpoint.
        assert_eq!(save(&base, &json!({"name":"Box", "url":url, "efforts":["High", " none ", "low", "high"]})).unwrap(), 2);
        let configured = ["default", "none", "low", "high"];
        assert_eq!(server().effort_choices(model), configured);
        assert_eq!(server().key, "keep");
        assert_eq!(summaries(&base)[0]["efforts"], json!(["none", "low", "high"]));
        for e in configured { assert!(server().check_effort(model, e).is_ok(), "{e}"); }
        assert!(server().check_effort(model, "medium").unwrap_err().to_string().contains("default, none, low, high"));
        for invalid in [json!(["maximum"]), json!(["default"]), json!(["low", ""]), json!([1]), json!("low")] {
            assert!(save(&base, &json!({"name":"Changed", "url":url, "efforts":invalid})).unwrap_err().to_string().contains("Effort levels"));
            assert_eq!(server().effort_choices(model), configured);
            assert_eq!(server().name, "Box");
        }
        save(&base, &json!({"name":"Renamed", "url":url})).unwrap();
        assert_eq!(server().effort_choices(model), configured, "older clients do not clear the setting");

        let rows: Vec<_> = crate::models::catalog(&base.join("routes.json"), |_| false, &crate::models::KeyModels::new(), 0)
            .into_iter().filter(|c| c.route.as_ref().is_some_and(|r| r.1 == var)).collect();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|c| c.efforts == configured && c.efforts[crate::models::start_effort(c, "", "")] == "default"));
        let c = rows.iter().find(|c| c.model == model).unwrap();
        assert_eq!(crate::models::resolve(c, "low"), model, "a saved ID is exact even on the OmniRoute URL");
        let mut live = crate::live::Live::new("claude-sonnet-5-5", "medium").unwrap();
        let (choices, _) = crate::app_models(&rows, &live, true);
        assert!(choices.iter().all(|r| r["efforts"] == json!(configured) && r["effort"] == "default"));
        let mut session = crate::Session::new("", "medium");
        crate::app_pick_model(&mut live, &mut session, c, &json!({"effort":"unsupported"})).unwrap();
        assert_eq!((live.model.as_str(), live.effort.as_str()), (model, "default"));

        save(&base, &json!({"name":"Box", "url":url, "efforts":[]})).unwrap();
        assert_eq!(server().effort_choices(model), ["default"]);
        assert_eq!(server().models, [model, "other"]);
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn model_server_detects_effort_per_endpoint_and_id_and_refresh_replaces_it() {
        use std::sync::{Arc, Mutex};
        let list = Arc::new(Mutex::new(json!({"data":[
            {"id":"qwen", "reasoning_effort_levels":["xhigh", "none", "high", "low", "low"]},
            {"id":"qwen", "reasoning_effort_levels":["max"]},
            {"id":"toggle", "reasoning_effort_levels":["on", "off"]},
            {"id":"plain", "reasoning_effort_levels":[]},
            {"id":"legacy"},
            {"id":"bad", "reasoning_effort_levels":["high", "surprise"]},
            {"id":"wrong-type", "reasoning_effort_levels":"high"},
            {"id":"surplus", "reasoning":{"supported_efforts":["max", "xhigh", "high"], "default_effort":"high"}},
            {"id":"both", "reasoning_effort_levels":["low"], "reasoning":{"supported_efforts":["max"]}},
            {"id":"no-levels", "reasoning":{"mandatory":true}},
        ]})));
        let reply = list.clone();
        let (root, seen) = crate::oauth::tests::stand_in(move |_, _, _| (200, reply.lock().unwrap().to_string()));
        let url = format!("{root}/v1");
        let var = key_var(&url);
        let base = home();
        assert_eq!(save(&base, &json!({"name":"Local", "url":url, "efforts":["medium"]})).unwrap(), 9);
        let server = || load(&base, &var).unwrap();
        let qwen = ["default", "none", "low", "high", "xhigh"];
        assert_eq!(server().effort_choices("qwen"), qwen);
        assert_eq!(server().effort_choices("toggle"), ["default", "off", "on"]);
        assert_eq!(server().effort_choices("plain"), ["default"], "an explicit empty list also wins over the fallback");
        for id in ["legacy", "bad", "wrong-type", "no-levels"] { assert_eq!(server().effort_choices(id), ["default", "medium"], "{id}"); }
        assert_eq!(server().effort_choices("surplus"), ["default", "high", "xhigh", "max"]);
        assert_eq!(server().effort_choices("both"), ["default", "low"], "the standard field wins");
        assert!(server().check_effort("qwen", "medium").is_err());
        assert!(server().check_effort("toggle", "off").is_ok());
        assert!(!server().sends_effort("qwen", "default"));
        save(&base, &json!({"name":"Renamed", "url":url})).unwrap();
        assert_eq!(server().effort_choices("qwen"), qwen);
        assert_eq!(seen.lock().unwrap().len(), 1, "editing without Refresh keeps discovery data offline");

        let other = "http://127.0.0.1:1/v1";
        save(&base, &json!({"name":"Other", "url":other, "model":"qwen", "efforts":["high"]})).unwrap();
        let rows = crate::models::catalog(&base.join("routes.json"), |_| false, &crate::models::KeyModels::new(), 0);
        let a = rows.iter().find(|c| c.model == "qwen" && c.route.as_ref().is_some_and(|r| r.1 == var)).unwrap();
        let b = rows.iter().find(|c| c.model == "qwen" && c.route.as_ref().is_some_and(|r| r.0 == other)).unwrap();
        assert_eq!(a.efforts, qwen);
        assert_eq!(b.efforts, ["default", "high"]);
        let mut live = crate::live::Live::new("qwen", "high").unwrap();
        live.provider = Some((url.clone(), var.clone()));
        let (choices, _) = crate::app_models(&[a.clone(), b.clone()], &live, true);
        assert_eq!(choices[0]["effort"], "high");
        assert_eq!(choices[1]["effort"], "default", "same model id is not the same destination");

        *list.lock().unwrap() = json!({"data":[{"id":"qwen", "reasoning_effort_levels":["low"]}]});
        save(&base, &json!({"name":"Local", "url":url, "model":""})).unwrap();
        assert_eq!(server().effort_choices("qwen"), ["default", "low"]);
        assert!(!server().sends_effort("qwen", "high"));
        assert_eq!(server().models, ["qwen"]);
        assert!(!server().model_efforts.contains_key("toggle"));
        save(&base, &json!({"name":"Local", "url":url, "model":"qwen"})).unwrap();
        assert_eq!(server().effort_choices("qwen"), ["default", "medium"], "manual IDs skip discovery");
        assert_eq!(seen.lock().unwrap().len(), 2);
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn model_server_can_be_reconfigured_or_removed_without_merging_duplicate_ids() {
        let base = home();
        let a = "http://127.0.0.1:1/v1";
        let b = "http://192.168.0.2:1/v1";
        let var = key_var(a);
        save(&base, &json!({"name":"Same name", "url":a, "model":"qwen", "key":"k"})).unwrap();
        save(&base, &json!({"name":"Same name", "url":b, "model":"qwen"})).unwrap();
        let choices = || crate::models::catalog(&base.join("routes.json"), |_| false, &crate::models::KeyModels::new(), 0)
            .into_iter().filter(|c| c.model == "qwen" && c.route.as_ref().is_some_and(|r| is_key(&r.1))).collect::<Vec<_>>();
        let rows = choices();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|c| c.state == crate::models::State::Ready));
        assert_ne!(crate::models::provider_of(&rows[0]), crate::models::provider_of(&rows[1]));
        for url in [a, b] {
            let cmd = json!({"model":"qwen", "url":url, "key_env":key_var(url)});
            assert_eq!(crate::app_model_choice(&rows, &cmd).unwrap().route.as_ref().unwrap().0, url);
        }
        assert!(crate::model_route("qwen", false, || Ok(rows.clone())).unwrap_err().to_string().contains("more than one endpoint"));
        assert!(crate::start_pick(&rows, &[], 0).is_none(), "a saved server is not a default");
        save(&base, &json!({"name":"New name", "url":a, "model":"qwen"})).unwrap();
        assert_eq!(load(&base, &var).unwrap().key, "k");
        save(&base, &json!({"name":"New name", "url":a, "model":"qwen", "key":""})).unwrap();
        assert_eq!(load(&base, &var).unwrap().key, "");
        remove(&base, "http://127.0.0.1:1/").unwrap();
        assert!(load(&base, &var).is_none());
        assert!(remove(&base, a).is_err());
        assert_eq!(choices().len(), 1);
        std::fs::remove_dir_all(&base).unwrap();
    }
}
