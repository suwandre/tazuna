//! Antseed's route preview, only when browsing a model's sellers. The gateway, not /v1/models, knows what a good
//! answer is expected to cost on this key (including waiting and failures). Never use that score as a billed price.

use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// The eligible sellers' estimates by the exact id the picker pins, not by display name or rank. Keep full precision
/// for sorting. An absent price is not zero, and an unavailable preview must not prevent picking a seller.
fn estimates(preview: &Value, model: &str) -> Value {
    let mut costs = serde_json::Map::new();
    if preview["model"] == model {
        for c in preview["candidates"].as_array().into_iter().flatten().filter(|c| c["eligible"] == true) {
            let Some(id) = c["peerId"].as_str().filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())) else { continue };
            if let Some(cost) = c["selection"]["expectedCostUsd"].as_f64().filter(|v| v.is_finite() && *v >= 0.0) {
                costs.insert(format!("{id}@{model}"), Value::from(cost));
            }
        }
    }
    Value::Object(costs)
}

/// The console accepts a gateway key through its API-key sign-in, NOT as an admin bearer token. A fresh key-only
/// session for this lookup, no redirects and no cookies from the browser. Log it out even on a failed preview. Neither
/// the key, cookies, policy nor the response body goes to the UI, a recording, or the model cache.
fn preview(url: &str, key: &str, model: &str) -> Option<Value> {
    let api = format!("{}/console/api", url.strip_suffix("/v1")?);
    let http: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(Duration::from_secs(5))).build().into();
    let post = |path: &str| http.post(format!("{api}/auth/{path}")).header("x-antseed-console", "1").header("Content-Type", "application/json");
    let login = post("api-key").send(json!({"key": key.trim()}).to_string()).ok()?;
    if !login.status().is_success() { return None; }
    let cookie = login.headers().get_all("set-cookie").iter().filter_map(|h| h.to_str().ok()?.split(';').next())
        .find(|s| s.strip_prefix("antseed_console=").is_some_and(|v| !v.is_empty()))?.to_owned();
    drop(login);
    let result = (|| {
        let mut r = http.get(format!("{api}/route-preview")).query("model", model).header("Cookie", &cookie).call().ok()?;
        if !r.status().is_success() { return None; }
        let body = r.body_mut().with_config().limit(2 << 20).read_to_string().ok()?;
        Some(estimates(&serde_json::from_str(&body).ok()?, model))
    })();
    let _ = post("logout").header("Cookie", &cookie).send("{}");
    result
}

/// Off the screen thread. Reopening the menu should not sign in again each time (the gateway limits sign-ins).
/// Keep only recent scores, scoped to this process, gateway, key and model. No lookup of a URL supplied by the UI.
pub(crate) fn costs(url: &str, model: &str) -> Value {
    use std::hash::{Hash, Hasher};
    use std::sync::Mutex;
    static RECENT: Mutex<Vec<(u64, Instant, Value)>> = Mutex::new(Vec::new());
    if url != super::antseed_url() || model.is_empty() { return Value::Null; }
    let Some(key) = super::key("ANTSEED_API_KEY") else { return Value::Null };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (url, &key, model).hash(&mut h);
    let id = h.finish();
    let Ok(mut recent) = RECENT.lock() else { return Value::Null };
    recent.retain(|(_, at, _)| at.elapsed().as_secs() < 60);
    if let Some((_, _, costs)) = recent.iter().find(|(k, ..)| *k == id) { return costs.clone(); }
    let costs = preview(url, &key, model).unwrap_or_default();
    if recent.len() >= 8 { recent.remove(0); }
    recent.push((id, Instant::now(), costs.clone()));
    costs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_only_match_the_requested_model_and_eligible_peer() {
        let peer = |id: &str, cost: Value, eligible| json!({"peerId": id.repeat(40), "displayName": "same", "eligible": eligible,
            "selection": {"expectedCostUsd": cost, "expectedPriceUsd": 0.01}});
        let reply = json!({"model": "m", "candidates": [peer("a", json!(0.000223), true), peer("b", json!(0), true),
            peer("c", Value::Null, true), peer("d", json!(0.1), false), peer("e", json!(-1), true), peer("x", json!(3), true)]});
        assert_eq!(estimates(&reply, "m"), json!({format!("{}@m", "a".repeat(40)): 0.000223, format!("{}@m", "b".repeat(40)): 0.0}));
        assert_eq!(estimates(&reply, "another"), json!({}));
    }

    #[test]
    fn a_preview_uses_a_key_session_and_logs_out_even_on_failure() {
        use std::io::{BufRead, BufReader, Read, Write};
        for (status, body) in [(200, r#"{"model":"a&b","candidates":[]}"#), (200, "not json"), (503, "down")] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let url = format!("http://{addr}/gateway/v1");
            let done = std::thread::spawn(move || {
                for (i, path) in ["POST /gateway/console/api/auth/api-key", "GET /gateway/console/api/route-preview?model=a%26b", "POST /gateway/console/api/auth/logout"].iter().enumerate() {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut r = BufReader::new(&stream);
                    let lines: Vec<_> = r.by_ref().lines().map(Result::unwrap).take_while(|s| !s.is_empty()).collect();
                    assert!(lines[0].starts_with(path), "{}", lines[0]);
                    let headers = lines.join("\n").to_lowercase();
                    assert!(!headers.contains("authorization:"));
                    assert_eq!(headers.contains("cookie: antseed_console=standin"), i != 0);
                    assert_eq!(headers.contains("x-antseed-console: 1"), i != 1);
                    let len = headers.lines().find_map(|s| s.strip_prefix("content-length: ")).and_then(|n| n.parse().ok()).unwrap_or(0);
                    let mut data = vec![0; len];
                    r.read_exact(&mut data).unwrap();
                    if i == 0 { assert_eq!(serde_json::from_slice::<Value>(&data).unwrap(), json!({"key":"example"})); }
                    let cookies = if i == 0 { "Set-Cookie: other=no\r\nSet-Cookie: antseed_console=standin; Path=/console; HttpOnly\r\n" } else { "" };
                    let (code, text) = if i == 1 { (status, body) } else { (200, "{}") };
                    write!(stream, "HTTP/1.1 {code} X\r\n{cookies}Content-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
                }
            });
            let result = preview(&url, "example", "a&b");
            // Wake the fixture if the lookup stopped early (e.g. forgot to sign out).
            let _ = std::net::TcpStream::connect(addr);
            done.join().unwrap();
            assert_eq!(result, (status == 200 && body.starts_with('{')).then(|| json!({})));
        }
    }
}
