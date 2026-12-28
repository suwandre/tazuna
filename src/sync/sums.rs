//! What the run log comes to, as it goes to your other computers: one row for each hour, model, provider and way of paying. By
//! the usage page's rules (main.rs `usage_rows`, desktop/src/lib/usage.ts `used`), so that both say the same.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// [the hour's start (seconds since 1970), model, provider, on a plan, cost, input, cache write, cache read, output, replies]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Row(pub i64, pub String, pub Option<String>, pub bool, pub f64, pub u64, pub u64, pub u64, pub u64, pub u64);

#[derive(Deserialize)]
struct Line<'a> {
    ts: Option<Value>,
    #[serde(borrow)]
    meta: Meta<'a>,
    cost_usd: Option<f64>,
    plan_cost_usd: Option<f64>,
    tokens: Option<Tokens>,
}

#[derive(Deserialize)]
struct Meta<'a> {
    #[serde(borrow)]
    mode: Option<Cow<'a, str>>,
    #[serde(borrow)]
    model: Option<Cow<'a, str>>,
    #[serde(borrow)]
    provider: Option<Cow<'a, str>>,
    #[serde(borrow)]
    machine: Option<Cow<'a, str>>,
    plan: Option<bool>,
    /// (the first runs name none and all ran on claude; the own loop's say null)
    #[serde(default = "unsaid")]
    claude_version: Value,
}

#[derive(Deserialize)]
struct Tokens {
    input: Option<u64>,
    cache_write: Option<u64>,
    cache_read: Option<u64>,
    output: Option<u64>,
}

fn unsaid() -> Value {
    Value::Bool(true)
}

/// The rows of `log` by day (UTC, days since 1970). `machine` is this one's number: runs that another wrote are its own to send.
/// `off`: the local offset from UTC at a second, so that an hour begins where the clock here says.
pub fn days(log: &str, machine: Option<&str>, off: impl Fn(i64) -> i64) -> BTreeMap<i64, Vec<Row>> {
    type Kind<'a> = (i64, Cow<'a, str>, Option<Cow<'a, str>>, bool);
    let mut all: BTreeMap<Kind, Row> = BTreeMap::new();
    for l in log.lines().filter_map(|l| serde_json::from_str::<Line>(l).ok()) {
        let (Some(ts), Some(t)) = (l.ts.and_then(|t| t.as_u64()), l.tokens) else { continue };
        let [i, w, r, o] = [t.input, t.cache_write, t.cache_read, t.output].map(|n| n.unwrap_or(0));
        let elsewhere = l.meta.machine.as_deref().is_some_and(|m| machine.is_some_and(|mine| mine != m));
        if i + w + r + o == 0 || l.meta.mode.as_deref() == Some("routed_chat") || elsewhere {
            continue;
        }
        let ts = ts as i64;
        let off = off(ts);
        let (hour, plan) = (ts - (ts + off).rem_euclid(3600), l.meta.plan.unwrap_or(!l.meta.claude_version.is_null()));
        let (model, provider) = (l.meta.model.unwrap_or_default(), l.meta.provider);
        let row = all.entry((hour, model.clone(), provider.clone(), plan))
            .or_insert_with(|| Row(hour, model.into_owned(), provider.map(Cow::into_owned), plan, 0.0, 0, 0, 0, 0, 0));
        row.4 += l.cost_usd.map_or(0.0, |c| c - l.plan_cost_usd.unwrap_or(0.0));
        row.5 += i;
        row.6 += w;
        row.7 += r;
        row.8 += o;
        row.9 += 1;
    }
    let mut days: BTreeMap<i64, Vec<Row>> = BTreeMap::new();
    for (_, mut r) in all {
        // (a sum of millionths, without the digits that adding leaves behind)
        r.4 = (r.4 * 1e9).round() / 1e9;
        days.entry(r.0.div_euclid(86_400)).or_default().push(r);
    }
    days
}

/// A day's rows without its hours: one for each model, provider and way of paying, at the day's first hour.
pub fn folded(rows: &[Row]) -> Vec<Row> {
    let mut all: BTreeMap<(&str, Option<&str>, bool), Row> = BTreeMap::new();
    let first = rows.iter().map(|r| r.0).min().unwrap_or_default();
    for r in rows {
        let to = all.entry((&r.1, r.2.as_deref(), r.3)).or_insert_with(|| Row(first, r.1.clone(), r.2.clone(), r.3, 0.0, 0, 0, 0, 0, 0));
        *to = Row(first, to.1.clone(), to.2.clone(), to.3, ((to.4 + r.4) * 1e9).round() / 1e9, to.5 + r.5, to.6 + r.6, to.7 + r.7, to.8 + r.8, to.9 + r.9);
    }
    all.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(ts: u64, model: &str, meta: Value, cost: Value, tokens: [u64; 4]) -> String {
        let mut m = json!({"model": model, "mode": "live", "cwd": "/home/me/secret-project", "version": "0.17.0"});
        m.as_object_mut().unwrap().extend(meta.as_object().cloned().unwrap_or_default());
        json!({"ts": ts, "id": "x", "prompt": "a \"secret\" prompt", "cost_usd": cost, "plan_cost_usd": null, "meta": m,
            "tokens": {"input": tokens[0], "cache_write": tokens[1], "cache_read": tokens[2], "output": tokens[3]}}).to_string()
    }

    /// The same runs as the usage page adds up, and none of what they were about.
    #[test]
    fn the_rows_come_to_what_the_usage_page_says() {
        let t = 1_798_200_000;
        let log = [
            run(t, "claude-opus-5-6", json!({"plan": true}), json!(0.5), [1, 2, 3, 4]),
            run(t + 60, "claude-opus-5-6", json!({"plan": true}), json!(0.25), [10, 20, 30, 40]),
            run(t + 60, "claude-opus-5-6", json!({"plan": false, "provider": "Anthropic API"}), json!(0.1), [1, 0, 0, 0]),
            run(t + 7200, "own", json!({"claude_version": null, "provider": "SubRouter"}), json!(0.3), [1, 0, 0, 1]),
            run(t + 90_000, "old", json!({}), Value::Null, [1, 0, 0, 1]),
            run(t, "nothing", json!({"plan": true}), json!(9.0), [0, 0, 0, 0]),
            run(t, "routed", json!({"mode": "routed_chat"}), json!(9.0), [1, 1, 1, 1]),
            run(t, "copied", json!({"machine": "other"}), json!(9.0), [1, 1, 1, 1]),
            "{\"ts\": 5, \"meta\": {}, ".into(),
            String::new(),
        ].join("\n");
        let days = days(&log, Some("mine"), |_| 0);
        let rows: Vec<&Row> = days.values().flatten().collect();
        let page = crate::usage_rows(crate::runlog::parse(&log), 0);
        let page: Vec<&Value> = page.iter().filter(|r| r[1] != "copied" && (5..9).any(|i| r[i].as_u64() > Some(0))).collect();
        assert_eq!(rows.iter().map(|r| r.9).sum::<u64>(), page.len() as u64);
        for plan in [true, false] {
            let (a, b): (f64, f64) = (rows.iter().filter(|r| r.3 == plan).map(|r| r.4).sum(), page.iter().filter(|r| r[3] == plan).filter_map(|r| r[4].as_f64()).sum());
            assert!((a - b).abs() < 1e-9, "{plan}: {a} and {b}");
        }
        let opus = rows.iter().find(|r| r.3 && r.1 == "claude-opus-5-6").unwrap();
        assert_eq!((opus.4, opus.5, opus.6, opus.7, opus.8, opus.9), (0.75, 11, 22, 33, 44, 2));
        assert_eq!(days.len(), 2);
        assert!(!serde_json::to_string(&days).unwrap().contains("secret"));
    }

    #[test]
    fn an_hour_begins_where_the_clock_here_says() {
        let half = 5 * 3600 + 1800;
        // 18:40 UTC is ten past midnight in India: an hour that began at 18:30 UTC
        let days = days(&run(20_000 * 86_400 + 18 * 3600 + 2400, "m", json!({}), json!(1), [1, 0, 0, 0]), None, |_| half);
        assert_eq!(days[&20_000][0].0, 20_000 * 86_400 + 18 * 3600 + 1800);
    }
}
