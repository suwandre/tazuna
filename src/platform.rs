//! What differs between macOS/Linux and Windows, in one place: the home folder, the shell commands run in, stopping a
//! command with everything it started, private files and folders, notifications, copying text and pasting an image,
//! quoting a path for a hook. Windows runs commands in Git Bash, as Claude Code itself does there, so the agent's commands, the test check
//! and `!` read the same on every platform.

use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The user's home: HOME, or USERPROFILE on Windows. Data lives under it everywhere (~/.local/share/tazuna,
/// ~/.config/tazuna), so one machine's folders can be synced to another as they are.
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).filter(|h| !h.is_empty()).map(PathBuf::from)
}

/// A path as other programs read it: Windows' real paths (`canonicalize`) start with `\\?\`, which git cannot open.
pub fn plain_path(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.into(),
        Some(rest) if rest.starts_with(r"UNC\") => format!(r"\\{}", &rest[4..]).into(),
        _ => p,
    }
}

/// Git Bash: TAZUNA_BASH, CLAUDE_CODE_GIT_BASH_PATH (Claude Code's own setting), Git's usual install folders; never
/// System32's bash.exe, which starts WSL instead. The script and its arguments go in an environment variable: on the
/// command line MSYS would re-parse quotes and backslashes its own way and expand wildcards (a failing CI run showed both).
/// The fixed command line turns off splitting and wildcards just long enough to hand the script to eval.
#[cfg(windows)]
fn git_bash(login: bool, script: &str, args: &[&OsStr]) -> Command {
    let found = [std::env::var_os("TAZUNA_BASH"), std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH")]
        .into_iter()
        .flatten()
        .map(PathBuf::from)
        .chain(["C:\\Program Files\\Git\\bin\\bash.exe", "C:\\Program Files (x86)\\Git\\bin\\bash.exe"].map(PathBuf::from))
        .find(|p| p.is_file());
    let mut c = Command::new(found.unwrap_or_else(|| PathBuf::from("bash.exe")));
    let words: Vec<String> = args.iter().map(|a| format!("'{}'", a.to_string_lossy().replace('\'', r"'\''"))).collect();
    c.env("CHERE_INVOKING", "1") // a login shell stays in the folder it was started in
        .env("TAZUNA_SH", format!("set +f; unset IFS TAZUNA_SH; set -- {}\n{script}", words.join(" ")))
        .args([if login { "-lc" } else { "-c" }, "set -f;IFS=;eval $TAZUNA_SH"]);
    c
}

/// A command line through the shell: `sh -c` on Unix, Git Bash on Windows. `args` become $1, $2 ... (never part of the
/// command line itself, so a path with spaces or quotes stays one word).
pub fn shell(cmd: &str, args: &[&OsStr]) -> Command {
    #[cfg(windows)]
    return git_bash(false, cmd, args);
    #[cfg(not(windows))]
    {
        let mut c = Command::new("sh");
        c.arg("-c").arg(cmd).arg("sh").args(args);
        c
    }
}

/// The PATH the user's login shell sets up, for a start by the system, which gives a bare one: `claude`, `git` and the
/// project's own tools are elsewhere. Before this process starts any thread.
pub fn login_path() {
    #[cfg(unix)]
    {
        let has = std::env::var_os("PATH").unwrap_or_default();
        if find_on_path("claude", &has).is_some() {
            return;
        }
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        let out = Command::new(shell).args(["-lic", "printf '\\n%s' \"$PATH\""]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
        if let Some(p) = out.ok().and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|t| t.lines().last().map(str::to_string)).filter(|p| p.contains('/')) {
            // SAFETY: the caller has started no thread yet
            unsafe { std::env::set_var("PATH", p) };
        }
    }
}

/// Today's local date, 2026-12-16: the C library's local time on unix (`sh -c date` took ~8 ms of a session's first
/// message, 2026-12-16), Windows' own there (`date` in Git Bash: 0.17 s of CPU). Git Bash is asked where TZ is set, which
/// Windows does not go by.
pub fn today() -> String {
    #[cfg(unix)]
    {
        // SAFETY: time and localtime_r write only into values that live here
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        let now = unsafe { libc::time(std::ptr::null_mut()) };
        if !unsafe { libc::localtime_r(&now, &mut tm) }.is_null() {
            return format!("{:04}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday);
        }
    }
    #[cfg(windows)]
    if std::env::var_os("TZ").is_none() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(now: *mut [u16; 8]);
        }
        // SYSTEMTIME: year, month, day of the week, day, then the time
        let mut now = [0u16; 8];
        // SAFETY: fills those 16 bytes
        unsafe { GetLocalTime(&mut now) };
        return format!("{:04}-{:02}-{:02}", now[0], now[1], now[3]);
    }
    shell("date +%Y-%m-%d", &[]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// `git`, without Git for Windows' launcher: its installer puts Git\cmd on the PATH, whose git.exe starts the real one (in
/// Git\ucrt64\bin, Git\mingw64\bin before) and waits for it, half of a short command's CPU and 28 of its 69 ms
/// (2026-12-23). The real one finds its folders and sets its own environment, hooks and filters included.
pub fn git() -> Command {
    #[cfg(windows)]
    {
        static REAL: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
        // (Git updated or removed meanwhile: the launcher again)
        if let Some(exe) = REAL.get_or_init(|| real_git(&std::env::var_os("PATH")?)).as_ref().filter(|p| p.is_file()) {
            return Command::new(exe);
        }
    }
    Command::new("git")
}

/// The git.exe the first one on `path` starts, where that is Git for Windows' launcher.
#[cfg(windows)]
fn real_git(path: &std::ffi::OsStr) -> Option<PathBuf> {
    let dir = std::env::split_paths(path).find(|d| d.is_absolute() && d.join("git.exe").is_file())?;
    ["ucrt64", "mingw64", "clangarm64", "mingw32"].iter().map(|sys| dir.parent().unwrap_or(&dir).join(sys).join("bin/git.exe")).find(|p| p.is_file())
        .filter(|_| ["cmd", "bin"].iter().any(|n| dir.file_name().is_some_and(|d| d.eq_ignore_ascii_case(n))))
}

/// This machine's offset from UTC in seconds at `at` (seconds since 1970), summer time counted; 0 where it cannot be told.
pub fn utc_offset(at: i64) -> i64 {
    #[cfg(unix)]
    return crate::accounts::local_offset(at).unwrap_or(0);
    #[cfg(windows)]
    {
        // the C runtime's own (std links it): the local time read back as if it were UTC is off by the offset
        #[repr(C)]
        struct Tm([i32; 9]);
        unsafe extern "C" {
            fn _localtime64_s(tm: *mut Tm, at: *const i64) -> i32;
            fn _mkgmtime64(tm: *mut Tm) -> i64;
        }
        let mut tm = Tm([0; 9]);
        // SAFETY: both only read `at` and write into `tm`, which live here and are laid out as the C runtime's
        unsafe {
            if _localtime64_s(&mut tm, &at) != 0 {
                return 0;
            }
            match _mkgmtime64(&mut tm) { -1 => 0, t => t - at }
        }
    }
    #[cfg(not(any(unix, windows)))]
    return 0;
}

/// The work tree's top folder and its git folder above `cwd` (`git rev-parse --show-toplevel --absolute-git-dir`), worked
/// out once per folder (that is one). Found by looking for `.git` upward where that is sure to agree with git; else git is asked. Each
/// `git rev-parse` took about 5 ms, and a session's start asked four times before its first frame (2026-12-16).
pub fn repo(cwd: &Path) -> Option<(PathBuf, PathBuf)> {
    static KEPT: std::sync::Mutex<Vec<(PathBuf, Option<(PathBuf, PathBuf)>)>> = std::sync::Mutex::new(Vec::new());
    if let Some((_, r)) = KEPT.lock().ok()?.iter().find(|(c, _)| c == cwd) {
        return r.clone();
    }
    let found = find_repo(cwd).unwrap_or_else(|| {
        let out = Command::new("git").args(["rev-parse", "--show-toplevel", "--absolute-git-dir"]).current_dir(cwd).output().ok().filter(|o| o.status.success())?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let mut lines = text.lines().map(|l| PathBuf::from(l.trim()));
        let (top, dir) = (lines.next()?, lines.next()?);
        Some((top.canonicalize().unwrap_or(top), dir))
    });
    // a folder that is no repository yet may become one (`git init` from the session): asked again
    if found.is_some() {
        KEPT.lock().ok()?.push((cwd.to_path_buf(), found.clone()));
    }
    found
}

/// `repo` without git: Some(None) outside any repository, None where git has to say (its variables set, a folder
/// inside `.git`, a `.git` git would not take as found or one another user owns, which git refuses without
/// safe.directory, and Windows).
fn find_repo(cwd: &Path) -> Option<Option<(PathBuf, PathBuf)>> {
    const ASKS: [&str; 5] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_CEILING_DIRECTORIES", "GIT_DISCOVERY_ACROSS_FILESYSTEM", "GIT_COMMON_DIR"];
    if cfg!(windows) || ASKS.iter().any(|v| std::env::var_os(v).is_some()) {
        return None;
    }
    let start = cwd.canonicalize().ok()?;
    if start.components().any(|c| c.as_os_str() == ".git") {
        return None;
    }
    #[cfg(unix)]
    let mine = |m: &std::fs::Metadata| std::os::unix::fs::MetadataExt::uid(m) == unsafe { libc::geteuid() };
    #[cfg(not(unix))]
    let mine = |_: &std::fs::Metadata| false;
    for dir in start.ancestors() {
        let dot = dir.join(".git");
        let Ok(meta) = std::fs::symlink_metadata(&dot) else { continue };
        if !mine(&meta) || !std::fs::metadata(dir).is_ok_and(|m| mine(&m)) {
            return None;
        }
        // a worktree's or a submodule's: "gitdir: <path>"
        let git = if meta.is_file() {
            let text = std::fs::read_to_string(&dot).ok()?;
            dir.join(text.strip_prefix("gitdir:")?.trim()).canonicalize().ok()?
        } else if meta.is_dir() {
            dot
        } else {
            return None;
        };
        return git.join("HEAD").is_file().then(|| Some((dir.to_path_buf(), git)));
    }
    Some(None)
}

/// `bash -lc`: the agent's commands, in a login shell like a terminal's.
pub fn login_bash(cmd: &str) -> Command {
    #[cfg(windows)]
    return git_bash(true, cmd, &[]);
    #[cfg(not(windows))]
    {
        let mut c = Command::new("bash");
        c.args(["-lc", cmd]);
        c
    }
}

/// grep, find and the like with their GNU flags: on Windows Git's, through Git Bash (Windows has a `find` of its own).
pub fn tool(name: &str, args: &[&OsStr]) -> Command {
    #[cfg(windows)]
    return git_bash(false, &format!("exec /usr/bin/{name} \"$@\""), args);
    #[cfg(not(windows))]
    {
        let mut c = Command::new(name);
        c.args(args);
        c
    }
}

/// A path as tools print it: on Windows without the \\?\ prefix canonicalize adds, with forward slashes (Git's tools
/// take and print C:/...).
pub fn plain(p: &Path) -> String {
    let s = p.display().to_string();
    #[cfg(windows)]
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).replace('\\', "/");
    s
}

/// The terminal closed or something asked tazuna to end (SIGHUP, SIGTERM; `end_with_terminal`).
static TOLD_TO_LEAVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The running claude's process (0: none): ended by the watchdog below when the loop cannot do it.
static CLAUDE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
/// How long the loop has to leave by itself: the agent's stop (500 ms, live.rs `leave`) and the last writes.
#[cfg(unix)]
const LEAVE_MS: u64 = 1500;

/// The loop ends as ctrl-d ends it: the agent stopped, the conversation logged, unsent words kept.
pub fn told_to_leave() -> bool {
    TOLD_TO_LEAVE.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn claude_runs(pid: Option<u32>) {
    CLAUDE.store(pid.map_or(0, |p| p as i32), std::sync::atomic::Ordering::Relaxed);
}

/// A closed terminal ends a session, as it ends any program in it, also where a launcher (`nohup`, a bench runner under it)
/// left SIGHUP ignored; so does SIGTERM. The loop is told first (`told_to_leave`): the default action alone ended tazuna
/// and left its agent at work, running commands and writing files with nobody there (2026-12-22). crossterm's reader
/// retries a read that only returns EOF or EIO, inside its poll, and a session spun a core for hours without its terminal
/// (2026-12-19): after a hangup that read gets a pipe with one key in it, and the poll returns. A loop still there after
/// LEAVE_MS gets the default action. Not for a headless run: under `nohup` it keeps the launcher's choice. Windows:
/// nothing to do.
pub fn end_with_terminal() {
    #[cfg(unix)]
    {
        use std::io::{Read, Write};
        use std::os::fd::{AsRawFd, IntoRawFd};
        use std::sync::atomic::{AtomicI32, Ordering};
        static WAKE: AtomicI32 = AtomicI32::new(-1);
        extern "C" fn told(signal: libc::c_int) {
            TOLD_TO_LEAVE.store(true, Ordering::Relaxed);
            let why = [signal as u8];
            // SAFETY: write is async-signal-safe; the pipe stays open as long as the process
            unsafe { libc::write(WAKE.load(Ordering::Relaxed), why.as_ptr().cast(), 1) };
        }
        // SAFETY: asks about one open file
        let screen = unsafe { libc::isatty(0) } == 1;
        // a thread that sleeps in a read until then: no wakeups while idle
        let Ok((mut woken, wake)) = std::io::pipe() else { return };
        WAKE.store(wake.into_raw_fd(), Ordering::Relaxed);
        std::thread::spawn(move || {
            let mut why = [0u8];
            if woken.read_exact(&mut why).is_err() {
                return;
            }
            if screen && i32::from(why[0]) == libc::SIGHUP && let Ok((key, mut write)) = std::io::pipe() {
                let _ = write.write_all(b"\r");
                // SAFETY: stdin was the terminal that is gone; nothing else reads it
                unsafe { libc::dup2(key.as_raw_fd(), 0) };
                std::mem::forget(write);
            }
            std::thread::sleep(std::time::Duration::from_millis(LEAVE_MS));
            let claude = CLAUDE.load(Ordering::Relaxed);
            // SAFETY: ends the child this process started, then this process
            unsafe {
                if claude > 0 {
                    libc::kill(claude, libc::SIGKILL);
                }
                libc::tcflush(1, libc::TCOFLUSH);
                libc::signal(libc::SIGHUP, libc::SIG_DFL);
                libc::kill(libc::getpid(), libc::SIGHUP);
            }
        });
        // a terminal nobody reads any more (its window hung, a launcher only waiting for the end): macOS keeps a process that
        // exits until its last output is read, for good, and that is now what puts the screen back. It gets a moment
        extern "C" fn unread() {
            if told_to_leave() {
                for _ in 0..30 {
                    let mut left: libc::c_int = 0;
                    // SAFETY: asks one open file (none: an error) how much of its output waits
                    if unsafe { libc::ioctl(1, libc::TIOCOUTQ, &mut left) } != 0 || left == 0 {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                // SAFETY: drops what waits there
                unsafe { libc::tcflush(1, libc::TCOFLUSH) };
            }
        }
        let told: extern "C" fn(libc::c_int) = told;
        // SAFETY: the handler makes async-signal-safe calls only; a child gets the default actions back as it starts
        unsafe {
            libc::atexit(unread);
            libc::signal(libc::SIGHUP, told as libc::sighandler_t);
            libc::signal(libc::SIGTERM, told as libc::sighandler_t);
        }
    }
}

/// In a session of its own, without the terminal: nothing it starts can open /dev/tty and print over tazuna's screen.
/// An agent's command woke a helper (OrbStack's, through `du` and `docker`) that wrote "live again" into the middle of
/// the transcript, where it stayed (2026-11-12); a password prompt would have done the same and waited there. Also a
/// process group of its own (setsid makes one), so a signal to the group still reaches it. Windows: nothing to do.
pub fn detach(cmd: &mut Command) -> &mut Command {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe extern "C" {
            fn setsid() -> i32;
        }
        // SAFETY: setsid is async-signal-safe, the one call made between fork and exec
        unsafe {
            cmd.pre_exec(|| if setsid() == -1 { Err(std::io::Error::last_os_error()) } else { Ok(()) });
        }
    }
    own_files(cmd)
}

/// For what may be asked to end (`Tree::ask_to_end`): it hears a Ctrl+C, though tazuna itself was started where nobody does (a
/// script's `tazuna &`), which everything started from there takes along.
pub fn hears_ctrl_c(cmd: &mut Command) -> &mut Command {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: signal is async-signal-safe, and changes the new process alone
        unsafe {
            cmd.pre_exec(|| {
                libc::signal(libc::SIGINT, libc::SIG_DFL);
                Ok(())
            });
        }
    }
    cmd
}

/// The same from the other side (`own_files`), first thing in a core: pipes the desktop app was just making for something else.
pub fn drop_strays() {
    #[cfg(target_os = "macos")]
    for fd in 3..1024 {
        // SAFETY: nothing is open here yet but what came with the start, and only a pipe is closed; a number that is not open is refused
        unsafe {
            let mut st: libc::stat = std::mem::zeroed();
            if libc::fstat(fd, &mut st) == 0 && st.st_mode & libc::S_IFMT == libc::S_IFIFO {
                libc::close(fd);
            }
        }
    }
}

/// For a process that stays: none of tazuna's open files but its own three. macOS cannot make a pipe that is closed at exec from
/// the start (no pipe2): for a moment after `pipe()` a process that another thread starts takes it along. An agent that took the
/// end `git` writes to kept it open, so whoever read git's answer waited until the agent ended: the reply never did
/// (2026-12-27, seen in the tests). Elsewhere nothing to do.
fn own_files(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: fcntl is async-signal-safe and changes the new process's own table; a number that is not open is refused.
        // Marked, not closed: std tells through one of them that the program could not be started. The lowest free number is
        // given first, so what is open is far below the end
        unsafe {
            cmd.pre_exec(|| {
                for fd in 3..1024 {
                    libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
                }
                Ok(())
            });
        }
    }
    cmd
}

/// crossterm's `event::poll` and `event::read`, and on Windows two things more. crossterm opens the console (CONIN$) there for
/// each wait and closes it after it, and the loop waits up to 60 times a second: a third of the screen's CPU in a session
/// (2026-12-23); here one handle stays open to wait on. And Windows hands a paste over as keys, two events and more a
/// character, which went into the box one a frame: 16 KiB took 9 s (2026-12-23); here they are read at once, as the one
/// `Event::Paste` they are elsewhere (`pasted`).
pub mod input {
    use ratatui::crossterm::event::{self, Event};
    use std::time::Duration;

    thread_local! {
        /// `poll` said yes and nothing was read since: crossterm holds the event, and the console has nothing left to say so.
        static HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        /// The event held is this paste.
        static PASTE: std::cell::Cell<Option<String>> = const { std::cell::Cell::new(None) };
    }

    pub fn poll(wait: Duration) -> std::io::Result<bool> {
        polled(wait, console::wait, console::pasted, event::poll)
    }

    pub fn read() -> std::io::Result<Event> {
        match taken() {
            Some(text) => Ok(Event::Paste(text)),
            None => event::read(),
        }
    }

    pub(super) fn taken() -> Option<String> {
        HELD.set(false);
        PASTE.take()
    }

    /// `look`: waits that long at most and says whether something came; None where crossterm has to wait itself. `paste`: what
    /// is there as text, where it is a paste.
    pub(super) fn polled(wait: Duration, look: impl Fn(Duration) -> Option<bool>, paste: impl Fn() -> Option<String>, ask: impl Fn(Duration) -> std::io::Result<bool>) -> std::io::Result<bool> {
        if HELD.get() {
            return Ok(true);
        }
        let began = std::time::Instant::now();
        loop {
            let left = wait.saturating_sub(began.elapsed());
            let there = match look(left) {
                Some(false) => return Ok(false),
                None => ask(left)?,
                Some(true) => match paste() {
                    Some(text) => {
                        PASTE.set(Some(text));
                        true
                    }
                    // one record at a time: left to wait for more it reads on, past the start of a paste
                    None if ask(Duration::ZERO)? => true,
                    None if began.elapsed() < wait => continue, // (a key let go, shift alone: nothing for tazuna)
                    None => false,
                },
            };
            HELD.set(there);
            return Ok(there);
        }
    }

    /// A key as the console records it (INPUT_RECORD with a KEY_EVENT_RECORD; another kind's bytes stand in the same places).
    #[cfg(any(windows, test))]
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub(super) struct Record {
        pub kind: u16,
        pub pad: u16,
        pub down: i32,
        pub repeat: u16,
        pub key: u16,
        pub scan: u16,
        pub ch: u16,
        pub state: u32,
    }

    /// The text that records start with: how many of them it takes, its UTF-16, and whether a character is in it that no key
    /// types.
    #[cfg(any(windows, test))]
    #[derive(Default)]
    pub(super) struct Run {
        pub records: usize,
        pub text: Vec<u16>,
        pub keyless: bool,
    }

    /// Up to the first record that is no text: a shortcut, an arrow, Esc, the mouse, the window.
    #[cfg(any(windows, test))]
    pub(super) fn run(records: &[Record]) -> Run {
        let mut run = Run::default();
        for r in records {
            let (alt, ctrl, shift) = (r.state & 0x3 != 0, r.state & 0xc != 0, r.state & 0x10 != 0);
            let text = match (r.kind, r.down != 0, r.key, r.ch) {
                (1, false, 18, ch) if ch != 0 => {
                    // alt let go with a character: one the keyboard has no key for (an emoji, € on a US one) comes as its code
                    // typed on the number pad. crossterm reports it as a key let go, which types nothing
                    run.keyless = true;
                    Some(ch)
                }
                (1, false, ..) => None,
                // shift, ctrl, alt, the locks and the Windows keys by themselves; alt's number pad
                (1, true, 16..=18 | 20 | 91 | 92 | 144 | 145, _) => None,
                (1, true, 96..=105, _) if alt && !ctrl => None,
                (1, true, 13, ch @ (10 | 13)) if !alt => Some(ch),
                (1, true, 9, 9) if !(alt || ctrl || shift) => Some(9),
                // (ctrl and alt together: AltGr, the @ and { of many keyboards)
                (1, true, _, ch) if ch >= 0x20 && ch != 0x7f && ctrl == alt => Some(ch),
                _ => break,
            };
            run.records += 1;
            run.text.extend(text);
        }
        run
    }

    /// More characters than hands type in `since`, the time nobody looked (40 a second, and a few at once), on top of the
    /// `left` that were typed before it and are still waiting: a tazuna that was held up is no reason to take what was typed
    /// meanwhile, and its Enter, for a paste.
    #[cfg(any(windows, test))]
    pub(super) fn too_many(typed: usize, since: Duration, left: usize) -> bool {
        typed > 3 + left + since.as_millis() as usize / 25
    }

    #[cfg(not(windows))]
    mod console {
        use std::time::Duration;

        pub fn wait(_: Duration) -> Option<bool> {
            None // crossterm keeps its terminal open here
        }
        pub fn pasted() -> Option<String> {
            None // the terminal says itself what is a paste
        }
    }

    #[cfg(windows)]
    mod console {
        use super::{Record, Run, run, too_many};
        use std::{cell::Cell, ffi::c_void, os::windows::io::AsRawHandle, time::{Duration, Instant}};
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
            fn PeekConsoleInputW(h: *mut c_void, into: *mut Record, room: u32, got: *mut u32) -> i32;
            fn ReadConsoleInputW(h: *mut c_void, into: *mut Record, room: u32, got: *mut u32) -> i32;
        }

        /// The console's portions of a paste: 4,096 characters, 5 ms apart at most on an idle PC (2026-12-24).
        const PORTION: usize = 8192;
        const NEXT: Duration = Duration::from_millis(15);
        /// A paste still coming after this goes on in the next one: the screen shows what is there.
        const LONG: Duration = Duration::from_secs(2);

        thread_local! {
            /// When the console was last looked at, and how many characters were left in it as typed (`too_many`).
            static LOOKED: Cell<Option<Instant>> = const { Cell::new(None) };
            static LEFT: Cell<usize> = const { Cell::new(0) };
            static SINCE: Cell<Duration> = const { Cell::new(Duration::ZERO) };
        }

        fn handle() -> Option<*mut c_void> {
            static CONSOLE: std::sync::OnceLock<Option<std::fs::File>> = std::sync::OnceLock::new();
            CONSOLE.get_or_init(|| std::fs::File::options().read(true).write(true).open("CONIN$").ok()).as_ref().map(|c| c.as_raw_handle())
        }

        /// None: no console, or one that is gone (crossterm says so).
        pub fn wait(time: Duration) -> Option<bool> {
            SINCE.set(LOOKED.get().map_or(Duration::ZERO, |t| t.elapsed()));
            // SAFETY: waits on a handle this process keeps open
            let said = handle().map(|h| unsafe { WaitForSingleObject(h, time.as_millis() as u32) });
            LOOKED.set(Some(Instant::now()));
            match said {
                Some(0) => Some(true),
                Some(258) => Some(false), // WAIT_TIMEOUT
                _ => None,
            }
        }

        /// The first `room` records waiting, left where they are, or taken out.
        fn records(room: usize, take: bool) -> Vec<Record> {
            let (mut list, mut got) = (vec![Record::default(); room], 0);
            // SAFETY: both fill at most `room` records of `list`; reading waits for one, and is asked only for what was seen
            let ok = handle().is_some_and(|h| unsafe { (if take { ReadConsoleInputW } else { PeekConsoleInputW })(h, list.as_mut_ptr(), room as u32, &mut got) != 0 });
            list.truncate(if ok { got as usize } else { 0 });
            list
        }

        /// The text at the front of the console's input, and whether nothing else was seen behind it.
        fn front() -> (Run, bool) {
            for room in [16, PORTION] {
                let seen = records(room, false);
                let text = run(&seen);
                if text.records < room || room == PORTION {
                    let all = text.records == seen.len();
                    return (text, all);
                }
            }
            unreachable!()
        }

        /// The paste at the front of the console's input, whole: taken out of it. None: nothing, or keys.
        pub fn pasted() -> Option<String> {
            let (mut next, mut all) = front();
            if !next.keyless && !too_many(next.text.len(), SINCE.get(), LEFT.get()) {
                LEFT.set(next.text.len().saturating_sub(1)); // crossterm takes one
                return None;
            }
            LEFT.set(0);
            let (mut text, began) = (Vec::new(), Instant::now());
            while next.records > 0 {
                records(next.records, true);
                text.append(&mut next.text);
                if !all || began.elapsed() > LONG || wait(NEXT) != Some(true) {
                    break;
                }
                (next, all) = front();
            }
            LOOKED.set(Some(Instant::now()));
            Some(String::from_utf16_lossy(&text))
        }
    }
}

/// The terminal's columns and rows, asked through the output tazuna draws to: crossterm opens the console for each ask, and
/// ratatui asks before every frame. None: not to be had this way.
pub fn screen_size() -> Option<(u16, u16)> {
    #[cfg(unix)]
    {
        // SAFETY: fills a struct of plain numbers
        let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
        (unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) } == 0 && ws.ws_col > 0 && ws.ws_row > 0).then_some((ws.ws_col, ws.ws_row))
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleScreenBufferInfo(h: *mut std::ffi::c_void, info: *mut [i16; 11]) -> i32;
        }
        // CONSOLE_SCREEN_BUFFER_INFO: the buffer's size, the cursor, the colours, the window (left, top, right, bottom, its
        // last column and row included), the largest window
        let mut info = [0i16; 11];
        // SAFETY: fills those 22 bytes
        let ok = unsafe { GetConsoleScreenBufferInfo(std::io::stdout().as_raw_handle(), &mut info) } != 0;
        let (w, h) = (i32::from(info[7]) - i32::from(info[5]) + 1, i32::from(info[8]) - i32::from(info[6]) + 1);
        (ok && w > 0 && h > 0).then_some((w as u16, h as u16))
    }
    #[cfg(not(any(unix, windows)))]
    None
}

/// Stops a command that shares tazuna's process group and everything it started, found by their parents.
#[cfg(unix)]
fn kill_with_children(pid: u32) {
    let out = Command::new("ps").args(["-A", "-o", "pid=,ppid="]).stderr(std::process::Stdio::null()).output().map(|o| o.stdout).unwrap_or_default();
    let rows: Vec<(u32, u32)> = String::from_utf8_lossy(&out).lines().filter_map(|l| {
        let mut n = l.split_whitespace().filter_map(|n| n.parse().ok());
        Some((n.next()?, n.next()?))
    }).collect();
    let (mut all, mut i) = (vec![pid], 0);
    while i < all.len() {
        let at = all[i];
        all.extend(rows.iter().filter(|r| r.1 == at && r.0 != at).map(|r| r.0));
        i += 1;
    }
    let _ = Command::new("kill").arg("-KILL").args(all.iter().map(u32::to_string)).stderr(std::process::Stdio::null()).status();
}

/// A started command with everything it starts, to stop them together. Unix: a process group of its own (`spawn_tree`), or
/// found by their parents where ctrl-c must reach them with tazuna (`spawn_tree_here`: they stay in its group).
/// Windows: a job, which every process started inside belongs to. `taskkill /T` follows parent ids, and a program that Git
/// Bash starts names a parent that is already gone: Esc ended bash, and what it had started ran on (2026-12-23).
#[derive(Clone)]
pub struct Tree {
    pub pid: u32,
    #[cfg(unix)]
    own_group: bool,
    #[cfg(windows)]
    job: Option<std::sync::Arc<std::os::windows::io::OwnedHandle>>,
}

pub fn spawn_tree(cmd: &mut Command) -> std::io::Result<(std::process::Child, Tree)> {
    start_tree(cmd, true)
}

/// `spawn_tree` in tazuna's own process group: ctrl-c ends it with a headless run.
pub fn spawn_tree_here(cmd: &mut Command) -> std::io::Result<(std::process::Child, Tree)> {
    start_tree(cmd, false)
}

fn start_tree(cmd: &mut Command, own_group: bool) -> std::io::Result<(std::process::Child, Tree)> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        if own_group {
            cmd.process_group(0);
        }
        let child = own_files(cmd).spawn()?;
        let pid = child.id();
        Ok((child, Tree { pid, own_group }))
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_SUSPENDED: u32 = 0x0000_0004;
        // SAFETY: makes a job without a name; the handle is owned here alone, and closing it ends no process
        let made = unsafe { job::CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        let made = (!made.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(made) });
        // held until it is in the job: nothing it starts can come before that
        let mut child = cmd.creation_flags(if own_group { CREATE_NEW_PROCESS_GROUP } else { 0 } | CREATE_SUSPENDED).spawn()?;
        // SAFETY: both handles are open here
        let job = made.filter(|j| unsafe { job::AssignProcessToJobObject(j.as_raw_handle(), child.as_raw_handle()) } != 0);
        // SAFETY: as above; the process has the one thread it was created with
        if unsafe { job::NtResumeProcess(child.as_raw_handle()) } < 0 {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::other("Windows created the process and did not let it run"));
        }
        let pid = child.id();
        Ok((child, Tree { pid, job: job.map(std::sync::Arc::new) }))
    }
}

/// Stops the process group `pid` leads (Unix: `spawn_tree`'s commands).
pub fn kill_group(pid: u32) {
    // (kill said "No such process" over the screen)
    let _ = Command::new("kill").args(["-KILL", "--", &format!("-{pid}")]).stderr(std::process::Stdio::null()).status();
}

impl Tree {
    /// Asks the command and everything it started to end, as Ctrl+C in a terminal does: git takes its lock files with it, and
    /// pre-commit puts back the edits it had set aside, which it does on no other signal. Windows has only the stop.
    pub fn ask_to_end(&self) {
        #[cfg(unix)]
        let _ = Command::new("kill").args(["-INT", "--", &format!("-{}", self.pid)]).stderr(std::process::Stdio::null()).status();
        #[cfg(windows)]
        self.kill();
    }

    /// Stops the command and everything it started.
    pub fn kill(&self) {
        #[cfg(unix)]
        if self.own_group {
            kill_group(self.pid);
        } else {
            kill_with_children(self.pid);
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            // SAFETY: the job's handle is open as long as `self`
            if !self.job.as_ref().is_some_and(|j| unsafe { job::TerminateJobObject(j.as_raw_handle(), 1) } != 0) {
                let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &self.pid.to_string()]).output();
            }
        }
    }
}

#[cfg(windows)]
mod job {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn CreateJobObjectW(security: *const c_void, name: *const u16) -> *mut c_void;
        pub fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        pub fn TerminateJobObject(job: *mut c_void, code: u32) -> i32;
        pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        pub fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
        pub fn GetCurrentProcess() -> *mut c_void;
        pub fn SetPriorityClass(process: *mut c_void, class: u32) -> i32;
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        /// std gives no handle to a new process's first thread, which `ResumeThread` needs. This has been in every Windows since XP.
        pub fn NtResumeProcess(process: *mut c_void) -> i32;
    }
}

/// Stops one process.
pub fn kill(pid: u32) {
    #[cfg(unix)]
    let _ = Command::new("kill").args(["-KILL", &pid.to_string()]).stderr(std::process::Stdio::null()).status();
    #[cfg(windows)]
    let _ = Command::new("taskkill").args(["/F", "/PID", &pid.to_string()]).output();
}

/// Whether process `pid` is there now (one of another user counts).
pub fn lives(pid: u32) -> bool {
    #[cfg(unix)]
    {
        // SAFETY: signal 0 only asks; 0 and less would name a group of processes
        libc::pid_t::try_from(pid).is_ok_and(|p| p > 0 && (unsafe { libc::kill(p, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)))
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const STILL_ACTIVE: u32 = 259;
        const ERROR_ACCESS_DENIED: i32 = 5;
        // SAFETY: the handle is ours alone and closed at the end
        let h = unsafe { job::OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if h.is_null() {
            return std::io::Error::last_os_error().raw_os_error() == Some(ERROR_ACCESS_DENIED);
        }
        let h = unsafe { OwnedHandle::from_raw_handle(h) };
        let mut code = 0;
        unsafe { job::GetExitCodeProcess(h.as_raw_handle(), &mut code) != 0 && code == STILL_ACTIVE }
    }
}

/// Whether process `pid` is a tazuna, by its program's name.
pub fn is_tazuna(pid: u32) -> bool {
    let mut cmd = if cfg!(windows) { Command::new("tasklist") } else { Command::new("ps") };
    if cfg!(windows) {
        cmd.args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]);
    } else {
        cmd.args(["-p", &pid.to_string(), "-o", "comm="]);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    cmd.output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("tazuna"))
}

/// This process gives way to every other from now on, on the disk too where the system can (macOS: the efficiency cores).
pub fn give_way() {
    // SAFETY: each call changes this process's own priority, nothing else
    #[cfg(target_os = "macos")]
    unsafe {
        const PRIO_DARWIN_PROCESS: libc::c_int = 4;
        const PRIO_DARWIN_BG: libc::c_int = 0x1000;
        libc::setpriority(PRIO_DARWIN_PROCESS, 0, PRIO_DARWIN_BG);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 19);
    }
    #[cfg(windows)]
    unsafe {
        const PROCESS_MODE_BACKGROUND_BEGIN: u32 = 0x0010_0000;
        job::SetPriorityClass(job::GetCurrentProcess(), PROCESS_MODE_BACKGROUND_BEGIN);
    }
}

/// Whether a process a shell command started is still there, by the shell's own number for it (`$!`; Git Bash counts apart
/// from Windows).
#[cfg(test)]
pub fn pid_lives(pid: &str) -> bool {
    shell("kill -0 \"$1\" 2>/dev/null", &[OsStr::new(pid.trim())]).status().unwrap().success()
}

/// Whether that process is gone, or goes within 5 seconds: Linux lists one that was just ended until its parent has heard of it.
#[cfg(test)]
pub fn pid_goes(pid: &str) -> bool {
    let t0 = std::time::Instant::now();
    while pid_lives(pid) {
        if t0.elapsed().as_secs() >= 5 {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    true
}

/// N random bytes: /dev/urandom, else (Windows) std's random hash keys, seeded per process and fresh for every RandomState.
pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).is_err() {
        use std::hash::BuildHasher;
        for (i, c) in b.chunks_mut(8).enumerate() {
            let h = std::collections::hash_map::RandomState::new().hash_one(i).to_le_bytes();
            c.copy_from_slice(&h[..c.len()]);
        }
    }
    b
}

/// A folder only the user can open: 0700 on Unix; on Windows the user's profile and temp folders are private already.
pub fn private_dir(path: &Path, recursive: bool) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).recursive(recursive).create(path)
    }
    #[cfg(not(unix))]
    std::fs::DirBuilder::new().recursive(recursive).create(path)
}

/// An existing folder made private too (0700 on Unix).
pub fn make_private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// A file only the user can read (0600 on Unix). `create_new`: fails when something is already there, so a planted file
/// or symlink is never written through.
pub fn private_file(path: &Path, create_new: bool) -> std::io::Result<File> {
    let mut o = OpenOptions::new();
    o.write(true);
    if create_new {
        o.create_new(true);
    } else {
        o.create(true).truncate(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)
}

/// Opens an http(s) address in the default browser (a link clicked in the transcript). The caller checked it with
/// `ui::safe_url`; it goes to the opener as one argument, never through a shell.
pub fn open_url(url: &str) -> std::io::Result<()> {
    if !crate::ui::safe_url(url) {
        return Err(std::io::Error::other("not an http(s) address"));
    }
    #[cfg(target_os = "macos")]
    let mut c = Command::new("open");
    #[cfg(windows)]
    let mut c = {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let mut c = Command::new("xdg-open");
    c.arg(url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(|_| ())
}

/// Opens `path` at `line` in the user's editor, detached; returns which editor. TAZUNA_EDITOR is a command template
/// ("code -g {path}:{line}", "idea --line {line} {path}"); otherwise the first of Cursor, VS Code, Zed, Windsurf, Sublime
/// Text or a JetBrains IDE found on PATH, else a plain text editor (macOS TextEdit through `open -t`, Windows Notepad).
/// Never the system's default app: the file is the agent's, and a `.command` or `.app` would run instead of opening.
/// Each word of the template is one argument (no shell): a path with spaces or quotes stays one argument.
pub fn open_in_editor(path: &Path, line: u32) -> std::io::Result<String> {
    let (p, l) = (path.to_string_lossy().into_owned(), line.max(1).to_string());
    let fill = |w: &str| w.replace("{path}", &p).replace("{line}", &l);
    let (cmd, args): (String, Vec<String>) = if let Ok(t) = std::env::var("TAZUNA_EDITOR") {
        let mut words = t.split_whitespace().map(fill);
        (words.next().unwrap_or_default(), words.collect())
    } else {
        const KNOWN: [(&str, &str); 9] = [("cursor", "-g {path}:{line}"), ("code", "-g {path}:{line}"), ("zed", "{path}:{line}"), ("windsurf", "-g {path}:{line}"),
            ("subl", "{path}:{line}"), ("idea", "--line {line} {path}"), ("webstorm", "--line {line} {path}"), ("goland", "--line {line} {path}"), ("pycharm", "--line {line} {path}")];
        let paths = std::env::var_os("PATH").unwrap_or_default();
        match KNOWN.iter().find(|(n, _)| on_path(n, &paths)) {
            Some((n, a)) => (n.to_string(), a.split_whitespace().map(fill).collect()),
            #[cfg(target_os = "macos")]
            None => ("open".into(), vec!["-t".into(), p.clone()]),
            #[cfg(windows)]
            None => ("notepad".into(), vec![p.clone()]),
            #[cfg(not(any(target_os = "macos", windows)))]
            None => return Err(std::io::Error::other("no editor found: set TAZUNA_EDITOR")),
        }
    };
    Command::new(&cmd).args(&args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn()?;
    Ok(cmd)
}

/// Whether the program `name` is in one of `paths` (PATH's value): the file itself, or on Windows name.exe or name.cmd.
pub fn on_path(name: &str, paths: &std::ffi::OsStr) -> bool {
    find_on_path(name, paths).is_some()
}

/// The file `on_path` finds for `name`, the first in PATH's order.
pub fn find_on_path(name: &str, paths: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(paths).flat_map(|d| ["", ".exe", ".cmd"].map(|x| d.join(format!("{name}{x}")))).find(|p| p.is_file())
}

/// What tells one install of the program `name` on PATH from another without starting it: the file PATH finds (resolved:
/// claude's is a link into versions/2.1.354 on macOS and Linux), its size and time. An update replaces it, so this changes.
pub fn install_mark(name: &str) -> Option<String> {
    let found = find_on_path(name, &std::env::var_os("PATH").unwrap_or_default())?;
    let real = std::fs::canonicalize(&found).unwrap_or(found);
    let m = std::fs::metadata(&real).ok()?;
    let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(format!("{}|{}|{at}", real.display(), m.len()))
}

/// A desktop notification: macOS through osascript; Linux through `notify-send` with OSC 9 terminal fallback;
/// Windows through OSC 9 terminal notification (Windows Terminal, WezTerm, ConPTY) when in a TTY.
/// Texts are passed as arguments, never interpolated into script source.
pub fn notify(title: &str, text: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("osascript")
            .args(["-e", "on run argv", "-e", "display notification (item 1 of argv) with title (item 2 of argv)", "-e", "end run", text, title])
            .output();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let ok = Command::new("notify-send")
            .args(["--app-name=tazuna", title, text])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            osc9_notify(title, text);
        }
    }
    #[cfg(windows)]
    {
        osc9_notify(title, text);
    }
}

/// Terminal notification via OSC 9 (supported by Windows Terminal, Ghostty, WezTerm, iTerm2, kitty, foot).
#[cfg(not(target_os = "macos"))]
fn osc9_notify(title: &str, text: &str) {
    use std::io::Write;
    let clean = |s: &str| s.chars().filter(|c| !c.is_control()).take(160).collect::<String>();
    let body = format!("{}: {}", clean(title), clean(text));
    let mut out = std::io::stdout().lock();
    let _ = write!(out, "\x1b]9;{body}\x07");
    let _ = out.flush();
}

/// Saves the clipboard's image as a PNG at `path` (macOS: osascript; Windows: PowerShell; Linux: wl-paste or xclip).
/// Nothing is written when the clipboard holds no image.
/// The file a Finder copy put on the clipboard (macOS), where it still exists; None elsewhere or for none.
pub fn clipboard_file() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("osascript").args(["-e", "POSIX path of (the clipboard as «class furl»)"]).output().ok()?;
        let p = std::path::PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        (out.status.success() && p.is_file()).then_some(p)
    }
    #[cfg(not(target_os = "macos"))]
    None
}

pub fn clipboard_image(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "set f to (open for access POSIX file \"{}\" with write permission)\ntry\nwrite (the clipboard as «class PNGf») to f\nend try\nclose access f",
            path.display()
        );
        Command::new("osascript").args(["-e", &script]).output().map(|_| ())
    }
    #[cfg(windows)]
    {
        // the path goes in as an argument ($args[0]), not into the script text
        let script = "Add-Type -AssemblyName System.Windows.Forms; $i = [System.Windows.Forms.Clipboard]::GetImage(); \
                      if ($i) { $i.Save($args[0], [System.Drawing.Imaging.ImageFormat]::Png) }";
        Command::new("powershell").args(["-NoProfile", "-STA", "-Command", script]).arg(path).output().map(|_| ())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let read_png = |cmd: &str, args: &[&str]| -> Option<Vec<u8>> {
            let out = Command::new(cmd).args(args).stderr(std::process::Stdio::null()).output().ok()?;
            (out.status.success() && out.stdout.starts_with(b"\x89PNG\r\n\x1a\n")).then_some(out.stdout)
        };
        let bytes = std::env::var_os("WAYLAND_DISPLAY")
            .and_then(|_| read_png("wl-paste", &["--no-newline", "--type", "image/png"]))
            .or_else(|| read_png("xclip", &["-selection", "clipboard", "-t", "image/png", "-o"]));
        if let Some(data) = bytes {
            return std::fs::write(path, data);
        }
        // Check if either tool exists so we give an actionable error when missing, or leave path unwritten when no image
        let paths = std::env::var_os("PATH").unwrap_or_default();
        if on_path("wl-paste", &paths) || on_path("xclip", &paths) {
            Ok(())
        } else {
            Err(std::io::Error::other("install wl-clipboard (Wayland) or xclip (X11) to paste images"))
        }
    }
}

/// Where `copy_text` put the text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Copied {
    Clipboard,
    /// Handed to the terminal (OSC 52), which cannot say whether it took it.
    Terminal,
}

impl Copied {
    /// What a "copied N chars" message adds.
    pub fn how(self) -> &'static str {
        match self {
            Copied::Clipboard => "",
            Copied::Terminal => " (through the terminal)",
        }
    }
}

/// Puts `text` on the clipboard. Over SSH this machine's clipboard is the wrong one, so the terminal gets it (OSC 52:
/// Windows Terminal, iTerm2, kitty, WezTerm, Ghostty; tmux with `set-clipboard on`). Otherwise the system's: pbcopy on
/// macOS, the clipboard API on Windows, wl-copy, xclip or xsel on Linux; the terminal when none of them takes it. Copying
/// ran pbcopy everywhere until 0.1.77: "pbcopy: program not found" on Windows.
/// TAZUNA_CLIPBOARD_FILE stands in for the clipboard (copies are written there, reads come from there): a test rig never
/// touches the real one.
pub fn copy_text(text: &str) -> std::io::Result<Copied> {
    if let Some(f) = std::env::var_os("TAZUNA_CLIPBOARD_FILE") {
        return std::fs::write(f, text).map(|_| Copied::Clipboard);
    }
    let remote = std::env::var_os("SSH_TTY").is_some() || std::env::var_os("SSH_CONNECTION").is_some();
    if !remote && system_copy(text).is_ok() {
        return Ok(Copied::Clipboard);
    }
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    write!(out, "\x1b]52;c;{}\x07", base64(text.as_bytes()))?;
    out.flush()?;
    Ok(Copied::Terminal)
}

/// The clipboard's text, where it can be read: pbpaste on macOS, wl-paste, xclip or xsel on Linux (TAZUNA_CLIPBOARD_FILE
/// where set). None over SSH, where copies go through the terminal (OSC 52) and cannot be read back, on Windows (copy
/// on release is off there), and without a tool.
pub fn read_text() -> Option<String> {
    if let Some(f) = std::env::var_os("TAZUNA_CLIPBOARD_FILE") {
        return std::fs::read_to_string(f).ok();
    }
    if std::env::var_os("SSH_TTY").is_some() || std::env::var_os("SSH_CONNECTION").is_some() || cfg!(windows) {
        return None;
    }
    let run = |cmd: &str, args: &[&str]| Command::new(cmd).args(args).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    if cfg!(target_os = "macos") {
        return run("pbpaste", &[]);
    }
    std::env::var_os("WAYLAND_DISPLAY").and_then(|_| run("wl-paste", &["--no-newline"]))
        .or_else(|| run("xclip", &["-selection", "clipboard", "-o"])).or_else(|| run("xsel", &["--clipboard", "--output"]))
}

fn system_copy(text: &str) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    return pipe_to("pbcopy", &[], text);
    #[cfg(windows)]
    return windows_clipboard(text);
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() && pipe_to("wl-copy", &[], text).is_ok() {
            return Ok(());
        }
        pipe_to("xclip", &["-selection", "clipboard"], text).or_else(|_| pipe_to("xsel", &["--clipboard", "--input"], text))
    }
}

/// `text` on the standard input of `cmd`, which must exit 0.
#[cfg(not(windows))]
fn pipe_to(cmd: &str, args: &[&str], text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(cmd).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    child.stdin.take().ok_or_else(|| std::io::Error::other("no stdin"))?.write_all(text.as_bytes())?;
    let status = child.wait()?;
    if status.success() { Ok(()) } else { Err(std::io::Error::other(format!("{cmd}: {status}"))) }
}

/// The text as CF_UNICODETEXT through the clipboard API. Not clip.exe: it guesses the input's encoding and guessed wrong
/// both ways on Windows 11 (2026-11-08): UTF-8 "Bush hid the facts" came out as CJK, UTF-16 "ä" alone as mojibake, and a
/// byte-order mark stays in as a character.
#[cfg(windows)]
fn windows_clipboard(text: &str) -> std::io::Result<()> {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(owner: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
    }
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    // Windows text has CRLF line ends; NUL-terminated UTF-16
    let wide: Vec<u16> = text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).collect();
    // another program can hold the clipboard for a moment
    let mut tries = 0;
    while unsafe { OpenClipboard(std::ptr::null_mut()) } == 0 {
        tries += 1;
        if tries == 10 {
            return Err(std::io::Error::last_os_error());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let put = || -> std::io::Result<()> {
        unsafe {
            if EmptyClipboard() == 0 {
                return Err(std::io::Error::last_os_error());
            }
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            if mem.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let p = GlobalLock(mem) as *mut u16;
            if p.is_null() {
                GlobalFree(mem);
                return Err(std::io::Error::last_os_error());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            GlobalUnlock(mem);
            // the clipboard owns the memory once this succeeds
            if SetClipboardData(CF_UNICODETEXT, mem).is_null() {
                let e = std::io::Error::last_os_error();
                GlobalFree(mem);
                return Err(e);
            }
            Ok(())
        }
    };
    let r = put();
    unsafe { CloseClipboard() };
    r
}

/// Standard base64 with padding, as OSC 52 carries the text.
pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

/// A path as one word in a command claude runs through its shell (the diagnostics and boss hooks): single-quoted for
/// bash; on Windows with forward slashes, which Git Bash reads as the same path, where backslashes would be escapes.
pub fn sh_quote(p: &Path) -> String {
    let s = p.to_string_lossy();
    #[cfg(windows)]
    let s = s.replace('\\', "/");
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_real_path_of_windows_is_plain_for_other_programs() {
        let is = |p: &str| super::plain_path(p.into()).to_string_lossy().into_owned();
        assert_eq!((is(r"\\?\D:\a\.git\config"), is(r"\\?\UNC\pc\share\a")), (r"D:\a\.git\config".into(), r"\\pc\share\a".into()));
        for same in [r"D:\a", "/home/me/a", r"\\?\Volume{x}\a", ""] { assert_eq!(is(same), same); }
    }

    /// An event `poll` found stays found until it is read, though the console has nothing more; nothing there, and crossterm
    /// is not asked; the wait is one wait, not two.
    #[test]
    fn an_event_found_is_not_waited_for_again() {
        use super::input::{polled, taken};
        use std::{cell::Cell, time::{Duration, Instant}};
        let ms = Duration::from_millis;
        let none = || None::<String>;
        assert!(!polled(ms(5), |_| Some(false), none, |_| panic!("asked for nothing")).unwrap());
        // a key let go: something was there, and it was nothing for tazuna. The rest of the time is waited for more
        let looks = Cell::new(0);
        assert!(!polled(ms(5), |left| { looks.set(looks.get() + 1); assert!(left <= ms(5)); Some(looks.get() == 1) }, none, |t| { assert!(t.is_zero()); Ok(false) }).unwrap());
        assert_eq!(looks.get(), 2);
        // nothing but such keys: over when the time is
        let began = Instant::now();
        assert!(!polled(ms(20), |_| Some(true), none, |_| Ok(false)).unwrap());
        assert!(began.elapsed() >= ms(20) && began.elapsed() < ms(2000));
        // where crossterm waits, it is asked once, for all of it
        assert!(!polled(ms(40), |_| None, none, |left| { assert!(left > ms(30) && left <= ms(40)); Ok(false) }).unwrap());
        assert!(polled(ms(40), |_| Some(true), none, |_| Ok(true)).unwrap());
        for _ in 0..2 {
            assert!(polled(ms(1000), |_| panic!("waited"), || panic!("looked for a paste"), |_| panic!("asked again")).unwrap());
        }
        assert_eq!(taken(), None); // `read`: crossterm's event
        // a paste is read as one, once
        assert!(polled(ms(5), |_| Some(true), || Some("a\nb".into()), |_| panic!("crossterm would take its first key")).unwrap());
        assert!(polled(ms(5), |_| panic!("waited"), none, |_| panic!("asked again")).unwrap());
        assert_eq!((taken().as_deref(), taken()), (Some("a\nb"), None));
        assert!(!polled(ms(5), |_| Some(false), none, |_| panic!("asked for nothing")).unwrap());
        assert!(polled(ms(5), |_| Some(true), none, |_| Err(std::io::Error::other("the terminal is gone"))).is_err());
        assert!(!polled(ms(5), |_| Some(false), none, |_| panic!("asked for nothing")).unwrap(), "an error holds nothing");
    }

    /// What Windows sends for a paste, as recorded in a console (2026-12-24, a US keyboard; AltGr as a German one has it).
    #[test]
    fn a_pastes_keys_are_its_text_up_to_the_first_other_key() {
        use super::input::{Record, run, too_many};
        let key = |down: i32, key: u16, ch: u16, state: u32| Record { kind: 1, down, repeat: 1, key, ch, state, ..Default::default() };
        let press = |k: u16, ch: char, state: u32| [key(1, k, ch as u16, state), key(0, k, ch as u16, state)];
        let code = |unit: u16| vec![key(1, 18, 0, 2), key(1, 102, 0, 2), key(0, 102, 0, 2), key(1, 99, 0, 2), key(0, 99, 0, 2), key(0, 18, unit, 0)];
        let mut all: Vec<Record> = vec![];
        all.extend(press(65, 'a', 0));
        all.push(key(1, 16, 0, 0x10)); // shift, B, shift let go
        all.extend(press(66, 'B', 0x10));
        all.push(key(0, 16, 0, 0));
        all.extend(press(81, '@', 0x9)); // AltGr: right alt and left ctrl
        all.extend(press(0, '\u{fc}', 0));
        all.extend(press(9, '\t', 0));
        all.extend(press(13, '\r', 0));
        all.push(key(1, 17, 0, 8)); // a line feed: ctrl and enter
        all.extend(press(13, '\n', 8));
        all.push(key(0, 17, 0, 0));
        assert!(!run(&all).keyless);
        for unit in "\u{20ac}\u{1f642}".encode_utf16() {
            all.extend(code(unit));
        }
        all.extend(press(0, '\u{4f60}', 0));
        let whole = run(&all);
        assert_eq!((whole.records, String::from_utf16(&whole.text).unwrap().as_str(), whole.keyless), (all.len(), "aB@\u{fc}\t\r\n\u{20ac}\u{1f642}\u{4f60}", true));
        // cut anywhere, as the console's portions cut it: the parts together are the whole
        for at in 0..=all.len() {
            let (one, two) = (run(&all[..at]), run(&all[at..]));
            assert_eq!((one.records + two.records, [one.text, two.text].concat()), (all.len(), whole.text.clone()), "{at}");
        }
        // what ends it: ctrl-c, alt-b, shift-tab, alt-enter, an arrow, esc, backspace, ctrl-space, the mouse, the window's focus
        let mouse = Record { kind: 2, ..key(1, 65, 'a' as u16, 0) };
        for stop in [key(1, 67, 3, 8), key(1, 66, 'b' as u16, 2), key(1, 9, 9, 0x10), key(1, 13, 13, 2), key(1, 37, 0, 0), key(1, 27, 27, 0), key(1, 8, 8, 0), key(1, 32, 32, 8), mouse, Record { kind: 16, ..mouse }] {
            let got = run(&[&press(65, 'a', 0)[..], &[stop], &press(66, 'b', 0)].concat());
            assert_eq!((got.records, got.text), (2, vec![97]), "{} {}", stop.key, stop.ch);
            assert_eq!(run(&[stop]).records, 0);
        }
        assert_eq!(run(&[]).records, 0);
        // hands or a paste: four at once in a frame are a paste; not what was typed while tazuna was held up, nor its rest
        let ms = std::time::Duration::from_millis;
        assert!(too_many(4, ms(5), 0) && !too_many(3, ms(5), 0));
        assert!(!too_many(20, ms(1000), 0) && !too_many(19, ms(5), 19) && too_many(200, ms(1000), 0));
    }

    #[cfg(windows)]
    #[test]
    fn a_consoles_key_record_has_windows_own_size() {
        assert_eq!((size_of::<super::input::Record>(), std::mem::offset_of!(super::input::Record, down), std::mem::offset_of!(super::input::Record, ch), std::mem::offset_of!(super::input::Record, state)), (20, 4, 14, 16));
    }

    /// Git for Windows' launcher is left out, whichever of its folders the PATH names; any other git is started as it is.
    #[cfg(windows)]
    #[test]
    fn git_starts_without_its_launcher() {
        let dir = std::env::temp_dir().join(format!("tazuna-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["Git/cmd", "Git/bin", "Git/ucrt64/bin", "Old/cmd", "Old/mingw64/bin", "scoop/shims", "scoop/mingw64/bin", "alone/cmd", "none"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
            if d != "none" {
                std::fs::write(dir.join(d).join("git.exe"), "").unwrap();
            }
        }
        let real = |on: &[&str]| super::real_git(&std::env::join_paths(on.iter().map(|d| if *d == "cmd" { "cmd".into() } else { dir.join(d) })).unwrap());
        for (on, want) in [
            (&["none", "Git/cmd", "Old/cmd"][..], Some("Git/ucrt64/bin/git.exe")),
            (&["Git/bin"], Some("Git/ucrt64/bin/git.exe")),
            (&["Old/cmd"], Some("Old/mingw64/bin/git.exe")),
            (&["Git/ucrt64/bin", "Git/cmd"], None),
            (&["scoop/shims", "Git/cmd"], None),
            (&["alone/cmd"], None),
            (&["none"], None),
            (&["cmd", "Git/cmd"], Some("Git/ucrt64/bin/git.exe")),
        ] {
            assert_eq!(real(on), want.map(|w| dir.join(w)), "{on:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
        // this machine's: the same git
        let said = |mut c: std::process::Command| c.arg("--version").output().map(|o| (o.status.success(), o.stdout)).unwrap();
        assert_eq!(said(super::git()), said(std::process::Command::new("git")));
    }

    /// A process that stays takes along no pipe that was just made for another one: its reader would wait for it to end.
    #[cfg(unix)]
    #[test]
    fn a_process_that_stays_keeps_nobody_elses_pipe_open() {
        use std::io::Read;
        use std::os::fd::FromRawFd;
        for tree in [false, true] {
            let mut ends = [0; 2];
            // SAFETY: both ends are open and owned here alone. Made as std makes them on macOS, seen before they are marked
            let (mut read, write) = unsafe {
                assert_eq!(libc::pipe(ends.as_mut_ptr()), 0);
                if cfg!(not(target_os = "macos")) {
                    libc::fcntl(ends[1], libc::F_SETFD, libc::FD_CLOEXEC);
                }
                (std::fs::File::from_raw_fd(ends[0]), std::fs::File::from_raw_fd(ends[1]))
            };
            let mut cmd = std::process::Command::new("sleep");
            cmd.arg("20");
            let mut child = if tree { super::spawn_tree(&mut cmd).unwrap().0 } else { super::detach(&mut cmd).spawn().unwrap() };
            drop(write);
            let began = std::time::Instant::now();
            assert_eq!(read.read_to_end(&mut vec![]).unwrap(), 0);
            let took = began.elapsed();
            let _ = child.kill();
            let _ = child.wait();
            assert!(took < std::time::Duration::from_secs(10), "the reader waited for a process of somebody else: {took:?}");
        }
        // and one that cannot be started still says so
        assert_eq!(super::detach(&mut std::process::Command::new("tazuna-no-such-program")).spawn().unwrap_err().kind(), std::io::ErrorKind::NotFound);
    }

    #[cfg(unix)]
    #[test]
    fn a_detached_command_cannot_reach_the_terminal() {
        // its own session: no controlling terminal, so /dev/tty does not open (with or without one in the test's run)
        let out = super::detach(&mut std::process::Command::new("sh").args(["-c", "(echo x > /dev/tty) 2>/dev/null && echo reached || echo none"]))
            .output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "none");
    }

    #[cfg(unix)]
    #[test]
    fn a_screen_ends_with_its_terminal_even_under_nohup() {
        // nohup's ignored SIGHUP, as a launcher hands it down; the test process goes on with the defaults it started with
        // SAFETY: sets and reads one signal's action; nothing in the tests handles SIGHUP
        unsafe {
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
            super::end_with_terminal();
            let mut now: libc::sigaction = std::mem::zeroed();
            assert_eq!(libc::sigaction(libc::SIGHUP, std::ptr::null(), &mut now), 0);
            assert!(now.sa_sigaction != libc::SIG_DFL && now.sa_sigaction != libc::SIG_IGN, "a hangup is told to the loop, never ignored");
            libc::signal(libc::SIGHUP, libc::SIG_DFL);
            libc::signal(libc::SIGTERM, libc::SIG_DFL);
        }
    }

    use super::*;

    #[test]
    fn the_repository_found_without_git_is_the_one_git_names() {
        let base = std::env::temp_dir().join(format!("tazuna-repo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (repo, plain) = (base.join("r"), base.join("plain"));
        std::fs::create_dir_all(repo.join("sub/deep")).unwrap();
        std::fs::create_dir_all(&plain).unwrap();
        let git = |dir: &Path, a: &[&str]| String::from_utf8(Command::new("git").args(a).current_dir(dir).output().unwrap().stdout).unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "x"]);
        git(&repo, &["worktree", "add", "-q", "../wt"]);
        for dir in [repo.clone(), repo.join("sub/deep"), base.join("wt")] {
            let said = git(&dir, &["rev-parse", "--show-toplevel", "--absolute-git-dir"]);
            let mut l = said.lines().map(|l| PathBuf::from(l).canonicalize().unwrap());
            let named = (l.next().unwrap(), l.next().unwrap());
            if cfg!(unix) {
                assert_eq!(find_repo(&dir), Some(Some(named.clone())), "{dir:?}");
            }
            let r = super::repo(&dir).unwrap();
            assert_eq!((r.0, r.1.canonicalize().unwrap()), named, "{dir:?}");
        }
        assert_eq!(find_repo(&repo.join(".git")), None, "inside .git: git says");
        // outside any repository (unless the temp folder is in one)
        if git(&plain, &["rev-parse", "--show-toplevel"]).is_empty() {
            assert_eq!(super::repo(&plain), None);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn today_is_the_local_date_date_prints() {
        let date = || shell("date +%Y-%m-%d", &[]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap();
        let (before, ours, after) = (date(), today(), date());
        assert!(ours == before || ours == after, "{ours} against {before}");
        assert_eq!(ours.len(), 10);
    }

    #[test]
    fn shell_args_stay_one_word_and_quoting_survives() {
        let out = shell("printf '%s|' \"$1\" \"$2\" *.none", &["a b".as_ref(), "it's \"q\" C:\\x".as_ref()]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "a b|it's \"q\" C:\\x|*.none|");
        let q = sh_quote(Path::new("/tmp/it's here/tazuna"));
        let out = shell(&format!("printf '%s' {q}"), &[]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "/tmp/it's here/tazuna");
        assert!(home().is_some());
    }

    #[test]
    fn base64_pads_like_the_standard() {
        assert_eq!([&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar"].map(base64), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy"]);
        assert_eq!(base64("Grüße 🙂".as_bytes()), "R3LDvMOfZSDwn5mC");
    }

    #[test]
    fn a_tree_stops_with_all_the_command_started() {
        use std::io::BufRead;
        // a sleep in the background, one started by a shell of its own, and one in the foreground
        for spawn in [spawn_tree, spawn_tree_here] {
            let mut c = shell("sleep 30 & echo $!; sh -c 'sleep 30 & echo $!; wait' & sleep 30", &[]);
            let (mut child, tree) = spawn(c.stdout(std::process::Stdio::piped())).unwrap();
            let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
            let pids = [lines.next().unwrap().unwrap(), lines.next().unwrap().unwrap()];
            assert!(pids.iter().all(|p| pid_lives(p)), "both run: {pids:?}");
            let t0 = std::time::Instant::now();
            tree.kill();
            child.wait().unwrap();
            assert!(t0.elapsed() < std::time::Duration::from_secs(5));
            assert_eq!(pids.map(|p| pid_goes(&p)), [true, true], "gone with the command");
        }
    }
}
