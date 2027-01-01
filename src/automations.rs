//! Automations: messages that send themselves (the window's page is desktop/src/components/Automations.tsx, the terminal
//! has `/automations` and `tazuna automations`). One is a message, when it goes, where, whether it is worth a run (new
//! commits, a command that succeeds: asked without a model) and what it may do with nobody there.
//!
//! A run is a conversation like any other: `run` starts a core as the window does (`tazuna app-server`), sends the message
//! and reads what comes back, so it works with the same model, rules and record as one typed at that minute. What auto
//! would ask about first is not done, and is listed on the run (live.rs `alone`).
//!
//! Who starts them: every open tazuna looks at the clock (`Watch`), and the first one there takes a due one (`claim`, under
//! a lock). With tazuna closed the system does, where the user switched that on (wake.rs): nothing stays running between.
//!
//! Two files in the data folder: automations.json (the list, and where each one stands) and automation-runs.jsonl (a line
//! for each thing that happened to a run; the later line's fields win).

use crate::{labels, platform, session, wake, worktree};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LIST: &str = "automations.json";
const RUNS: &str = "automation-runs.jsonl";
/// The runs shown of each, and how many lines the file keeps before the oldest go.
const SHOWN: usize = 30;
const KEPT: usize = 6000;
/// A run that takes longer is stopped.
const LONGEST: Duration = Duration::from_secs(3 * 3600);
/// Later than this after its time, a run says so.
const LATE: i64 = 600;
/// A plan window this full counts as used up: the run waits for the reset instead of spending extra usage.
const FULL: f64 = 99.5;

pub fn now() -> i64 {
    session::unix_now() as i64
}

// ---- when ----

/// The days since 1970 here at `t`, and the seconds into that day.
pub fn here(t: i64) -> (i64, i64) {
    let l = t + platform::utc_offset(t);
    (l.div_euclid(86_400), l.rem_euclid(86_400))
}

/// `h`:`m` of that day as Unix seconds. An hour the clocks skip is the one after it.
pub fn at(day: i64, h: i64, m: i64) -> i64 {
    let l = day * 86_400 + h * 3600 + m * 60;
    l - platform::utc_offset(l - platform::utc_offset(l))
}

fn time_of(w: &Value) -> Option<(i64, i64)> {
    let (h, m) = w["time"].as_str()?.split_once(':')?;
    let (h, m) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
}

/// The first time after `from` that `w` is due (lib/automations.ts `nextOf`, the same rules). None: over, or not a time.
fn next(w: &Value, from: i64) -> Option<i64> {
    match w["kind"].as_str()? {
        "once" | "reset" => w["at"].as_i64().filter(|t| *t > from),
        "hour" => {
            let (day, s) = here(from);
            Some(at(day, s / 3600, 0) + 3600).filter(|t| *t > from).or(Some(from - from.rem_euclid(3600) + 3600))
        }
        kind => {
            let (h, m) = time_of(w)?;
            let today = here(from).0;
            (today..today + 63).find_map(|day| {
                // Monday is 1; 1970-01-01 was a Thursday
                let (week, (y, mo, d)) = ((day + 3).rem_euclid(7) + 1, crate::accounts::civil(day));
                let its = match kind {
                    "day" => true,
                    "weekday" => week <= 5,
                    "week" => w["days"].as_array()?.iter().any(|x| x.as_i64() == Some(week)),
                    "month" => {
                        let (ny, nm) = if mo == 12 { (y + 1, 1) } else { (y, mo + 1) };
                        let last = crate::accounts::days_from_civil(ny, nm, 1) - crate::accounts::days_from_civil(y, mo, 1);
                        d == w["day"].as_i64()?.min(last)
                    }
                    _ => false,
                };
                Some(at(day, h, m)).filter(|t| its && *t > from)
            })
        }
    }
}

/// When `a` is due next, a time it already passed too (it is made up); None: off, or over.
fn due_at(a: &Value) -> Option<i64> {
    if a["on"] != true {
        return None;
    }
    a["retry_at"].as_i64().or_else(|| next(&a["when"], a["since"].as_i64().unwrap_or(0)))
}

/// The times from `from` to `to` that tazuna has to be there for, at most `most`.
pub fn moments(v: &Value, from: i64, to: i64, most: usize) -> Vec<i64> {
    let mut out: Vec<i64> = list(v).filter(|a| a["on"] == true).flat_map(|a| {
        let mut t = from;
        let later = std::iter::from_fn(move || { t = next(&a["when"], t)?; Some(t) }).take_while(|t| *t <= to).take(most);
        later.chain(a["retry_at"].as_i64().filter(|t| (from..=to).contains(t)))
    }).collect();
    out.sort_unstable();
    out.dedup();
    out.truncate(most);
    out
}

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// "every weekday at 09:00".
pub fn when_words(w: &Value) -> String {
    let time = w["time"].as_str().unwrap_or_default();
    match w["kind"].as_str().unwrap_or_default() {
        "once" => format!("once, {}", moment(w["at"].as_i64().unwrap_or(0))),
        "reset" => "once, when the 5-hour limit resets".into(),
        "hour" => "every hour".into(),
        "day" => format!("every day at {time}"),
        "weekday" => format!("every weekday at {time}"),
        "week" => format!("every {} at {time}", w["days"].as_array().into_iter().flatten().filter_map(|d| DAYS.get(d.as_u64()?.checked_sub(1)? as usize)).copied().collect::<Vec<_>>().join(", ")),
        "month" => match w["day"].as_i64().unwrap_or(1) { 31.. => format!("on the last day of every month at {time}"), d => format!("on day {d} of every month at {time}") },
        _ => String::new(),
    }
}

/// "2026-12-24 09:00", as the clock here has it.
pub fn moment(t: i64) -> String {
    let (day, s) = here(t);
    let (y, m, d) = crate::accounts::civil(day);
    format!("{y}-{m:02}-{d:02} {:02}:{:02}", s / 3600, s % 3600 / 60)
}

/// "today 09:00", "tomorrow 09:00", "Mon 09:00", further off by its date (lib/automations.ts `soon`).
fn soon(t: i64, now: i64) -> String {
    let (day, words) = (here(t).0, moment(t));
    let clock = words.split_once(' ').map_or("", |w| w.1);
    match day - here(now).0 {
        0 => format!("today {clock}"),
        1 => format!("tomorrow {clock}"),
        -1 => format!("yesterday {clock}"),
        -6..=6 => format!("{} {clock}", &DAYS[(day + 3).rem_euclid(7) as usize][..3]),
        _ => words,
    }
}

// ---- the list ----

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v["list"].as_array().into_iter().flatten()
}

pub fn load(base: &Path) -> Value {
    std::fs::read(base.join(LIST)).ok().and_then(|t| serde_json::from_slice(&t).ok()).filter(|v: &Value| v["list"].is_array()).unwrap_or_else(|| json!({"closed": null, "list": []}))
}

fn lock_file(base: &Path, name: &str) -> std::io::Result<File> {
    File::options().create(true).truncate(false).read(true).write(true).open(base.join(name))
}

/// Changes the list with no other tazuna in between; an error leaves it as it was.
pub fn update<R>(base: &Path, f: impl FnOnce(&mut Value) -> Result<R>) -> Result<R> {
    platform::private_dir(base, true)?;
    let lock = lock_file(base, "automations.lock")?;
    lock.lock()?;
    let path = base.join(LIST);
    // one that cannot be read is not written over: it may hold the user's automations
    if path.exists() && std::fs::read(&path).ok().and_then(|t| serde_json::from_slice::<Value>(&t).ok()).is_none_or(|v| !v["list"].is_array()) {
        bail!("{} cannot be read", path.display());
    }
    let was = load(base);
    let mut v = was.clone();
    let r = f(&mut v)?;
    if v != was {
        let new = base.join("automations.json.new");
        std::fs::write(&new, serde_json::to_vec_pretty(&v)?)?;
        platform::make_private(&new);
        std::fs::rename(&new, &path)?;
    }
    Ok(r)
}

fn one<'a>(v: &'a mut Value, id: &str) -> Result<&'a mut Value> {
    v["list"].as_array_mut().and_then(|l| l.iter_mut().find(|a| a["id"] == id)).context("that automation is gone")
}

fn set(base: &Path, id: &str, fields: Value) {
    let _ = update(base, |v| {
        let a = one(v, id)?;
        for (k, x) in fields.as_object().into_iter().flatten() {
            a[k] = x.clone();
        }
        Ok(())
    });
}

fn new_id() -> String {
    platform::random::<5>().iter().map(|b| format!("{b:02x}")).collect()
}

/// When the plan's 5 hours start anew, a minute on; now, where they have not begun.
fn reset_at(base: &Path) -> i64 {
    session::last_limits(&base.join("sessions")).and_then(|l| l.3).map_or_else(now, |r| r as i64 + 60)
}

/// What the user may set, checked: a wrong one is said now, not at 02:00.
fn checked(c: &Value, base: &Path) -> Result<Value> {
    let text = |k: &str| c[k].as_str().unwrap_or_default().trim().to_string();
    let (prompt, may) = (text("prompt"), text("may"));
    if prompt.is_empty() {
        bail!("it has no message");
    }
    let dir = c["dir"].as_str().filter(|d| !d.is_empty());
    if let Some(d) = dir && !Path::new(d).is_dir() {
        bail!("no such folder: {d}");
    }
    if !["read", "copy", "folder", "all"].contains(&may.as_str()) {
        bail!("it may read, copy, folder or all, not {may}");
    }
    let git = dir.is_some_and(|d| platform::repo(Path::new(d)).is_some());
    if dir.is_none() && ["copy", "folder"].contains(&may.as_str()) {
        bail!("without a folder there is nothing to edit");
    }
    if may == "copy" && !git {
        bail!("only a Git repository can be worked on in a copy");
    }
    let mut when = c["when"].clone();
    match when["kind"].as_str() {
        Some("reset") => when["at"] = json!(reset_at(base)),
        Some("once") if when["at"].as_i64().is_none_or(|t| t <= now()) => bail!("that time has passed"),
        _ => {}
    }
    if next(&when, now() - 5).is_none() {
        bail!("it has no time to run at");
    }
    let only_if = match c["only_if"]["kind"].as_str() {
        Some("commits") if git => json!({"kind": "commits"}),
        Some("commits") => bail!("only a Git repository has new commits"),
        Some("command") if !c["only_if"]["command"].as_str().unwrap_or_default().trim().is_empty() => json!({"kind": "command", "command": c["only_if"]["command"]}),
        Some("command") => bail!("the check has no command"),
        _ => Value::Null,
    };
    let name = Some(text("name")).filter(|n| !n.is_empty()).unwrap_or_else(|| prompt.lines().next().unwrap_or_default().chars().take(42).collect());
    Ok(json!({"name": name, "prompt": prompt, "dir": dir, "talk": if c["talk"]["id"].is_string() { c["talk"].clone() } else { Value::Null }, "when": when, "only_if": only_if, "may": may,
        "model": c["model"], "effort": c["effort"], "url": c["url"], "key_env": c["key_env"]}))
}

/// The window's and the terminal's changes, one name each (`OPS`): the ids of what they made.
pub const OPS: [&str; 8] = ["automations", "automation_save", "automation_on", "automation_run", "automation_stop", "automation_remove", "automation_read", "automations_closed"];
pub fn op(base: &Path, c: &Value) -> Result<Vec<String>> {
    let id = c["id"].as_str().unwrap_or_default();
    let mut ids = vec![];
    match c["op"].as_str().unwrap_or_default() {
        "automation_save" => {
            let new = checked(c, base)?;
            ids = update(base, |v| {
                let (id, was) = if id.is_empty() { (new_id(), Value::Null) } else { (id.to_string(), one(v, id)?.clone()) };
                let mut a = if was.is_null() { json!({"id": id}) } else { was.clone() };
                for (k, x) in new.as_object().into_iter().flatten() {
                    a[k] = x.clone();
                }
                a["on"] = json!(c["on"] == true);
                // its clock starts over with a new time, or switched on: nothing from before is made up
                if was["when"] != a["when"] || was["on"] != a["on"] {
                    (a["since"], a["retry_at"]) = (json!(now() - 5), Value::Null);
                }
                // what is there now is no news
                if was["only_if"] != a["only_if"] || was["dir"] != a["dir"] {
                    a["seen"] = Value::Null;
                }
                let l = v["list"].as_array_mut().context("no list")?;
                match l.iter_mut().find(|x| x["id"] == a["id"]) {
                    Some(x) => *x = a,
                    None => l.push(a),
                }
                Ok(vec![id])
            })?;
        }
        "automation_on" => update(base, |v| {
            let a = one(v, id)?;
            if c["on"] == true && a["when"]["kind"] == "reset" {
                a["when"]["at"] = json!(reset_at(base));
            }
            (a["on"], a["since"], a["retry_at"]) = (json!(c["on"] == true), json!(now() - 5), Value::Null);
            if c["on"] == true && next(&a["when"], now() - 5).is_none() {
                bail!("its time has passed: pick another");
            }
            Ok(())
        })?,
        "automation_run" => {
            one(&mut load(base), id)?;
            return Ok(vec![start(base, id, None)?]);
        }
        "automation_stop" => return say(base, json!({"id": c["run"], "stop": true})).map(|()| ids),
        "automation_remove" => update(base, |v| {
            // the last one deleted stays until the next, for Undo
            if c["removed"] == false {
                let back = v["removed"].take();
                if back["id"] != id {
                    bail!("it cannot be put back any more");
                }
                v["list"].as_array_mut().context("no list")?.push(back);
                return Ok(());
            }
            let gone = one(v, id)?.clone();
            v["list"].as_array_mut().context("no list")?.retain(|a| a["id"] != id);
            v["removed"] = gone;
            Ok(())
        })?,
        "automation_read" => return say(base, json!({"id": c["run"], "unread": false})).map(|()| ids),
        "automations_closed" => {
            let on = c["on"] == true;
            if on {
                wake::can()?;
            }
            update(base, |v| {
                v["closed"] = json!(on);
                Ok(())
            })?;
        }
        "automations" => return Ok(ids),
        o => bail!("no such thing to do with an automation: {o}"),
    }
    wake::sync(base, true)?;
    Ok(ids)
}

// ---- the runs ----

fn say(base: &Path, line: Value) -> Result<()> {
    platform::private_dir(base, true)?;
    // (made private before anything is in it)
    File::options().create(true).append(true).open(base.join(RUNS))?;
    platform::make_private(&base.join(RUNS));
    Ok(crate::runlog::append(&base.join(RUNS), &line.to_string())?)
}

/// Every run, oldest first, its lines put together. One whose process is gone without a word was cut off.
fn runs(base: &Path) -> Vec<Value> {
    let (mut out, mut at): (Vec<Value>, HashMap<String, usize>) = Default::default();
    for l in std::fs::read_to_string(base.join(RUNS)).unwrap_or_default().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        let Some(id) = l["id"].as_str() else { continue };
        if let Some(i) = at.get(id) {
            for (k, x) in l.as_object().into_iter().flatten() {
                out[*i][k] = x.clone();
            }
        } else if l["auto"].is_string() {
            at.insert(id.to_string(), out.len());
            out.push(l);
        }
    }
    let now = now();
    for r in &mut out {
        // (its number may be another process's by now; a computer asleep makes a run old too: then its name says)
        let old = now - r["at"].as_i64().unwrap_or(0);
        if r["how"] == "running" && r["pid"].as_u64().map_or(old > 60, |p| !platform::lives(p as u32) || (old > LONGEST.as_secs() as i64 + 600 && !platform::is_tazuna(p as u32))) {
            (r["how"], r["line"], r["unread"]) = (json!("failed"), json!("Cut off: tazuna or your computer stopped"), json!(r["unread"] != false));
        }
    }
    out
}

/// The file cut to its newest runs, now and then.
fn trim(base: &Path) {
    let path = base.join(RUNS);
    if std::fs::metadata(&path).map_or(0, |m| m.len()) < KEPT as u64 * 300 {
        return;
    }
    let _ = update(base, |_| {
        let all = runs(base);
        let text: String = all[all.len().saturating_sub(KEPT / 2)..].iter().map(|r| format!("{r}\n")).collect();
        let new = path.with_extension("new");
        std::fs::write(&new, text)?;
        platform::make_private(&new);
        Ok(std::fs::rename(&new, &path)?)
    });
}

/// The runs' own conversations, by session, and when each run ended.
pub fn sessions(base: &Path) -> HashMap<String, u64> {
    if !base.join(RUNS).exists() {
        return Default::default();
    }
    runs(base).iter().filter(|r| r["talk"] != true).filter_map(|r| {
        let end = if r["how"] == "running" { u64::MAX } else { r["at"].as_u64()? + r["secs"].as_u64().unwrap_or(0) + 120 };
        Some((r["session"].as_str()?.to_string(), end))
    }).collect()
}

/// Whether `e` is a run and nothing else: the user has not gone on with it.
pub fn only_run(runs: &HashMap<String, u64>, e: &crate::Earlier) -> bool {
    e.ids.iter().filter_map(|i| runs.get(i)).any(|end| e.last_at <= *end)
}

/// All of it as the window shows it (lib/automations.ts `Automations`).
pub fn view(base: &Path) -> Value {
    let (v, all, today) = (load(base), runs(base), here(now()).0);
    let month = crate::accounts::civil(today);
    let from = at(crate::accounts::days_from_civil(month.0, month.1, 1), 0, 0);
    let rows: Vec<Value> = list(&v).map(|a| {
        let mine: Vec<&Value> = all.iter().rev().filter(|r| r["auto"] == a["id"]).collect();
        let this = || mine.iter().filter(|r| r["at"].as_i64().is_some_and(|t| t >= from) && r["how"] != "running");
        let mut o = json!({"next": due_at(a), "runs": mine.iter().take(SHOWN).collect::<Vec<_>>(),
            "month": {"runs": this().filter(|r| r["how"] != "skipped").count(), "skipped": this().filter(|r| r["how"] == "skipped").count(), "cost": this().filter_map(|r| r["cost"].as_f64()).sum::<f64>()}});
        for k in ["id", "name", "prompt", "dir", "talk", "when", "only_if", "may", "model", "effort", "url", "key_env", "on"] {
            o[k] = a[k].clone();
        }
        o
    }).collect();
    json!({"type": "automations", "closed": v["closed"], "list": rows})
}

// ---- starting them ----

/// Takes the due ones, so that nobody else runs them: each with when it was due. Several missed are one.
fn claim(base: &Path, now: i64) -> Vec<(String, i64)> {
    if list(&load(base)).all(|a| due_at(a).is_none_or(|t| t > now)) {
        return vec![];
    }
    update(base, |v| {
        let mut out = vec![];
        for a in v["list"].as_array_mut().into_iter().flatten() {
            let Some(due) = due_at(a).filter(|t| *t <= now) else { continue };
            (a["since"], a["retry_at"]) = (json!(now), Value::Null);
            // missed, and its next time is near: that one does for both
            if now - due > LATE && a["when"]["kind"] != "hour" && next(&a["when"], now).is_some_and(|n| n - now < 3600) {
                continue;
            }
            out.push((a["id"].as_str().unwrap_or_default().to_string(), due));
        }
        Ok(out)
    }).unwrap_or_default()
}

fn begin(base: &Path, id: &str, due: Option<i64>) -> Result<String> {
    let (rid, at) = (new_id(), now());
    say(base, json!({"id": rid, "auto": id, "at": at, "how": "running", "line": "", "late": due.filter(|d| at - d > LATE)}))?;
    Ok(rid)
}

/// Runs it in a process of its own, which stays when this one ends.
fn start(base: &Path, id: &str, due: Option<i64>) -> Result<String> {
    let rid = begin(base, id, due)?;
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(["automations", "run-one", id, &rid, if due.is_some() { "due" } else { "now" }]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    match platform::detach(&mut cmd).spawn() {
        Ok(mut child) => {
            let _ = say(base, json!({"id": rid, "pid": child.id()}));
            std::thread::spawn(move || child.wait());
        }
        Err(e) => say(base, json!({"id": rid, "how": "failed", "line": format!("Could not start: {e}"), "unread": true}))?,
    }
    Ok(rid)
}

/// What an open tazuna does: looks at the clock and at the files, every two seconds.
pub struct Watch {
    base: PathBuf,
    looked: Option<Instant>,
    seen: [Option<(std::time::SystemTime, u64)>; 2],
    next: Option<i64>,
    /// the runs that had ended at the first look, and those it told of since
    told: std::collections::HashSet<String>,
    /// held as long as this tazuna is open: the runs then leave their notification to it
    _here: Option<File>,
}

impl Watch {
    pub fn new(base: &Path) -> Self {
        let here = platform::private_dir(base, true).ok().and_then(|_| lock_file(base, "automations.open").ok()).filter(|f| f.lock_shared().is_ok());
        Watch { base: base.to_path_buf(), looked: None, seen: [None; 2], next: None, told: Default::default(), _here: here }
    }

    pub fn base(&self) -> &Path {
        &self.base
    }

    /// What ended since the last look and is worth a line: its name and how it went.
    pub fn news(&mut self) -> Vec<String> {
        let v = load(&self.base);
        runs(&self.base).iter().filter(|r| r["how"] != "running" && self.told.insert(r["id"].as_str().unwrap_or_default().to_string()))
            .filter(|r| r["how"] == "done" || r["how"] == "failed")
            .map(|r| format!("{}: {}", list(&v).find(|a| a["id"] == r["auto"]).and_then(|a| a["name"].as_str()).unwrap_or("automation"), went(r))).collect()
    }

    /// Whether something changed since the last look; the due ones start here.
    pub fn look(&mut self) -> bool {
        if self.looked.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return false;
        }
        if self.looked.replace(Instant::now()).is_none() {
            // (not in `new`: the first frame does not wait for it)
            self.told = runs(&self.base).iter().filter(|r| r["how"] != "running").filter_map(|r| r["id"].as_str().map(String::from)).collect();
            let _ = wake::sync(&self.base, false);
        }
        let seen = [LIST, RUNS].map(|f| std::fs::metadata(self.base.join(f)).ok().and_then(|m| Some((m.modified().ok()?, m.len()))));
        let changed = seen != self.seen;
        if changed {
            self.seen = seen;
            self.next = list(&load(&self.base)).filter_map(due_at).min();
        }
        if self.next.is_some_and(|t| t <= now()) {
            for (id, due) in claim(&self.base, now()) {
                let _ = start(&self.base, &id, Some(due));
            }
            let _ = wake::sync(&self.base, false);
            self.next = list(&load(&self.base)).filter_map(due_at).min();
        }
        changed
    }
}

/// `tazuna automations due`, which the system starts: runs what is due. On a Mac in processes of their own: a change of the
/// list takes the entry that started this away and puts it back (wake.rs), and launchd ends what is still in it. Elsewhere
/// here, since systemd ends what a service leaves behind: until all of it is done, with what comes due meanwhile.
fn due(base: &Path) -> Result<()> {
    let taken = claim(base, now());
    if !taken.is_empty() {
        platform::login_path();
    }
    if cfg!(target_os = "macos") {
        for (id, due) in &taken {
            let _ = start(base, id, Some(*due));
        }
        // this one is still in the entry: another process makes it anew after it
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["automations", "wake", &std::process::id().to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        platform::detach(&mut cmd).spawn()?;
        return Ok(());
    }
    let mut set = Ok(());
    std::thread::scope(|s| {
        let (mut taken, mut at_work) = (taken, vec![]);
        loop {
            for (id, due) in taken {
                at_work.push(s.spawn(move || {
                    if let Ok(rid) = begin(base, &id, Some(due)) {
                        let _ = say(base, json!({"id": rid, "pid": std::process::id()}));
                        run(base, &id, &rid, true);
                    }
                }));
            }
            at_work.retain(|t| !t.is_finished());
            if at_work.is_empty() {
                // the system starts nothing for a time that is over: one that came due meanwhile is taken here
                set = wake::sync(base, false);
                taken = claim(base, now());
                if taken.is_empty() {
                    return;
                }
                continue;
            }
            std::thread::sleep(Duration::from_secs(1));
            taken = claim(base, now());
        }
    });
    set
}

// ---- one run ----

/// How it went, as its last line has it.
struct End {
    how: &'static str,
    line: String,
    more: Value,
}

fn end(how: &'static str, line: impl Into<String>) -> End {
    End { how, line: line.into(), more: json!({}) }
}

fn run(base: &Path, id: &str, rid: &str, due: bool) {
    let began = now();
    let e = go(base, id, rid, due).unwrap_or_else(|e| end("failed", format!("{e:#}")));
    let mut row = json!({"id": rid, "how": e.how, "line": e.line, "unread": matches!(e.how, "done" | "failed")});
    if e.how != "skipped" {
        row["secs"] = json!(now() - began);
    }
    for (k, v) in e.more.as_object().into_iter().flatten() {
        row[k] = v.clone();
    }
    let _ = say(base, row);
    trim(base);
    // said by the open tazuna where there is one
    let open = lock_file(base, "automations.open").is_ok_and(|f| f.try_lock().is_err());
    if matches!(e.how, "done" | "failed") {
        let a = list(&load(base)).find(|a| a["id"] == id).cloned().unwrap_or_default();
        let name = a["name"].as_str().unwrap_or_default();
        if !open {
            platform::notify(name, &e.line);
        }
        crate::phone::push::automation(base, name, &e.line, e.how == "done", e.more["session"].as_str(), e.more["dir"].as_str().or(a["dir"].as_str()));
    }
}

/// `program` in `dir`, for at most `secs`: how it ended and what it printed.
fn quick(mut cmd: Command, dir: &Path, secs: u64) -> Option<(bool, String)> {
    let (mut child, tree) = platform::spawn_tree(cmd.current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())).ok()?;
    let mut out = child.stdout.take()?;
    let read = std::thread::spawn(move || { let mut s = vec![]; let _ = std::io::Read::read_to_end(&mut out, &mut s); s });
    let until = Instant::now() + Duration::from_secs(secs);
    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                // what it left running in the background would hold the pipe
                tree.kill();
                return Some((s.success(), String::from_utf8_lossy(&read.join().unwrap_or_default()).trim().to_string()));
            }
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                tree.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn git(dir: &Path, args: &[&str], secs: u64) -> Option<String> {
    let mut cmd = platform::git();
    // nobody is there for a password
    cmd.args(args).env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never");
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        cmd.env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes");
    }
    quick(cmd, dir, secs).filter(|r| r.0).map(|r| r.1)
}

/// The commits the folder stands on: its own, its branch's on the server and the server's main one.
fn heads(dir: &Path) -> Value {
    json!(["HEAD", "@{u}", "origin/HEAD"].map(|r| git(dir, &["rev-parse", "--verify", "--quiet", r], 10).unwrap_or_default()))
}

/// From where on nothing starts: also from 99% where Claude's chats pause there (pause.rs).
fn full() -> f64 {
    if crate::pause::wanted() { 99.0 } else { FULL }
}

/// Whether the plan is used up: why, and when to try again.
fn used_up(limits: Option<(f64, f64, u64, Option<u64>)>, now: i64, full: f64) -> Option<(&'static str, i64)> {
    let (h5, week, _, reset) = limits?;
    if week >= full {
        return Some(("your plan's week is used up", now + 3 * 3600));
    }
    reset.filter(|_| h5 >= full).map(|r| ("your plan's 5 hours are used up", r as i64 + 60))
}

fn go(base: &Path, id: &str, rid: &str, due: bool) -> Result<End> {
    let v = load(base);
    let a = list(&v).find(|a| a["id"] == id).context("that automation is gone")?;
    let home = platform::home().context("no home folder")?;
    let project = a["dir"].as_str().map_or(home, PathBuf::from);
    if !project.is_dir() {
        bail!("The folder {} is gone", project.display());
    }
    if runs(base).iter().any(|r| r["auto"] == id && r["id"] != rid && r["how"] == "running") {
        return Ok(end("skipped", "the run before was still at work"));
    }
    let _awake = awake();
    // worth a run? asked without a model, and not where the user asked for this one
    let commits = a["only_if"]["kind"] == "commits";
    if commits && due {
        git(&project, &["fetch", "--quiet"], 90);
    }
    let stands = if commits { heads(&project) } else { Value::Null };
    if due && commits && a["seen"] == stands {
        return Ok(end("skipped", "no new commits"));
    }
    if due && a["only_if"]["kind"] == "command" {
        let c = a["only_if"]["command"].as_str().unwrap_or_default();
        match quick(platform::shell(c, &[]), &project, 120) {
            Some((true, _)) => {}
            Some(_) => return Ok(end("skipped", "your check said no")),
            None => return Ok(end("failed", "Your check did not end within 2 minutes")),
        }
    }
    let claude = a["url"].is_null();
    let limits = || session::last_limits(&base.join("sessions")).filter(|_| claude);
    if due && let Some((why, again)) = used_up(limits(), now(), full()) {
        set(base, id, json!({"retry_at": again}));
        return Ok(end("skipped", format!("{why}, it goes at {}", moment(again))));
    }
    let copy = if a["may"] == "copy" {
        let name: String = a["name"].as_str().unwrap_or("automation").to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).take(5).collect::<Vec<_>>().join("-");
        let made = worktree::create(&project, &worktree::root(base), &format!("{}-{rid}", if name.is_empty() { "automation" } else { &name }), None).context("No copy to work in")?;
        if crate::trust::is_trusted(base, &project) {
            let _ = crate::trust::trust(base, &made.path);
        }
        Some((made, git(&project, &["rev-parse", "HEAD"], 10).unwrap_or_default()))
    } else {
        None
    };
    let dir = copy.as_ref().map_or(project.as_path(), |c| c.0.path.as_path());
    let before = runs(base).into_iter().rev().find(|r| r["auto"] == id && matches!(r["how"].as_str(), Some("done" | "quiet"))).and_then(|r| r["at"].as_i64());
    // (an error ends the run, not what follows it: the copy goes)
    let mut done = drive(base, a, dir, rid, &note(a, before, copy.as_ref().map(|c| c.0.branch.as_str()))).unwrap_or_else(|e| end("failed", format!("{e:#}")));
    if let Some((made, from)) = &copy {
        // nothing done there: nothing to keep
        let same = git(&made.path, &["rev-parse", "HEAD"], 10).as_deref() == Some(from) && git(&made.path, &["status", "--porcelain"], 30).is_some_and(|s| s.is_empty());
        if same && worktree::remove(&project, &worktree::root(base), &made.path, false).is_ok() {
            let _ = git(&project, &["branch", "-d", &made.branch], 10);
        } else {
            (done.more["dir"], done.more["branch"]) = (json!(made.path), json!(made.branch));
        }
    }
    if commits && matches!(done.how, "done" | "quiet") {
        // the ones it began with: what came in while it ran is for the next one. Where it may commit in the folder, its own
        // are no news to it
        let own = matches!(a["may"].as_str(), Some("folder" | "all"));
        set(base, id, json!({"seen": if own { heads(&project) } else { stands }}));
    }
    // stopped by the plan's limit: again when it is over
    if done.how == "failed" && due && let Some((why, again)) = used_up(limits(), now(), full()) {
        set(base, id, json!({"retry_at": again}));
        done.line = format!("Stopped: {why}. It goes again at {}", moment(again));
    }
    Ok(done)
}

/// What the agent is told of where it is, in its instructions; the message stays the user's own. None where it goes on
/// with a conversation, whose instructions are written.
fn note(a: &Value, before: Option<i64>, branch: Option<&str>) -> String {
    if !a["talk"].is_null() {
        return String::new();
    }
    let mut s = format!("This conversation is a run of the user's automation \"{}\" ({}). Nobody is there to answer: never ask, decide yourself, do what you can and say what is left for the user.",
        a["name"].as_str().unwrap_or_default(), when_words(&a["when"]));
    if let Some(t) = before {
        s.push_str(&format!(" Its last run was at {}.", moment(t)));
    }
    match (a["may"].as_str(), branch) {
        (Some("read"), _) => s.push_str(" It only reads: change no files, and run no command that changes anything."),
        (_, Some(b)) => s.push_str(&format!(" You work in a copy of the project, on its own branch {b}: commit your work there, the user looks at it and merges it (files git ignores are thrown away with the copy).")),
        _ => {}
    }
    s.push_str(" The user sees your final answer in a list of results first: start it with one plain line of at most 100 characters that says what came out, then a blank line and the rest. If there is nothing the user needs to know, answer only: Nothing to report.");
    s
}

/// The first line of the answer, without its marks.
fn first_line(text: &str) -> String {
    let l = text.lines().map(|l| l.trim().trim_start_matches(['#', '>', '-', '*', ' ']).replace("**", "").replace('`', "")).find(|l| !l.trim().is_empty()).unwrap_or_default();
    let l = l.trim();
    if l.chars().count() > 160 { format!("{}…", l.chars().take(160).collect::<String>().trim_end()) } else { l.to_string() }
}

/// A core of its own for the run, as the window has one for each conversation: the message goes in, and what it shows is
/// read until the reply is done.
fn drive(base: &Path, a: &Value, dir: &Path, rid: &str, note: &str) -> Result<End> {
    let may = a["may"].as_str().unwrap_or("read");
    let talk = a["talk"]["id"].as_str();
    // the user is writing there now: after that
    let until = Instant::now() + Duration::from_secs(1800);
    while talk.is_some_and(|id| crate::runlog::at_work(&base.join("open"), id, "")) {
        if Instant::now() > until {
            bail!("The conversation was still at work after half an hour");
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(["app-server", "--allow-non-git", "--no-route", "--mode", match may { "all" => "full", "read" => "ask", _ => "auto" }]);
    if a["dir"].is_null() {
        cmd.args(["--profile", "chat"]);
    }
    cmd.current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let (mut child, tree) = platform::spawn_tree(&mut cmd).context("Could not start tazuna")?;
    let (mut to, from) = (child.stdin.take().context("no stdin")?, child.stdout.take().context("no stdout")?);
    let (tx, rx) = std::sync::mpsc::channel::<Value>();
    std::thread::spawn(move || {
        for l in std::io::BufReader::new(from).lines().map_while(Result::ok) {
            if serde_json::from_str(&l).is_ok_and(|v| tx.send(v).is_err()) {
                return;
            }
        }
    });
    let mut tell = |v: Value| writeln!(to, "{v}").and_then(|_| to.flush()).context("The core ended");
    // a conversation goes on with its own model
    tell(match talk {
        Some(id) => json!({"op": "resume", "id": id}),
        None => json!({"op": "model", "restore": true, "model": a["model"], "url": a["url"], "key_env": a["key_env"], "effort": a["effort"]}),
    })?;
    tell(json!({"op": "alone", "may": may, "note": note}))?;
    let r = follow(base, a, rid, talk, &rx, &mut tell);
    let _ = tell(json!({"op": "quit"}));
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(50));
    }
    tree.kill();
    let _ = child.wait();
    r
}

/// What the core shows, put together: the last view, with every block.
#[derive(Default)]
struct Shown {
    v: Value,
    blocks: Vec<Value>,
}

impl Shown {
    fn take(&mut self, mut v: Value) {
        let new = v["blocks"].take();
        self.blocks.truncate(v["from"].as_u64().unwrap_or(0) as usize);
        self.blocks.extend(new.as_array().cloned().unwrap_or_default());
        self.v = v;
    }

    fn after(&self, from: usize) -> impl DoubleEndedIterator<Item = &Value> {
        self.blocks.iter().skip(from)
    }

    fn done(&self, from: usize) -> bool {
        let rest = matches!(self.v["activity"].as_str(), Some("Ready" | "Done")) && self.v["asking"].is_null();
        rest && self.after(from).any(|b| b["kind"] == "done" || b["rejected"] == true)
    }

    fn at_work_behind(&self) -> bool {
        self.v["tasks"].as_array().into_iter().flatten().any(|t| t["running"] == true)
    }
}

fn follow(base: &Path, a: &Value, rid: &str, talk: Option<&str>, rx: &std::sync::mpsc::Receiver<Value>, tell: &mut dyn FnMut(Value) -> Result<()>) -> Result<End> {
    let began = Instant::now();
    let (mut s, mut ready, mut sent) = (Shown::default(), false, None::<usize>);
    let (mut told, mut rest, mut stop, mut read) = (Value::Null, None::<Instant>, None::<&str>, 0);
    let mut cost0 = 0.0;
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            // the core has taken what came before it: its next view shows that
            Ok(v) if v["type"] == "alone" => {
                ready = true;
                tell(json!({"op": "full"}))?;
            }
            Ok(v) if v["type"] == "view" => {
                s.take(v);
                rest = None;
                if ready && sent.is_none() {
                    let r = &s.v["model_restore"];
                    if r["waiting"] == true {
                        // the lists are being read
                    } else if !r.is_null() {
                        bail!("The model {} cannot run now", a["model"].as_str().unwrap_or_default());
                    } else if talk.is_some_and(|t| s.v["session_id"] != t && !s.v["earlier_sessions"].as_array().into_iter().flatten().any(|e| e == t)) {
                        bail!("The conversation it goes on with is gone");
                    } else {
                        (sent, cost0) = (Some(s.blocks.len()), s.v["cost"].as_f64().unwrap_or(0.0));
                        tell(json!({"op": "send", "text": a["prompt"], "agent": !a["dir"].is_null()}))?;
                    }
                }
                // opened from its row while it works
                if s.v["session_id"].is_string() && s.v["session_id"] != told && sent.is_some() {
                    told = s.v["session_id"].clone();
                    let _ = say(base, json!({"id": rid, "session": told, "talk": talk.is_some()}));
                }
            }
            Ok(_) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => bail!("tazuna ended in the middle of it"),
        }
        let len = std::fs::metadata(base.join(RUNS)).map_or(0, |m| m.len());
        if len != read {
            read = len;
            if stop.is_none() && runs(base).iter().any(|r| r["id"] == rid && r["stop"] == true) {
                stop = Some("Stopped by you");
                tell(json!({"op": "interrupt"}))?;
                rest = None;
            }
        }
        if stop.is_none() && began.elapsed() > LONGEST {
            stop = Some("Stopped: it was still at work after 3 hours");
            tell(json!({"op": "interrupt"}))?;
        }
        if sent.is_none() && (stop.is_some() || began.elapsed() > Duration::from_secs(120)) {
            bail!("{}", stop.unwrap_or("The model's list did not come within 2 minutes"));
        }
        let Some(from) = sent.filter(|f| s.done(*f)) else { continue };
        // its checks and fix rounds follow at once; a command left in the background may still wake it
        let still = rest.get_or_insert_with(Instant::now).elapsed();
        if still < Duration::from_secs(if s.at_work_behind() && stop.is_none() { 600 } else { 2 }) {
            continue;
        }
        let text = s.after(from).rev().filter(|b| b["kind"] == "text").filter_map(|b| b["text"].as_str()).find(|t| !t.trim().is_empty()).unwrap_or_default();
        let ok = s.after(from).rev().find(|b| b["kind"] == "done").is_some_and(|d| d["ok"] == true && d["stopped"] != true);
        let wrong = s.after(from).rev().filter(|b| b["kind"] == "notice" && b["error"] == true).find_map(|b| b["text"].as_str()).map(first_line);
        let mut e = match stop {
            Some(why) => end("failed", why),
            None if !ok => end("failed", wrong.filter(|w| !w.is_empty()).unwrap_or_else(|| "It ended before its answer was done".into())),
            None if text.trim().len() < 40 && text.trim().to_lowercase().starts_with("nothing to report") => end("quiet", ""),
            None => end("done", Some(first_line(text)).filter(|l| !l.is_empty()).unwrap_or_else(|| "Done".into())),
        };
        e.more = json!({"cost": (s.v["cost"].as_f64().unwrap_or(0.0) - cost0).max(0.0), "session": s.v["session_id"], "talk": talk.is_some()});
        if s.v["left_out"].as_array().is_some_and(|l| !l.is_empty()) {
            e.more["left_out"] = s.v["left_out"].clone();
        }
        return Ok(e);
    }
}

/// The computer stays awake for the run (macOS alone: elsewhere a desktop sleeps on input alone, and a run is short). -s: on
/// power also a Mac that is only half awake, as at night for 45 seconds at a time, which -i does not hold.
fn awake() -> Option<Kept> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    Command::new("caffeinate").args(["-i", "-s", "-w", &std::process::id().to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok().map(Kept)
}
struct Kept(std::process::Child);
impl Drop for Kept {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// ---- the terminal ----

const HELP: &str = "tazuna automations                  the list
tazuna automations add WHEN [HOW] MESSAGE
  WHEN  \"hourly\", \"daily 09:00\", \"weekdays 09:00\", \"mon,thu 09:00\"
        \"monthly 1 09:00\", \"monthly last 09:00\"
        \"09:00\" or \"2027-01-04 09:00\" for once
        \"reset\" when the plan's 5 hours start anew
  HOW   --may read      only read (the default)
        --may copy      work in a copy, on a branch of its own
        --may folder    edit the folder
        --may all       risky commands too
        --if-commits    only when there are new commits (asked without a model)
        --if COMMAND    only when this command succeeds
        --name NAME     --in FOLDER (here)     --chat (no folder)
        --model MODEL   --effort EFFORT
tazuna automations run|on|off|remove NAME
tazuna automations runs NAME        how its runs went
tazuna automations closed on|off    run them while tazuna is closed too";

/// `tazuna automations ...`, and what a run and the system start.
pub fn main(args: &[String]) -> Result<()> {
    let base = labels::dir()?;
    match args.first().map(String::as_str) {
        Some("due") => due(&base),
        Some("run-one") => {
            let [id, rid, how] = &args[1..] else { bail!("run-one ID RUN due|now") };
            run(&base, id, rid, how == "due");
            wake::sync(&base, false)
        }
        // after a run the system started, which cannot change its own entry (wake.rs)
        Some("wake") => {
            let until = Instant::now() + Duration::from_secs(20);
            while args.get(1).and_then(|p| p.parse().ok()).is_some_and(platform::lives) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(100));
            }
            wake::sync(&base, false)
        }
        _ => {
            println!("{}", cli(&base, args, &std::env::current_dir()?, None)?);
            Ok(())
        }
    }
}

/// When, as typed.
fn typed(text: &str, now: i64) -> Result<Value> {
    let wrong = || anyhow::anyhow!("\"{text}\" is no time: tazuna automations help");
    let low = text.trim().to_lowercase();
    let words: Vec<&str> = low.split_whitespace().collect();
    let time = |t: &str| -> Result<String> {
        let w = json!({"time": t});
        time_of(&w).map(|(h, m)| format!("{h:02}:{m:02}")).ok_or_else(wrong)
    };
    Ok(match words.as_slice() {
        ["hourly"] => json!({"kind": "hour"}),
        ["reset"] => json!({"kind": "reset"}),
        ["daily", t] => json!({"kind": "day", "time": time(t)?}),
        ["weekdays", t] => json!({"kind": "weekday", "time": time(t)?}),
        ["monthly", "last", t] => json!({"kind": "month", "day": 31, "time": time(t)?}),
        ["monthly", d, t] => json!({"kind": "month", "day": d.parse::<i64>().ok().filter(|d| (1..=31).contains(d)).ok_or_else(wrong)?, "time": time(t)?}),
        [t] => json!({"kind": "once", "at": next(&json!({"kind": "day", "time": time(t)?}), now).ok_or_else(wrong)?}),
        [d, t] if d.starts_with(|c: char| c.is_ascii_digit()) => {
            let n: Vec<i64> = d.split('-').filter_map(|x| x.parse().ok()).collect();
            let ([y, m, day], time) = (n[..].try_into().map_err(|_| wrong())?, time(t)?);
            let days = crate::accounts::days_from_civil(y, m, day);
            if crate::accounts::civil(days) != (y, m, day) {
                return Err(wrong());
            }
            let (h, min) = time_of(&json!({"time": time})).ok_or_else(wrong)?;
            json!({"kind": "once", "at": at(days, h, min)})
        }
        [days, t] => {
            let mut n: Vec<usize> = days.split(',').map(|d| DAYS.iter().position(|x| d.len() >= 2 && x.to_lowercase().starts_with(d)).map(|i| i + 1).ok_or_else(wrong)).collect::<Result<_>>()?;
            n.sort_unstable();
            n.dedup();
            json!({"kind": "week", "days": n, "time": time(t)?})
        }
        _ => return Err(wrong()),
    })
}

/// `/automations ...` as `cli` takes it: words, quoted where they hold a space, and the message of `add` as it was typed.
pub fn split(text: &str) -> Vec<String> {
    let (mut out, mut rest): (Vec<String>, &str) = (vec![], text.trim());
    while !rest.is_empty() {
        let value = out.last().is_some_and(|w| ["--may", "--if", "--name", "--in", "--model", "--effort"].contains(&w.as_str()));
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
        let quoted = quote.and_then(|q| rest[1..].split_once(q));
        if out.first().is_some_and(|w| w == "add") && out.len() > 1 && !value && !rest.starts_with("--") {
            out.push(quoted.filter(|q| q.1.trim().is_empty()).map_or(rest, |q| q.0).to_string());
            break;
        }
        let (word, after) = quoted.or_else(|| rest.split_once(char::is_whitespace)).unwrap_or((rest, ""));
        out.push(word.to_string());
        rest = after.trim_start();
    }
    out
}

/// The one called `name`, by its name's start where only one has it.
fn named(base: &Path, name: &str) -> Result<Value> {
    let (v, low) = (load(base), name.trim().to_lowercase());
    let its = |a: &Value| a["name"].as_str().unwrap_or_default().to_lowercase();
    let found: Vec<&Value> = Some(list(&v).filter(|a| its(a) == low).collect::<Vec<_>>()).filter(|f| !f.is_empty()).unwrap_or_else(|| list(&v).filter(|a| !low.is_empty() && its(a).starts_with(&low)).collect());
    match found.as_slice() {
        [a] => Ok((*a).clone()),
        [] => bail!("no automation called \"{name}\""),
        _ => bail!("more than one is called \"{name}\": say more of its name"),
    }
}

/// How a run went, in a few words.
pub fn went(r: &Value) -> String {
    let line = r["line"].as_str().unwrap_or_default();
    match r["how"].as_str() {
        Some("running") => "working now".into(),
        Some("quiet") => "nothing to report".into(),
        Some("skipped") => format!("skipped, {line}"),
        Some("failed") => format!("failed: {line}"),
        _ => line.to_string(),
    }
}

/// `args` as typed after `tazuna automations` or `/automations`, in folder `here`; `on`: the session's own model, and
/// whether it is a `chat`.
pub fn cli(base: &Path, args: &[String], here: &Path, on: Option<Value>) -> Result<String> {
    let rest = args.get(1..).unwrap_or_default();
    let name = || rest.join(" ");
    match args.first().map_or("list", String::as_str) {
        "list" => {
            let v = view(base);
            let rows: Vec<String> = list(&v).map(|a| {
                let place = a["dir"].as_str().map_or("chat".into(), |d| Path::new(d).file_name().unwrap_or_default().to_string_lossy().into_owned());
                let when = match a["next"].as_i64() { _ if a["on"] != true => "off".into(), Some(t) => format!("next {}", soon(t, now())), None => "over".into() };
                let last = a["runs"].as_array().and_then(|r| r.first()).map_or(String::new(), |r| format!("\n  {}  {}", soon(r["at"].as_i64().unwrap_or(0), now()), went(r)));
                format!("{}\n  {}, {place}, {when}{last}", a["name"].as_str().unwrap_or_default(), when_words(&a["when"]))
            }).collect();
            if rows.is_empty() {
                return Ok(format!("No automations yet. An automation is a message that sends itself.\n\n{HELP}"));
            }
            Ok(format!("{}\n\n{}", rows.join("\n"), if v["closed"] == true { "They run while tazuna is closed too (tazuna automations closed off)." } else { "They run while tazuna is open. While it is closed too: tazuna automations closed on" }))
        }
        "add" => {
            let when = typed(rest.first().context("when? tazuna automations help")?, now())?;
            let model = crate::models::start_model();
            let mut c = on.unwrap_or_else(|| json!({"model": model, "effort": crate::models::claude_start(model)}));
            (c["op"], c["when"], c["dir"], c["may"], c["on"]) = (json!("automation_save"), when, if c["chat"] == true { Value::Null } else { json!(here) }, json!("read"), json!(true));
            let (mut words, mut it) = (vec![], rest[1..].iter());
            while let Some(a) = it.next() {
                let mut val = || it.next().cloned().with_context(|| format!("{a} needs a value"));
                match a.as_str() {
                    "--may" => c["may"] = json!(val()?),
                    "--if" => c["only_if"] = json!({"kind": "command", "command": val()?}),
                    "--if-commits" => c["only_if"] = json!({"kind": "commits"}),
                    "--name" => c["name"] = json!(val()?),
                    "--in" => c["dir"] = json!(std::fs::canonicalize(here.join(val()?)).map(|p| platform::plain(&p)).context("no such folder")?),
                    "--chat" => c["dir"] = Value::Null,
                    "--model" => (c["model"], c["url"], c["key_env"]) = (json!(val()?), Value::Null, Value::Null),
                    "--effort" => c["effort"] = json!(val()?),
                    a if a.starts_with("--") => bail!("unknown flag {a}"),
                    a => words.push(a.to_string()),
                }
            }
            c["prompt"] = json!(words.join(" "));
            let id = op(base, &c)?.pop().unwrap_or_default();
            let v = view(base);
            let a = list(&v).find(|a| a["id"] == id).context("it was not kept")?;
            Ok(format!("\"{}\" is on: {}, next {}.{}", a["name"].as_str().unwrap_or_default(), when_words(&a["when"]), a["next"].as_i64().map_or("now".into(), |t| soon(t, now())),
                if v["closed"] == true { "" } else { " It runs while tazuna is open; while it is closed too: tazuna automations closed on" }))
        }
        "run" => {
            let a = named(base, &name())?;
            op(base, &json!({"op": "automation_run", "id": a["id"]}))?;
            Ok(format!("\"{}\" started: tazuna automations runs {}", a["name"].as_str().unwrap_or_default(), name()))
        }
        w @ ("on" | "off") => {
            let a = named(base, &name())?;
            op(base, &json!({"op": "automation_on", "id": a["id"], "on": w == "on"}))?;
            Ok(format!("\"{}\" is {w}", a["name"].as_str().unwrap_or_default()))
        }
        "remove" => {
            let a = named(base, &name())?;
            op(base, &json!({"op": "automation_remove", "id": a["id"]}))?;
            Ok(format!("\"{}\" is gone", a["name"].as_str().unwrap_or_default()))
        }
        "runs" => {
            let (a, v) = (named(base, &name())?, view(base));
            let rows: Vec<String> = list(&v).filter(|x| x["id"] == a["id"]).flat_map(|x| x["runs"].as_array().into_iter().flatten()).map(|r| {
                let cost = r["cost"].as_f64().filter(|c| *c > 0.0).map_or(String::new(), |c| format!("  ${c:.3}"));
                let left: String = r["left_out"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|l| format!("\n  left for you: {l}")).collect();
                let open = r["session"].as_str().map_or(String::new(), |s| format!("\n  tazuna --resume {s}"));
                format!("{}  {}{cost}{left}{open}", soon(r["at"].as_i64().unwrap_or(0), now()), went(r))
            }).collect();
            Ok(if rows.is_empty() { "Not run yet.".into() } else { rows.join("\n") })
        }
        "closed" => {
            let on = match rest.first().map(String::as_str) { Some("on") => true, Some("off") => false, _ => bail!("closed on, or closed off") };
            op(base, &json!({"op": "automations_closed", "on": on}))?;
            Ok(if on { "Automations run while tazuna is closed too: your computer starts it when one is due.".into() } else { "Automations run only while tazuna is open.".into() })
        }
        "help" | "--help" | "-h" => Ok(HELP.into()),
        o => bail!("automations {o}? {HELP}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tazuna-auto-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The Unix seconds of a time here.
    fn t(y: i64, mo: i64, d: i64, h: i64, m: i64) -> i64 {
        at(crate::accounts::days_from_civil(y, mo, d), h, m)
    }

    #[test]
    fn the_next_time_is_the_first_after_now_in_the_clocks_words() {
        // 2026-12-24 is a Thursday
        let now = t(2026, 12, 24, 10, 30);
        for (w, then) in [
            (json!({"kind": "hour"}), t(2026, 12, 24, 11, 0)),
            (json!({"kind": "day", "time": "09:00"}), t(2026, 12, 25, 9, 0)),
            (json!({"kind": "day", "time": "10:30"}), t(2026, 12, 25, 10, 30)),
            (json!({"kind": "day", "time": "23:59"}), t(2026, 12, 24, 23, 59)),
            (json!({"kind": "weekday", "time": "09:00"}), t(2026, 12, 25, 9, 0)),
            (json!({"kind": "week", "days": [1, 3], "time": "09:00"}), t(2026, 12, 28, 9, 0)),
            (json!({"kind": "week", "days": [4], "time": "09:00"}), t(2026, 12, 31, 9, 0)),
            (json!({"kind": "month", "day": 1, "time": "00:00"}), t(2027, 1, 1, 0, 0)),
            (json!({"kind": "month", "day": 31, "time": "09:00"}), t(2026, 12, 31, 9, 0)),
            (json!({"kind": "once", "at": now + 60}), now + 60),
        ] {
            assert_eq!(next(&w, now).map(moment), Some(moment(then)), "{w}");
        }
        // the last day of a short month, and a Friday's next weekday
        assert_eq!(next(&json!({"kind": "month", "day": 31, "time": "09:00"}), t(2027, 2, 1, 0, 0)).map(moment), Some("2027-02-28 09:00".into()));
        assert_eq!(next(&json!({"kind": "month", "day": 30, "time": "09:00"}), t(2028, 2, 1, 0, 0)).map(moment), Some("2028-02-29 09:00".into()));
        assert_eq!(next(&json!({"kind": "weekday", "time": "09:00"}), t(2026, 12, 25, 9, 0)).map(moment), Some("2026-12-28 09:00".into()));
        // over, never, and no times at all
        for w in [json!({"kind": "once", "at": now}), json!({"kind": "week", "days": [], "time": "09:00"}), json!({"kind": "day", "time": "24:00"}), json!({"kind": "day"}), json!({"kind": "often"}), json!(null)] {
            assert_eq!(next(&w, now), None, "{w}");
        }
        // a year of 09:00s: each day has one, also where the clocks change
        let (w, mut at) = (json!({"kind": "day", "time": "09:00"}), now);
        for i in 0..370 {
            at = next(&w, at).unwrap();
            assert_eq!(here(at), (here(now).0 + 1 + i, 9 * 3600), "{}", moment(at));
        }
        // and each hour follows the one before
        let mut at = now;
        for _ in 0..24 * 370 {
            let n = next(&json!({"kind": "hour"}), at).unwrap();
            assert!(n > at && n - at <= 7200 && here(n).1 % 3600 == 0, "{} after {}", moment(n), moment(at));
            at = n;
        }
    }

    #[test]
    fn a_line_in_the_terminal_keeps_its_message_as_typed() {
        let s = |t: &str| split(t).join("|");
        assert_eq!(s(" "), "");
        assert_eq!(s("run  Morning brief"), "run|Morning|brief");
        assert_eq!(s("add \"weekdays 09:00\" --if-commits Don't push, say \"done\"  and stop"), "add|weekdays 09:00|--if-commits|Don't push, say \"done\"  and stop");
        assert_eq!(s("add hourly --if 'test -e go' --name \"A b\" --may copy \"Read it\""), "add|hourly|--if|test -e go|--name|A b|--may|copy|Read it");
        assert_eq!(s("add reset 'tis so"), "add|reset|'tis so");
        assert_eq!(s("add \"daily 09:00"), "add|\"daily|09:00");
    }

    #[test]
    fn a_near_time_is_said_by_its_day() {
        let now = t(2026, 12, 24, 10, 30);
        assert_eq!([t(2026, 12, 24, 23, 59), t(2026, 12, 25, 0, 0), t(2026, 12, 23, 9, 5), t(2026, 12, 28, 9, 0), t(2026, 12, 20, 9, 0), t(2026, 12, 31, 9, 0)].map(|t| soon(t, now)),
            ["today 23:59", "tomorrow 00:00", "yesterday 09:05", "Mon 09:00", "Sun 09:00", "2026-12-31 09:00"]);
    }

    #[test]
    fn a_time_as_typed() {
        let now = t(2026, 12, 24, 10, 30);
        let w = |s: &str| typed(s, now).ok();
        assert_eq!(w("Weekdays 9:00"), Some(json!({"kind": "weekday", "time": "09:00"})));
        assert_eq!(w("thu,mon 09:05"), Some(json!({"kind": "week", "days": [1, 4], "time": "09:05"})));
        assert_eq!(w("sunday 09:05"), Some(json!({"kind": "week", "days": [7], "time": "09:05"})));
        assert_eq!(w("monthly last 09:00"), Some(json!({"kind": "month", "day": 31, "time": "09:00"})));
        assert_eq!(w("monthly 3 09:00"), Some(json!({"kind": "month", "day": 3, "time": "09:00"})));
        assert_eq!(w("10:00"), Some(json!({"kind": "once", "at": t(2026, 12, 25, 10, 0)})));
        assert_eq!(w("2027-01-04 09:00"), Some(json!({"kind": "once", "at": t(2027, 1, 4, 9, 0)})));
        for bad in ["", "soon", "daily", "daily 9", "monthly 32 09:00", "s 09:00", "2027-02-30 09:00", "2027-1 09:00", "mon,xx 09:00", "daily 09:00 x"] {
            assert_eq!(w(bad), None, "{bad}");
        }
    }

    #[test]
    fn what_was_missed_runs_once_and_only_one_takes_it() {
        let b = base("claim");
        let now = t(2026, 12, 24, 10, 30);
        let daily = |id: &str, time: &str, since: i64, on: bool| json!({"id": id, "on": on, "since": since, "when": {"kind": "day", "time": time}});
        let list = json!([
            daily("missed", "09:00", now - 5 * 86_400, true), daily("off", "09:00", now - 5 * 86_400, false), daily("later", "11:00", now - 60, true),
            daily("near", "11:00", now - 5 * 86_400, true), // yesterday's 11:00 was missed, today's is in half an hour
            {"id": "hourly", "on": true, "since": now - 3 * 3600, "when": {"kind": "hour"}},
            {"id": "waits", "on": true, "since": now, "retry_at": now - 5, "when": {"kind": "day", "time": "09:00"}},
            {"id": "once", "on": true, "since": now - 3 * 86_400, "when": {"kind": "once", "at": now - 2 * 86_400}}]);
        std::fs::write(b.join(LIST), json!({"closed": null, "list": list}).to_string()).unwrap();
        let took: Vec<(String, i64)> = std::thread::scope(|s| {
            let all: Vec<_> = (0..8).map(|_| s.spawn(|| claim(&b, now))).collect();
            all.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let took: Vec<(&str, String)> = took.iter().map(|(i, d)| (i.as_str(), moment(*d))).collect();
        assert_eq!(took, [("missed", "2026-12-20 09:00"), ("hourly", "2026-12-24 08:00"), ("waits", "2026-12-24 10:29"), ("once", "2026-12-22 10:30")].map(|(i, d)| (i, d.to_string())));
        let v = load(&b);
        let next: Vec<Option<String>> = super::list(&v).map(|a| due_at(a).map(moment)).collect();
        assert_eq!(next, [Some("2026-12-25 09:00"), None, Some("2026-12-24 11:00"), Some("2026-12-24 11:00"), Some("2026-12-24 11:00"), Some("2026-12-25 09:00"), None].map(|m| m.map(String::from)));
        // what the system is told: each time ahead, once
        assert_eq!(moments(&v, now, now + 86_400, 3).into_iter().map(moment).collect::<Vec<_>>(), ["2026-12-24 11:00", "2026-12-24 12:00", "2026-12-24 13:00"]);
        std::fs::write(b.join(LIST), json!({"closed": true, "list": [{"id": "m", "on": true, "when": {"kind": "month", "day": 3, "time": "09:00"}}]}).to_string()).unwrap();
        assert_eq!(moments(&load(&b), now, now + 366 * 86_400, 40).len(), 12, "a monthly one is told of too");
        std::fs::remove_dir_all(&b).unwrap();
    }

    #[test]
    fn a_change_is_checked_and_a_deleted_one_comes_back() {
        let b = base("op");
        let new = |f: Value| { let mut c = json!({"op": "automation_save", "prompt": "Read what came in\nand more", "dir": b, "may": "read", "on": true, "when": {"kind": "day", "time": "09:00"}, "model": "m"}); for (k, v) in f.as_object().unwrap() { c[k] = v.clone(); } c };
        for (f, why) in [(json!({"prompt": " "}), "no message"), (json!({"dir": "/not/there"}), "no such folder"), (json!({"may": "anything"}), "may read"), (json!({"may": "copy"}), "Git repository"), (json!({"dir": null, "may": "folder"}), "without a folder"),
            (json!({"when": {"kind": "once", "at": 5}}), "has passed"), (json!({"when": {"kind": "week", "days": [], "time": "09:00"}}), "no time"), (json!({"only_if": {"kind": "commits"}}), "Git repository"), (json!({"only_if": {"kind": "command", "command": ""}}), "no command"), (json!({"id": "gone"}), "gone")] {
            let e = format!("{:#}", op(&b, &new(f.clone())).unwrap_err());
            assert!(e.contains(why), "{f}: {e}");
        }
        assert!(!b.join(LIST).exists(), "nothing was kept of them");
        let id = op(&b, &new(json!({}))).unwrap().remove(0);
        let a = || list(&load(&b)).next().cloned();
        assert_eq!(a().unwrap()["name"], "Read what came in");
        // its clock starts over with a new time only
        set(&b, &id, json!({"since": 7, "seen": ["x"]}));
        op(&b, &new(json!({"id": id, "name": "Brief"}))).unwrap();
        assert_eq!((a().unwrap()["since"].clone(), a().unwrap()["name"].clone(), a().unwrap()["seen"].clone()), (json!(7), json!("Brief"), json!(["x"])));
        op(&b, &new(json!({"id": id, "when": {"kind": "day", "time": "10:00"}}))).unwrap();
        assert!(a().unwrap()["since"].as_i64().unwrap() > 7);
        op(&b, &json!({"op": "automation_on", "id": id, "on": false})).unwrap();
        assert_eq!(due_at(&a().unwrap()), None);
        op(&b, &json!({"op": "automation_remove", "id": id})).unwrap();
        assert!(a().is_none());
        op(&b, &json!({"op": "automation_remove", "id": id, "removed": false})).unwrap();
        assert_eq!(a().unwrap()["id"], id);
        assert!(op(&b, &json!({"op": "automation_remove", "id": id, "removed": false})).is_err() && list(&load(&b)).count() == 1, "back once");
        // a list that cannot be read is not written over
        std::fs::write(b.join(LIST), "{\"list\": [").unwrap();
        assert!(op(&b, &new(json!({}))).is_err());
        assert_eq!(std::fs::read_to_string(b.join(LIST)).unwrap(), "{\"list\": [");
        std::fs::remove_dir_all(&b).unwrap();
    }

    #[test]
    fn a_runs_lines_are_one_run_and_a_cut_off_one_is_said() {
        let b = base("runs");
        // two are a day old: one's number is another program's by now, the other slept with its computer
        let mut other = Command::new(if cfg!(windows) { "ping" } else { "sleep" }).args(if cfg!(windows) { &["-n", "30", "127.0.0.1"][..] } else { &["30"] }).stdout(Stdio::null()).spawn().unwrap();
        let gone = { let mut c = Command::new(std::env::current_exe().unwrap()).arg("--list").stdout(Stdio::null()).spawn().unwrap(); c.wait().unwrap(); c.id() };
        for l in [json!({"id": "1", "auto": "a", "at": now() - 90, "how": "running", "line": "", "pid": std::process::id()}), json!({"id": "2", "auto": "a", "at": now(), "how": "running", "pid": gone}),
            json!({"id": "1", "session": "s1"}), json!({"id": "1", "how": "done", "line": "Fine", "unread": true, "secs": 9, "cost": 0.02}), json!({"id": "3", "auto": "a", "at": now(), "how": "running"}),
            json!({"id": "4", "auto": "a", "at": now() - 200, "how": "running"}), json!({"id": "5", "auto": "a", "at": now() - 90_000, "how": "running", "pid": other.id()}), json!({"id": "9", "how": "done"}),
            json!({"id": "6", "auto": "a", "at": now() - 90_000, "how": "running", "pid": std::process::id()}),
            json!({"id": "1", "unread": false}), json!({"id": "2", "unread": false})] {
            say(&b, l).unwrap();
        }
        let r = runs(&b);
        let how: Vec<(&str, &str, bool)> = r.iter().map(|r| (r["id"].as_str().unwrap(), r["how"].as_str().unwrap(), r["unread"] == true)).collect();
        assert_eq!(how, [("1", "done", false), ("2", "failed", false), ("3", "running", false), ("4", "failed", true), ("5", "failed", true), ("6", "running", false)]);
        let _ = other.kill();
        let _ = other.wait();
        assert_eq!((went(&r[0]), went(&r[1])), ("Fine".into(), "failed: Cut off: tazuna or your computer stopped".into()));
        // its conversation is the run's until the user goes on with it
        let s = sessions(&b);
        assert!(s.contains_key("s1") && s.len() == 1);
        std::fs::remove_dir_all(&b).unwrap();
    }

    #[test]
    fn a_used_up_plan_waits_and_an_answer_is_a_line() {
        assert_eq!(used_up(None, 100, FULL), None);
        assert_eq!(used_up(Some((99.4, 80.0, 0, Some(500))), 100, FULL), None);
        assert_eq!(used_up(Some((100.0, 80.0, 0, Some(500))), 100, FULL).unwrap().1, 560);
        assert_eq!(used_up(Some((99.0, 80.0, 0, Some(500))), 100, 99.0).unwrap().1, 560, "where Claude pauses at 99%");
        assert_eq!(used_up(Some((3.0, 99.6, 0, Some(500))), 100, FULL).unwrap().1, 100 + 3 * 3600);
        assert_eq!(first_line("\n## **Two** commits, `a.rs`\n\nMore"), "Two commits, a.rs");
        assert_eq!(first_line("- one\n- two"), "one");
        assert_eq!(first_line(&"ä".repeat(300)).chars().count(), 161);
        assert_eq!(first_line(" \n"), "");
    }
}
