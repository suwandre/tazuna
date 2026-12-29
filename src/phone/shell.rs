//! `tazuna shell COMPUTER [FOLDER]`: a terminal on another of the user's computers, as ssh opens one, once that computer
//! allowed it. The host here keeps the way there (shells.rs); this is the screen and the keys. With `--pipe` it is neither:
//! the desktop window's Terminal tab says and hears the frames itself (desktop/src-tauri/src/pty.rs).

use super::{link, load, start_host};
use crate::{far::{list::short_name, split}, pty::{self, put, take}, session::shown, sync};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::io::{BufReader, IsTerminal, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

/// The host may have to be started first, or makes way for a later one.
const STARTS: Duration = Duration::from_secs(12);

pub fn main(args: &[String]) -> Result<i32> {
    let base = crate::labels::dir()?;
    if let Some(["--pipe", pc, dir, cols, rows]) = args.iter().map(String::as_str).collect::<Vec<_>>().get(..5) {
        return pipe(&base, &json!({"pc": pc, "dir": dir, "cols": cols.parse::<u16>()?, "rows": rows.parse::<u16>()?}));
    }
    let known = sync::computers(&base).context("No other computer is linked. Link one in tazuna: /sync")?;
    let others: Vec<(String, String)> = known.all.iter().filter(|c| c["gone"].is_null() && c["id"] != known.here.as_str()).filter_map(|c| Some((c["id"].as_str()?.to_string(), c["name"].as_str()?.to_string()))).collect();
    let all = others.iter().map(|o| shown(&short_name(&o.1), 60)).collect::<Vec<_>>().join(", ");
    let Some(name) = args.first() else { bail!("tazuna shell COMPUTER [FOLDER]: a terminal there. Your computers: {all}") };
    let (id, name) = which(&others, name).with_context(|| format!("There is no computer {:?}. Yours: {all}", shown(name, 60)))?;
    allowed(&load(&base)["pcs"], &id, &name)?;
    ensure!(std::io::stdin().is_terminal() && std::io::stdout().is_terminal(), "tazuna shell needs a terminal here too.");
    let dir = args.get(1).map_or("~", |d| split(d).map_or(d.as_str(), |s| s.1));
    screen(&base, &id, &name, dir)
}

/// The computer that is meant: its name in the account, or how it is called beside a chat, or how one of these begins.
fn which(others: &[(String, String)], said: &str) -> Option<(String, String)> {
    let said = said.trim().to_lowercase();
    let is = |f: &dyn Fn(&str) -> bool| others.iter().find(|(id, n)| *id == said || f(&n.to_lowercase()) || f(&short_name(n).to_lowercase())).cloned();
    others.iter().find(|o| o.0.eq_ignore_ascii_case(&said)).cloned().or_else(|| is(&|n| n == said)).or_else(|| is(&|n| !said.is_empty() && n.starts_with(&said))).map(|(id, n)| (id, shown(&short_name(&n), 60)))
}

/// Whether computer `id` gives this one a terminal, as it said last; else what is to be done for it.
fn allowed(pcs: &Value, id: &str, name: &str) -> Result<()> {
    let p = pcs.as_array().into_iter().flatten().find(|p| p["id"] == id).unwrap_or(&Value::Null);
    ensure!(p["calls"] == true && matches!(p["gives"].as_str(), Some("read" | "write")), "{name}'s chats are not open to this computer yet. In tazuna: /resume, and pick {name}.");
    ensure!(p["gives"] == "write", "{name} lets this computer only read. More is chosen there, in Settings, Sync.");
    ensure!(p["gives_term"].is_string(), "The tazuna on {name} cannot do this yet. Update it there.");
    ensure!(p["gives_term"] == "yes", "{name} gives this computer no terminal yet. Ask for one: open one of its chats in tazuna and send /terminal.");
    Ok(())
}

/// The way to the host here, which is started where it is not there.
fn connect(base: &Path, m: &Value) -> Result<(TcpStream, BufReader<TcpStream>)> {
    let since = Instant::now();
    loop {
        match link::connect(base, Some(m)) {
            Ok(c) => return Ok(c),
            Err(e) if since.elapsed() > STARTS => return Err(e.context("tazuna's host on this computer does not answer")),
            Err(_) => start_host(base),
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

/// Frames in on this program's input and out on its output, as they are.
fn pipe(base: &Path, m: &Value) -> Result<i32> {
    let (mut w, mut r) = match connect(base, m) {
        Ok(c) => c,
        Err(e) => {
            put(&mut std::io::stdout().lock(), pty::NONE, format!("{e:#}").as_bytes())?;
            return Ok(1);
        }
    };
    let end = w.try_clone()?;
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut w);
        let _ = end.shutdown(Shutdown::Both);
    });
    let (mut out, mut b) = (std::io::stdout().lock(), vec![0; 64 << 10]);
    while let Ok(n @ 1..) = r.read(&mut b) {
        // (each as it comes: somebody watches it)
        out.write_all(&b[..n])?;
        out.flush()?;
    }
    Ok(0)
}

/// The terminal as programs need it, and as it was again afterwards.
struct Raw {
    #[cfg(windows)]
    was: Option<[u32; 2]>,
}

impl Raw {
    fn new() -> Result<Self> {
        #[cfg(windows)]
        let was = console::modes();
        ratatui::crossterm::terminal::enable_raw_mode()?;
        // keys as the programs there read them, and drawn as they draw
        #[cfg(windows)]
        console::vt();
        Ok(Self { #[cfg(windows)] was })
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        let _ = ratatui::crossterm::terminal::disable_raw_mode();
        #[cfg(windows)]
        if let Some(m) = self.was {
            console::set(m);
        }
    }
}

#[cfg(windows)]
mod console {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(n: u32) -> *mut core::ffi::c_void;
        fn GetConsoleMode(h: *mut core::ffi::c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(h: *mut core::ffi::c_void, mode: u32) -> i32;
    }
    /// Its input and its output, by the system's numbers for them.
    const BOTH: [u32; 2] = [-10i32 as u32, -11i32 as u32];

    pub fn modes() -> Option<[u32; 2]> {
        let mut m = [0; 2];
        // SAFETY: each call fills one of these numbers, or says that it did not
        BOTH.iter().zip(&mut m).all(|(h, m)| unsafe { GetConsoleMode(GetStdHandle(*h), m) } != 0).then_some(m)
    }

    pub fn set(m: [u32; 2]) {
        // SAFETY: plain numbers; a mode it does not know is refused
        BOTH.iter().zip(m).for_each(|(h, m)| unsafe { drop(SetConsoleMode(GetStdHandle(*h), m)) });
    }

    /// Input: escape sequences for keys (0x200), no lines, no echo, no Ctrl-C of its own (0x1, 0x2, 0x4); windows' and the
    /// mouse's news as they were. Output: processed (0x1), sequences (0x4), no line end moved by itself (0x8).
    pub fn vt() {
        if let Some([i, o]) = modes() {
            set([i & !0x7 | 0x200, o | 0x1 | 0x4 | 0x8]);
        }
    }
}

/// What a program that broke off may have left on: the other screen, the mouse, marked pastes, a hidden cursor, colours.
const BACK: &[u8] = b"\x1b[?1049l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?2004l\x1b[?25h\x1b[0m\r\n";

fn screen(base: &Path, id: &str, name: &str, dir: &str) -> Result<i32> {
    let size = || ratatui::crossterm::terminal::size().unwrap_or((80, 24));
    let (cols, rows) = size();
    let (w, mut r) = connect(base, &json!({"pc": id, "dir": dir, "cols": cols, "rows": rows}))?;
    let (w, off, over) = (Arc::new(Mutex::new(w)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let say = |w: &Arc<Mutex<TcpStream>>, kind: u8, b: &[u8]| put(&mut *w.lock().unwrap_or_else(PoisonError::into_inner), kind, b);
    let raw = Raw::new()?;
    // the keys
    let (to, away) = (w.clone(), off.clone());
    std::thread::spawn(move || {
        let (mut keys, mut b) = (std::io::stdin().lock(), vec![0; 8 << 10]);
        loop {
            let n = match keys.read(&mut b) {
                // (Windows says so for Ctrl-Z)
                Ok(0) if cfg!(windows) => {
                    b[0] = 26;
                    1
                }
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            if away.load(Ordering::Relaxed) {
                // (nobody hears it: a sound, and the way out)
                if b[..n].contains(&3) {
                    break;
                }
                let _ = std::io::stdout().write_all(b"\x07").and_then(|()| std::io::stdout().flush());
            } else if say(&to, pty::INPUT, &b[..n]).is_err() {
                return;
            }
        }
        let _ = to.lock().unwrap_or_else(PoisonError::into_inner).shutdown(Shutdown::Both);
    });
    // its size, looked at now and then: every system tells of it in another way
    let (to, ends) = (w.clone(), over.clone());
    std::thread::spawn(move || {
        let mut was = (cols, rows);
        while !ends.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(150));
            let now = size();
            if std::mem::replace(&mut was, now) != now && say(&to, pty::RESIZE, &pty::dims(now.0, now.1)).is_err() {
                return;
            }
        }
    });
    let mut out = std::io::stdout();
    let mut said = |b: &[u8]| out.write_all(b).and_then(|()| out.flush());
    let end = loop {
        let Ok((kind, b)) = take(&mut r) else { break Err(anyhow::anyhow!("{name} cannot be reached.")) };
        match kind {
            pty::OUTPUT => said(&b)?,
            pty::DROPPED => said(b"\x07")?,
            // (in the title: anything on the screen is the program's there)
            pty::LINE => {
                let gone = b != [1];
                if off.swap(gone, Ordering::Relaxed) != gone {
                    said(&if gone { format!("\x1b[22;2t\x1b]2;{name} cannot be reached. What runs there goes on. ctrl-c leaves\x07").into_bytes() } else { b"\x1b[23;2t".to_vec() })?;
                }
            }
            pty::ENDED => break Ok(serde_json::from_slice::<Value>(&b).unwrap_or_default()),
            pty::NONE => break Err(anyhow::anyhow!("{}", shown(&String::from_utf8_lossy(&b), 300))),
            _ => {}
        }
    };
    over.store(true, Ordering::Relaxed);
    if off.load(Ordering::Relaxed) {
        let _ = said(b"\x1b[23;2t");
    }
    if end.is_err() {
        let _ = said(BACK);
    }
    drop(raw);
    let v = end?;
    if let Some(s) = v["signal"].as_str() {
        eprintln!("{}", shown(s, 100));
    }
    Ok(v["code"].as_i64().map_or(0, |c| c as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_is_found_by_how_it_is_called() {
        let all = [("Ab1".to_string(), "Ann's MacBook Pro".to_string()), ("Cd2".into(), "PC 1".into()), ("Ef3".into(), "PC 10".into())];
        for (said, id) in [("pc 1", "Cd2"), ("PC 10", "Ef3"), ("pc", "Cd2"), ("ann", "Ab1"), ("ann's macbook pro", "Ab1"), ("Ef3", "Ef3"), ("ef3", "Ef3")] {
            assert_eq!(which(&all, said).map(|w| w.0).as_deref(), Some(id), "{said}");
        }
        assert!(which(&all, "").is_none() && which(&all, "server").is_none());
    }

    #[test]
    fn why_there_is_no_terminal_is_said_with_what_helps() {
        let why = |p: Value| allowed(&json!([p]), "x", "PC 1").err().map(|e| e.to_string()).unwrap_or_default();
        let p = |calls: bool, gives: &str, term: Value| json!({"id": "x", "calls": calls, "gives": gives, "gives_term": term});
        assert_eq!(why(p(true, "write", json!("yes"))), "");
        for (p, w) in [(Value::Null, "/resume"), (p(false, "write", json!("yes")), "/resume"), (p(true, "off", json!("no")), "/resume"), (p(true, "read", json!("no")), "only read"), (p(true, "write", Value::Null), "Update it there"), (p(true, "write", json!("no")), "/terminal")] {
            assert!(why(p.clone()).contains(w), "{p}: {}", why(p.clone()));
        }
    }
}
