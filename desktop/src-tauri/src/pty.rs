// The window's terminals (../../../src/pty.rs has the sessions themselves): their commands, and the ones that run on another of
// the user's computers. Those have no PTY here: `tazuna shell --pipe` brings their bytes as they are, in frames, over the line
// the conversations use (src/phone/shells.rs), so nothing of what a program there draws is drawn twice.

#[path = "../../../src/pty.rs"]
mod ptys;

use ptys::{shell, start_dir, take, Flow, REFUSED};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter, State};

/// The window's terminals: the ones here, and the ones on other computers, whose ids begin at `THERE`.
#[derive(Default)]
pub struct Ptys {
    here: Arc<ptys::Ptys>,
    there: Arc<Far>,
}

impl Ptys {
    pub fn kill_all(&self) {
        self.here.kill_all();
        self.there.all.lock().unwrap().drain().for_each(|(_, o)| o.close());
    }
}

const THERE: u64 = 1 << 40;
/// Typed and not yet taken by the way there, in bytes: past this it is refused, as for a terminal here.
const QUEUED: usize = 256 * 1024;
/// So long a new one may take: the way there has its own patience, and says when that is over.
const BEGINS: Duration = Duration::from_secs(30);

/// The terminals on other computers.
#[derive(Default)]
pub struct Far {
    all: Mutex<HashMap<u64, Arc<One>>>,
    next: AtomicU64,
}

struct One {
    /// its frames, written by a thread of its own; without a sender the program's input ends, and so does it
    to: Mutex<Option<mpsc::Sender<(u8, Vec<u8>)>>>,
    waits: Arc<AtomicUsize>,
    flow: Arc<Flow>,
    dropped: AtomicBool,
}

impl One {
    fn say(&self, kind: u8, b: Vec<u8>) -> Result<(), String> {
        let to = self.to.lock().unwrap();
        self.waits.fetch_add(b.len(), Ordering::Relaxed);
        to.as_ref().and_then(|t| t.send((kind, b)).ok()).ok_or_else(|| "no such terminal".to_string())
    }

    fn close(&self) {
        let _ = self.say(ptys::CLOSE, vec![]);
        self.to.lock().unwrap().take();
        self.flow.close();
    }
}

impl Far {
    fn get(&self, id: u64) -> Result<Arc<One>, String> {
        self.all.lock().unwrap().get(&id).cloned().ok_or_else(|| "no such terminal".to_string())
    }

    /// Runs `cmd`, which says and hears a terminal's frames, and waits until that is there: its id, or why there is none
    /// ("off": its computer cannot be reached). Its output goes to `out` (false: the window is gone), the rest to `news`.
    fn spawn(self: &Arc<Self>, mut cmd: Command, out: impl Fn(Vec<u8>) -> bool + Send + 'static, news: impl Fn(&str, Value) + Send + 'static) -> Result<u64, String> {
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        let (mut w, mut r) = (child.stdin.take().ok_or("no input")?, std::io::BufReader::new(child.stdout.take().ok_or("no output")?));
        let id = THERE + self.next.fetch_add(1, Ordering::Relaxed);
        let (to, frames) = mpsc::channel::<(u8, Vec<u8>)>();
        let one = Arc::new(One { to: Mutex::new(Some(to)), waits: Arc::default(), flow: Arc::default(), dropped: AtomicBool::new(false) });
        self.all.lock().unwrap().insert(id, one.clone());
        let waits = one.waits.clone();
        std::thread::spawn(move || {
            for (kind, b) in frames {
                let done = ptys::put(&mut w, kind, &b);
                waits.fetch_sub(b.len(), Ordering::Relaxed);
                if done.is_err() {
                    return;
                }
            }
        });
        let (begins, begun) = mpsc::channel::<Result<(), String>>();
        let me = self.clone();
        std::thread::spawn(move || {
            let mut on = false;
            // how it ended, where it was there at all; without a word: the way there broke off on this computer
            let end = loop {
                let Ok((kind, b)) = take(&mut r) else { break json!({"code": 0, "signal": null, "why": "The way to this terminal ended here. Open a new one."}) };
                match kind {
                    ptys::FROM if !on => {
                        on = true;
                        let _ = begins.send(Ok(()));
                    }
                    ptys::OUTPUT => {
                        if !one.flow.room() {
                            break Value::Null;
                        }
                        one.flow.sent(b.len());
                        if !out(b) {
                            break Value::Null;
                        }
                    }
                    ptys::BUSY => news("pty-busy", json!({"id": id, "name": String::from_utf8_lossy(&b)})),
                    ptys::ENDED => break serde_json::from_slice(&b).unwrap_or_else(|_| json!({"code": 0, "signal": null})),
                    ptys::NONE => break json!({"code": 0, "signal": null, "why": String::from_utf8_lossy(&b)}),
                    ptys::LINE if !on && b == [0] => break json!({"why": "off"}),
                    ptys::DROPPED => one.dropped.store(true, Ordering::Relaxed),
                    _ => {}
                }
            };
            let known = me.all.lock().unwrap().remove(&id).is_some();
            one.close();
            if !on {
                let _ = begins.send(Err(end["why"].as_str().unwrap_or("it did not start").into()));
            } else if known && end.is_object() {
                let mut end = end;
                end["id"] = json!(id);
                news("pty-exit", end);
            }
            let _ = child.wait();
        });
        match begun.recv_timeout(BEGINS).unwrap_or_else(|_| Err("off".into())) {
            Ok(()) => Ok(id),
            Err(e) => {
                self.kill(id);
                Err(e)
            }
        }
    }

    fn write(&self, id: u64, data: Vec<u8>) -> Result<(), String> {
        let one = self.get(id)?;
        let waits = one.waits.load(Ordering::Relaxed);
        if one.dropped.swap(false, Ordering::Relaxed) || waits > 0 && waits + data.len() > QUEUED {
            return Err(REFUSED.into());
        }
        one.say(ptys::INPUT, data)
    }

    fn kill(&self, id: u64) {
        let one = self.all.lock().unwrap().remove(&id);
        if let Some(o) = one {
            o.close();
        }
    }
}

/// A new terminal session in `cwd` (a project's folder; none: the home folder): its id. Its output comes on `on_data` as
/// raw bytes, each batch to be acknowledged (`pty_ack`) once drawn; `pty-busy` ({id, name}: "" at the prompt) says what
/// runs in front of the shell, and `pty-exit` ({id, code, signal}) that the shell ended, and how. A `cwd` on another of the
/// user's computers (`@COMPUTER|FOLDER`): the shell runs there; its end may say `why` in a sentence.
#[tauri::command]
pub async fn pty_open(app: AppHandle, ptys: State<'_, Arc<Ptys>>, cwd: Option<String>, cols: u16, rows: u16, on_data: Channel<InvokeResponseBody>) -> Result<u64, String> {
    if let Some((pc, dir)) = cwd.as_deref().and_then(|c| c.strip_prefix('@')?.split_once('|')) {
        let mut cmd = super::tazuna_command();
        cmd.args(["shell", "--pipe", pc, dir, &cols.to_string(), &rows.to_string()]);
        let there = ptys.there.clone();
        return tauri::async_runtime::spawn_blocking(move || {
            there.spawn(cmd, move |bytes| on_data.send(InvokeResponseBody::Raw(bytes)).is_ok(), move |event, what| {
                let _ = app.emit_to("main", event, what);
            })
        }).await.map_err(|e| e.to_string())?;
    }
    let dir = start_dir(cwd)?;
    ptys.here.spawn(shell(&dir), cols, rows, move |bytes| on_data.send(InvokeResponseBody::Raw(bytes)).is_ok(), move |id, news| {
        let (event, what) = news.event(id);
        let _ = app.emit_to("main", event, what);
    })
}

/// Input: typed text, or `bytes` as they are (xterm's binary input: mouse reports past 127). Not async: the window's writes
/// run one after another in the order typed (queuing never blocks).
#[tauri::command]
pub fn pty_write(ptys: State<'_, Arc<Ptys>>, id: u64, data: Option<String>, bytes: Option<Vec<u8>>) -> Result<(), String> {
    let data = data.map(String::into_bytes).or(bytes).unwrap_or_default();
    if id >= THERE { ptys.there.write(id, data) } else { ptys.here.write(id, data) }
}

#[tauri::command]
pub async fn pty_resize(ptys: State<'_, Arc<Ptys>>, id: u64, cols: u16, rows: u16) -> Result<(), String> {
    if id >= THERE { ptys.there.get(id)?.say(ptys::RESIZE, ptys::dims(cols, rows).to_vec()) } else { ptys.here.resize(id, cols, rows) }
}

#[tauri::command]
pub async fn pty_ack(ptys: State<'_, Arc<Ptys>>, id: u64, n: usize) -> Result<(), String> {
    if id >= THERE {
        ptys.there.get(id)?.flow.ack(n);
        return Ok(());
    }
    ptys.here.ack(id, n)
}

/// Stop; `force`: a kill, once Stop was not enough.
#[tauri::command]
pub async fn pty_interrupt(ptys: State<'_, Arc<Ptys>>, id: u64, force: Option<bool>) -> Result<(), String> {
    let force = force.unwrap_or(false);
    if id >= THERE { ptys.there.get(id)?.say(ptys::STOP, vec![force.into()]) } else { ptys.here.interrupt(id, force) }
}

#[tauri::command]
pub async fn pty_kill(ptys: State<'_, Arc<Ptys>>, id: u64) -> Result<(), String> {
    if id >= THERE {
        ptys.there.kill(id);
        return Ok(());
    }
    ptys.here.kill(id, Duration::from_secs(2))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// A program that says these frames and then runs `then`.
    fn says(frames: &[(u8, &[u8])], then: &str) -> Command {
        let mut b = vec![];
        frames.iter().for_each(|(k, d)| ptys::put(&mut b, *k, d).unwrap());
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg(format!("printf '{}'; {then}", b.iter().map(|b| format!("\\{b:03o}")).collect::<String>()));
        c
    }

    fn run(far: &Arc<Far>, cmd: Command) -> (Result<u64, String>, mpsc::Receiver<Vec<u8>>, mpsc::Receiver<(String, Value)>) {
        let ((out, bytes), (tell, news)) = (channel(), channel());
        (far.spawn(cmd, move |b| out.send(b).is_ok(), move |e, v| drop(tell.send((e.into(), v)))), bytes, news)
    }

    #[test]
    fn what_a_shell_there_says_reaches_the_window_as_from_one_here() {
        let far = Arc::new(Far::default());
        let (id, bytes, news) = run(&far, says(&[(ptys::FROM, &[0; 8]), (ptys::OUTPUT, b"hi"), (ptys::BUSY, b"vite"), (ptys::ENDED, br#"{"code":3,"signal":null}"#)], "sleep 0.1"));
        let id = id.unwrap();
        assert!(id >= THERE);
        assert_eq!(bytes.recv().unwrap(), b"hi");
        assert_eq!(news.recv().unwrap(), ("pty-busy".into(), json!({"id": id, "name": "vite"})));
        assert_eq!(news.recv().unwrap(), ("pty-exit".into(), json!({"id": id, "code": 3, "signal": null})));
        assert!(far.get(id).is_err());
    }

    #[test]
    fn why_there_is_none_is_told() {
        let far = Arc::new(Far::default());
        assert_eq!(run(&far, says(&[(ptys::NONE, b"PC 1 gives this computer no terminal.")], "cat")).0.unwrap_err(), "PC 1 gives this computer no terminal.");
        assert_eq!(run(&far, says(&[(ptys::LINE, &[0])], "cat")).0.unwrap_err(), "off");
        assert!(run(&far, Command::new("/no such program")).0.is_err());
        // taken away while it was open, and one that ends without a word
        let (id, _, news) = run(&far, says(&[(ptys::FROM, &[0; 8]), (ptys::NONE, b"No more.")], "cat"));
        assert_eq!(news.recv().unwrap().1, json!({"id": id.unwrap(), "code": 0, "signal": null, "why": "No more."}));
        let (_, _, news) = run(&far, says(&[(ptys::FROM, &[0; 8])], "true"));
        assert!(news.recv().unwrap().1["why"].as_str().unwrap().contains("Open a new one"));
        assert!(far.all.lock().unwrap().is_empty());
    }

    #[test]
    fn what_is_typed_goes_there_in_order_and_closing_it_ends_the_way() {
        let far = Arc::new(Far::default());
        let f = std::env::temp_dir().join(format!("tz-far-pty-{}", std::process::id()));
        let (id, _, news) = run(&far, says(&[(ptys::FROM, &[0; 8]), (ptys::DROPPED, b"")], &format!("cat > '{}'", f.display())));
        let id = id.unwrap();
        // (it was said that what was typed before is lost: once, to the next)
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(far.write(id, b"x".to_vec()).unwrap_err(), REFUSED);
        far.write(id, b"ls\r".to_vec()).unwrap();
        far.get(id).unwrap().say(ptys::RESIZE, ptys::dims(100, 30).to_vec()).unwrap();
        far.kill(id);
        assert!(far.write(id, b"x".to_vec()).is_err() && news.recv().is_err(), "closed here: nothing more is said of it");
        let want = [&[ptys::INPUT, 0, 0, 0, 3][..], b"ls\r", &[ptys::RESIZE, 0, 0, 0, 4, 0, 100, 0, 30], &[ptys::CLOSE, 0, 0, 0, 0]].concat();
        assert_eq!(std::fs::read(&f).unwrap(), want);
        std::fs::remove_file(&f).unwrap();
    }

    #[test]
    fn a_flood_waits_for_the_window_and_a_program_that_reads_nothing_refuses() {
        let far = Arc::new(Far::default());
        let much = vec![b'a'; 400 << 10];
        let mut b = vec![];
        ptys::put(&mut b, ptys::FROM, &[0; 8]).unwrap();
        (0..10).for_each(|_| ptys::put(&mut b, ptys::OUTPUT, &much).unwrap());
        let f = std::env::temp_dir().join(format!("tz-far-flood-{}", std::process::id()));
        std::fs::write(&f, b).unwrap();
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg(format!("cat '{}'; sleep 20", f.display()));
        let (id, bytes, _news) = run(&far, c);
        let id = id.unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(bytes.try_iter().count(), 3, "a megabyte and what it had begun");
        // each drawn, and the next one comes
        far.get(id).unwrap().flow.ack(3 * much.len());
        for _ in 0..7 {
            assert_eq!(bytes.recv_timeout(Duration::from_secs(5)).unwrap().len(), much.len());
            far.get(id).unwrap().flow.ack(much.len());
        }
        far.write(id, vec![b'x'; 200 << 10]).unwrap();
        assert_eq!(far.write(id, vec![b'x'; 200 << 10]).unwrap_err(), REFUSED);
        far.kill(id);
        std::fs::remove_file(&f).unwrap();
    }
}
