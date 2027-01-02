//! Terminals: a real PTY per session (portable-pty; ConPTY on Windows) running the user's login shell in a folder. One file for
//! two programs: the desktop window's Terminal tab has its sessions in the shell (desktop/src-tauri/src/pty.rs, which takes
//! this file in), and the ones another of the user's computers has here run in the host (phone/shells.rs). Here only the
//! processes: started when asked for, their output in batches that are acknowledged (a flood waits instead of piling up),
//! input through a queue of its own (a program that does not read blocks nobody; Ctrl-C goes ahead of it), and a hang-up of
//! the whole session when it is closed (a folder that vanished ends nothing: a remount, a rename, a `git switch` may bring it
//! back).

use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::collections::{HashMap, VecDeque};
use std::io::{ErrorKind, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Output is sent in batches of at most this, gathered for at most `WINDOW` (one message a frame, not one per read), and
/// while more comes within `NEXT`: a key's echo, which is all there is, does not wait for a frame's end.
const BATCH: usize = 64 * 1024;
const WINDOW: Duration = Duration::from_millis(16);
const NEXT: Duration = Duration::from_millis(3);
/// Output the window has not yet drawn (its acks, `pty_ack`): past this the session stops reading its PTY, so the program
/// writing waits on the PTY as it would on a slow terminal.
const UNACKED: usize = 1024 * 1024;
/// Input waiting for the program to read it, in bytes; past this a write is refused rather than blocking.
const QUEUED: usize = 256 * 1024;
/// Input is written in pieces of this, so a Ctrl-C (or Stop) waits behind at most one of them, not a whole paste.
const PIECE: usize = 1024;
/// How long a shell that ended waits for its last words to be sent (a job it left behind may keep the PTY open for good).
const LAST: Duration = Duration::from_millis(500);

// What goes between a terminal here and its shell on another of the user's computers (phone/shells.rs), on every part of the
// way: frames, [kind, u8][length, u32][bytes].

/// To the shell: typed; its new size ([cols, u16][rows, u16]); Stop, as Ctrl-C ([0]) or by force ([1]); closed here.
pub const INPUT: u8 = 0;
pub const RESIZE: u8 = 1;
pub const STOP: u8 = 2;
pub const CLOSE: u8 = 3;
/// From it: what it wrote; what runs in front of it; how it ended ({code, signal}); why there is none; from which byte on
/// what it writes is told ([u64]); whether its computer is reached now ([0] or [1]); what was typed was dropped, as the
/// program reads nothing.
pub const OUTPUT: u8 = 10;
pub const BUSY: u8 = 11;
pub const ENDED: u8 = 12;
pub const NONE: u8 = 13;
pub const FROM: u8 = 14;
pub const LINE: u8 = 15;
pub const DROPPED: u8 = 16;

pub fn put(w: &mut impl Write, kind: u8, data: &[u8]) -> std::io::Result<()> {
    let mut b = Vec::with_capacity(data.len() + 5);
    b.push(kind);
    b.extend((data.len() as u32).to_be_bytes());
    b.extend(data);
    w.write_all(&b)?;
    w.flush()
}

/// The next one. (A longer one than anybody sends is none.)
pub fn take(r: &mut impl Read) -> std::io::Result<(u8, Vec<u8>)> {
    let mut h = [0; 5];
    r.read_exact(&mut h)?;
    let len = u32::from_be_bytes([h[1], h[2], h[3], h[4]]) as usize;
    if len > 16 << 20 {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut b = vec![];
    r.take(len as u64).read_to_end(&mut b)?;
    if b.len() < len { Err(ErrorKind::UnexpectedEof.into()) } else { Ok((h[0], b)) }
}

pub fn dims(cols: u16, rows: u16) -> [u8; 4] {
    let (c, r) = (cols.to_be_bytes(), rows.to_be_bytes());
    [c[0], c[1], r[0], r[1]]
}

/// What a session's process tells the window: what runs in front of the shell ("" at its prompt), or that it ended, with
/// its exit code and, where a signal ended it (Unix), that signal's words ("Killed: 9").
#[derive(Debug, PartialEq)]
pub enum News {
    Busy(String),
    Exit { code: u32, signal: Option<String> },
}
impl News {
    /// Its event and what that carries.
    #[allow(dead_code)]
    pub fn event(self, id: u64) -> (&'static str, serde_json::Value) {
        match self {
            News::Busy(name) => ("pty-busy", serde_json::json!({"id": id, "name": name})),
            News::Exit { code, signal } => ("pty-exit", serde_json::json!({"id": id, "code": code, "signal": signal})),
        }
    }
}

/// Output sent and not yet acknowledged; `closed` once the session is gone (everything waiting on it stops).
#[derive(Default)]
pub struct Flow {
    state: Mutex<(usize, bool)>,
    cv: Condvar,
}
impl Flow {
    /// Waits while too much is unacknowledged; false once the session is gone.
    pub fn room(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while g.0 > UNACKED && !g.1 {
            g = self.cv.wait_timeout(g, Duration::from_millis(500)).unwrap().0;
        }
        !g.1
    }
    pub fn sent(&self, n: usize) {
        self.state.lock().unwrap().0 += n;
    }
    pub fn ack(&self, n: usize) {
        let mut g = self.state.lock().unwrap();
        g.0 = g.0.saturating_sub(n);
        self.cv.notify_all();
    }
    pub fn close(&self) {
        self.state.lock().unwrap().1 = true;
        self.cv.notify_all();
    }
    fn closed(&self) -> bool {
        self.state.lock().unwrap().1
    }
}

/// Input waiting for the writer thread: its bytes, a count of flushes (a piece of a flushed paste is not written), closed.
#[derive(Default)]
struct Input {
    state: Mutex<(VecDeque<Vec<u8>>, usize, u64, bool)>,
    cv: Condvar,
}
pub const REFUSED: &str = "the program in this terminal is not reading its input";
impl Input {
    fn push(&self, data: Vec<u8>) -> Result<(), String> {
        let mut g = self.state.lock().unwrap();
        if g.3 {
            return Err(GONE.into());
        }
        // (one paste of any size into an empty queue: the writer takes it in pieces, and a flush drops its rest)
        if g.1 > 0 && g.1 + data.len() > QUEUED {
            return Err(REFUSED.into());
        }
        g.1 += data.len();
        g.0.push_back(data);
        self.cv.notify_all();
        Ok(())
    }
    /// Drops what waits (and the rest of a piece being written), then queues `data` first: a typed Ctrl-C, as the terminal
    /// drops what was typed ahead of it.
    fn urgent(&self, data: Vec<u8>) {
        let mut g = self.state.lock().unwrap();
        g.0.clear();
        g.1 = data.len();
        g.2 += 1;
        g.0.push_back(data);
        self.cv.notify_all();
    }
    fn clear(&self) {
        let mut g = self.state.lock().unwrap();
        g.0.clear();
        g.1 = 0;
        g.2 += 1;
    }
    fn close(&self) {
        self.state.lock().unwrap().3 = true;
        self.cv.notify_all();
    }
    /// The next input to write and the flush count it was taken at; None once closed.
    fn next(&self) -> Option<(Vec<u8>, u64)> {
        let mut g = self.state.lock().unwrap();
        loop {
            if g.3 {
                return None;
            }
            if let Some(d) = g.0.pop_front() {
                g.1 -= d.len();
                return Some((d, g.2));
            }
            g = self.cv.wait(g).unwrap();
        }
    }
    fn flushes(&self) -> u64 {
        self.state.lock().unwrap().2
    }
}

struct Session {
    master: Mutex<Box<dyn MasterPty + Send>>,
    input: Arc<Input>,
    flow: Arc<Flow>,
    /// the shell's process id: its own session and process group (portable-pty calls setsid)
    #[cfg(unix)]
    pid: u32,
    #[cfg(windows)]
    killer: Mutex<Box<dyn portable_pty::ChildKiller + Send + Sync>>,
}

/// The open sessions, by an id this side gives (the window cannot name a process of its own). The map's lock is held only
/// to find a session, never across a write, a resize or a signal.
#[derive(Default)]
pub struct Ptys {
    sessions: Mutex<HashMap<u64, Arc<Session>>>,
    next: AtomicU64,
}

const GONE: &str = "no such terminal";

impl Ptys {
    fn get(&self, id: u64) -> Result<Arc<Session>, String> {
        self.sessions.lock().unwrap().get(&id).cloned().ok_or_else(|| GONE.to_string())
    }

    /// Starts `cmd` on a new PTY of `cols` × `rows` and wires it: its output in batches to `out` (false: the window is gone),
    /// its news to `news`. Its id.
    pub fn spawn(self: &Arc<Self>, cmd: CommandBuilder, cols: u16, rows: u16, mut out: impl FnMut(Vec<u8>) -> bool + Send + 'static,
        news: impl Fn(u64, News) + Send + Sync + 'static) -> Result<u64, String> {
        let pair = native_pty_system().openpty(size(cols, rows)).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        heeds_ctrl_c();
        let mut child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
        // the slave's end belongs to the shell alone: held here too, its output would never end
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let mut writer = pair.master.take_writer().map_err(|e| e.to_string())?;
        let input = Arc::new(Input::default());
        let flow = Arc::new(Flow::default());
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let s = Session {
            master: Mutex::new(pair.master), input: input.clone(), flow: flow.clone(),
            #[cfg(unix)]
            pid: child.process_id().unwrap_or(0),
            #[cfg(windows)]
            killer: Mutex::new(child.clone_killer()),
        };
        self.sessions.lock().unwrap().insert(id, Arc::new(s));
        // input, on a thread of its own: a write blocks only it; a flush (Ctrl-C, Stop) drops the rest of a paste
        std::thread::spawn(move || {
            while let Some((bytes, at)) = input.next() {
                for piece in bytes.chunks(PIECE) {
                    if input.flushes() != at {
                        break;
                    }
                    if writer.write_all(piece).and_then(|_| writer.flush()).is_err() {
                        return;
                    }
                }
            }
        });
        // output: read as it comes; a bounded queue to the sender, so a window that does not keep up stops the reading
        let (read_tx, read_rx) = mpsc::sync_channel::<Vec<u8>>(16);
        let f = flow.clone();
        std::thread::spawn(move || {
            let mut buf = vec![0u8; 16 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        // closed: a job that outlived its session (nohup) is not read any longer, and the PTY hangs up
                        if f.closed() || read_tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        });
        let f = flow.clone();
        let (sent_tx, sent_rx) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            // (dropped with this thread: everything the shell wrote is with the window)
            let _sent = sent_tx;
            while let Ok(first) = read_rx.recv() {
                let mut batch = first;
                let until = Instant::now() + WINDOW;
                let mut ended = false;
                while batch.len() < BATCH {
                    match read_rx.recv_timeout(until.saturating_duration_since(Instant::now()).min(NEXT)) {
                        Ok(more) => batch.extend_from_slice(&more),
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => { ended = true; break; }
                    }
                }
                if !f.room() {
                    break;
                }
                f.sent(batch.len());
                if !out(batch) || ended {
                    break;
                }
            }
        });
        // the shell ended by itself (exit, ctrl-d, a start that failed, a kill): its session ends with it, once its last
        // output is out, and the window hears how
        let me = self.clone();
        let news = Arc::new(news);
        let said = news.clone();
        std::thread::spawn(move || {
            let how = child.wait();
            let _ = sent_rx.recv_timeout(LAST);
            let _ = me.kill(id, Duration::from_secs(2));
            said(id, how.map_or(News::Exit { code: 1, signal: None }, |h| News::Exit { code: h.exit_code(), signal: h.signal().map(String::from) }));
        });
        // what runs in front of the shell, said when it changes (a spinner on its tab, Stop, the panel tab's dot); Unix only
        #[cfg(unix)]
        {
            let me = self.clone();
            std::thread::spawn(move || {
                let mut was = String::new();
                while let Some(now) = me.running(id) {
                    if now != was {
                        news(id, News::Busy(now.clone()));
                        was = now;
                    }
                    std::thread::sleep(Duration::from_millis(400));
                }
            });
        }
        #[cfg(not(unix))]
        let _ = news;
        Ok(id)
    }

    /// Input for session `id`, queued: refused (never waited for) when the program has not read what came before. A typed
    /// Ctrl-C is Stop: it never waits behind a paste being written to a program that reads nothing.
    pub fn write(&self, id: u64, data: Vec<u8>) -> Result<(), String> {
        if data == [3] {
            return self.interrupt(id, false);
        }
        self.get(id)?.input.push(data)
    }

    pub fn resize(&self, id: u64, cols: u16, rows: u16) -> Result<(), String> {
        let s = self.get(id)?;
        let m = s.master.lock().unwrap();
        m.resize(size(cols, rows)).map_err(|e| e.to_string())
    }

    pub fn ack(&self, id: u64, n: usize) -> Result<(), String> {
        self.get(id)?.flow.ack(n);
        Ok(())
    }

    /// Stop. Where the terminal turns Ctrl-C into an interrupt (ISIG: a shell's commands), as a typed Ctrl-C does: what was
    /// typed or pasted ahead is dropped (the queue and the terminal's own input), then the job in front of the shell is
    /// interrupted, by signal, so no input queued before it can hold it back. Where it does not (a program in raw mode: ssh,
    /// docker exec, an editor), the program gets Ctrl-C as input: a signal would end ssh itself. Windows: Ctrl-C as input.
    /// `force` (Unix): the job in front of the shell killed, for one that took no notice; never the shell itself.
    pub fn interrupt(&self, id: u64, force: bool) -> Result<(), String> {
        let s = self.get(id)?;
        #[cfg(unix)]
        if force {
            let front = s.master.lock().unwrap().process_group_leader();
            if let Some(g) = front.filter(|g| *g > 1 && *g as u32 != s.pid) {
                s.input.clear();
                unsafe { libc::killpg(g, libc::SIGKILL) };
            }
            return Ok(());
        }
        #[cfg(not(unix))]
        let _ = force;
        #[cfg(unix)]
        {
            let (front, isig, tty) = {
                let m = s.master.lock().unwrap();
                let isig = m.as_raw_fd().and_then(|fd| {
                    let mut t: libc::termios = unsafe { std::mem::zeroed() };
                    (unsafe { libc::tcgetattr(fd, &mut t) } == 0).then_some(t.c_lflag & libc::ISIG != 0)
                });
                (m.process_group_leader(), isig, m.tty_name())
            };
            if isig != Some(false) {
                s.input.clear();
                if let Some(tty) = tty.and_then(|t| std::ffi::CString::new(t.into_os_string().into_encoded_bytes()).ok()) {
                    let fd = unsafe { libc::open(tty.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_NONBLOCK) };
                    if fd >= 0 {
                        unsafe { libc::tcflush(fd, libc::TCIFLUSH); libc::close(fd) };
                    }
                }
                if let Some(g) = front.filter(|g| *g > 1 && *g as u32 != s.pid) {
                    unsafe { libc::killpg(g, libc::SIGINT) };
                    return Ok(());
                }
            }
        }
        // a program in raw mode, a shell without job control, or Windows: Ctrl-C as typed, ahead of anything queued
        s.input.urgent(vec![3]);
        Ok(())
    }

    /// What runs in session `id` in front of its shell: None when the session is gone, Some("") at the prompt, else the
    /// foreground process's name ("sleep", "node"). Unix only (the terminal's foreground process group); Windows' console
    /// tells nothing like it.
    fn running(&self, id: u64) -> Option<String> {
        let s = self.get(id).ok()?;
        #[cfg(unix)]
        {
            let front = s.master.lock().unwrap().process_group_leader();
            match front {
                Some(g) if g as u32 != s.pid => Some(process_name(g).unwrap_or_else(|| "command".into())),
                _ => Some(String::new()),
            }
        }
        #[cfg(not(unix))]
        {
            let _ = s;
            Some(String::new())
        }
    }

    /// Ends session `id`: a hang-up to the shell's process group and the job in front of it, then after `grace` a kill to
    /// both for what ignored it, and the PTY closed. Unknown ids are an error.
    pub fn kill(&self, id: u64, grace: Duration) -> Result<(), String> {
        let s = self.sessions.lock().unwrap().remove(&id).ok_or(GONE)?;
        hang_up(vec![s], grace);
        Ok(())
    }

    /// Every session ended (the main window gone, its page loading again, the app quitting): nothing outlives the window.
    pub fn kill_all(&self) {
        let all: Vec<Arc<Session>> = self.sessions.lock().unwrap().drain().map(|(_, s)| s).collect();
        if !all.is_empty() {
            hang_up(all, Duration::ZERO);
        }
    }
}

/// The hang-up, off the caller's thread unless `grace` is zero (on quit, the process is about to end): the PTY is closed
/// only after the kill, as closing it may write to it (portable-pty's writer sends an end of file).
fn hang_up(sessions: Vec<Arc<Session>>, grace: Duration) {
    for s in &sessions {
        s.flow.close();
        s.input.close();
    }
    #[cfg(unix)]
    {
        let mut groups: Vec<libc::pid_t> = Vec::new();
        for s in &sessions {
            let front = s.master.lock().unwrap().process_group_leader();
            for g in [Some(s.pid as libc::pid_t), front].into_iter().flatten() {
                if g > 1 && !groups.contains(&g) {
                    groups.push(g);
                }
            }
        }
        let signal = move |sig| for g in &groups { unsafe { libc::killpg(*g, sig) }; };
        signal(libc::SIGHUP);
        let finish = move || {
            std::thread::sleep(grace.max(Duration::from_millis(150)));
            signal(libc::SIGKILL);
            drop(sessions);
        };
        if grace.is_zero() { finish() } else { std::thread::spawn(finish); }
    }
    #[cfg(windows)]
    {
        let _ = grace;
        for s in &sessions {
            let _ = s.killer.lock().unwrap().kill();
        }
        std::thread::spawn(move || drop(sessions));
    }
}

/// Windows hands down whether Ctrl-C is ignored, and whoever started tazuna may have it so (each program begun in a group of
/// its own has): without this no command in a terminal here could be stopped.
#[cfg(windows)]
fn heeds_ctrl_c() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: *const std::ffi::c_void, add: i32) -> i32;
    }
    // SAFETY: no handler of ours: with none given it sets this alone, for this process and those it starts from now on
    unsafe { SetConsoleCtrlHandler(std::ptr::null(), 0) };
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { cols: cols.clamp(2, 1000), rows: rows.clamp(1, 500), pixel_width: 0, pixel_height: 0 }
}

#[cfg(target_os = "macos")]
fn process_name(pid: libc::pid_t) -> Option<String> {
    let mut buf = [0u8; 256];
    let n = unsafe { libc::proc_name(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}
#[cfg(all(unix, not(target_os = "macos")))]
fn process_name(pid: libc::pid_t) -> Option<String> {
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())?;
    // (node calls its first thread so, and Linux takes that for the program's name)
    let file = (name == "MainThread").then(|| std::fs::read_link(format!("/proc/{pid}/exe")).ok()).flatten();
    Some(file.and_then(|f| Some(f.file_name()?.to_string_lossy().into_owned())).unwrap_or(name))
}

fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(Into::into).unwrap_or_default()
}

/// The folder a session starts in: an existing absolute folder, or the home folder for a plain chat.
pub fn start_dir(cwd: Option<String>) -> Result<std::path::PathBuf, String> {
    let dir = cwd.map(std::path::PathBuf::from).unwrap_or_else(home);
    if !dir.is_absolute() || !dir.is_dir() {
        return Err(format!("no such folder: {}", dir.display()));
    }
    Ok(dir)
}

/// The user's login shell, started directly, never through a command string: on Unix portable-pty's default program
/// ($SHELL or the account's shell, as a login shell); on Windows PowerShell 7 (pwsh.exe on the PATH), else Windows
/// PowerShell, else ComSpec, each by its absolute path.
pub fn shell(dir: &std::path::Path) -> CommandBuilder {
    #[cfg(windows)]
    let mut cmd = {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let found = std::env::split_paths(&path).filter(|d| d.is_absolute()).map(|d| d.join("pwsh.exe")).find(|p| p.is_file())
            .or_else(|| Some(std::path::Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")).filter(|p| p.is_file()));
        match found {
            Some(p) => { let mut c = CommandBuilder::new(p); c.arg("-NoLogo"); c }
            None => CommandBuilder::new_default_prog(),
        }
    };
    #[cfg(not(windows))]
    let mut cmd = CommandBuilder::new_default_prog();
    cmd.cwd(dir);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    // an app started from the Finder has no locale, and the shell would show UTF-8 as escapes
    #[cfg(unix)]
    if ["LANG", "LC_ALL", "LC_CTYPE"].iter().all(|k| std::env::var_os(k).is_none()) {
        cmd.env("LANG", "en_US.UTF-8");
    }
    cmd
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    type Seen = Arc<Mutex<(Vec<u8>, Vec<News>, usize)>>;
    /// A session of /bin/sh in the temp folder, its output, news and number of batches kept; `ack`: acknowledged at once.
    fn sh(ptys: &Arc<Ptys>, ack: bool) -> (u64, Seen) {
        let seen: Seen = Arc::default();
        let (o, n) = (seen.clone(), seen.clone());
        let mut cmd = CommandBuilder::new("/bin/sh");
        cmd.cwd(std::env::temp_dir().canonicalize().unwrap());
        cmd.env("PS1", "$ ");
        let p = ptys.clone();
        let id_cell = Arc::new(AtomicU64::new(0));
        let idc = id_cell.clone();
        let id = ptys.spawn(cmd, 80, 24, move |b| {
            let len = b.len();
            { let mut g = o.lock().unwrap(); g.0.extend_from_slice(&b); g.2 += 1; }
            if ack { let _ = p.ack(idc.load(Ordering::Relaxed), len); }
            true
        }, move |_, news| n.lock().unwrap().1.push(news)).unwrap();
        id_cell.store(id, Ordering::Relaxed);
        (id, seen)
    }
    fn until(f: impl Fn() -> bool, secs: u64) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(secs) {
            if f() { return true; }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
    fn text(s: &Seen) -> String { String::from_utf8_lossy(&s.lock().unwrap().0).into_owned() }
    fn alive(pid: i32) -> bool { pid > 1 && unsafe { libc::kill(pid, 0) == 0 } }
    /// The number after `tag` in the output (its first one with digits: the echoed command line has "$$" there).
    fn pid_of(out: &str, tag: &str) -> i32 {
        out.split(tag).skip(1).find_map(|r| r.split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse().ok())).unwrap_or(0)
    }

    #[test]
    fn a_folder_is_absolute_and_exists() {
        assert!(start_dir(Some("relative/dir".into())).is_err());
        assert_eq!(start_dir(Some("/no/such/folder".into())).unwrap_err(), "no such folder: /no/such/folder");
        assert!(start_dir(Some(std::env::temp_dir().to_string_lossy().into_owned())).is_ok());
        assert!(start_dir(None).is_ok_and(|d| d.is_absolute()));
    }

    /// A session runs its shell in the folder, takes input, says what runs in front of it (and when it is back at the
    /// prompt), and its close ends the shell and the job in front of it; an id it never gave is refused.
    #[test]
    fn a_session_runs_reports_and_is_killed_whole() {
        let ptys = Arc::new(Ptys::default());
        let (id, seen) = sh(&ptys, true);
        let dir = std::env::temp_dir().canonicalize().unwrap();
        ptys.write(id, b"pwd; echo PID=$$; echo do''ne\n".to_vec()).unwrap();
        assert!(until(|| text(&seen).contains("done"), 5), "{}", text(&seen));
        assert!(text(&seen).contains(dir.to_str().unwrap()), "{}", text(&seen));
        assert!(until(|| pid_of(&text(&seen), "PID=") > 1, 5));
        let shell = pid_of(&text(&seen), "PID=");
        assert_eq!(ptys.running(id).as_deref(), Some(""));
        ptys.resize(id, 120, 40).unwrap();
        // a job in front of the shell, in a process group of its own once job control is on
        ptys.write(id, b"set -m; sleep 37\n".to_vec()).unwrap();
        assert!(until(|| ptys.running(id).as_deref() == Some("sleep"), 5));
        assert!(until(|| seen.lock().unwrap().1.contains(&News::Busy("sleep".into())), 3), "{:?}", seen.lock().unwrap().1);
        // Stop: the job ends, the shell is back at its prompt and says so
        ptys.interrupt(id, false).unwrap();
        assert!(until(|| seen.lock().unwrap().1.ends_with(&[News::Busy(String::new())]), 3), "{:?}", seen.lock().unwrap().1);
        ptys.write(id, b"sleep 37\n".to_vec()).unwrap();
        assert!(until(|| ptys.running(id).as_deref() == Some("sleep"), 5));
        ptys.kill(id, Duration::from_millis(200)).unwrap();
        assert!(until(|| !alive(shell), 3), "the shell outlived its session");
        assert!(until(|| std::process::Command::new("pgrep").args(["-f", "^sleep 37$"]).output().map(|o| o.stdout.is_empty()).unwrap_or(true), 3), "the job outlived its session");
        assert_eq!(ptys.running(id), None);
        assert!(ptys.write(id, b"x".to_vec()).is_err() && ptys.resize(id, 80, 24).is_err() && ptys.kill(id, Duration::ZERO).is_err());
        assert!(ptys.write(999, b"x".to_vec()).is_err() && ptys.ack(999, 1).is_err() && ptys.interrupt(999, false).is_err());
    }

    /// Stop drops what was typed ahead (a command queued behind a running one never runs); a program in raw mode (ssh, an
    /// editor) gets Ctrl-C as input instead of a signal.
    #[test]
    fn stop_drops_typed_ahead_input_and_spares_raw_programs() {
        let ptys = Arc::new(Ptys::default());
        let (id, seen) = sh(&ptys, true);
        ptys.write(id, b"set -m; sleep 30\n".to_vec()).unwrap();
        assert!(until(|| ptys.running(id).as_deref() == Some("sleep"), 5));
        ptys.write(id, b"echo RAN''_IT\n".to_vec()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        ptys.interrupt(id, false).unwrap();
        assert!(until(|| ptys.running(id).as_deref() == Some(""), 3));
        ptys.write(id, b"echo DO''NE\n".to_vec()).unwrap();
        assert!(until(|| text(&seen).contains("DONE"), 5), "{}", text(&seen));
        assert!(!text(&seen).contains("RAN_IT"), "input typed ahead ran after Stop: {}", text(&seen));
        // raw: the byte the program reads is Ctrl-C itself
        ptys.write(id, b"stty raw -echo; dd bs=1 count=1 2>/dev/null | od -An -tx1; stty sane\n".to_vec()).unwrap();
        assert!(until(|| ptys.running(id).as_deref() == Some("dd"), 5), "{:?}", ptys.running(id));
        ptys.interrupt(id, false).unwrap();
        assert!(until(|| text(&seen).contains(" 03"), 5), "the raw program did not read Ctrl-C: {}", text(&seen));
        ptys.kill(id, Duration::ZERO).unwrap();
    }

    fn ended(s: &Seen) -> Option<(u32, Option<String>)> {
        s.lock().unwrap().1.iter().find_map(|n| match n { News::Exit { code, signal } => Some((*code, signal.clone())), _ => None })
    }

    /// A shell that exits by itself ends its session and says how: its code, or the signal that ended it; what it wrote
    /// last is with the window before that, and a job it left behind holds nothing up.
    #[test]
    fn a_shell_that_exits_ends_its_session() {
        let ptys = Arc::new(Ptys::default());
        let (id, seen) = sh(&ptys, true);
        ptys.write(id, b"echo LAST''_WORDS; exit 3\n".to_vec()).unwrap();
        assert!(until(|| ended(&seen).is_some(), 5), "{:?}", seen.lock().unwrap().1);
        assert_eq!(ended(&seen), Some((3, None)));
        assert!(text(&seen).contains("LAST_WORDS"), "its last output was lost: {}", text(&seen));
        assert_eq!(ptys.running(id), None);
        assert!(ptys.sessions.lock().unwrap().is_empty());
        let (id, seen) = sh(&ptys, true);
        ptys.write(id, b"kill -9 $$\n".to_vec()).unwrap();
        assert!(until(|| ended(&seen).is_some(), 5));
        assert!(ended(&seen).unwrap().1.is_some_and(|s| s.contains("Kill")), "{:?}", ended(&seen));
        let (_, what) = News::Exit { code: 1, signal: Some("Killed: 9".into()) }.event(7);
        assert_eq!(what, serde_json::json!({"id": 7, "code": 1, "signal": "Killed: 9"}));
        let (id, seen) = sh(&ptys, true);
        let t = Instant::now();
        ptys.write(id, b"(trap '' HUP; sleep 6) & exit\n".to_vec()).unwrap();
        assert!(until(|| ended(&seen).is_some(), 5) && t.elapsed() < Duration::from_secs(3), "waited for a job left behind: {:?}", t.elapsed());
    }

    /// A program that ignores Ctrl-C goes on after Stop; forced, it is killed and the shell is back at its prompt. With
    /// nothing in front of the shell a forced stop ends nothing.
    #[test]
    fn a_forced_stop_ends_what_ignores_ctrl_c() {
        let ptys = Arc::new(Ptys::default());
        let (id, seen) = sh(&ptys, true);
        ptys.write(id, b"set -m; sh -c 'trap \"\" INT TERM; echo UP; while :; do sleep 1; done'\n".to_vec()).unwrap();
        // (what it says, not the line that was typed, which has a ";" there)
        assert!(until(|| text(&seen).contains("UP\r"), 5), "{}", text(&seen));
        ptys.interrupt(id, false).unwrap();
        std::thread::sleep(Duration::from_millis(600));
        assert_ne!(ptys.running(id).as_deref(), Some(""), "it does not ignore Ctrl-C");
        ptys.interrupt(id, true).unwrap();
        assert!(until(|| ptys.running(id).as_deref() == Some(""), 3), "{:?}", ptys.running(id));
        ptys.interrupt(id, true).unwrap();
        ptys.write(id, b"echo ST''ILL\n".to_vec()).unwrap();
        assert!(until(|| text(&seen).contains("STILL"), 5), "a forced stop at the prompt ended the shell");
        assert!(ptys.interrupt(999, true).is_err());
        ptys.kill(id, Duration::ZERO).unwrap();
    }

    /// A flood (`yes`) is sent in batches and stops at the window's unacknowledged limit; Stop and input still get through
    /// at once; acknowledging lets it go on.
    #[test]
    fn a_flood_waits_for_the_window() {
        let ptys = Arc::new(Ptys::default());
        let (id, seen) = sh(&ptys, false);
        ptys.write(id, b"echo PID=$$; yes\n".to_vec()).unwrap();
        assert!(until(|| seen.lock().unwrap().0.len() > UNACKED, 5), "no flood: {}", seen.lock().unwrap().0.len());
        std::thread::sleep(Duration::from_millis(500));
        let (got, batches) = { let g = seen.lock().unwrap(); (g.0.len(), g.2) };
        assert!(got <= UNACKED + BATCH, "past the limit: {got}");
        assert!(batches < got / 1024, "not batched: {batches} batches for {got} bytes");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(seen.lock().unwrap().0.len(), got, "kept sending without acks");
        // Stop and typing do not wait for the flood
        let t = Instant::now();
        ptys.interrupt(id, false).unwrap();
        ptys.write(id, b"echo after''wards\n".to_vec()).unwrap();
        assert!(t.elapsed() < Duration::from_millis(100), "{:?}", t.elapsed());
        // drawn: what was held comes, then the prompt and the command after Stop
        ptys.ack(id, usize::MAX).unwrap();
        let p = ptys.clone();
        assert!(until(|| { let _ = p.ack(id, usize::MAX); text(&seen).contains("afterwards") }, 10), "the flood did not end");
        ptys.kill(id, Duration::ZERO).unwrap();
    }

    /// Input to a program that does not read never blocks the caller: it queues, then is refused; closing still works.
    #[test]
    fn writing_to_a_program_that_does_not_read_never_blocks() {
        let ptys = Arc::new(Ptys::default());
        let (id, seen) = sh(&ptys, true);
        // raw, and reading nothing: the PTY's input fills and a write to it would block
        ptys.write(id, b"echo PID=$$; set -m; stty raw -echo; sleep 30\n".to_vec()).unwrap();
        assert!(until(|| ptys.running(id).as_deref() == Some("sleep"), 5));
        assert!(until(|| pid_of(&text(&seen), "PID=") > 1, 5));
        let shell = pid_of(&text(&seen), "PID=");
        let t = Instant::now();
        let mut refused = false;
        for _ in 0..2000 {
            refused |= ptys.write(id, vec![b'x'; 4096]).is_err();
        }
        assert!(t.elapsed() < Duration::from_millis(500), "writes waited: {:?}", t.elapsed());
        assert!(refused, "8 MB queued for a program that reads nothing");
        // a typed Ctrl-C is never refused: it goes ahead of what waits
        assert!(ptys.write(id, vec![3]).is_ok());
        let t = Instant::now();
        ptys.kill(id, Duration::from_millis(100)).unwrap();
        assert!(t.elapsed() < Duration::from_millis(100), "the close waited: {:?}", t.elapsed());
        assert!(until(|| !alive(shell), 3), "the shell outlived its session");
    }

    /// A typed Ctrl-C at a shell's command ends it at once, though a paste waits in front of it for a program that reads
    /// nothing.
    #[test]
    fn a_typed_ctrl_c_does_not_wait_behind_a_paste() {
        let ptys = Arc::new(Ptys::default());
        let (id, _seen) = sh(&ptys, true);
        ptys.write(id, b"set -m; sleep 30\n".to_vec()).unwrap();
        assert!(until(|| ptys.running(id).as_deref() == Some("sleep"), 5));
        for _ in 0..64 {
            let _ = ptys.write(id, vec![b'x'; 4096]);
        }
        let t = Instant::now();
        ptys.write(id, vec![3]).unwrap();
        assert!(until(|| ptys.running(id).as_deref() == Some(""), 3), "the job outlived a typed Ctrl-C");
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        ptys.kill(id, Duration::ZERO).unwrap();
    }

    #[test]
    fn quitting_ends_every_session() {
        let ptys = Arc::new(Ptys::default());
        let a = sh(&ptys, true);
        let b = sh(&ptys, true);
        for (id, seen) in [&a, &b] {
            ptys.write(*id, b"echo PID=$$\n".to_vec()).unwrap();
            assert!(until(|| pid_of(&text(seen), "PID=") > 1, 5));
        }
        let pids = [pid_of(&text(&a.1), "PID="), pid_of(&text(&b.1), "PID=")];
        ptys.kill_all();
        assert!(until(|| pids.iter().all(|p| !alive(*p)), 3));
        assert!(ptys.sessions.lock().unwrap().is_empty());
    }
}
