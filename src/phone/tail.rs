//! The second way a phone comes here: the user's own Tailscale network, with no server of ours in between. `tailscale serve`
//! hands what comes to this computer's name in it on to the host's door on 127.0.0.1 (serve.rs), with a certificate a
//! browser takes. It runs in front, as a child of the host: when that ends nothing of it is left set up.

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Where it is reached: a port of its own, 443 may be taken by something else the user serves.
const PORT: u16 = 7443;

/// What is missing on the way to a first phone, in the order it is done: Settings > Phone and `/phone` show them as steps.
const INSTALL: &str = "Tailscale is not installed on this computer.";
pub const CONNECT: &str = "Tailscale is not connected on this computer.";
const HTTPS: &str = "Your Tailscale network has no HTTPS certificates yet.";

/// The step that `why` (what `up` came to) is stuck at, from 1.
pub fn step(why: &str) -> Option<usize> {
    [INSTALL, CONNECT, HTTPS].iter().position(|s| *s == why).map(|i| i + 1)
}

/// Its process, for as long as it runs. A host that was killed leaves it running, and it keeps the address for a door that is
/// gone: the next host finds it here and ends it.
const LEFT: &str = "tail.pid";

pub struct Tail {
    child: Child,
    left: PathBuf,
    /// this computer in that network, with the port
    pub at: String,
}

impl Tail {
    pub fn ended(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Tail {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.left);
    }
}

/// Ends what an earlier host left running, if the process of that number is still the one.
fn end_left(left: &Path) {
    let Some(pid) = std::fs::read_to_string(left).ok().and_then(|t| t.trim().parse::<u32>().ok()) else { return };
    if is_ours(pid) {
        crate::platform::kill(pid);
        let t = Instant::now();
        while crate::platform::lives(pid) && t.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = std::fs::remove_file(left);
}

/// Whether process `pid` is a `tailscale serve` of a host's.
fn is_ours(pid: u32) -> bool {
    let mut c = if cfg!(windows) { Command::new("tasklist") } else { Command::new("ps") };
    if cfg!(windows) {
        c.args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]);
    } else {
        c.args(["-p", &pid.to_string(), "-o", "command="]);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let what = if cfg!(windows) { "tailscale".into() } else { format!("serve --yes --https={PORT} ") };
    c.output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&what))
}

fn tool() -> Command {
    // (a Mac's app has it inside, and Windows' installer does not always put it on the PATH of what runs already)
    let known = ["/Applications/Tailscale.app/Contents/MacOS/Tailscale", "C:\\Program Files\\Tailscale\\tailscale.exe"].map(PathBuf::from).into_iter().find(|p| p.is_file());
    let mut c = Command::new(std::env::var_os("TAZUNA_TAILSCALE").map(PathBuf::from).or(known).unwrap_or_else(|| "tailscale".into()));
    // (the app itself would open instead)
    c.env("TAILSCALE_BE_CLI", "1").stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

/// This computer's name in the network, from `tailscale status --json`: why there is none, as the window says it.
fn name(status: &Value) -> Result<String> {
    ensure!(status["BackendState"] == "Running", CONNECT);
    let name = status["Self"]["DNSName"].as_str().unwrap_or_default().trim_end_matches('.');
    ensure!(!name.is_empty() && status["CertDomains"].as_array().is_some_and(|d| d.iter().any(|d| d == name)),
        HTTPS);
    Ok(name.into())
}

/// Hands on to `port` here. Takes a second or two. `dir`: the phone's folder (`LEFT`).
pub fn up(dir: &Path, port: u16) -> Result<Tail> {
    let left = dir.join(LEFT);
    end_left(&left);
    let out = tool().args(["status", "--json"]).stderr(Stdio::null()).output().ok().context(INSTALL)?;
    let name = name(&serde_json::from_slice(&out.stdout).ok().context(CONNECT)?)?;
    let mut child = tool().args(["serve", "--yes", &format!("--https={PORT}"), &format!("http://127.0.0.1:{port}")]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("Tailscale did not start.")?;
    let _ = std::fs::write(&left, child.id().to_string());
    // it says where it is reached once it is, or what is missing
    let (tx, rx) = channel();
    let both: [Option<Box<dyn Read + Send>>; 2] = [child.stdout.take().map(|s| Box::new(s) as _), child.stderr.take().map(|s| Box::new(s) as _)];
    for s in both.into_iter().flatten() {
        let tx = tx.clone();
        std::thread::spawn(move || BufReader::new(s).lines().map_while(Result::ok).for_each(|l| drop(tx.send(l))));
    }
    drop(tx);
    let mut tail = Tail { child, left, at: format!("{name}:{PORT}") };
    let mut said = vec![];
    loop {
        match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(l) if l.contains(&format!("https://{}", tail.at)) => return Ok(tail),
            Ok(l) => said.extend(Some(l.trim().to_string()).filter(|l| !l.is_empty())),
            Err(RecvTimeoutError::Timeout) => bail!("Tailscale does not hand on: {}", short(&said)),
            Err(RecvTimeoutError::Disconnected) => {
                let _ = tail.child.wait();
                bail!("Tailscale said: {}", short(&said));
            }
        }
    }
}

/// Opens this computer's address once: Tailscale gets the certificate with the first connection, which took 15 seconds, and a
/// phone would look at an empty page for as long. (Where that fails a phone may still come: nothing is said about it.)
pub fn first_look(at: &str) {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).http_status_as_error(false).build().into();
    let _ = agent.get(format!("https://{at}/code")).call();
}

fn short(said: &[String]) -> String {
    if said.is_empty() { "nothing".into() } else { crate::session::shown(&said.join(" "), 300) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    #[cfg(unix)]
    fn only_what_a_host_left_is_ended() {
        let left = std::env::temp_dir().join(format!("tz-tail-{}", std::process::id()));
        // (a stand-in that has the same words in its command)
        let run = |words: &str| Command::new("sh").args(["-c", "while :; do sleep 0.2; done"]).args(words.split(' ')).spawn().unwrap();
        for (words, ends) in [("tailscale serve --yes --https=7443 http://127.0.0.1:1", true), ("tailscale serve --yes --https=8443 http://127.0.0.1:1", false)] {
            let mut c = run(words);
            std::fs::write(&left, c.id().to_string()).unwrap();
            // (it is this test's own child: gone for `lives` only once it was waited for)
            let t = std::thread::spawn({ let left = left.clone(); move || end_left(&left) });
            let gone = (0..50).any(|_| { std::thread::sleep(Duration::from_millis(20)); c.try_wait().unwrap().is_some() });
            t.join().unwrap();
            let _ = c.kill();
            let _ = c.wait();
            assert_eq!((gone, left.exists()), (ends, false), "{words}");
        }
        end_left(&left);
    }

    #[test]
    fn what_is_missing_is_named() {
        let s = json!({"BackendState": "Running", "Self": {"DNSName": "pc.a-b.ts.net."}, "CertDomains": ["pc.a-b.ts.net"]});
        assert_eq!(name(&s).unwrap(), "pc.a-b.ts.net");
        assert!(name(&json!({"BackendState": "Stopped"})).unwrap_err().to_string().contains("not connected"));
        assert!(name(&json!({"BackendState": "Running", "Self": {"DNSName": "pc.a-b.ts.net."}, "CertDomains": null})).unwrap_err().to_string().contains("HTTPS certificates"));
        assert_eq!([INSTALL, CONNECT, HTTPS, "Tailscale said: x"].map(step), [Some(1), Some(2), Some(3), None]);
    }
}
