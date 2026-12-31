//! Claude's conversations pause at 99% of the plan's 5 hours or of its week, and go on by themselves once that window has
//! started again (Settings: "Pause Claude at 99% of the plan", /pause-at-limit). Past 100% Claude ends a run in the middle, or
//! bills extra usage where the account has it on, and says so nowhere (bench/README.md, 2026-11).
//!
//! A run pauses between two of its steps, with no call to Claude under way: claude runs a hook before every tool call, its
//! subagents' too, and waits for its end (`hook`; tried on 2.1.358: a stop ends the hook, the held call then runs as if
//! nothing had been). A message sent meanwhile waits in tazuna (live.rs `hold`).
//!
//! What every tazuna here knows of the plan is one file in the data folder, there only while a window is full (`mark`): any
//! conversation's reading writes it, or takes it away, so that all of them stop at the same moment. Without it the hook is
//! one `test -f` of the shell claude runs hooks in, so it is always there and the switch works for runs at work too.

use anyhow::Result;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How full a window is when Claude's conversations pause (the event's own figure, in steps of 0.01).
const FULL: f64 = 0.99;
/// How long after a window's end it goes on (seconds): the service's clock is not this one.
const AFTER: u64 = 20;
/// The hook's time limit for claude (seconds): longer than a week's window lasts. claude's own is 60.
const LONGEST: u64 = 8 * 86_400;

/// A full window: "5-hour window" or "week", and when it starts again (Unix seconds).
#[derive(Clone, Debug, PartialEq)]
pub struct Full {
    pub window: &'static str,
    pub until: u64,
}

/// Where the switch is kept: "on", missing for off.
pub fn file() -> Option<PathBuf> {
    crate::platform::home().map(|h| h.join(".config/tazuna/pause-at-limit"))
}

/// Whether Claude's conversations pause: off until switched on, for open ones too (`TAZUNA_PAUSE_AT_LIMIT` for one start).
pub fn wanted() -> bool {
    wanted_in(std::env::var("TAZUNA_PAUSE_AT_LIMIT").ok().as_deref(), file().and_then(|f| std::fs::read_to_string(f).ok()).as_deref())
}

fn wanted_in(env: Option<&str>, file: Option<&str>) -> bool {
    matches!(env.or(file).map(str::trim), Some("1" | "on"))
}

/// The full windows and when each starts again, for every tazuna here.
fn mark() -> Option<PathBuf> {
    crate::labels::dir().ok().map(|d| d.join("plan-full.json"))
}

/// A reading of the plan from claude (`rate_limit_event`).
pub fn note(e: &Value) {
    if let Some(m) = mark() {
        note_in(&m, e, crate::session::unix_now());
    }
}

fn note_in(mark: &Path, e: &Value, now: u64) {
    let w = &e["rate_limit_info"]["unifiedWindows"];
    let read = |k: &str| Some((w[k]["utilization"].as_f64()?, w[k]["resetsAt"].as_u64()?));
    let (Some(five), Some(week)) = (read("five_hour"), read("seven_day")) else { return };
    let full: serde_json::Map<String, Value> = [("five_hour", five), ("seven_day", week)].into_iter()
        .filter(|(_, (used, until))| *used > FULL - 1e-6 && *until > now).map(|(k, (_, until))| (k.to_string(), json!(until))).collect();
    if full.is_empty() {
        let _ = std::fs::remove_file(mark);
    } else {
        // renamed into place: a hook never reads half of it
        let new = mark.with_extension(format!("{}.new", std::process::id()));
        let _ = std::fs::write(&new, Value::Object(full).to_string()).and_then(|()| std::fs::rename(&new, mark));
    }
}

/// The window that is full now; of two, the one that is longer. None too where the switch is off.
pub fn full() -> Option<Full> {
    full_in(&mark()?, crate::session::unix_now()).filter(|_| wanted())
}

fn full_in(mark: &Path, now: u64) -> Option<Full> {
    let v: Value = serde_json::from_slice(&std::fs::read(mark).ok()?).ok()?;
    [("five_hour", "5-hour window"), ("seven_day", "week")].into_iter()
        .filter_map(|(k, window)| Some(Full { window, until: v[k].as_u64().filter(|u| now < u + AFTER)? })).max_by_key(|f| f.until)
}

/// The hook as claude's `--settings` take it, for a conversation whose folder is `dir`.
pub fn settings(exe: &Path, dir: &Path) -> Option<Value> {
    let q = crate::platform::sh_quote;
    // (exec: a stop ends the process claude started, not a shell around it)
    let command = format!("if test -f {}; then exec {} pause-hook {}; fi", q(&mark()?), q(exe), q(dir));
    Some(json!({"matcher": "", "hooks": [{"type": "command", "command": command, "timeout": LONGEST}]}))
}

/// `tazuna pause-hook DIR`: ends once the conversation may take its next step.
pub fn hook(dir: &Path) -> Result<()> {
    std::io::copy(&mut std::io::stdin(), &mut std::io::sink())?;
    let seat = dir.join(format!("wait-{}", std::process::id()));
    let began_by = parent();
    // (the folder goes with the conversation, and claude may be gone without a word to its hooks)
    while full().is_some_and(|f| !goes_on(dir, f.until)) && dir.is_dir() && parent() == began_by {
        if !seat.exists() {
            let _ = std::fs::write(&seat, "");
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    let _ = std::fs::remove_file(&seat);
    Ok(())
}

#[cfg(unix)]
fn parent() -> u32 {
    std::os::unix::process::parent_id()
}
#[cfg(not(unix))]
fn parent() -> u32 {
    0
}

/// The user said to go on in this conversation, up to that window's end.
pub fn go_on(dir: &Path, until: u64) -> std::io::Result<()> {
    std::fs::write(dir.join("go"), until.to_string())
}

fn goes_on(dir: &Path, until: u64) -> bool {
    std::fs::read_to_string(dir.join("go")).ok().and_then(|t| t.trim().parse::<u64>().ok()).is_some_and(|t| t >= until)
}

/// Whether a step of the conversation is held now. A hook that a stop ended leaves its file: gone with its process.
pub fn waits(dir: &Path) -> bool {
    let mut any = false;
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if let Some(pid) = f.file_name().to_str().and_then(|n| n.strip_prefix("wait-")?.parse().ok()) {
            if crate::platform::lives(pid) {
                any = true;
            } else {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }
    any
}

/// When a window starts again, as a person says it: "06:50", from tomorrow on with its day ("Sat 03:00").
pub fn moment(until: u64) -> String {
    let (day, s) = crate::automations::here(until as i64);
    let time = format!("{:02}:{:02}", s / 3600, s % 3600 / 60);
    if day == crate::automations::here(crate::session::unix_now() as i64).0 {
        return time;
    }
    format!("{} {time}", ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][(day + 3).rem_euclid(7) as usize])
}

/// "at 06:50" or "Sat 03:00", after "goes on".
pub fn when(until: u64) -> String {
    let m = moment(until);
    if m.contains(' ') { m } else { format!("at {m}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(five: f64, five_at: u64, week: f64, week_at: u64) -> Value {
        json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"five_hour": {"utilization": five, "resetsAt": five_at}, "seven_day": {"utilization": week, "resetsAt": week_at}}}})
    }

    #[test]
    fn a_full_window_is_marked_until_it_starts_again() {
        let dir = std::env::temp_dir().join(format!("tz-pause-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let m = dir.join("plan-full.json");
        note_in(&m, &read(0.98, 5_000, 0.5, 90_000), 1_000);
        assert!(!m.exists() && full_in(&m, 1_000).is_none());
        note_in(&m, &read(0.99, 5_000, 0.5, 90_000), 1_000);
        assert_eq!(full_in(&m, 1_000), Some(Full { window: "5-hour window", until: 5_000 }));
        assert!(full_in(&m, 5_010).is_some() && full_in(&m, 5_020).is_none(), "a little after its end");
        note_in(&m, &read(1.0, 5_000, 0.99, 90_000), 1_000);
        assert_eq!(full_in(&m, 1_000), Some(Full { window: "week", until: 90_000 }), "both: the longer one");
        assert_eq!(full_in(&m, 6_000).unwrap().window, "week");
        // an old reading whose window is over, one without its windows, and the next one with room again
        note_in(&m, &read(1.0, 900, 0.5, 90_000), 1_000);
        assert!(!m.exists());
        note_in(&m, &read(0.99, 5_000, 0.5, 90_000), 1_000);
        note_in(&m, &json!({"rate_limit_info": {"status": "allowed"}}), 1_000);
        assert!(m.exists(), "a reading that says nothing of them changes nothing");
        note_in(&m, &read(0.02, 23_000, 0.5, 90_000), 1_000);
        assert!(!m.exists());
        std::fs::write(&m, "{half").unwrap();
        assert!(full_in(&m, 1_000).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn it_is_off_until_switched_on() {
        assert!(!wanted_in(None, None) && !wanted_in(None, Some("off")) && !wanted_in(Some("0"), Some("on")));
        assert!(wanted_in(None, Some("on\n")) && wanted_in(Some("1"), None));
    }

    #[test]
    fn a_seat_counts_while_its_process_is_there_and_go_on_holds_for_that_window() {
        let dir = std::env::temp_dir().join(format!("tz-seat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!waits(&dir) && !waits(&dir.join("none")));
        std::fs::write(dir.join(format!("wait-{}", std::process::id())), "").unwrap();
        assert!(waits(&dir));
        std::fs::remove_file(dir.join(format!("wait-{}", std::process::id()))).unwrap();
        let mut gone = std::process::Command::new(std::env::current_exe().unwrap()).arg("--list").stdout(std::process::Stdio::null()).spawn().unwrap();
        let pid = gone.id();
        gone.wait().unwrap();
        std::fs::write(dir.join(format!("wait-{pid}")), "").unwrap();
        assert!(!waits(&dir) && !dir.join(format!("wait-{pid}")).exists(), "left by a hook that a stop ended");
        assert!(!goes_on(&dir, 5_000));
        go_on(&dir, 5_000).unwrap();
        assert!(goes_on(&dir, 5_000) && !goes_on(&dir, 23_000), "not for the next window");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
