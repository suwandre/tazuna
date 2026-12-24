//! tazuna on your phone (docs/PHONE.md): the conversations of this computer, live, from any network. A process of its own,
//! the host (host.rs), holds the paired phones and carries everything sealed (seal.rs); each running tazuna is linked to it
//! on this computer (link.rs). Here: what is kept (`phone/phone.json`), and how the host starts.
//!
//! Nothing of it runs until a phone is set up: `phone/on` says that one is (or is being paired).

pub mod door;
pub mod files;
pub mod host;
pub mod link;
pub mod push;
pub mod relay;
pub mod seal;
pub mod serve;
pub mod tail;
pub mod view;
pub mod ws;

use crate::{mcpc::b64url, platform};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The relay that phones reach this computer through, and whose site has their page. (Another one, of your own: `relay` in
/// phone.json; TAZUNA_PHONE_RELAY while it is worked on; "": none.)
const RELAY: &str = "https://tazuna-phone.tazuna.workers.dev";

pub fn relay_of(conf: &Value) -> Option<String> {
    let set = std::env::var("TAZUNA_PHONE_RELAY").ok().or_else(|| conf["relay"].as_str().map(String::from));
    Some(set.unwrap_or_else(|| RELAY.into()).trim_end_matches('/').to_string()).filter(|r| !r.is_empty())
}

/// The file that says a phone is set up.
pub const ON: &str = "on";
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
    if on.exists() {
        return Ok(None);
    }
    if cmd["do"] == "pair" {
        platform::private_dir(&dir(base), true)?;
        std::fs::write(on, "")?;
        return Ok(None);
    }
    Ok(Some(none(&cmd["req"])))
}

/// How things stand with no phone set up.
pub fn none(req: &Value) -> Value {
    json!({"type": "phone", "req": req, "on": false, "phones": []})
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
        _ => bail!("Your conversations on your phone: open tazuna and send /phone, or Settings > Phone in the desktop app."),
    }
}

/// This computer's name, as its phones show it.
pub fn computer() -> String {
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
