//! tazuna on your phone (docs/PHONE.md): the conversations of this computer, live, from any network. A process of its own,
//! the host (host.rs), holds the paired phones and carries everything sealed (seal.rs); each running tazuna is linked to it
//! on this computer (link.rs). Here: what is kept (`phone/phone.json`), and how the host starts.
//!
//! Nothing of it runs until a phone is set up: `phone/on` says that one is (or is being paired). Another computer of the
//! user's is let in by the same host (docs/COMPUTERS.md): `phone/pcs` says that one is linked.

pub mod door;
pub mod files;
pub mod host;
pub mod line;
pub mod link;
pub mod near;
pub mod pages;
pub mod push;
pub mod relay;
pub mod seal;
pub mod serve;
pub mod shell;
pub mod shells;
pub mod tail;
pub mod tunnel;
pub mod view;
pub mod ws;

use crate::{mcpc::b64url, platform};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The relay that phones reach this computer through, and whose site has their page: `relay` in phone.json, set with `tazuna
/// phone relay` (TAZUNA_PHONE_RELAY while it is worked on). None is set by itself: ours serves its owner's computers alone, so
/// phones come through Tailscale (ROADMAP.md, 2026-12-25).
pub fn relay_of(conf: &Value) -> Option<String> {
    let set = std::env::var("TAZUNA_PHONE_RELAY").ok().or_else(|| conf["relay"].as_str().map(String::from));
    set.map(|r| r.trim_end_matches('/').to_string()).filter(|r| !r.is_empty())
}

/// `tazuna phone relay [URL|off]`: the relay phones may come through, or which one that is.
fn relay(base: &Path, to: Option<&str>) -> Result<String> {
    let site = match to {
        None => {
            let conf = load(base);
            // (nothing is made for a look: the key comes with the first phone or relay)
            return Ok(relay_of(&conf).map_or_else(|| "No relay is set: phones come through Tailscale. Another way: tazuna phone relay https://ADDRESS".into(), |r| format!("Phones may come through {r}, where this computer is {}.", key(base).map_or_else(|e| format!("not known ({e:#})"), |k| relay::room(&k)))));
        }
        Some("off") => String::new(),
        Some(r) => {
            let r = r.trim_end_matches('/');
            let here = ["http://127.0.0.1", "http://localhost"].iter().any(|h| r.strip_prefix(h).is_some_and(|p| p.is_empty() || p.starts_with(':')));
            let named = r.strip_prefix("https://").is_some_and(|h| !h.is_empty() && !h.contains(['/', '?', '#', ' ', '@']));
            anyhow::ensure!(here || named, "{r:?} is no relay's address. It begins with https:// and ends with the name: https://phone.example.com");
            r.to_string()
        }
    };
    // ("": none is wanted, not the one another computer has either: host/pcs.rs)
    update(base, |c| {
        c["relay"] = json!(site);
        Ok(())
    })?;
    if site.is_empty() {
        return Ok("No relay any more: phones come through Tailscale. Those that came through it have to be connected again.".into());
    }
    Ok(format!("Phones may come through {site} now. Which way they come is in /phone, under \"Goes through\".\nA relay that serves chosen computers alone knows this one as {}", relay::room(&key(base)?)))
}

/// The file that says a phone is set up.
pub const ON: &str = "on";
/// The file that says another of the user's computers is linked (sync.rs).
pub const PCS: &str = "pcs";
const KEPT: &str = "phone.json";

pub fn dir(base: &Path) -> PathBuf {
    base.join("phone")
}

/// What is kept: this computer's key, its phones and the settings. An empty one where nothing is yet.
pub fn load(base: &Path) -> Value {
    std::fs::read(dir(base).join(KEPT)).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(Value::is_object).unwrap_or_else(|| json!({"phones": []}))
}

/// Changes it, with no other tazuna in between.
pub fn update<R>(base: &Path, f: impl FnOnce(&mut Value) -> Result<R>) -> Result<R> {
    let d = dir(base);
    platform::private_dir(&d, true)?;
    let lock = File::options().create(true).truncate(false).write(true).open(d.join("phone.lock"))?;
    lock.lock()?;
    let path = d.join(KEPT);
    // one that cannot be read is not written over: the phones' keys are in it
    if path.exists() && std::fs::read(&path).ok().and_then(|t| serde_json::from_slice::<Value>(&t).ok()).is_none_or(|v| !v["phones"].is_array()) {
        bail!("{} cannot be read", path.display());
    }
    let was = load(base);
    let mut v = was.clone();
    let r = f(&mut v)?;
    if v != was {
        let new = d.join("phone.json.new");
        let _ = std::fs::remove_file(&new);
        std::io::Write::write_all(&mut platform::private_file(&new, true)?, &serde_json::to_vec_pretty(&v)?)?;
        std::fs::rename(&new, &path)?;
    }
    Ok(r)
}

/// This computer's signing key, made the first time.
pub fn key(base: &Path) -> Result<seal::Key> {
    let kept = update(base, |v| {
        if v["key"].is_null() {
            v["key"] = json!(b64url(&seal::Key::make()?));
        }
        Ok(v["key"].as_str().unwrap_or_default().to_string())
    })?;
    seal::Key::from(&crate::oauth::unb64url(&kept)?)
}

/// What the window asks before the host is there: how things stand with no phone set up is said here; pairing one switches it
/// on. None: the host answers.
pub fn wanted(base: &Path, cmd: &Value) -> Result<Option<Value>> {
    let on = dir(base).join(ON);
    // (what new conversations start on here: another computer starts some too)
    if on.exists() || cmd["do"] == "start" && dir(base).join(PCS).exists() {
        return Ok(None);
    }
    if cmd["do"] == "pair" {
        platform::private_dir(&dir(base), true)?;
        std::fs::write(on, "")?;
        return Ok(None);
    }
    Ok(Some(none(base, &cmd["req"])))
}

/// Whether another computer of the user's is there to be let in: its host runs beside the user's tazunas then.
pub fn beside(base: &Path, any: bool) {
    let at = dir(base).join(PCS);
    if any && !at.exists() {
        let _ = platform::private_dir(&dir(base), true).and_then(|()| Ok(std::fs::write(at, "")?));
    } else if !any {
        let _ = std::fs::remove_file(at);
        // (what was kept of them to read; the host may not run)
        let _ = std::fs::remove_dir_all(base.join("far"));
    }
}

/// How things stand with no phone set up.
pub fn none(base: &Path, req: &Value) -> Value {
    json!({"type": "phone", "req": req, "on": false, "phones": [], "relay": relay_of(&load(base)).is_some()})
}

/// The host, in a process of its own that stays when this one ends. One that runs already is the only one (its lock).
pub fn start_host(_base: &Path) {
    let Ok(me) = std::env::current_exe() else { return };
    let mut cmd = Command::new(me);
    cmd.args(["phone", "host"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    if let Ok(mut c) = platform::detach(&mut cmd).spawn() {
        std::thread::spawn(move || c.wait());
    }
}

/// `tazuna phone`.
pub fn main(args: &[String]) -> Result<()> {
    let base = crate::labels::dir()?;
    match args.first().map(String::as_str) {
        // --stay: the system started it at login (wake.rs): one that runs already is waited for, not left alone
        Some("host") => host::run(&base, args.get(1).is_some_and(|a| a == "--stay")),
        Some("relay") => {
            println!("{}", relay(&base, args.get(1).map(String::as_str))?);
            Ok(())
        }
        _ => bail!("Your conversations on your phone: open tazuna and send /phone, or Settings > Phone in the desktop app."),
    }
}

/// This computer's name, as the user's phones and other computers show it. (TAZUNA_COMPUTER: one of the user's own.)
pub fn computer() -> String {
    if let Some(n) = std::env::var("TAZUNA_COMPUTER").ok().map(|n| crate::session::shown(n.trim(), 40)).filter(|n| !n.is_empty()) {
        return n;
    }
    let run = |c: &str, a: &[&str]| Command::new(c).args(a).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|n| !n.is_empty());
    let name = if cfg!(target_os = "macos") { run("scutil", &["--get", "ComputerName"]) } else { std::env::var("COMPUTERNAME").ok().or_else(|| run("hostname", &[])) };
    name.map_or_else(|| "Computer".into(), |n| n.trim_end_matches(".local").chars().take(40).collect())
}

/// Seconds since 1970.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// One lock on `name` in the phone's folder, held while the file lives; None: another has it (`wait`: until it has not).
pub fn only_one(base: &Path, name: &str, wait: bool) -> Result<Option<File>> {
    platform::private_dir(&dir(base), true)?;
    let f = File::options().create(true).truncate(false).write(true).open(dir(base).join(name)).with_context(|| format!("opening {name}"))?;
    if wait {
        f.lock()?;
        return Ok(Some(f));
    }
    Ok(f.try_lock().is_ok().then_some(f))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_relay_is_set_by_itself_and_only_an_address_is_taken() {
        let b = std::env::temp_dir().join(format!("tz-relay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&b);
        std::fs::create_dir_all(&b).unwrap();
        assert!(relay_of(&load(&b)).is_none() && relay(&b, None).unwrap().starts_with("No relay is set"));
        assert!(!dir(&b).exists(), "nothing is made for a look");
        for no in ["phone.example.com", "https://", "https://a.b/c", "https://me@a.b", "http://a.b", "http://127.0.0.1x"] {
            assert!(relay(&b, Some(no)).unwrap_err().to_string().contains("is no relay's address"), "{no}");
        }
        let said = relay(&b, Some("https://phone.example.com/")).unwrap();
        let room = said.rsplit(' ').next().unwrap();
        assert_eq!((relay_of(&load(&b)).as_deref(), room.len()), (Some("https://phone.example.com"), 22));
        assert!(relay(&b, None).unwrap().contains(room));
        assert!(relay(&b, Some("http://127.0.0.1:8787")).is_ok() && relay(&b, Some("off")).unwrap().starts_with("No relay any more"));
        assert!(relay_of(&load(&b)).is_none());
        std::fs::remove_dir_all(&b).unwrap();
    }
}
