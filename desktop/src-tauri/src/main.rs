// tazuna desktop: the window around tazuna's own core. Each open conversation (a "thread", by an id the window picks)
// runs its own `tazuna app-server` (the same session model the terminal UI renders), so one can keep working while
// another is open. The relay: each session's views to the frontend as `tazuna-view` events tagged with their thread, the
// user's input back as JSON lines. docs/DESKTOP.md.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::borrow::Cow;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

mod pty;
#[cfg(feature = "probe")]
mod probe;
mod web;

#[cfg(unix)]
static PATH: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// The running cores by thread: each with the start it came from (a number bumped on every start, so a core that was
/// replaced does not report its exit as its successor's), its process and its input.
#[derive(Default)]
struct Core {
    threads: Mutex<HashMap<String, (u64, Child, ChildStdin)>>,
    started: AtomicU64,
}

/// The tazuna binary: TAZUNA_BIN, else the one the app carries (bundle.externalBin, next to the app's own binary), else
/// `tazuna` on the PATH (a development build run with `tauri dev`).
fn tazuna_bin() -> String {
    if let Ok(b) = std::env::var("TAZUNA_BIN") {
        return b;
    }
    let carried = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(if cfg!(windows) { "tazuna.exe" } else { "tazuna" })));
    carried.filter(|p| p.is_file()).map_or_else(|| "tazuna".into(), |p| p.to_string_lossy().into_owned())
}

/// The core to run, as every one of the window's is.
fn tazuna_command() -> Command {
    let mut cmd = Command::new(tazuna_bin());
    // what the system starts for an automation that is due while the app is closed (`automations_due`)
    if let Some(p) = app_file() {
        cmd.env("TAZUNA_APP", p);
    }
    #[cfg(unix)]
    if let Some(p) = PATH.get_or_init(login_path) {
        cmd.env("PATH", p);
    }
    // the app has no console, so Windows would open a new one for the core: CREATE_NO_WINDOW
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    cmd
}

/// A window opened from the Finder or a desktop launcher gets a bare PATH (/usr/bin:/bin...), without the folders
/// where tazuna and the `claude` CLI usually live: take the PATH the user's login shell sets up.
#[cfg(unix)]
fn login_path() -> Option<String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    eprintln!("tazuna desktop: reading PATH from {shell}");
    let out = Command::new(shell).args(["-lic", "printf '\\n%s' \"$PATH\""]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    String::from_utf8(out.stdout).ok()?.lines().last().map(str::to_string).filter(|p| !p.is_empty())
}

/// This app as something else can start it: an AppImage by its file, since what runs is in a folder that goes with it.
fn app_file() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok())
}

/// `--automations-due`: the system started the app for the automations that are due (the core's wake.rs), so that on a Mac
/// they have the folders the user gave the app and on Windows no console flashes. No window: the core runs them, then it ends.
fn automations_due() -> i32 {
    unseen(&["automations", "due"])
}

/// The core with `args` and no window, until it ends: its exit code.
fn unseen(args: &[&str]) -> i32 {
    let mut cmd = Command::new(tazuna_bin());
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(p) = app_file() {
        cmd.env("TAZUNA_APP", p);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    cmd.status().ok().and_then(|s| s.code()).unwrap_or(1)
}

/// Starts (or restarts) thread `tid`'s core in `cwd` (a project) or the home folder (a chat). Async: stopping an old
/// core waits for it, off the main thread.
#[tauri::command]
async fn start(app: AppHandle, core: State<'_, Core>, tid: String, cwd: Option<String>, profile: Option<String>, saved_model: Option<serde_json::Value>) -> Result<String, String> {
    stop_thread(&core, &tid);
    // one of another computer of the user's (`@COMPUTER|FOLDER`, the core's far.rs): its core shows it, and works nowhere here
    let far = cwd.clone().filter(|c| c.starts_with('@'));
    // a chat runs in the home folder: HOME, or USERPROFILE on Windows (which has no HOME, and "." is the app's own folder)
    let dir = cwd.filter(|_| far.is_none()).or_else(|| std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok()).unwrap_or_else(|| ".".into());
    // a project moved or deleted since: the command it couldn't start in there was blamed, "No such file or directory"
    if !std::path::Path::new(&dir).is_dir() {
        return Err(format!("no such folder: {dir}"));
    }
    // one line each on stderr: where a start stops shows in a terminal or a CI log
    eprintln!("tazuna desktop: starting {} app-server in {dir}", tazuna_bin());
    let mut cmd = tazuna_command();
    cmd.arg("app-server").arg("--allow-non-git").current_dir(&dir);
    // the agent gets the browser tool only where there is a window to show its page in (web.rs)
    match &far {
        Some(f) => cmd.env("TAZUNA_FAR", f),
        None => cmd.env("TAZUNA_BROWSER", "1"),
    };
    if let Some(p) = profile {
        cmd.args(["--profile", &p]);
    }
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
        .map_err(|e| format!("could not start {} app-server: {e}", tazuna_bin()))?;
    eprintln!("tazuna desktop: app-server running (pid {})", child.id());
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    // The saved pick goes in before the window can send a message to this thread.
    if let Some(req) = saved_model.as_ref().filter(|_| far.is_none()).and_then(saved_pick) {
        writeln!(stdin, "{req}").map_err(|e| e.to_string())?;
    }
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let run = core.started.fetch_add(1, Ordering::SeqCst) + 1;
    let t = tid.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                // (the core asks the shell for something on a page: not the window's)
                if v["type"] == "browse" {
                    web::from_core(&app, &t, &v);
                } else {
                    let _ = app.emit("tazuna-view", serde_json::json!({"tid": t, "msg": v}));
                }
            }
        }
        let mine = app.state::<Core>().threads.lock().unwrap().get(&t).is_some_and(|(r, ..)| *r == run);
        if mine {
            let _ = app.emit("tazuna-exit", &t);
        }
    });
    core.threads.lock().unwrap().insert(tid, (run, child, stdin));
    Ok(far.unwrap_or(dir))
}

/// The window's saved pick as the core takes it: a provider's model by its URL and key, a Claude model without them, or only
/// an effort (`model` null: for the model the core starts on). None: not a pick.
fn saved_pick(m: &serde_json::Value) -> Option<serde_json::Value> {
    let claude = m["url"].is_null() && m["key_env"].is_null();
    let whole = if claude { m["model"].is_string() || (m["model"].is_null() && m["effort"].is_string()) }
        else { m["model"].is_string() && m["url"].is_string() && m["key_env"].is_string() };
    whole.then(|| serde_json::json!({"op": "model", "restore": true, "model": m["model"], "url": m["url"], "key_env": m["key_env"], "effort": m["effort"]}))
}

/// Ends thread `tid`'s core (its conversation stays in the lists, resumable).
#[tauri::command]
async fn stop(app: AppHandle, core: State<'_, Core>, tid: String) -> Result<(), String> {
    stop_thread(&core, &tid);
    web::gone(&app, &tid);
    Ok(())
}

fn write(core: &State<Core>, tid: &str, v: serde_json::Value) -> Result<(), String> {
    let mut guard = core.threads.lock().unwrap();
    let (_, _, stdin) = guard.get_mut(tid).ok_or("that conversation is not running")?;
    writeln!(stdin, "{v}").and_then(|_| stdin.flush()).map_err(|e| e.to_string())
}

fn stop_thread(core: &State<Core>, tid: &str) {
    let gone = core.threads.lock().unwrap().remove(tid);
    if let Some((_, child, stdin)) = gone {
        quit_core(child, stdin);
    }
}

/// Asks a core to quit and waits for it, at most 3 seconds, then ends it. A core in the middle of a model call or a test
/// run reads the quit only when that ends, and the window waited for it without limit: an update's "Installing… tazuna
/// restarts by itself" stayed on screen until the reply was done (2026-11-18).
// ponytail: the core's own claude runs in a session of its own (platform::detach), so a killed core leaves it to end at
// its stdin's close; kill its tree from the core's side if that ever costs a reply's worth of tokens
fn quit_core(mut child: Child, mut stdin: ChildStdin) {
    let _ = writeln!(stdin, "{}", serde_json::json!({"op": "quit"}));
    drop(stdin);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < end {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    eprintln!("tazuna desktop: app-server {} did not quit in 3 s: ended", child.id());
    let _ = child.kill();
    let _ = child.wait();
}

/// Every core at once (the window closing, an update's restart): their 3 seconds side by side, not one after another.
fn stop_all(core: &Core) {
    quit_all(take_all(core));
}

/// Every core running now, taken off the list: one started after this is not among them.
fn take_all(core: &Core) -> Vec<(Child, ChildStdin)> {
    core.threads.lock().unwrap().drain().map(|(_, (_, c, i))| (c, i)).collect()
}

fn quit_all(all: Vec<(Child, ChildStdin)>) {
    let quits: Vec<_> = all.into_iter().map(|(c, i)| std::thread::spawn(move || quit_core(c, i))).collect();
    for q in quits {
        let _ = q.join();
    }
}

/// `agent`: past the router, straight to the agent ("send to agent" on a message answered as a chat).
#[tauri::command]
fn send(core: State<Core>, tid: String, text: String, agent: bool, draft: Option<serde_json::Value>) -> Result<(), String> {
    write(&core, &tid, serde_json::json!({"op": "send", "text": text, "agent": agent, "draft": draft}))
}

/// The user's yes to trusting the open folder's settings (hooks, skills); the window starts the core again after it.
#[tauri::command]
fn trust(core: State<Core>, tid: String) -> Result<(), String> {
    write(&core, &tid, serde_json::json!({"op": "trust"}))
}

/// A provider's page for making a key, in the browser: any valid https URL (or OmniRoute's local dashboard)
/// so all 88+ catalog providers work instead of failing on a stale 6-host allowlist (review 25, D2).
#[tauri::command]
fn open_key_page(url: String) -> Result<(), String> {
    let ok = (url.starts_with("https://") || url == "http://localhost:20128")
        && url.len() < 2048
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"');
    if !ok {
        return Err(format!("not a provider page: {url}"));
    }
    #[cfg(target_os = "macos")]
    let r = Command::new("/usr/bin/open").arg(&url).spawn();
    #[cfg(target_os = "windows")]
    let r = Command::new("explorer").arg(&url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = Command::new("xdg-open").arg(&url).spawn();
    r.map(|mut c| { std::thread::spawn(move || { let _ = c.wait(); }); }).map_err(|e| e.to_string())
}

/// A link in an answer, in the browser: http and https only (an answer could hold any URL; a click is the user's).
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"') {
        return Err(format!("not a web link: {url}"));
    }
    #[cfg(target_os = "macos")]
    let r = Command::new("open").arg(&url).status();
    #[cfg(target_os = "windows")]
    let r = Command::new("explorer").arg(&url).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = Command::new("xdg-open").arg(&url).status();
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// The editors "Open in" offers where they are installed (design review 14), by id: the macOS app's name (in /Applications or
/// ~/Applications), the command on the PATH elsewhere, and on Windows the program under %LOCALAPPDATA%\Programs.
const EDITORS: [(&str, &str, &[&str], &str); 4] = [
    ("vscode", "Visual Studio Code", &["code"], "Microsoft VS Code\\Code.exe"),
    ("cursor", "Cursor", &["cursor"], "cursor\\Cursor.exe"),
    ("zed", "Zed", &["zed", "zeditor"], "Zed\\Zed.exe"),
    ("windsurf", "Windsurf", &["windsurf"], "Windsurf\\Windsurf.exe"),
];
/// The terminals tried on Linux, in order: modern Wayland/X11 terminals first, then distro defaults (review 25, X4).
#[cfg(all(unix, not(target_os = "macos")))]
const TERMINALS: [&str; 11] = ["ghostty", "ptyxis", "x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "kitty", "alacritty", "wezterm", "foot", "xterm"];
/// Package folders macOS opens as one thing (`open Calculator.app` launches it): never a project folder.
#[cfg(target_os = "macos")]
const PACKAGES: [&str; 12] = ["app", "bundle", "framework", "plugin", "kext", "pkg", "mpkg", "xpc", "appex", "prefpane", "qlgenerator", "saver"];

/// Modern macOS terminal apps tried before Terminal.app (review 25, X4).
#[cfg(target_os = "macos")]
const MAC_TERMINALS: [&str; 6] = ["Ghostty", "iTerm", "Warp", "WezTerm", "kitty", "Terminal"];

/// The PATH an opened app gets: the login shell's (as the cores get it) or the app's own, without its relative entries
/// ("." or an empty one), so nothing in a project's folder stands in for a program or a helper a launcher script runs.
#[inline(never)]
fn absolute_path_var() -> Option<std::ffi::OsString> {
    #[cfg(unix)]
    let path = PATH.get_or_init(login_path).clone().or_else(|| std::env::var("PATH").ok())?;
    #[cfg(not(unix))]
    let path = std::env::var("PATH").ok()?;
    std::env::join_paths(std::env::split_paths(&path).filter(|d| d.is_absolute())).ok()
}

/// A program on that PATH, by name, as an absolute path.
#[inline(never)]
fn on_path(name: &str) -> Option<std::path::PathBuf> {
    let path = absolute_path_var()?;
    #[cfg(windows)]
    // (not the bare name: beside code.cmd is a `code` for other shells, which Windows cannot start)
    let exts: &[&str] = &[".exe", ".cmd"];
    #[cfg(not(windows))]
    let exts: &[&str] = &[""];
    for dir in std::env::split_paths(&path) {
        for ext in exts {
            let p = dir.join(format!("{name}{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn mac_app_dirs() -> [std::path::PathBuf; 2] {
    [std::path::PathBuf::from("/Applications"), std::path::Path::new(&std::env::var("HOME").unwrap_or_default()).join("Applications")]
}
#[cfg(target_os = "macos")]
fn mac_app_installed(app: &str) -> bool {
    mac_app_dirs().iter().any(|d| d.join(format!("{app}.app")).is_dir())
}

/// How app `id` starts on this machine (the program, by its absolute path, and its arguments before the folder), None where
/// it is not here. Never a bare name: the terminal runs in the project's folder, and one could be found there first (a
/// repository with its own cmd.bat; security review of design review 14).
#[inline(never)]
fn open_in_command(id: &str) -> Option<(String, Vec<String>)> {
    #[cfg(target_os = "macos")]
    {
        let s = |x: &str| x.to_string();
        if id == "files" { return Some((s("/usr/bin/open"), vec![])); }
        if id == "terminal" {
            let app = MAC_TERMINALS.iter().copied().find(|a| mac_app_installed(a)).unwrap_or("Terminal");
            return Some((s("/usr/bin/open"), vec![s("-a"), s(app)]));
        }
        let (_, app, _, _) = EDITORS.iter().find(|e| e.0 == id)?;
        mac_app_installed(app).then(|| (s("/usr/bin/open"), vec![s("-a"), s(app)]))
    }
    #[cfg(target_os = "windows")]
    {
        let s = |x: &str| x.to_string();
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| s(r"C:\Windows"));
        if id == "files" { return Some((format!(r"{root}\explorer.exe"), vec![])); }
        // Prefer Windows Terminal (wt.exe) or PowerShell 7 (pwsh.exe) before legacy cmd.exe (review 25, X4).
        if id == "terminal" {
            if let Some(wt) = on_path("wt") {
                return Some((wt.to_string_lossy().into_owned(), vec![]));
            }
            if let Some(pwsh) = on_path("pwsh") {
                return Some((pwsh.to_string_lossy().into_owned(), vec![s("-NoLogo")]));
            }
            return Some((std::env::var("ComSpec").unwrap_or_else(|_| format!(r"{root}\System32\cmd.exe")), vec![]));
        }
        let (_, _, names, exe) = EDITORS.iter().find(|e| e.0 == id)?;
        let cands = [
            std::env::var("LOCALAPPDATA").ok().map(|d| std::path::Path::new(&d).join("Programs").join(exe)),
            std::env::var("ProgramFiles").ok().map(|d| std::path::Path::new(&d).join(exe)),
        ];
        cands.into_iter().flatten().find(|p| p.is_file())
            .or_else(|| names.iter().find_map(|n| on_path(n)))
            .map(|p| (p.to_string_lossy().into_owned(), vec![]))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if id == "files" { return on_path("xdg-open").map(|p| (p.to_string_lossy().into_owned(), vec![])); }
        if id == "terminal" { return TERMINALS.iter().find_map(|t| on_path(t)).map(|p| (p.to_string_lossy().into_owned(), vec![])); }
        let (_, _, names, _) = EDITORS.iter().find(|e| e.0 == id)?;
        names.iter().find_map(|n| on_path(n)).map(|p| (p.to_string_lossy().into_owned(), vec![]))
    }
}

/// A project's folder in the file manager, a terminal or an editor ("Open in", design review 14). Without `app`: the apps
/// there are on this machine, by id ("files", "terminal", then the editors installed). With it: only an app of that list,
/// only an existing folder given whole (an absolute path, so never read as an option; on macOS no package), started
/// without a shell, with a PATH of absolute entries; only the terminal starts in the folder, the others are given it.
#[tauri::command]
fn open_in(path: Option<String>, app: Option<String>) -> Result<Vec<String>, String> {
    let Some(app) = app else {
        return Ok(["files", "terminal"].into_iter().chain(EDITORS.iter().map(|e| e.0)).filter(|id| open_in_command(id).is_some()).map(str::to_string).collect());
    };
    let dir = std::path::PathBuf::from(path.unwrap_or_default());
    if !dir.is_absolute() || !dir.is_dir() {
        return Err(format!("not a folder: {}", dir.display()));
    }
    #[cfg(target_os = "macos")]
    if dir.extension().and_then(|e| e.to_str()).is_some_and(|e| PACKAGES.contains(&e.to_ascii_lowercase().as_str())) {
        return Err(format!("not a project folder: {}", dir.display()));
    }
    let Some((program, args)) = open_in_command(&app) else { return Err(format!("not an app to open in: {app}")) };
    let terminal = app == "terminal";
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(p) = absolute_path_var() {
        cmd.env("PATH", p);
    }
    if terminal {
        // its working directory is the folder (on Windows and Linux its only way in); its console is its own
        cmd.current_dir(&dir);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            cmd.creation_flags(CREATE_NEW_CONSOLE);
        }
    } else {
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    }
    if !terminal || cfg!(target_os = "macos") {
        cmd.arg(&dir);
    }
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    // reaped off this thread: a terminal or an editor runs on
    std::thread::spawn(move || { let _ = child.wait(); });
    Ok(vec![])
}

/// The branch checked out in `path`'s repository (the header's chip, design review 14): read from the nearest .git above the
/// folder's real path (a folder, or a worktree's or submodule's .git file naming its git folder), no git process but for a
/// reftable repository, whose HEAD names no branch. None outside a repository and on a detached HEAD (the header stays
/// quiet then).
#[tauri::command]
async fn git_branch(path: String) -> Option<String> {
    // off the async runtime's threads: a file read, and for reftable a git process
    tauri::async_runtime::spawn_blocking(move || branch_of(&path)).await.ok().flatten()
}

fn branch_of(path: &str) -> Option<String> {
    if !std::path::Path::new(path).is_absolute() {
        return None;
    }
    // a link into a repository's subfolder is in that repository (Windows' real path drops its \\?\ prefix, under which a
    // relative gitdir's ".." would not resolve)
    let start = std::fs::canonicalize(path).ok()?;
    #[cfg(windows)]
    let start = match start.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if !rest.starts_with("UNC\\") => std::path::PathBuf::from(rest),
        _ => start,
    };
    let dot = start.ancestors().map(|d| d.join(".git")).find(|g| g.exists())?;
    let git = if dot.is_file() {
        let to = std::fs::read_to_string(&dot).ok()?.strip_prefix("gitdir:")?.trim().to_string();
        dot.parent()?.join(to)
    } else {
        dot
    };
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let branch = head.trim().strip_prefix("ref: refs/heads/")?;
    if branch == ".invalid" {
        // reftable (git 2.45+, --ref-format=reftable): HEAD holds a placeholder; git itself says the branch, started by name
        // on a PATH of absolute entries, without a shell
        let mut cmd = Command::new("git");
        cmd.args(["symbolic-ref", "--short", "-q", "HEAD"]).current_dir(&start).stdin(Stdio::null()).stderr(Stdio::null());
        if let Some(p) = absolute_path_var() {
            cmd.env("PATH", p);
        }
        let out = cmd.output().ok()?;
        return String::from_utf8(out.stdout).ok().map(|b| b.trim().to_string()).filter(|b| !b.is_empty());
    }
    Some(branch.to_string()).filter(|b| !b.is_empty())
}

/// A line from the page on stderr ("loaded", a script error): where the window stops shows in a terminal or a CI log.
#[tauri::command]
fn ui_log(msg: String) {
    eprintln!("tazuna desktop (page): {}", msg.chars().take(500).collect::<String>());
}

/// What the page's own storage would not take (src/lib/stored.ts): for the next start, by key, null for one taken out.
fn unsaved_file() -> std::path::PathBuf {
    desktop_dir().join("unsaved.json")
}

#[tauri::command]
fn unsaved() -> Option<serde_json::Value> {
    serde_json::from_slice(&std::fs::read(unsaved_file()).ok()?).ok()
}

/// (words not sent yet are in it: for the user alone)
#[tauri::command]
fn keep_unsaved(left: Option<serde_json::Value>) -> Result<(), String> {
    let path = unsaved_file();
    let Some(left) = left else {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    };
    write_atomic(&path, &left)?;
    #[cfg(unix)]
    let _ = std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o600));
    Ok(())
}

fn home_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".into()))
}

/// The desktop app's own folder: ~/.config/tazuna/desktop (under the user's profile on Windows).
fn desktop_dir() -> std::path::PathBuf {
    home_dir().join(".config/tazuna/desktop")
}

/// The user's panels and plugins (docs/PLUGINS.md), one folder each: a panel has index.html, a plugin plugin.js.
fn widgets_dir() -> std::path::PathBuf {
    desktop_dir().join("plugins")
}

/// A plugin's code, fingerprinted (SHA-256): approval holds for this exact code (a change made outside creator mode asks
/// again), and nobody can write another code with the same print.
fn code_print(code: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(code).iter().map(|b| format!("{b:02x}")).collect()
}

/// The print before 0.23.0, a short one that was never meant to stand against someone who tries: `moved_over` alone reads it.
fn old_print(code: &[u8]) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    code.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// The approvals, those given before 0.23.0 for the code that is there now under today's print (nobody enables a plugin
/// again for a new version of tazuna); whether any was moved over.
fn moved_over(root: &std::path::Path, a: &mut serde_json::Map<String, serde_json::Value>) -> bool {
    let mut any = false;
    for (id, print) in a.iter_mut().filter(|(id, p)| widget_id_ok(id) && p.as_str().is_some_and(|p| p.len() == 16)) {
        let Some(code) = std::fs::read(root.join(id).join("plugin.js")).ok().filter(|c| c.len() <= 1 << 20) else { continue };
        if print.as_str() == Some(&old_print(&code)) {
            *print = serde_json::json!(code_print(&code));
            any = true;
        }
    }
    any
}

/// plugins.json: {"<id>": "<fingerprint of the code the user enabled>"}.
fn approvals() -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(desktop_dir().join("plugins.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_approvals(a: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    std::fs::create_dir_all(desktop_dir()).map_err(|e| e.to_string())?;
    std::fs::write(desktop_dir().join("plugins.json"), serde_json::to_string_pretty(a).unwrap_or_default()).map_err(|e| e.to_string())
}

/// A panel's id as a folder name: lowercase letters, digits and "-" only (nothing that leaves the folder).
fn widget_id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The user's panels and plugins: each folder's id, kind (panel: index.html; plugin: plugin.js), manifest fields, and for
/// a plugin its state: "enabled" (the user enabled this exact code), "changed" (enabled, but the code changed since) or
/// "new". Code is served by the tzwidget: and tzplugin: schemes, not sent here.
#[tauri::command]
fn widgets_list() -> Vec<serde_json::Value> {
    let Ok(rd) = std::fs::read_dir(widgets_dir()) else { return vec![] };
    let mut ok = approvals();
    if moved_over(&widgets_dir(), &mut ok) {
        let _ = save_approvals(&ok); // (not saved: moved over again at the next look)
    }
    let mut out: Vec<serde_json::Value> = rd.flatten().filter_map(|e| {
        let id = e.file_name().into_string().ok().filter(|i| widget_id_ok(i))?;
        let manifest: serde_json::Value = std::fs::read_to_string(e.path().join("manifest.json")).ok()
            .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
        let title = manifest["title"].as_str().unwrap_or(&id).chars().take(60).collect::<String>();
        let code = std::fs::read(e.path().join("plugin.js")).ok().filter(|c| c.len() <= 1 << 20);
        if let Some(code) = code {
            let print = code_print(&code);
            let state = match ok.get(&id).and_then(|v| v.as_str()) {
                Some(p) if p == print => "enabled",
                Some(_) => "changed",
                None => "new",
            };
            return Some(serde_json::json!({"id": id, "kind": "plugin", "title": title, "state": state, "print": print, "imported": e.path().join(".imported").exists(),
                "about": manifest["description"].as_str().unwrap_or_default().chars().take(200).collect::<String>()}));
        }
        e.path().join("index.html").is_file().then_some(())?;
        Some(serde_json::json!({"id": id, "kind": "panel", "title": title, "slot": manifest["slot"].as_str().unwrap_or("rail")}))
    }).collect();
    out.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    out
}

/// A new panel's folder (creator mode works in it), created empty; its path.
#[tauri::command]
fn widgets_new(id: String) -> Result<String, String> {
    if !widget_id_ok(&id) {
        return Err(format!("not a panel id: {id}"));
    }
    let dir = widgets_dir().join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.to_string_lossy().into_owned())
}

/// Enables plugin `id` for its code as it is now (`print` from the list: what the user saw); off with `on` false.
#[tauri::command]
fn plugins_enable(id: String, print: String, on: bool) -> Result<(), String> {
    if !widget_id_ok(&id) {
        return Err(format!("not a plugin id: {id}"));
    }
    let mut a = approvals();
    if on {
        let code = std::fs::read(widgets_dir().join(&id).join("plugin.js")).map_err(|e| e.to_string())?;
        if code_print(&code) != print {
            return Err("the plugin changed since it was listed: look at it again".into());
        }
        a.insert(id, serde_json::json!(print));
    } else {
        a.remove(&id);
    }
    save_approvals(&a)
}

/// A plugin's code as text with the fingerprint of those same bytes: what the user reads is what Enable turns on
/// (plugins_enable refuses if the file changed since).
#[tauri::command]
fn plugins_code(id: String) -> Result<serde_json::Value, String> {
    if !widget_id_ok(&id) {
        return Err(format!("not a plugin id: {id}"));
    }
    let bytes = std::fs::read(widgets_dir().join(&id).join("plugin.js")).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({"code": String::from_utf8_lossy(&bytes), "print": code_print(&bytes)}))
}

/// A panel's folder (for editing it with tazuna).
#[tauri::command]
fn widgets_path(id: String) -> Result<String, String> {
    widget_id_ok(&id).then(|| widgets_dir().join(&id).to_string_lossy().into_owned()).ok_or(format!("not a panel id: {id}"))
}

/// The files a shared panel or plugin carries (docs/PLUGINS.md, Sharing): nothing else is written on import.
const SHARED: [&str; 3] = ["manifest.json", "index.html", "plugin.js"];

/// A panel or plugin as one file to share, `{"tazuna_plugin": 1, "id", "files": {name: text}}`, saved where the user
/// picks; its path, or None when the dialog was cancelled.
#[tauri::command]
async fn plugins_export(app: AppHandle, id: String) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    if !widget_id_ok(&id) {
        return Err(format!("not a plugin id: {id}"));
    }
    let dir = widgets_dir().join(&id);
    let files: serde_json::Map<String, serde_json::Value> = SHARED.iter()
        .filter_map(|n| std::fs::read_to_string(dir.join(n)).ok().map(|t| (n.to_string(), serde_json::json!(t)))).collect();
    let text = serde_json::to_string_pretty(&serde_json::json!({"tazuna_plugin": 1, "id": id, "files": files})).map_err(|e| e.to_string())?;
    let Some(path) = app.dialog().file().set_file_name(format!("{id}.tazuna.json")).blocking_save_file().and_then(|p| p.into_path().ok()) else { return Ok(None) };
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// A shared panel or plugin (the shared file's text, from a file or the gallery) into the plugins folder under a free id:
/// only its manifest, index.html and plugin.js, as text, 1 MB together at most. A plugin arrives off: it runs only once the
/// user has read its code and enabled it (Settings), like one the agent made; an approval left under the same id goes.
#[tauri::command]
fn plugins_import(text: String) -> Result<String, String> {
    import_into(&widgets_dir(), &text)
}

fn import_into(root: &std::path::Path, text: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| "not a shared tazuna panel or plugin".to_string())?;
    let files = v["files"].as_object().filter(|_| v["tazuna_plugin"] == 1).ok_or("not a shared tazuna panel or plugin")?;
    if let Some(odd) = files.keys().find(|k| !SHARED.contains(&k.as_str())) {
        return Err(format!("it carries {odd}: a shared panel or plugin holds only manifest.json and index.html or plugin.js"));
    }
    let texts: Vec<(&str, &str)> = files.iter().map(|(k, t)| t.as_str().map(|t| (k.as_str(), t)).ok_or(format!("{k} is not text"))).collect::<Result<_, _>>()?;
    if texts.iter().map(|(_, t)| t.len()).sum::<usize>() > 1 << 20 {
        return Err("it is over 1 MB".into());
    }
    let manifest = files.get("manifest.json").and_then(|m| m.as_str()).and_then(|m| serde_json::from_str::<serde_json::Value>(m).ok()).filter(|m| m.is_object());
    if manifest.is_none() || !(files.contains_key("index.html") || files.contains_key("plugin.js")) {
        return Err("it needs a manifest.json and an index.html or a plugin.js".into());
    }
    let base = v["id"].as_str().filter(|i| widget_id_ok(i) && i.len() <= 56).unwrap_or("shared").to_string();
    let id = (1..100).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|i| !root.join(i).exists()).ok_or("no free id")?;
    let dir = root.join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, t) in texts {
        std::fs::write(dir.join(name), t).map_err(|e| e.to_string())?;
    }
    // tazuna's own mark (no shared file can carry it): Settings warns harder before enabling what came from someone else
    std::fs::write(dir.join(".imported"), "").map_err(|e| e.to_string())?;
    if root == widgets_dir() {
        let mut a = approvals();
        if a.remove(&id).is_some() {
            save_approvals(&a)?;
        }
    }
    Ok(id)
}

/// The file picker for a shared panel or plugin, then plugins_import; None when cancelled.
#[tauri::command]
async fn plugins_import_file(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = app.dialog().file().add_filter("tazuna panel or plugin", &["json"]).blocking_pick_file().and_then(|p| p.into_path().ok()) else { return Ok(None) };
    if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 2 << 20 {
        return Err("it is over 2 MB".into());
    }
    plugins_import(std::fs::read_to_string(&path).map_err(|e| e.to_string())?).map(Some)
}

/// A panel off the window: its folder moves to widgets/.removed/ (kept, not deleted). The time it went under, for Undo.
#[tauri::command]
fn widgets_remove(id: String) -> Result<u64, String> {
    remove_in(&widgets_dir(), &id, now_secs())
}

/// Undo of a removal: the folder back in its place, where nothing took its name since.
#[tauri::command]
fn widgets_restore(id: String, at: u64) -> Result<(), String> {
    restore_in(&widgets_dir(), &id, at)
}

fn remove_in(root: &std::path::Path, id: &str, at: u64) -> Result<u64, String> {
    if !widget_id_ok(id) {
        return Err(format!("not a panel id: {id}"));
    }
    let gone = root.join(".removed");
    std::fs::create_dir_all(&gone).map_err(|e| e.to_string())?;
    // the same one removed twice in a second: the next free time
    let at = (at..).find(|t| !gone.join(format!("{id}-{t}")).exists()).unwrap_or(at);
    std::fs::rename(root.join(id), gone.join(format!("{id}-{at}"))).map_err(|e| e.to_string())?;
    Ok(at)
}

fn restore_in(root: &std::path::Path, id: &str, at: u64) -> Result<(), String> {
    if !widget_id_ok(id) {
        return Err(format!("not a panel id: {id}"));
    }
    if root.join(id).exists() {
        return Err(format!("there is a {id} again"));
    }
    std::fs::rename(root.join(".removed").join(format!("{id}-{at}")), root.join(id)).map_err(|e| e.to_string())
}

/// The code tzplugin://localhost/<id> serves: plugin.js, only while the user has enabled exactly this code (the window
/// imports it as a module, which runs inside the window; docs/PLUGINS.md).
fn plugin_code(path: &str) -> (u16, String) {
    let id = path.trim_matches('/');
    if !widget_id_ok(id) {
        return (404, String::new());
    }
    let Ok(code) = std::fs::read(widgets_dir().join(id).join("plugin.js")) else { return (404, String::new()) };
    if code.len() > 1 << 20 || approvals().get(id).and_then(|v| v.as_str()) != Some(&code_print(&code)) {
        return (403, String::new());
    }
    (200, String::from_utf8_lossy(&code).into_owned())
}

/// tzwidget://localhost/__dryrun/<id>: a plugin's code run once in the sandboxed frame (no tazuna, no network, no
/// window), against a stand-in `ctx` that only records what it registers; the result goes to the window by message.
/// Creator mode's check, before the user enables anything (security review: agent-written code must not run in the
/// window unseen). The default export is found by turning `export default` into an assignment.
fn dry_run_page(id: &str) -> (u16, String) {
    if !widget_id_ok(id) || !widgets_dir().join(id).join("plugin.js").is_file() {
        return (404, String::new());
    }
    // the stand-in ctx records into a closure; the plugin's code loads from its own address (never pasted into this
    // page); the result is posted once. The plugin runs in this same page, so what it registers is self-reported: the
    // window says so and points to the code.
    let page = r#"<!doctype html><meta charset="utf-8"><script>
(function(){var rec={slots:[],hidden:[],palette:[],theme:0,css:0},sent=false,noop=function(){},
h=function(){return null},R={createElement:h,useState:function(v){return[v,noop]},useEffect:noop,useMemo:function(f){return f()},useRef:function(v){return{current:v}},useCallback:function(f){return f},Fragment:"f"};
window.__ctx={api:1,id:ID,React:R,h:h,useData:function(){return null},
slots:{register:function(s,e){rec.slots.push([String(s),String(e&&e.id)]);},hide:function(i){rec.hidden.push(String(i))},map:function(){return{}}},
actions:{send:noop,newChat:noop,setMode:noop,notify:noop,openLink:noop,review:noop},
theme:{set:function(){rec.theme++},css:function(){rec.css++}},palette:{add:function(a){rec.palette.push(String(a&&a.id))}},storage:{get:function(){return null},set:noop}};
var post=parent.postMessage.bind(parent);
window.__done=function(err){if(sent)return;sent=true;post({type:"tazuna-dryrun",id:ID,error:err,rec:JSON.parse(JSON.stringify(rec))},"*")};
window.addEventListener("error",function(e){window.__done(String(e.message||e))});})();
</script><script src="../__dryrun-code/IDRAW"></script><script>
try{if(typeof window.__plugin!=="function")throw new Error("plugin.js has no default export function(ctx)");var r=window.__plugin(window.__ctx);
Promise.resolve(r).then(function(){window.__done(null)},function(e){window.__done(String(e&&e.message||e))});}catch(e){window.__done(String(e&&e.message||e))}
</script>"#;
    (200, page.replace("IDRAW", id).replace("ID", &serde_json::json!(id).to_string()))
}

/// The dry-run page's policy: its own inline harness and the one script at its plugin's code address, nothing else (no
/// other address on the scheme, and on macOS and Linux no http://tzwidget.localhost, which is port 80 of this machine).
/// Windows' webview reaches the scheme over http.
fn dry_run_csp(id: &str) -> String {
    let id = if widget_id_ok(id) { id } else { "-" };
    let at = if cfg!(windows) { "http://tzwidget.localhost" } else { "tzwidget://localhost" };
    format!("default-src 'none'; script-src 'unsafe-inline' {at}/__dryrun-code/{id}")
}

/// tzwidget://localhost/__dryrun-code/<id>: a plugin's code for its dry run, as a classic script whose default export
/// becomes window.__plugin.
fn dry_run_code(path: &str) -> (u16, String) {
    let id = path.trim_matches('/').trim_start_matches("__dryrun-code/");
    if !widget_id_ok(id) {
        return (404, String::new());
    }
    match std::fs::read_to_string(widgets_dir().join(id).join("plugin.js")) {
        Ok(code) if code.len() <= 1 << 20 => (200, code.replacen("export default", "window.__plugin =", 1)),
        _ => (404, String::new()),
    }
}

/// The page tzwidget://localhost/<id> serves: the panel's index.html after a small preamble (the design tokens, filled
/// in by the window's first message), under its own policy: scripts and styles inline only, images and fonts from data:
/// URLs, no network. The window frames it sandboxed (no same origin), so it cannot reach tazuna either.
fn widget_page(path: &str) -> (u16, String) {
    if let Some(id) = path.trim_matches('/').strip_prefix("__dryrun/") {
        return dry_run_page(id);
    }
    if path.trim_matches('/').starts_with("__dryrun-code/") {
        return (404, String::new()); // served as JavaScript by widget_response
    }
    let id = path.trim_matches('/');
    if !widget_id_ok(id) {
        return (404, String::new());
    }
    let file = widgets_dir().join(id).join("index.html");
    match std::fs::metadata(&file) {
        Ok(m) if m.len() <= 1 << 20 => {}
        _ => return (404, String::new()),
    }
    let body = std::fs::read_to_string(file).unwrap_or_default();
    let pre = r#"<!doctype html><meta charset="utf-8"><style>
html,body{margin:0;background:transparent;color:var(--ink);font:12.5px/1.5 var(--font-ui,system-ui,sans-serif);overflow:hidden}
</style><script>
window.addEventListener("message",function(e){var d=e.data;if(!d||d.type!=="tazuna"||!d.tokens)return;
var r=document.documentElement.style;for(var k in d.tokens)r.setProperty(k,d.tokens[k]);});
</script>"#;
    (200, format!("{pre}
{body}"))
}

/// A newer tazuna desktop, from the desktop releases' latest.json (desktop.yml writes it): its version and notes, or
/// null. Each build it names is signed with tazuna's updater key; the app checks that signature before installing.
#[tauri::command]
async fn update_check(app: AppHandle) -> Result<Option<serde_json::Value>, String> {
    use tauri_plugin_updater::UpdaterExt;
    let u = match app.updater().map_err(|e| e.to_string()) {
        Ok(up) => up.check().await.map_err(|e| e.to_string()),
        Err(e) => Err(e),
    };
    eprintln!("tazuna desktop: update check: {}", match &u {
        Ok(Some(u)) => format!("{} available", u.version),
        Ok(None) => "up to date".into(),
        Err(e) => format!("failed: {e}"),
    });
    let u = u?;
    Ok(u.map(|u| serde_json::json!({"version": u.version, "notes": u.body})))
}

/// An update downloaded and its signature checked, waiting to be installed (`update_apply`) once no reply runs.
#[derive(Default)]
struct Downloaded(std::sync::Mutex<Option<(tauri_plugin_updater::Update, Vec<u8>)>>);

/// The update downloaded and its signature checked, kept for `update_apply`: the window installs it once no reply runs
/// (a restart in the middle of one stopped its work; the user, 2026-12-06).
#[tauri::command]
async fn update_download(app: AppHandle, kept: State<'_, Downloaded>) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    // the download's progress for the window ("update-progress"), and an end to it: GitHub's release storage served the
    // 6 MB at 80-200 KB/s (2026-11-18), and the window said only "Installing…" for over a minute
    let updater = app.updater_builder().timeout(std::time::Duration::from_secs(300)).build().map_err(|e| e.to_string())?;
    let u = updater.check().await.map_err(|e| e.to_string())?.ok_or("no update to install")?;
    let (window, mut got, mut said) = (app.clone(), 0u64, 0u64);
    let bytes = u.download(move |n, total| {
        got += n as u64;
        if got - said >= 64 * 1024 || total == Some(got) {
            said = got;
            let _ = window.emit("update-progress", serde_json::json!({"got": got, "total": total}));
        }
    }, || {}).await.map_err(|e| e.to_string())?;
    *kept.0.lock().map_err(|e| e.to_string())? = Some((u, bytes));
    Ok(())
}

/// The downloaded update installed: every conversation's core stopped (they stay resumable), the new version started.
#[tauri::command]
fn update_apply(app: AppHandle, core: State<'_, Core>, kept: State<'_, Downloaded>) -> Result<(), String> {
    let (u, bytes) = kept.0.lock().map_err(|e| e.to_string())?.take().ok_or("no update downloaded")?;
    let _ = app.emit("update-progress", serde_json::json!({"installing": true}));
    stop_all(&core);
    eprintln!("tazuna desktop: installing {}", u.version);
    u.install(bytes).map_err(|e| e.to_string())?;
    app.restart()
}

/// What `tazuna ARGS` prints as JSON: the carried binary, run with the PATH and without the console window a core gets. A
/// failure that prints JSON too (`clis update`, exit 1) is an answer.
fn tazuna_json(args: &[&str]) -> Result<serde_json::Value, String> {
    let mut cmd = Command::new(tazuna_bin());
    cmd.args(args);
    #[cfg(unix)]
    if let Some(p) = PATH.get_or_init(login_path) {
        cmd.env("PATH", p);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    let out = cmd.stdin(Stdio::null()).stderr(Stdio::piped()).output().map_err(|e| format!("could not run {}: {e}", tazuna_bin()))?;
    serde_json::from_slice(&out.stdout).map_err(|_| format!("tazuna {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()))
}

/// The CLIs tazuna runs, as installed and as released (`tazuna clis`, versions.rs): the window says when one is behind
/// (the user, 2026-12-21: Opus and Sonnet 5.6 came with a Claude Code update). `fresh`: the registry asked now (Check for
/// Updates), else its answer from today.
#[tauri::command]
async fn cli_versions(fresh: bool) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || tazuna_json(if fresh { &["clis", "--fresh"] } else { &["clis"] })).await.map_err(|e| e.to_string())?
}

/// A CLI updated by its own command (`tazuna clis update claude` runs `claude update`): whether it went well, its version
/// before and after, what it said, and whether the model list changed with it.
#[tauri::command]
async fn cli_update(bin: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || tazuna_json(&["clis", "update", &bin])).await.map_err(|e| e.to_string())?
}

/// tazuna started again, as an update restarts it: every conversation's core stopped (they stay resumable). After a CLI's
/// update, the open conversations' cores still run the CLI they started with.
#[tauri::command]
fn relaunch(app: AppHandle, core: State<'_, Core>) {
    stop_all(&core);
    app.restart()
}

/// Whether this computer writes the time with 24 hours, by its region or its own setting; None: not known, the web view's guess
/// by the language stays (lib/clock.ts).
#[tauri::command]
fn clock24() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        use objc2::{class, msg_send, runtime::AnyObject};
        // the system's own pattern for an hour ("j"): "HH" with 24 hours, "h a" with am and pm
        // SAFETY: class methods without side effects; both answers are autoreleased and used here only
        unsafe {
            let locale: *mut AnyObject = msg_send![class!(NSLocale), currentLocale];
            let hour = objc2_foundation::NSString::from_str("j");
            let said: *mut objc2_foundation::NSString = msg_send![class!(NSDateFormatter), dateFormatFromTemplate: &*hour, options: 0usize, locale: locale];
            said.as_ref().map(|s| !s.to_string().contains('a'))
        }
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocaleInfoEx(name: *const u16, kind: u32, out: *mut u16, len: i32) -> i32;
        }
        let mut said = [0u16; 8];
        // the user's own locale (null), LOCALE_ITIME: "1" is 24 hours
        // SAFETY: writes at most the 8 letters it is told of
        (unsafe { GetLocaleInfoEx(std::ptr::null(), 0x23, said.as_mut_ptr(), 8) } > 0).then(|| said[0] == u16::from(b'1'))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    None
}

/// The quick-chat shortcut from anywhere (Settings; empty: none): the window comes to the front and opens a new chat. A
/// chord another app holds, or one that is not a chord, fails here and Settings says so.
#[tauri::command]
fn hotkey(app: AppHandle, keys: String) -> Result<(), String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    /// The one that works now: it comes back where a new one is refused (it was gone until the next start; review 36).
    static NOW: Mutex<Option<tauri_plugin_global_shortcut::Shortcut>> = Mutex::new(None);
    let new = shortcut(&keys)?;
    let mut now = NOW.lock().unwrap();
    app.global_shortcut().unregister_all().map_err(|e| e.to_string())?;
    let set = new.map_or(Ok(()), |s| quick_chat_on(&app, s));
    match set {
        Ok(()) => *now = new,
        Err(_) => {
            if let Some(old) = *now {
                let _ = quick_chat_on(&app, old);
            }
        }
    }
    set.map_err(|e| {
        eprintln!("tazuna desktop: the quick-chat shortcut {keys}: {e}");
        "another app may hold it".to_string()
    })
}

/// A shortcut as typed ("Alt+Space"); None: none.
fn shortcut(keys: &str) -> Result<Option<tauri_plugin_global_shortcut::Shortcut>, String> {
    let keys = keys.trim();
    if keys.is_empty() {
        return Ok(None);
    }
    let s: tauri_plugin_global_shortcut::Shortcut = keys.parse().map_err(|_| format!("“{keys}” can't be one: take a letter, a digit, Space or an F key"))?;
    // a key alone, or with Shift, would be taken from every app: no "k" typed anywhere again
    if (s.mods - tauri_plugin_global_shortcut::Modifiers::SHIFT).is_empty() && !keys.rsplit('+').next().unwrap_or_default().trim().trim_start_matches(['F', 'f']).parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)) {
        return Err(format!("“{keys}” alone would be taken from every app: add Alt, Ctrl or Cmd"));
    }
    Ok(Some(s))
}

fn quick_chat_on(app: &AppHandle, s: tauri_plugin_global_shortcut::Shortcut) -> Result<(), tauri_plugin_global_shortcut::Error> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    app.global_shortcut().on_shortcut(s, |app, _, e| {
        if e.state == ShortcutState::Pressed {
            if let Some(w) = app.get_webview_window("main") {
                let _ = (w.unminimize(), w.show(), w.set_focus());
            }
            let _ = app.emit("quick-chat", ());
        }
    })
}

/// A system notification (a conversation in the background finished or asks): plain text, shown by the system.
#[tauri::command]
fn notify(app: AppHandle, title: String, body: String) -> Result<(), String> {
    use tauri_plugin_notification::NotificationExt;
    app.notification().builder().title(title.chars().take(80).collect::<String>()).body(body.chars().take(200).collect::<String>())
        .show().map_err(|e| e.to_string())
}

/// The native file picker for attachments (images go to the model as images, other files as their paths).
#[tauri::command]
async fn pick_files(app: AppHandle) -> Vec<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog().file().blocking_pick_files().unwrap_or_default().into_iter()
        .filter_map(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned()).collect()
}

/// The largest picture the window shows.
const IMAGE_MAX: usize = 8 << 20;

/// Where the file is that an answer names: from the conversation's folder, or anywhere here by its whole path.
fn named_file(path: &str, cwd: Option<&str>) -> Result<std::path::PathBuf, String> {
    let p = std::path::Path::new(path);
    Ok(if let Ok(rest) = p.strip_prefix("~") { home_dir().join(rest) } else if p.is_absolute() { p.to_path_buf() } else { std::path::Path::new(cwd.ok_or("a relative path needs its folder")?).join(p) })
}

/// An image file as a data URL, for an attachment's thumbnail and an image an answer names (the page's own policy lets it
/// load nothing from disk). Images only, by their extension, and up to 8 MB; `cwd` is the folder a relative path is from.
#[tauri::command]
async fn image_data(path: String, cwd: Option<String>) -> Result<String, String> {
    on_this_computer(&path, cwd.as_slice())?;
    let p = named_file(&path, cwd.as_deref())?;
    let mime = match p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png", Some("jpg" | "jpeg") => "image/jpeg", Some("gif") => "image/gif", Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml", Some("bmp") => "image/bmp", Some("avif") => "image/avif",
        _ => return Err("not an image".into()),
    };
    // (what a model made for the user may be a large one: a PNG in 4K)
    let most = if p.starts_with(share_dir().join("made")) { 5 * IMAGE_MAX } else { IMAGE_MAX };
    if std::fs::metadata(&p).map_err(|e| e.to_string())?.len() > most as u64 { return Err(format!("larger than {} MB", most >> 20)); }
    Ok(format!("data:{mime};base64,{}", base64(&std::fs::read(&p).map_err(|e| e.to_string())?)))
}

/// What kind of picture these bytes begin as.
fn image_kind(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f' | b's', ..] => Some("image/avif"),
        _ => None,
    }
}

/// A picture on the web as a data URL, on the user's click alone (an answer's pictures never load by themselves: that tells
/// their server who reads it, and an address can carry words out). Nothing goes along but tazuna's name: no cookies, no page
/// it came from. What comes has to be a picture by its first bytes (an SVG by its type), up to 8 MB, within 20 seconds; the
/// page shows it as one, so nothing in it runs.
#[tauri::command]
async fn web_image(url: String) -> Result<String, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 4096 { return Err("not a web address".into()); }
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default(); // (fails only where one is there already: the updater's)
    }
    let said = |e: reqwest::Error| if e.is_timeout() { "the site did not answer in time" } else if e.is_connect() { "the site could not be reached" } else { "the site's answer could not be read" }.to_string();
    let client = reqwest::Client::builder().user_agent(concat!("tazuna/", env!("CARGO_PKG_VERSION"))).referer(false)
        .redirect(reqwest::redirect::Policy::limited(5)).timeout(std::time::Duration::from_secs(20)).build().map_err(said)?;
    let mut r = client.get(&url).header("accept", "image/*").send().await.map_err(said)?;
    if !r.status().is_success() { return Err(format!("the site answered with an error ({})", r.status().as_u16())); }
    let svg = r.headers().get("content-type").and_then(|t| t.to_str().ok()).is_some_and(|t| t.starts_with("image/svg+xml"));
    if r.content_length().is_some_and(|n| n > IMAGE_MAX as u64) { return Err("larger than 8 MB".into()); }
    let mut bytes = vec![];
    while let Some(part) = r.chunk().await.map_err(said)? {
        if bytes.len() + part.len() > IMAGE_MAX { return Err("larger than 8 MB".into()); }
        bytes.extend_from_slice(&part);
    }
    let mime = image_kind(&bytes).or(svg.then_some("image/svg+xml")).ok_or("there is no picture at that address")?;
    Ok(format!("data:{mime};base64,{}", base64(&bytes)))
}

/// Refuses a path on another computer (`\\host\share`, however its slashes stand), but for a project that is there itself:
/// Windows signs in to a host as soon as a file on it is asked for, so a path in an answer would hand the user's login to
/// whoever it names. Read before the disk is touched.
fn on_this_computer(path: &str, roots: &[String]) -> Result<(), String> {
    let flat = |s: &str| s.replace('\\', "/").to_lowercase();
    let p = flat(path);
    let far = p.starts_with("//") || p.starts_with("/??/");
    // ("\\?\C:\x" is Windows' long way to write C:\x)
    let drive = p.strip_prefix("//?/").or(p.strip_prefix("/??/")).is_some_and(|r| r.as_bytes().get(1) == Some(&b':'));
    let project = || roots.iter().map(|r| flat(r)).any(|r| r.starts_with("//") && p.starts_with(&format!("{}/", r.trim_end_matches('/'))) && !p.contains("/../"));
    if far && !drive && !project() { return Err("a path on another computer".into()); }
    Ok(())
}

/// Resolves `path` inside canonicalized `cwd` or any canonicalized `extra_dirs` (added folders; review 25, D3).
fn resolve_project_file(path: &str, cwd: Option<String>, extra_dirs: Option<Vec<String>>) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let root_raw = cwd.ok_or("no project folder")?;
    on_this_computer(path, &[std::slice::from_ref(&root_raw), extra_dirs.as_deref().unwrap_or_default()].concat())?;
    let root = std::fs::canonicalize(&root_raw).map_err(|e| e.to_string())?;
    let mut roots = vec![root.clone()];
    for d in extra_dirs.unwrap_or_default() {
        if let Ok(c) = std::fs::canonicalize(&d) {
            if c.is_dir() && !roots.contains(&c) {
                roots.push(c);
            }
        }
    }
    let p = std::path::Path::new(path);
    let real = if p.is_absolute() {
        std::fs::canonicalize(p).map_err(|e| e.to_string())?
    } else {
        roots.iter().find_map(|r| std::fs::canonicalize(r.join(p)).ok())
            .ok_or_else(|| format!("file not found: {path}"))?
    };
    let owner = roots.into_iter().find(|r| real.starts_with(r)).ok_or("file is outside this project folder")?;
    Ok((owner, real))
}

/// Read-only text file preview for Quick File Peek (review 24 S1 + review 25 D3): strictly inside canonicalized
/// `cwd` or `extra_dirs` (`Add folder…`), capped at 512 KB, UTF-8 text only.
#[tauri::command]
async fn read_file(path: String, cwd: Option<String>, extra_dirs: Option<Vec<String>>) -> Result<serde_json::Value, String> {
    let (owner, real) = resolve_project_file(&path, cwd, extra_dirs)?;
    let meta = std::fs::metadata(&real).map_err(|e| e.to_string())?;
    if !meta.is_file() { return Err("not a regular file".into()); }
    if meta.len() > 512 << 10 { return Err("file is larger than 512 KB".into()); }
    let bytes = std::fs::read(&real).map_err(|e| e.to_string())?;
    if bytes.contains(&0) { return Err("binary file".into()); }
    let text = String::from_utf8(bytes).map_err(|_| "not UTF-8 text".to_string())?;
    let rel = real.strip_prefix(&owner).unwrap_or(&real).to_string_lossy().replace('\\', "/");
    let lines = text.lines().count();
    Ok(serde_json::json!({ "path": rel, "abs": plain_path(&real), "text": text, "lines": lines }))
}

/// A file of tazuna's own folder of things made (`share`/made), where `path` names one: it belongs to a card and to no project.
/// None: `path` is somewhere else, which the project's rules are for.
fn made_file(path: &str, share: &std::path::Path) -> Option<Result<std::path::PathBuf, String>> {
    let made = share.join("made");
    if !std::path::Path::new(path).starts_with(&made) { return None; }
    let gone = |_| "it is not here any more".to_string();
    Some(std::fs::canonicalize(&made).map_err(gone).and_then(|made| {
        let real = std::fs::canonicalize(path).map_err(gone)?;
        // (a link or a ".." out of it is not in it)
        if real.starts_with(&made) { Ok(real) } else { Err("the file is outside tazuna's folder".into()) }
    }))
}

/// A sound file's bytes: one an answer names (components/Sounds.tsx) or the preview plays (Sound.tsx), or one a card has
/// (Made.tsx). The project's or its added folders', from tazuna's own folder, or anywhere on this computer as a picture is
/// (`image_data`); by its extension, up to 64 MB (what the browser saves at most). It is unpacked whole there: a packed file of
/// an hour would take a gigabyte, so one that is longer than about 15 minutes is for another program.
#[tauri::command]
async fn sound_data(path: String, cwd: Option<String>, extra_dirs: Option<Vec<String>>) -> Result<tauri::ipc::Response, String> {
    let real = sound_file(&path, cwd, extra_dirs)?;
    let kind = real.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    if !matches!(kind.as_deref(), Some("mp3" | "wav" | "ogg" | "oga" | "opus" | "m4a" | "aac" | "flac" | "weba" | "aif" | "aiff")) { return Err("not a sound".into()); }
    let meta = std::fs::metadata(&real).map_err(|e| e.to_string())?;
    if !meta.is_file() { return Err("not a regular file".into()); }
    if meta.len() > 64 << 20 { return Err("larger than 64 MB".into()); }
    let bytes = std::fs::read(&real).map_err(|e| e.to_string())?;
    if long_sound(kind.as_deref().unwrap_or_default(), &bytes) { return Err("it is too long for this player".into()); }
    Ok(tauri::ipc::Response::new(bytes))
}

fn sound_file(path: &str, cwd: Option<String>, extra_dirs: Option<Vec<String>>) -> Result<std::path::PathBuf, String> {
    if let Some(real) = made_file(path, &share_dir()) { return real; }
    on_this_computer(path, &[cwd.as_slice(), extra_dirs.as_deref().unwrap_or_default()].concat())?;
    if let Ok((_, real)) = resolve_project_file(path, cwd.clone(), extra_dirs) { return Ok(real); }
    std::fs::canonicalize(named_file(path, cwd.as_deref())?).map_err(|e| e.to_string())
}

/// How long a recording is, in seconds (what having it written down costs goes by that): asked of the core, which reads its head.
#[tauri::command]
async fn sound_secs(path: String, cwd: Option<String>) -> Result<f64, String> {
    let real = sound_file(&path, cwd, None)?;
    let s = tauri::async_runtime::spawn_blocking(move || tazuna_json(&["secs", &real.to_string_lossy()])).await.map_err(|e| e.to_string())??;
    s.as_f64().ok_or_else(|| "it does not say how long it is".into())
}

/// What was said into the microphone at the message box, written down by the model picked for it: the core's part, which has
/// the user's keys. It comes as a WAV, lies in a file only this user can read for as long as that takes, and is deleted.
#[tauri::command]
async fn dictate(request: tauri::ipc::Request<'_>) -> Result<String, String> {
    let wav = paste_bytes(request.body()).ok().filter(|b| b.starts_with(b"RIFF") && b.len() < 64 << 20).ok_or("no recording to write down")?.into_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let file = private_file("tazuna-desktop-voice", "said", "wav", &wav)?;
        let said = tazuna_json(&["dictate", &file]);
        let _ = std::fs::remove_file(&file);
        let said = said?;
        said["text"].as_str().map(String::from).ok_or_else(|| said["error"].as_str().unwrap_or("nothing came back").to_string())
    }).await.map_err(|e| e.to_string())?
}

/// Who may have the microphone: tazuna's own window, for speaking a message. No camera, no place, and nothing for the providers'
/// pages in the console windows (the browser's pages are refused by web.rs): without this the Mac's web view gives them to
/// any page once the user has allowed the app.
fn permitted(window: &str, what: &tauri::webview::PermissionKind) -> tauri::webview::PermissionResponse {
    if window == "main" && matches!(what, tauri::webview::PermissionKind::Microphone) { tauri::webview::PermissionResponse::Allow } else { tauri::webview::PermissionResponse::Deny }
}

/// The web view on Linux has no microphone unless it is switched on.
#[cfg(target_os = "linux")]
fn with_microphone(app: &AppHandle) {
    use webkit2gtk::{SettingsExt, WebViewExt};
    let Some(w) = app.get_webview_window("main") else { return };
    let _ = w.with_webview(|w| if let Some(s) = WebViewExt::settings(&w.inner()) { s.set_enable_media_stream(true) });
}

/// A recording the agent had listened to, as it was then: the core keeps it by what was told of it (src/hear.rs `sound_name`,
/// the same name there), so a step plays what was heard and not what its file has become since.
#[tauri::command]
async fn heard_data(told: String) -> Result<tauri::ipc::Response, String> {
    let bytes = std::fs::read(share_dir().join("heard").join(heard_name(&told))).map_err(|_| "it is not kept here")?;
    Ok(tauri::ipc::Response::new(bytes))
}

fn heard_name(told: &str) -> String {
    let h = told.trim().chars().take(600).collect::<String>().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}.wav")
}

/// By what a file says of itself (FLAC, which can pack hours of silence into nothing), else by its size.
fn long_sound(kind: &str, b: &[u8]) -> bool {
    if b.starts_with(b"fLaC") {
        let Some(h) = b.get(18..26) else { return true };
        let h = h.iter().fold(0u64, |n, b| n << 8 | u64::from(*b));
        let (rate, all) = (h >> 44, h & ((1 << 36) - 1));
        return all == 0 || rate == 0 || all / rate > 900;
    }
    b.len() > 20 << 20 && !matches!(kind, "wav" | "aif" | "aiff")
}

/// A path as an editor (and a person) reads it: Windows' real paths start with `\\\\?\\`, which editors take for a file of that name.
fn plain_path(p: &std::path::Path) -> String {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.to_string(),
        _ => s.into_owned(),
    }
}

/// How editor `id` opens `file` at `line`: the program and its arguments. On a Mac the command-line tool inside the app
/// (`apps`: the folders apps are in), found without the user having installed it on the PATH: `open -a` opens the file and
/// drops the line (review 31). `code -g file:line`, the same for Cursor and Windsurf; `zed file:line`.
fn file_command(id: &str, file: &std::path::Path, line: Option<u32>, apps: &[std::path::PathBuf]) -> Option<(String, Vec<String>)> {
    let (_, app, names, _) = EDITORS.iter().find(|e| e.0 == id)?;
    let file = plain_path(file);
    let at = match line.filter(|&l| l > 0) {
        Some(l) if id != "zed" => vec!["-g".to_string(), format!("{file}:{l}")],
        Some(l) => vec![format!("{file}:{l}")],
        None => vec![file.clone()],
    };
    let tool = if id == "zed" { "Contents/MacOS/cli".to_string() } else { format!("Contents/Resources/app/bin/{}", names[0]) };
    let inside = apps.iter().map(|d| d.join(format!("{app}.app")).join(&tool)).find(|p| p.is_file());
    if let Some(p) = inside.or_else(|| if cfg!(target_os = "macos") { names.iter().find_map(|n| on_path(n)) } else { None }) {
        return Some((p.to_string_lossy().into_owned(), at));
    }
    let (program, mut args) = open_in_command(id)?;
    if cfg!(target_os = "macos") { args.push(file) } else { args.extend(at) }
    Some((program, args))
}

/// Opens a project file at `line` in an editor (review 25, D3).
#[tauri::command]
fn open_file(path: String, line: Option<u32>, app: String, cwd: Option<String>, extra_dirs: Option<Vec<String>>) -> Result<(), String> {
    let (_, real) = resolve_project_file(&path, cwd, extra_dirs)?;
    if !real.is_file() { return Err("not a regular file".into()); }
    #[cfg(target_os = "macos")]
    let apps = mac_app_dirs();
    #[cfg(not(target_os = "macos"))]
    let apps: [std::path::PathBuf; 0] = [];
    let (program, args) = file_command(&app, &real, line, &apps).ok_or_else(|| format!("editor not found: {app}"))?;
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(p) = absolute_path_var() { cmd.env("PATH", p); }
    // (an editor's .cmd launcher would open a console of its own)
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || { let _ = child.wait(); });
    Ok(())
}

/// What a link in an answer may open in the system's app for it (the browser for a page): pages, PDFs and pictures, never
/// a program, a script or anything `open` would run. Read from the file the path resolves to, so a link named x.html
/// that leads to a script is refused.
const VIEWABLE: [&str; 8] = ["html", "htm", "pdf", "png", "jpg", "jpeg", "gif", "webp"];
fn viewable_file(path: &str, cwd: Option<String>, extra_dirs: Option<Vec<String>>) -> Result<std::path::PathBuf, String> {
    on_this_computer(path, &[cwd.as_slice(), extra_dirs.as_deref().unwrap_or_default()].concat())?;
    let real = if std::path::Path::new(path).is_absolute() {
        std::fs::canonicalize(path).map_err(|e| e.to_string())?
    } else {
        resolve_project_file(path, cwd, extra_dirs)?.1
    };
    if !real.is_file() { return Err("not a file".into()); }
    let ext = real.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !VIEWABLE.contains(&ext.as_str()) { return Err("not a page, PDF or picture".into()); }
    Ok(real)
}

/// A page, PDF or picture an answer links to (`[the preview](file:///tmp/x/preview.html)`), in its app: by an absolute
/// path anywhere (a plain chat's files are anywhere), by a relative one only in the project.
#[tauri::command]
fn open_local(path: String, cwd: Option<String>, extra_dirs: Option<Vec<String>>) -> Result<(), String> {
    let real = viewable_file(&path, cwd, extra_dirs)?;
    let (prog, args) = open_in_command("files").ok_or("no app to open files with here")?;
    let mut child = Command::new(prog).args(args).arg(&real).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || { let _ = child.wait(); });
    Ok(())
}

/// Resolves the `tazuna` CLI binary to invoke from `open_cli`: user's PATH `tazuna` if installed, else the bundled
/// sidecar (`tazuna_bin()`) so desktop-only installs work cleanly on every OS (review 25, X4).
fn cli_bin_for_terminal() -> String {
    on_path("tazuna").map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(tazuna_bin)
}

/// What tazuna gets in the user's terminal: the conversation by its id (its folder, model and effort come with it, the
/// core's continuity.rs), or for one that has sent nothing yet the model picked for it (`start`: mode, model, effort, url,
/// key_env). The mode goes along, but for full, which is chosen where it is used, and review, whose reviewer the terminal
/// has yet to set up: it asks. Only words that mean the same in every shell.
fn cli_args(session_id: Option<&str>, start: &serde_json::Value) -> Result<Vec<String>, String> {
    let word = |k: &str, also: &[char]| start[k].as_str().filter(|v| !v.is_empty() && v.len() <= 200 && !v.starts_with('-')
        && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') || also.contains(&c)));
    let mut args: Vec<String> = vec![];
    if let Some(id) = session_id {
        if id.is_empty() || id.len() > 128 || id.starts_with('-') || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
            return Err("invalid session id".into());
        }
        args.extend(["--resume".into(), id.into()]);
    } else if let Some(model) = word("model", &['/', ':']) {
        // a model server saved in tazuna is found by the model's name; a provider by its URL and key
        let route = (word("url", &['/', ':']), word("key_env", &[]));
        if let (Some(url), Some(key)) = route {
            args.extend(["--provider".into(), url.into(), "--key-env".into(), key.into()]);
        }
        if start["url"].is_null() || route.1.is_some() {
            args.extend(["--model".into(), model.into()]);
            args.extend(word("effort", &[]).into_iter().flat_map(|e| ["--effort".to_string(), e.into()]));
        }
    }
    if let Some(m) = start["mode"].as_str().and_then(|m| match m { "ask" | "edits" | "plan" => Some(m), "review" => Some("ask"), "auto" | "full" => Some("auto"), _ => None }) {
        args.extend(["--mode".into(), m.into()]);
    }
    Ok(args)
}

/// A conversation the terminal's /desktop handed over (the core's continuity.rs `hand_over`), once, and only just now: one
/// the app never came up for is not opened hours later.
#[tauri::command]
fn handed() -> Option<serde_json::Value> {
    take_handed(&desktop_dir().join("open.json"), now_ms())
}

fn take_handed(file: &std::path::Path, now_ms: u64) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(file).ok()?;
    let _ = std::fs::remove_file(file);
    let mut v: serde_json::Value = serde_json::from_str(&text).ok()?;
    // the home folder's conversations are the window's chats
    v["home"] = v["dir"].as_str().is_some_and(|d| std::fs::canonicalize(d).ok() == std::fs::canonicalize(home_dir()).ok()).into();
    let fresh = v["at"].as_u64().is_some_and(|at| at <= now_ms + 5_000 && now_ms < at + 120_000);
    (fresh && v["dir"].as_str().is_some_and(|d| std::path::Path::new(d).is_dir())).then_some(v)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Opens the current conversation in the user's terminal running `tazuna --resume <id>` (review 24 S6 + review 25 X4).
#[tauri::command]
fn open_cli(path: Option<String>, session_id: Option<String>, start: Option<serde_json::Value>) -> Result<(), String> {
    let dir = path.map(std::path::PathBuf::from).unwrap_or_else(home_dir);
    let real = std::fs::canonicalize(&dir).map_err(|e| e.to_string())?;
    if !real.is_dir() { return Err("folder does not exist".into()); }
    let args = cli_args(session_id.as_deref(), &start.unwrap_or_default())?;
    let bin = cli_bin_for_terminal();
    let dir_s = real.to_string_lossy().into_owned();
    #[cfg(unix)]
    let cmd_str = sh_line(&dir_s, &bin, &args);
    #[cfg(target_os = "macos")]
    {
        // Prefer modern terminals (Ghostty, WezTerm, kitty) directly without AppleScript privacy popups;
        // fall back cleanly to async Terminal.app AppleScript.
        if mac_app_installed("Ghostty") {
            if let Some(g) = on_path("ghostty") {
                let mut c = Command::new(g);
                c.args(["-e", "sh", "-lc", &cmd_str]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                if let Some(p) = absolute_path_var() { c.env("PATH", p); }
                let mut child = c.spawn().map_err(|e| e.to_string())?;
                std::thread::spawn(move || { let _ = child.wait(); });
                return Ok(());
            }
        }
        if mac_app_installed("iTerm") {
            let script = iterm_script(&cmd_str);
            let mut child = Command::new("/usr/bin/osascript").args(["-e", &script]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
            std::thread::spawn(move || { let _ = child.wait(); });
            return Ok(());
        }
        let script = format!("tell application \"Terminal\"\nactivate\ndo script \"{}\"\nend tell", cmd_str.replace('\\', "\\\\").replace('"', "\\\""));
        let mut child = Command::new("/usr/bin/osascript").args(["-e", &script]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        std::thread::spawn(move || { let _ = child.wait(); });
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let (prog, _) = open_in_command("terminal").ok_or("no terminal found")?;
        let name = std::path::Path::new(&prog).file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let mut c = Command::new(&prog);
        c.current_dir(&real);
        // Per-terminal exec syntax: gnome-terminal/ptyxis use `--`, wezterm uses `start --`, foot/kitty take args directly.
        match name {
            "gnome-terminal" | "ptyxis" => { c.args(["--", "sh", "-lc", &cmd_str]); }
            "wezterm" => { c.args(["start", "--", "sh", "-lc", &cmd_str]); }
            "foot" | "kitty" => { c.args(["sh", "-lc", &cmd_str]); }
            _ => { c.args(["-e", "sh", "-lc", &cmd_str]); }
        }
        if let Some(p) = absolute_path_var() { c.env("PATH", p); }
        let mut child = c.spawn().map_err(|e| e.to_string())?;
        std::thread::spawn(move || { let _ = child.wait(); });
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        // (`cli_args` passes only plain words)
        let resume_args = std::iter::once(format!("\"{bin}\"")).chain(args.iter().cloned()).collect::<Vec<_>>().join(" ");
        if let Some(wt) = on_path("wt") {
            let mut c = Command::new(wt);
            c.args(["-d", &dir_s]);
            if let Some(pwsh) = on_path("pwsh") {
                let pwsh_s = pwsh.to_string_lossy().into_owned();
                let ps_cmd = std::iter::once(format!("& '{}'", bin.replace('\'', "''"))).chain(args.iter().map(|a| format!("'{a}'"))).collect::<Vec<_>>().join(" ");
                c.args([pwsh_s.as_str(), "-NoLogo", "-NoExit", "-Command", ps_cmd.as_str()]);
            } else {
                c.args(["cmd.exe", "/K", &resume_args]);
            }
            c.spawn().map(|_| ()).map_err(|e| e.to_string())
        } else {
            let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            let comspec = std::env::var("ComSpec").unwrap_or_else(|_| format!(r"{root}\System32\cmd.exe"));
            Command::new(comspec).current_dir(&real).args(["/K", &resume_args]).creation_flags(CREATE_NEW_CONSOLE).spawn().map(|_| ()).map_err(|e| e.to_string())
        }
    }
}

/// `cd DIR && tazuna …` for `sh -lc`, each part quoted.
#[cfg(unix)]
fn sh_line(dir: &str, bin: &str, args: &[String]) -> String {
    let words: Vec<String> = std::iter::once(bin).chain(args.iter().map(String::as_str)).map(sh_q).collect();
    format!("cd {} && {}", sh_q(dir), words.join(" "))
}

#[cfg(unix)]
fn sh_q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// iTerm splits the command it is given into words as a shell does: the whole line is one word for `sh -lc`. Unquoted, sh
/// got "cd" alone and the window closed at once (review 45).
#[cfg(target_os = "macos")]
fn iterm_script(line: &str) -> String {
    let command = format!("/bin/sh -lc {}", sh_q(line));
    format!("tell application \"iTerm\"\nactivate\ncreate window with default profile command \"{}\"\nend tell", command.replace('\\', "\\\\").replace('"', "\\\""))
}

fn paste_bytes(body: &tauri::ipc::InvokeBody) -> Result<Cow<'_, [u8]>, String> {
    use tauri::ipc::InvokeBody::{Json, Raw};

    match body {
        Raw(bytes) => Ok(Cow::Borrowed(bytes)),
        Json(serde_json::Value::Array(bytes)) => bytes.iter().map(|byte| byte.as_u64().and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| "no image in the paste".into())).collect::<Result<_, _>>().map(Cow::Owned),
        Json(_) => Err("no image in the paste".into()),
    }
}

/// A pasted image (Cmd-V of a screenshot, or of an image file copied in Finder) saved as a file the message can name: the
/// window has its bytes, not a path. Tauri delivers raw bytes or a JSON byte array via its fallback IPC; the kind is in
/// an `x-ext` header. Saves up to 20 MB in the app's own temp folder, readable by this user alone.
#[tauri::command]
fn paste_image(request: tauri::ipc::Request<'_>) -> Result<String, String> {
    let bytes = paste_bytes(request.body())?;
    let ext = match request.headers().get("x-ext").and_then(|v| v.to_str().ok()).map(str::to_ascii_lowercase).as_deref() {
        Some(e @ ("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "avif")) => e.to_string(),
        _ => "png".into(),
    };
    save_pasted_image(&bytes, &ext)
}

/// WebKitGTK can deliver an empty paste event even when the system clipboard holds an image.
#[tauri::command]
async fn paste_clipboard_image(_app: AppHandle) -> Result<Option<String>, String> {
    #[cfg(target_os = "linux")]
    {
        let (tx, mut rx) = tauri::async_runtime::channel(1);
        _app.run_on_main_thread(move || {
            gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).request_image(move |_, image| {
                let bytes = image.map(|p| p.save_to_bufferv("png", &[]).map_err(|e| e.to_string())).transpose();
                let _ = tx.try_send(bytes);
            });
        }).map_err(|e| e.to_string())?;
        let bytes = rx.recv().await.ok_or("could not read the clipboard")??;
        bytes.map(|b| save_pasted_image(&b, "png")).transpose()
    }
    #[cfg(not(target_os = "linux"))]
    Ok(None)
}

/// The files copied in the system's file manager, by path, in its order: a paste hands the window their contents and
/// names alone, and a file that is no image goes to the model as its path. Read right after a paste, never else.
#[tauri::command]
fn copied_files() -> Vec<String> {
    #[cfg(target_os = "macos")]
    let paths = files_on(&objc2_app_kit::NSPasteboard::generalPasteboard());
    #[cfg(target_os = "linux")]
    let paths: Vec<PathBuf> = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).wait_for_uris().iter()
        .filter_map(|u| gtk::glib::filename_from_uri(u).ok().map(|(p, _)| p)).collect();
    #[cfg(windows)]
    let paths = files_on_clipboard();
    paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

#[cfg(target_os = "macos")]
fn files_on(board: &objc2_app_kit::NSPasteboard) -> Vec<PathBuf> {
    use objc2::ClassType;
    use objc2_foundation::{NSArray, NSURL};
    // SAFETY: the one class asked for reads itself from a pasteboard, and no options are passed
    let items = unsafe { board.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), None) };
    items.iter().flat_map(|all| all.iter()).filter_map(|item| {
        let url = item.downcast::<NSURL>().ok()?;
        // (Finder's are references to a file, "/.file/id=…", until asked for the path)
        if url.isFileURL() { Some(PathBuf::from(url.filePathURL()?.path()?.to_string())) } else { None }
    }).collect()
}

#[cfg(windows)]
fn files_on_clipboard() -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::{System::{DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard}, Ole::CF_HDROP}, UI::Shell::{DragQueryFileW, HDROP}};
    // SAFETY: the list is the clipboard's own and is read only while the clipboard is open
    unsafe {
        if OpenClipboard(None).is_err() { return vec![]; }
        let paths = GetClipboardData(CF_HDROP.0.into()).map(|list| {
            let list = HDROP(list.0);
            (0..DragQueryFileW(list, u32::MAX, None)).map(|i| {
                let mut name = vec![0u16; DragQueryFileW(list, i, None) as usize + 1];
                let n = DragQueryFileW(list, i, Some(&mut name)) as usize;
                PathBuf::from(std::ffi::OsString::from_wide(&name[..n]))
            }).collect()
        }).unwrap_or_default();
        let _ = CloseClipboard();
        paths
    }
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn copied_files_come_by_path_in_order() {
    use objc2_app_kit::{NSPasteboard, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSString, NSURL};
    // a pasteboard of the test's own: the user's clipboard is not touched
    let board = NSPasteboard::pasteboardWithUniqueName();
    let dir = std::env::temp_dir().join(format!("tazuna copied {}", std::process::id()));
    std::fs::create_dir_all(dir.join("folder")).unwrap();
    let files = [dir.join("plan é.pdf"), dir.join("folder"), dir.join("a.png")];
    for f in [&files[0], &files[2]] { std::fs::write(f, "x").unwrap(); }
    let urls: Vec<_> = files.iter().map(|f| objc2::runtime::ProtocolObject::<dyn NSPasteboardWriting>::from_retained(NSURL::fileURLWithPath(&NSString::from_str(f.to_str().unwrap())))).collect();
    board.clearContents();
    assert!(board.writeObjects(&NSArray::from_retained_slice(&urls)));
    let got: Vec<_> = files_on(&board).iter().map(|p| std::fs::canonicalize(p).unwrap()).collect();
    assert_eq!(got, files.iter().map(|p| std::fs::canonicalize(p).unwrap()).collect::<Vec<_>>());
    // words copied are no files
    board.clearContents();
    board.setString_forType(&NSString::from_str("/etc/hosts"), unsafe { objc2_app_kit::NSPasteboardTypeString });
    assert!(files_on(&board).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The PNG in a request's body, of 20 MB at most; anything else is refused.
fn picture_bytes(body: &tauri::ipc::InvokeBody) -> Result<Cow<'_, [u8]>, String> {
    let png = paste_bytes(body)?;
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") || png.len() > 20 << 20 { return Err("no picture to take".into()); }
    Ok(png)
}

/// A picture the window drew (a receipt to share) on the system's clipboard. Windows' own web view does it from the page
/// (lib/tazuna.ts copyPicture), so there it is refused here.
#[tauri::command]
fn copy_picture(request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let png = picture_bytes(request.body())?;
    #[cfg(target_os = "macos")]
    return picture_on(&objc2_app_kit::NSPasteboard::generalPasteboard(), &png);
    #[cfg(target_os = "linux")]
    {
        let image = gtk::gdk_pixbuf::Pixbuf::from_read(std::io::Cursor::new(png.into_owned())).map_err(|e| e.to_string())?;
        let board = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
        board.set_image(&image);
        // (kept by the desktop once this window is gone)
        board.store();
        Ok(())
    }
    #[cfg(windows)]
    {
        drop(png);
        Err("the page copies it here".into())
    }
}

#[cfg(target_os = "macos")]
fn picture_on(board: &objc2_app_kit::NSPasteboard, png: &[u8]) -> Result<(), String> {
    board.clearContents();
    // SAFETY: a constant of AppKit's
    let kind = unsafe { objc2_app_kit::NSPasteboardTypePNG };
    if board.setData_forType(Some(&objc2_foundation::NSData::with_bytes(png)), kind) { Ok(()) } else { Err("the clipboard did not take it".into()) }
}

/// The same picture as a file, saved where the user picks; its path, or None when the dialog was cancelled. The name offered
/// is in an `x-name` header.
#[tauri::command]
async fn save_picture(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let png = picture_bytes(request.body())?.into_owned();
    let name = picture_name(request.headers().get("x-name").and_then(|v| v.to_str().ok()));
    let Some(path) = app.dialog().file().add_filter("PNG", &["png"]).set_file_name(name).blocking_save_file().and_then(|p| p.into_path().ok()) else { return Ok(None) };
    std::fs::write(&path, png).map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// A plain file name, never a path.
fn picture_name(asked: Option<&str>) -> String {
    asked.filter(|n| n.len() < 80 && n.ends_with(".png") && !n.starts_with('.') && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))).unwrap_or("tazuna-receipt.png").to_string()
}

#[cfg(test)]
#[test]
fn a_picture_is_a_png_under_a_plain_name() {
    use tauri::ipc::InvokeBody;
    let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
    assert_eq!(picture_bytes(&InvokeBody::Raw(png.clone())).unwrap().as_ref(), &png[..]);
    // (the web view's other way in sends them as numbers)
    assert_eq!(picture_bytes(&InvokeBody::Json(serde_json::json!(png))).unwrap().as_ref(), &png[..]);
    for other in [b"GIF89a".to_vec(), vec![], b"<svg/>".to_vec()] { assert!(picture_bytes(&InvokeBody::Raw(other)).is_err()); }
    assert!(picture_bytes(&InvokeBody::Raw([&png[..], &vec![0; 20 << 20]].concat())).is_err());
    assert_eq!(picture_name(Some("tazuna-receipt-2026-12-25.png")), "tazuna-receipt-2026-12-25.png");
    for odd in [None, Some("../x.png"), Some("/etc/x.png"), Some(".png"), Some("x.app"), Some("a b.png")] { assert_eq!(picture_name(odd), "tazuna-receipt.png", "{odd:?}"); }
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn a_picture_goes_on_the_clipboard_as_it_is() {
    use objc2_foundation::NSString;
    // a pasteboard of the test's own: the user's clipboard is not touched
    let board = objc2_app_kit::NSPasteboard::pasteboardWithUniqueName();
    let (png, text) = (b"\x89PNG\r\n\x1a\nrest", unsafe { objc2_app_kit::NSPasteboardTypeString });
    board.clearContents();
    board.setString_forType(&NSString::from_str("what was there"), text);
    picture_on(&board, png).unwrap();
    assert_eq!(board.dataForType(unsafe { objc2_app_kit::NSPasteboardTypePNG }).unwrap().to_vec(), png);
    assert!(board.stringForType(text).is_none(), "the words copied before are gone with it");
}

fn save_pasted_image(bytes: &[u8], ext: &str) -> Result<String, String> {
    if bytes.is_empty() || bytes.len() > 20 << 20 { return Err("an image up to 20 MB".into()); }
    private_file("tazuna-desktop-images", "paste", ext, bytes)
}

/// `bytes` in a folder of the app's own among the temporary ones, readable by this user alone: its path.
fn private_file(folder: &str, name: &str, ext: &str, bytes: &[u8]) -> Result<String, String> {
    let dir = std::env::temp_dir().join(folder);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700)).map_err(|e| e.to_string())?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let path = dir.join(format!("{name}-{nanos}.{ext}"));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

/// Standard base64 with padding (the one use here does not earn a dependency).
fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
#[test]
fn base64_pads() {
    assert_eq!([base64(b""), base64(b"f"), base64(b"fo"), base64(b"foo"), base64(b"foob")], ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
}

/// The native folder picker; async so it does not block the main thread it needs.
#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog().file().blocking_pick_folder().and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned())
}

/// The picker's, the sidebar's and the composer's commands for the core ({"op":"models"}, "model", "effort", "sessions",
/// "resume", "mode", "answer", "diff", "undo");
/// nothing else passes (the core drops other lines too).
#[tauri::command]
fn op(core: State<Core>, tid: String, msg: serde_json::Value) -> Result<(), String> {
    if !is_window_op(&msg) {
        // (in words: "not a command the window sends: {"do":"look","op":"phone"}" stood on Settings > Phone in 0.18.0)
        return Err(format!("This part of tazuna's window and the program behind it do not fit together (“{}”). Please update tazuna.", msg["op"].as_str().unwrap_or("?")));
    }
    write(&core, &tid, msg)
}

fn is_window_op(msg: &serde_json::Value) -> bool {
    msg.get("type").is_none() && matches!(msg["op"].as_str(), Some("add_dir" | "models" | "seller_costs" | "seller_facts" | "refresh_model_list" | "model" | "model_server" | "effort" | "sessions" | "search_sessions" | "chats" | "resume" | "mode" | "answer" | "diff" | "undo" | "redo" | "allow_checks" | "settings" | "login" | "data" | "route" | "full" | "rename" | "hide" | "rewind" | "mcp" | "mcp_on" | "mcp_add" | "mcp_remove" | "mcp_restore" | "mcp_check" | "hook" | "setup" | "gallery" | "gallery_get" | "accounts" | "review" | "piece" | "git" | "allow_root" | "fork" | "fork_branch" | "context_info" | "usage" | "spend_cap" | "worktree_new" | "worktrees" | "worktree_remove" | "pr" | "create" | "create_enable" | "create_discard" | "retry" | "complete" | "agent" | "sub" | "task_stop" | "usage_sources" | "usage_track" | "usage_allowance" | "autocompact" | "reasoning_as_text" | "recall" | "keep_warm" | "firecrawl" | "pause_at_limit" | "go_on" | "ears" | "team" | "move" | "project" | "pin"
        | "phone" | "sync" | "computers" | "pic" | "jobs" | "make"
        | "automations" | "automation_save" | "automation_on" | "automation_run" | "automation_stop" | "automation_remove" | "automation_read" | "automations_closed"))
}

#[tauri::command]
fn interrupt(core: State<Core>, tid: String, clicked_w: Option<u64>) -> Result<(), String> {
    // when Stop was clicked (Unix ms): the core's record of the stop says how long the click took to reach it
    write(&core, &tid, serde_json::json!({"op": "interrupt", "clicked_w": clicked_w}))
}

#[tauri::command]
fn new_chat(core: State<Core>, tid: String) -> Result<(), String> {
    write(&core, &tid, serde_json::json!({"op": "new"}))
}

#[tauri::command]
fn set_profile(core: State<Core>, tid: String, name: String) -> Result<(), String> {
    write(&core, &tid, serde_json::json!({"op": "profile", "name": name}))
}

// The console reader (usage sources, review 14; experimental, off by default): a provider's own usage page, read in a window
// of tazuna's with the user's own sign-in, for the providers whose API tells no usage. The window's initialization script
// (console.js) watches the JSON the page itself gets and its visible text, and reports through one command (`report`) that
// checks everything again and writes under ~/.local/share/tazuna, where the core reads it: console-learn/<provider>.json
// (shapes and digit-masked lines only, from the first visit) and console/<provider>.json (the numbers). tazuna keeps no password: the sign-in lives in the window's own store.

/// A provider whose usage page tazuna may read: its name as the core says it, the page its window opens on (its usage page
/// for a signed-in account; signed out, the site sends it to its sign-in and back), the exact hosts of its console (capabilities/console.json lists the same; sign-in pages elsewhere get no script
/// and no command), the hosts of its own sign-in (its window may go there too, nav_ok), and its
/// extractors, written from its learn file (Phase 2; until then none, and nothing is read in the background), either or
/// both: `read`, a JS function (path, json) => {left, total, unit, used_pct, resets} | null on usage-like JSON the page
/// gets; `read_text`, a JS function (text, p) => the same, on the page's visible text once it settles, with console.js's
/// parser as `p` (p.line(text, /re/), p.nums, p.num, p.pct, p.date: review/console.cjs shows one for a typical layout).
struct Console {
    name: &'static str,
    start: &'static str,
    sites: &'static [&'static str],
    sign_in: &'static [&'static str],
    read: Option<&'static str>,
    read_text: Option<&'static str>,
}

// sign-in hosts as each sign-in page sends them (2026-11-26): Qwen's goes through its account site to Alibaba Cloud's
// (passport: its identity check); Mistral's is Ory on auth and v2.auth; Caffeine's is Internet Identity on id.ai (its
// II_URL; not the older identity.ic0.app). The usage pages (2026-11-27): Qwen Cloud's Token Plan usage
// (docs.qwencloud.com/token-plan/token-plan-usage-quota), Mistral's Subscription page with the included monthly usage
// (docs.mistral.ai/admin/billing-usage/subscriptions; signed out it goes to v2.auth.mistral.ai's sign-in), Caffeine
// Inference's usage (a route of caffeine.ai's own app, beside its API keys)
/// Qwen Cloud's Token Plan usage page (2026-11-27, from the user's screenshot): its JSON carries the plan but not the
/// quota, which the page draws: "Individual Plan", then "Monthly Quota", "Reset time 2026-12-22 17:00:00", "Remaining
/// 95.8%", "Plan quota 45,000" (credits), then "Credit Pack". Only that block: from the Individual Plan's Monthly Quota to
/// the next section (a credit pack's or a team plan's "Remaining" is not the plan's), its labels in any case (innerText
/// keeps a CSS text-transform), a number grouped by a space too ("45 000"). The reset as the page writes it, in the window's
/// local time.
const QWEN_TEXT: &str = r#"(t, p) => {
  var s = String(t).replace(/\s+/g, " "), a = s.search(/individual plan/i);
  if (a < 0) return null;
  s = s.slice(a);
  var q = s.search(/monthly quota/i);
  if (q < 0) return null;
  s = s.slice(q);
  var end = s.search(/credit packs?|team plan|individual plan/i);
  if (end > 0) s = s.slice(0, end);
  var N = "(\\d{1,3}(?:[.,\\s\\u00a0\\u202f]\\d{3}(?!\\d))+(?:[.,]\\d+)?|\\d+(?:[.,]\\d+)?)", n = function (x) { return p.num(x.replace(/[\s\u00a0\u202f]/g, "")); };
  var left = new RegExp("Remaining\\s+" + N + "\\s*%", "i").exec(s), total = new RegExp("Plan quota\\s+" + N, "i").exec(s);
  var reset = /Reset time\s+(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2})(?::(\d{2}))?)?/i.exec(s);
  if (!left) return null;
  var share = n(left[1]), tot = total ? n(total[1]) : null;
  var at = reset ? Math.floor(new Date(+reset[1], reset[2] - 1, +reset[3], +(reset[4] || 0), +(reset[5] || 0), +(reset[6] || 0)).getTime() / 1000) : null;
  return { left: tot ? tot * share / 100 : share, total: tot, unit: tot ? "credits" : "percent", used_pct: 100 - share, resets: at };
}"#;

/// Mistral's Subscription page (2026-11-27, from the user's screenshot), drawn by its server: "Included Vibe & Studio
/// usage", the amount used ("$49.63") and the allowance ("$150"), "Resets in 3 days": the Vibe plan's own allowance (the
/// "Included API usage" above it is the API key's). An amount's sign at either end ("$49.63", "49,63 €", "US$49.63"); in
/// euros a share alone (the core has no euro unit). It resets on the first day of each calendar month at 00:00 UTC: the
/// block's "Resets in N days" from today's UTC date, else next month's first day.
const MISTRAL_VIBE_TEXT: &str = r#"(t, p) => {
  var L = String(t).split("\n").map(function (x) { return x.trim(); }).filter(Boolean), i = -1, money = [], eur = false, days = null;
  for (var k = 0; k < L.length; k++) if (/^Included Vibe\s*&\s*Studio usage/i.test(L[k])) { i = k; break; }
  if (i < 0) return null;
  for (var j = i + 1; j < L.length && j <= i + 8; j++) {
    if (/^Resets\b/i.test(L[j])) { var r = /\bin\s+(\d+)\s+days?\b/i.exec(L[j]); if (r) days = +r[1]; break; }
    if (/^Included\b.*\busage$/i.test(L[j])) break;
    if (/^(US)?[$€]\s?\d|\d\s?[$€]$/i.test(L[j])) { money = money.concat(p.nums(L[j])); eur = eur || L[j].indexOf("€") >= 0; }
  }
  if (money.length < 2 || !(money[1] > 0)) return null;
  var d = new Date(), at = (days != null ? Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate() + days) : Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + 1, 1)) / 1000;
  var used = 100 * money[0] / money[1];
  return eur ? { left: null, total: null, unit: "percent", used_pct: used, resets: at } : { left: money[1] - money[0], total: money[1], unit: "usd", used_pct: used, resets: at };
}"#;

const CONSOLES: [Console; 3] = [
    Console { name: "Qwen Cloud Token Plan", start: "https://home.qwencloud.com/analytics/token-plan?region=ap-southeast-1", sites: &["home.qwencloud.com"],
        sign_in: &["account.qwencloud.com", "account.alibabacloud.com", "passport.alibabacloud.com"], read: None, read_text: Some(QWEN_TEXT) },
    Console { name: "Mistral Vibe", start: "https://admin.mistral.ai/subscription", sites: &["chat.mistral.ai", "console.mistral.ai", "admin.mistral.ai"],
        sign_in: &["auth.mistral.ai", "v2.auth.mistral.ai"], read: None, read_text: Some(MISTRAL_VIBE_TEXT) },
    Console { name: "Caffeine", start: "https://caffeine.ai/inference/usage", sites: &["caffeine.ai", "www.caffeine.ai"], sign_in: &["id.ai"], read: None, read_text: None },
];

/// The sign-ins the providers' pages offer, open to every console window: Google (Qwen, Mistral), Apple and Microsoft's
/// work and personal accounts (Mistral), GitHub's sign-in and OAuth pages alone (Qwen), and Google's and Microsoft's own steps
/// in a sign-in (a recovery check, a phone to confirm). "host/part": only paths whose first part it is. A company's own
/// single sign-on is not here: it opens in the browser.
const SIGN_IN: [&str; 10] = ["accounts.google.com", "myaccount.google.com", "gds.google.com", "appleid.apple.com", "login.microsoftonline.com", "login.live.com",
    "account.live.com", "github.com/login", "github.com/session", "github.com/sessions"];

/// Where a console window or its sign-in popup may be (console_page, popup): about:blank (a popup's first page), or over
/// https on its provider's sites or sign-in hosts or SIGN_IN, exactly (no host under them, no port).
fn nav_ok(c: &Console, url: &str) -> bool {
    let Ok(u) = tauri::Url::parse(url) else { return false };
    let first = u.path_segments().and_then(|mut s| s.next()).unwrap_or_default();
    u.as_str() == "about:blank" || (u.scheme() == "https" && u.port().is_none() && c.sites.iter().chain(c.sign_in).chain(&SIGN_IN).any(|h| {
        let (host, part) = h.split_once('/').map_or((*h, None), |(h, p)| (h, Some(p)));
        u.host_str() == Some(host) && part.is_none_or(|p| p == first)
    }))
}

const CONSOLE_JS: &str = include_str!("console.js");

/// The console windows' state: whether a hidden reading runs (one at a time), and who waits for its report.
#[derive(Default)]
struct Consoles {
    hidden: AtomicBool,
    waiting: Mutex<Option<(String, std::sync::mpsc::Sender<&'static str>)>>,
    /// held around a learn file's read, merge and write: reports arrive on several threads at once
    learning: Mutex<()>,
    /// what each learning window found on this visit (by its label), for its title
    found: Mutex<std::collections::HashMap<String, Found>>,
}

/// A learning visit's usage-like field names and lines of text.
type Found = (Vec<String>, Vec<String>);

fn console_of(provider: &str) -> Option<&'static Console> {
    CONSOLES.iter().find(|c| c.name == provider)
}

/// A provider's name in a file or window name, as the core names its credits files: "Qwen-Cloud-Token-Plan".
fn slug(name: &str) -> String {
    name.replace(|c: char| !c.is_ascii_alphanumeric(), "-")
}

fn label_of(name: &str) -> String {
    format!("console-{}", slug(name))
}

/// tazuna's data, as the core has it: ~/.local/share/tazuna.
fn share_dir() -> std::path::PathBuf {
    home_dir().join(".local/share/tazuna")
}

/// A URL over https on one of `sites`, exactly (no host under it: any subdomain could otherwise write a reading).
fn on_site(sites: &[&str], url: &str) -> bool {
    let Ok(u) = tauri::Url::parse(url) else { return false };
    u.scheme() == "https" && u.port().is_none() && sites.contains(&u.host_str().unwrap_or_default())
}

/// A report comes from a window opened for that provider: `console-<provider>`, or its background reading's
/// `console-<provider>-read` (a label of its own: a sign-in window opening never waits on one closing).
fn caller_ok(label: &str, provider: &str) -> bool {
    console_of(provider).is_some() && (label == label_of(provider) || label == format!("{}-read", label_of(provider)))
}

// no "token": accessToken is a sign-in, not usage
const USAGE_WORDS: [&str; 9] = ["quota", "usage", "remain", "balance", "credit", "limit", "used", "total", "plan"];

/// A name that may be a value (console.js valueLike has the same rules): a UUID, five digits or sixteen hex digits in a row, a
/// run of 8+ letters and digits mixed or of 8+ with a third of it capitals, a prefixed id ("cus_NffrFeUf", "sk-AbCdEf").
fn value_like(s: &str) -> bool {
    let run = |f: fn(char) -> bool| s.split(|c: char| !f(c)).map(str::len).max().unwrap_or(0);
    let uuid = s.split(|c: char| !(c.is_ascii_hexdigit() || c == '-')).any(|r| {
        let g: Vec<&str> = r.split('-').collect();
        g.windows(5).any(|w| w.iter().map(|x| x.len()).eq([8, 4, 4, 4, 12]))
    });
    let mixed = s.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| {
        let caps = t.chars().filter(char::is_ascii_uppercase).count();
        t.len() >= 8 && ((t.chars().any(|c| c.is_ascii_digit()) && t.chars().any(|c| c.is_ascii_alphabetic()))
            || (t.chars().any(|c| c.is_ascii_lowercase()) && caps >= 2 && caps * 3 >= t.len()))
    });
    // [a-z]{2,6}[_-] after a start or a non-alphanumeric, then 6+ letters and digits with a capital or a digit
    let b = s.as_bytes();
    let prefixed = (0..b.len()).filter(|&i| b[i] == b'_' || b[i] == b'-').any(|i| {
        let pre = b[..i].iter().rev().take_while(|c| c.is_ascii_lowercase()).count();
        let before_ok = i == pre || !b[i - pre - 1].is_ascii_alphanumeric();
        let rest: Vec<u8> = b[i + 1..].iter().copied().take_while(u8::is_ascii_alphanumeric).collect();
        (2..=6).contains(&pre) && before_ok && rest.len() >= 6 && rest.iter().any(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    });
    uuid || mixed || prefixed || run(|c| c.is_ascii_digit()) >= 5 || run(|c| c.is_ascii_hexdigit()) >= 16
}

/// A field name as console.js keeps it: "*" (one that may be a value), or a letter, "_" or "$" and then those and digits (a
/// dot, a dash or an @ makes it a value: john.smith, acme-prod).
fn key_ok(k: &str) -> bool {
    k == "*" || (k.len() <= 64 && k.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && k.chars().all(|c| c.is_ascii_alphanumeric() || "_$".contains(c)) && !value_like(k))
}

/// A path as console.js makes it: "/a/:id/b", its query's keys alone ("?region&lang"); a dot only in a file's name (api.json).
fn path_ok(p: &str) -> bool {
    let (path, query) = p.split_once('?').unwrap_or((p, ""));
    let file = |s: &str| s.split_once('.').is_some_and(|(n, ext)| n.len() <= 41 && n.starts_with(|c: char| c.is_ascii_alphabetic())
        && n.chars().all(|c| c.is_ascii_alphabetic() || c == '-') && ["json", "php", "html", "htm", "asp", "aspx", "do"].contains(&ext));
    let part = |s: &str| s.is_empty() || s == ":id" || (s.len() <= 64 && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && (s.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c)) || file(s)) && !value_like(s));
    p.len() <= 512 && path.starts_with('/') && path.split('/').all(part) && (query.is_empty() || query.split('&').all(key_ok))
}

/// Query keys a learned page keeps, with the values each may have (console.js SAFE_QUERY, the same): the region a console
/// shows its usage for (Qwen Cloud's ap-southeast-1), so a reading opens the right one. Any other key or value: not a page.
const SAFE_QUERY: [(&str, &[&str]); 1] = [("region", &["ap-southeast-1", "us-east-1", "cn-beijing", "cn-hongkong", "eu-central-1"])];

fn query_ok(u: &tauri::Url) -> bool {
    u.query_pairs().all(|(k, v)| SAFE_QUERY.iter().any(|(key, values)| *key == k && values.contains(&v.as_ref())))
}

/// A learned page as console.js pageOf makes it: on the console's sites, a cleaned path, no fragment, SAFE_QUERY's alone.
fn page_ok(c: &Console, p: &str) -> bool {
    on_site(c.sites, p) && tauri::Url::parse(p).is_ok_and(|u| u.fragment().is_none() && query_ok(&u) && path_ok(u.path()))
}

/// The usage-like words of a line of text (console.js WORDS, the same; whole words, any case) and its signs.
const TEXT_WORDS: [&str; 24] = ["usage", "used", "left", "remaining", "limit", "limits", "quota", "quotas", "credit", "credits", "included", "plan", "plans",
    "reset", "resets", "renew", "renews", "renewal", "billing", "token", "tokens", "request", "requests", "%"];

/// A line of a page's text as console.js textLines keeps it: a short label and its number, every digit of any script "#"
/// (a "#" there, no digit), a usage-like word or sign, 8 words and 160 characters at most, no @, no control character,
/// nothing that may be a value.
fn text_ok(l: &str) -> bool {
    let word = |w: &str| TEXT_WORDS.contains(&w.to_ascii_lowercase().as_str());
    l.contains('#') && l.chars().count() <= 160 && l.split_whitespace().count() <= 8 && !value_like(l)
        && !l.chars().any(|c| c.is_numeric() || c.is_control() || c == '@' || c == '\u{FF20}')
        && (l.contains(['%', '€', '$']) || l.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(word))
}

/// A URL on a console's start page: its host and path exactly (its query may differ: SAFE_QUERY's region). Text is learned
/// there alone, the usage page: a chat or an invoice page's lines are someone's words.
fn on_start(c: &Console, url: &str) -> bool {
    let (Ok(u), Ok(s)) = (tauri::Url::parse(url), tauri::Url::parse(c.start)) else { return false };
    u.scheme() == "https" && u.port().is_none() && u.host_str() == s.host_str() && u.path() == s.path()
}

/// A shape and nothing more: type names as leaves ("string", "number", "boolean", "null"), objects of field names, arrays
/// of one item at most. A number, a boolean, null or any other string is a value and fails.
fn shape_ok(v: &serde_json::Value, depth: usize) -> bool {
    use serde_json::Value as V;
    depth <= 12 && match v {
        V::String(s) => matches!(s.as_str(), "string" | "number" | "boolean" | "null"),
        V::Array(a) => a.len() <= 1 && a.iter().all(|x| shape_ok(x, depth + 1)),
        V::Object(o) => o.len() <= 100 && o.iter().all(|(k, x)| key_ok(k) && shape_ok(x, depth + 1)),
        _ => false,
    }
}

/// The usage-like field names in a shape.
fn usage_keys(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Array(a) => a.iter().for_each(|x| usage_keys(x, out)),
        serde_json::Value::Object(o) => for (k, x) in o {
            let low = k.to_ascii_lowercase();
            if USAGE_WORDS.iter().any(|w| low.contains(w)) && !out.contains(k) {
                out.push(k.clone());
            }
            usage_keys(x, out);
        },
        _ => {}
    }
}

/// What a console page reported, checked.
#[derive(Debug, PartialEq)]
enum Report {
    /// a response's shape for the learn file: {path, method, status, shape, usage, page?}
    Learn(serde_json::Value),
    /// a page's usage-like lines for the learn file, digits masked: {page, lines}
    Text(serde_json::Value),
    /// the numbers for the reading: {left, total, unit, used_pct, resets}, each there (null where not known)
    Read(serde_json::Value),
    SignedOut,
}

/// A console page's report, checked: it is the provider's page talking, and any script on it can call the command. From its
/// own window (`console-<provider>`) on that provider's sites, 64 KB at most, and only a shape (learn: field names and type
/// names, a cleaned path, a page on its sites only where usage-like fields appeared), lines without a digit (text: 40 at
/// most, text_ok, from the learning window on its start page alone) or numbers (read: finite numbers or null, one unit of
/// four).
fn check_report(label: &str, url: &str, provider: &str, kind: &str, payload: &serde_json::Value) -> Result<Report, String> {
    let c = console_of(provider).ok_or("not a console reader's provider")?;
    if !caller_ok(label, provider) {
        return Err(format!("not {provider}'s console window: {label}"));
    }
    if !on_site(c.sites, url) {
        return Err(format!("not on {provider}'s console: {url}"));
    }
    if payload.to_string().len() > 64 * 1024 {
        return Err("a report over 64 KB".into());
    }
    let fields = |allowed: &[&str]| payload.as_object().filter(|o| o.keys().all(|k| allowed.contains(&k.as_str())));
    match kind {
        "learn" => {
            let o = fields(&["path", "method", "status", "shape", "page"]).ok_or("not a learn report")?;
            let path = o.get("path").and_then(|p| p.as_str()).filter(|p| path_ok(p)).ok_or("not a cleaned path")?;
            let method = o.get("method").and_then(|m| m.as_str())
                .filter(|m| matches!(*m, "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS")).ok_or("not a method")?;
            let status = o.get("status").and_then(|s| s.as_u64()).filter(|s| (100..600).contains(s)).ok_or("not a status")?;
            let shape = o.get("shape").filter(|s| s.is_object() || s.is_array()).filter(|s| shape_ok(s, 0)).ok_or("not a shape")?;
            let mut keys = vec![];
            usage_keys(shape, &mut keys);
            let page = match o.get("page") {
                None | Some(serde_json::Value::Null) => None,
                Some(p) => Some(p.as_str().filter(|p| page_ok(c, p) && !keys.is_empty()).ok_or("not a usage page")?),
            };
            let mut entry = serde_json::json!({"path": path, "method": method, "status": status, "shape": shape, "usage": !keys.is_empty()});
            if let Some(p) = page {
                entry["page"] = serde_json::json!(p);
            }
            Ok(Report::Learn(entry))
        }
        "text" if label != label_of(provider) || !on_start(c, url) => Err("text comes from the learning window on its start page alone".into()),
        "text" => {
            let o = fields(&["page", "lines"]).ok_or("not a text report")?;
            let page = o.get("page").and_then(|p| p.as_str()).filter(|p| page_ok(c, p) && on_start(c, p)).ok_or("not its start page")?;
            let lines = o.get("lines").and_then(|l| l.as_array()).filter(|l| !l.is_empty() && l.len() <= 40).ok_or("not 1 to 40 lines")?;
            let mut kept: Vec<&str> = vec![];
            for l in lines {
                let l = l.as_str().filter(|l| text_ok(l)).ok_or("a line with a digit or a value")?;
                if !kept.contains(&l) {
                    kept.push(l);
                }
            }
            Ok(Report::Text(serde_json::json!({"page": page, "lines": kept})))
        }
        "read" if c.read.is_none() && c.read_text.is_none() => Err(format!("no reader for {provider} yet")),
        "read" => check_numbers(payload),
        "signed_out" if payload.is_null() => Ok(Report::SignedOut),
        _ => Err(format!("not a report: {kind}")),
    }
}

/// A reading's numbers: the five fields, finite numbers or null, one unit of four, at least one number.
fn check_numbers(payload: &serde_json::Value) -> Result<Report, String> {
    let fields = |allowed: &[&str]| payload.as_object().filter(|o| o.keys().all(|k| allowed.contains(&k.as_str())));
    {
        {
            let n = fields(&["numbers"]).and_then(|o| o.get("numbers")).and_then(|n| n.as_object())
                .filter(|n| n.keys().all(|k| ["left", "total", "unit", "used_pct", "resets"].contains(&k.as_str()))).ok_or("not a reading")?;
            // the core's own limits (src/accounts.rs console_check): finite and under 1e15, a total over 0, a share 0-1000, a
            // reset in epoch seconds (1e9 to 1e10: not milliseconds, not seconds from now)
            let num = |k: &str| match n.get(k) {
                None | Some(serde_json::Value::Null) => Ok(serde_json::Value::Null),
                Some(v) if v.as_f64().is_some_and(|f| f.is_finite() && f.abs() < 1e15) => Ok(v.clone()),
                Some(_) => Err(format!("{k} is not a number")),
            };
            let (left, total, used_pct, resets) = (num("left")?, num("total")?, num("used_pct")?, num("resets")?);
            if total.as_f64().is_some_and(|t| t <= 0.0) || used_pct.as_f64().is_some_and(|p| !(0.0..=1000.0).contains(&p))
                || resets.as_f64().is_some_and(|r| !(1e9..1e10).contains(&r)) {
                return Err("a total, a share or a reset out of range".into());
            }
            let unit = n.get("unit").and_then(|u| u.as_str()).filter(|u| matches!(*u, "usd" | "tokens" | "credits" | "percent")).ok_or("not a unit")?;
            if left.is_null() && total.is_null() && used_pct.is_null() {
                return Err("a reading with no number".into());
            }
            // below zero only in dollars (a balance spent past its credit); tokens, credits or a share left are not
            if unit != "usd" && left.as_f64().is_some_and(|l| l < 0.0) {
                return Err("less than nothing left".into());
            }
            Ok(Report::Read(serde_json::json!({"left": left, "total": total, "unit": unit, "used_pct": used_pct, "resets": resets})))
        }
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A file written whole or not at all (the core may read it at any moment).
fn write_atomic(path: &std::path::Path, v: &serde_json::Value) -> Result<(), String> {
    std::fs::create_dir_all(path.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
    static N: AtomicU64 = AtomicU64::new(0);
    let tmp = path.with_extension(format!("tmp{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::write(&tmp, serde_json::to_vec_pretty(v).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// The learn file with one more response: one entry per method, path and shape (the newest; a console that sends every
/// call to one address, as Qwen's /data/api.json, kept only its last answer, an order list, and lost the usage), at most
/// 32 shapes of one address, the usage page where the most usage-like fields appeared (a chat page that mentions a plan
/// does not replace /usage), 200 entries and 1 MB as written at most. Over a limit the oldest entry without usage-like
/// fields goes first, then the oldest: the usage answer comes on the first page, so it is the oldest, and a visit that
/// clicks on through orders and keys must not push it out.
fn merge_learn(mut old: serde_json::Value, entry: serde_json::Value, now: u64) -> serde_json::Value {
    let mut list: Vec<serde_json::Value> = old["responses"].as_array().cloned().unwrap_or_default();
    let same = |e: &serde_json::Value| e["path"] == entry["path"] && e["method"] == entry["method"];
    list.retain(|e| !(same(e) && e["shape"] == entry["shape"]));
    let drop_one = |list: &mut Vec<serde_json::Value>, of: &dyn Fn(&serde_json::Value) -> bool| {
        if let Some(i) = list.iter().position(|e| of(e) && e["usage"] != true).or_else(|| list.iter().position(|e| of(e))) {
            list.remove(i);
        }
    };
    while list.iter().filter(|e| same(e)).count() >= 32 {
        drop_one(&mut list, &same);
    }
    if entry["page"].is_string() {
        let mut keys = vec![];
        usage_keys(&entry["shape"], &mut keys);
        if keys.len() as u64 >= old["page_fields"].as_u64().unwrap_or(0) {
            old["page"] = entry["page"].clone();
            old["page_fields"] = serde_json::json!(keys.len());
        }
    }
    list.push(entry);
    // (measured as written_atomic writes it, pretty: some 2x the compact size)
    while list.len() > 1 && (list.len() > 200 || serde_json::to_vec_pretty(&list).map_or(0, |s| s.len()) > 1 << 20) {
        drop_one(&mut list, &|_| true);
    }
    serde_json::json!({"at": now, "page": old["page"], "page_fields": old["page_fields"], "responses": list, "texts": old["texts"]})
}

/// The learn file with one more page's lines ({page, lines}): the newest per page, 20 pages at most (the oldest goes).
fn merge_texts(old: serde_json::Value, entry: serde_json::Value, now: u64) -> serde_json::Value {
    let mut list: Vec<serde_json::Value> = old["texts"].as_array().cloned().unwrap_or_default();
    list.retain(|e| e["page"] != entry["page"]);
    list.push(entry);
    list.drain(..list.len().saturating_sub(20));
    serde_json::json!({"at": now, "page": old["page"], "page_fields": old["page_fields"], "responses": old["responses"], "texts": list})
}

/// The learned page with the most usage-like lines of text.
fn text_page(l: &serde_json::Value) -> Option<&str> {
    l["texts"].as_array()?.iter().max_by_key(|e| e["lines"].as_array().map_or(0, Vec::len))?["page"].as_str()
}

/// The page a background reading opens (console_refresh), or None: no reading. A provider read by its text reads its start,
/// the page its extractor was written for (its usage page: no learn visit needed first); one read by its JSON alone, the
/// page where the usage-like fields came (not one with an id in its path: no page to open again).
fn read_page(c: &Console, learned: &serde_json::Value) -> Option<String> {
    if c.read_text.is_some() {
        return Some(c.start.to_string());
    }
    learned["page"].as_str().filter(|p| c.read.is_some() && !p.contains(":id")).map(str::to_string)
}

/// Whether and where a background reading goes: read_page's page, only while the window's store is there (a sign-in made and
/// not forgotten). Never for one never signed in, nor after Forget, which a reading would undo, making the store again.
fn refresh_page(c: &Console, learned: &serde_json::Value, store: bool) -> Option<String> {
    read_page(c, learned).filter(|_| store)
}

/// What the visits found, for Settings: the page a reading opens (read_page; without a reader the learned one), the
/// usage-like field names and lines of text found, when.
fn learned_summary(c: &Console, l: &serde_json::Value) -> serde_json::Value {
    let mut keys = vec![];
    for e in l["responses"].as_array().into_iter().flatten().filter(|e| e["usage"] == true) {
        usage_keys(&e["shape"], &mut keys);
    }
    let lines: usize = l["texts"].as_array().into_iter().flatten().map(|e| e["lines"].as_array().map_or(0, Vec::len)).sum();
    let page = read_page(c, l).or_else(|| l["page"].as_str().or(text_page(l)).map(str::to_string)).and_then(|p| tauri::Url::parse(&p).ok()).map(|u| u.path().to_string());
    serde_json::json!({"page": page, "fields": keys.len(), "lines": lines, "at": l["at"]})
}

fn learn_file(root: &std::path::Path, provider: &str) -> std::path::PathBuf {
    root.join("console-learn").join(format!("{}.json", slug(provider)))
}

fn read_json(path: &std::path::Path) -> Option<serde_json::Value> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok())
}

/// A reading for the core: {"at", "status": "ok" | "signed_out" | "error", "numbers" (null unless ok), "source": "console"}.
fn write_reading(root: &std::path::Path, provider: &str, status: &str, numbers: serde_json::Value) -> Result<(), String> {
    let v = serde_json::json!({"at": now_secs(), "status": status, "numbers": numbers, "source": "console"});
    write_atomic(&root.join("console").join(format!("{}.json", slug(provider))), &v)
}

/// The console reader's one command, plugin:console|report (capabilities/console.json grants it to the console windows on
/// their providers' sites, and nothing else to them): the report checked, then written, the waiting reading told.
#[tauri::command]
async fn report(app: AppHandle, webview: tauri::Webview, provider: String, kind: String, payload: serde_json::Value) -> Result<(), String> {
    let url = webview.url().map_err(|e| e.to_string())?;
    let r = check_report(webview.label(), url.as_str(), &provider, &kind, &payload);
    if let Err(e) = &r {
        eprintln!("tazuna desktop: console report refused: {e}");
    }
    take_report(&app, &webview, &provider, r?)
}

#[inline(never)]
fn take_report(app: &AppHandle, webview: &tauri::Webview, provider: &str, r: Report) -> Result<(), String> {
    let root = share_dir();
    let tell = |kind: &'static str| tell(app, provider, kind);
    match r {
        Report::Learn(entry) => {
            let mut keys = vec![];
            if entry["usage"] == true {
                usage_keys(&entry["shape"], &mut keys);
            }
            learned(app, webview, provider, keys, vec![], |old| merge_learn(old, entry, now_secs()))
        }
        Report::Text(entry) => {
            let lines = entry["lines"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(str::to_string)).collect();
            learned(app, webview, provider, vec![], lines, |old| merge_texts(old, entry, now_secs()))
        }
        Report::Read(numbers) => write_reading(&root, provider, "ok", numbers).map(|_| tell("read")),
        Report::SignedOut => write_reading(&root, provider, "signed_out", serde_json::Value::Null).map(|_| tell("signed_out")),
    }
}

/// The background reading waiting on `provider`, told what came ("read", "signed_out").
fn tell(app: &AppHandle, provider: &str, kind: &'static str) {
    if let Some((p, tx)) = app.state::<Consoles>().waiting.lock().unwrap().as_ref() {
        if p == provider {
            let _ = tx.send(kind);
        }
    }
}

/// A learn report written (`merge` into the learn file, under the lock: reports arrive on several threads at once), and
/// what this visit found (its usage-like field names and lines) in the window's own title: tazuna draws nothing on the
/// provider's page.
fn learned(app: &AppHandle, webview: &tauri::Webview, provider: &str, keys: Vec<String>, lines: Vec<String>,
    merge: impl FnOnce(serde_json::Value) -> serde_json::Value) -> Result<(), String> {
    let (file, consoles) = (learn_file(&share_dir(), provider), app.state::<Consoles>());
    let _one = consoles.learning.lock().unwrap();
    write_atomic(&file, &merge(read_json(&file).unwrap_or_default()))?;
    if !keys.is_empty() || !lines.is_empty() {
        let mut found = consoles.found.lock().unwrap();
        let (fields, seen) = found.entry(webview.label().to_string()).or_default();
        fields.extend(keys.into_iter().filter(|k| !fields.contains(k)).collect::<Vec<_>>());
        seen.extend(lines.into_iter().filter(|l| !seen.contains(l)).collect::<Vec<_>>());
        let _ = webview.window().set_title(&learn_title(provider, fields.len(), seen.len()));
    }
    Ok(())
}

/// A learning window's title (the native title bar, never a bar over the page, which hid Mistral's own sign-in): what it
/// does, then the usage-like fields and lines of text this visit found (not earlier visits'); closing the window is done.
fn learn_title(provider: &str, fields: usize, lines: usize) -> String {
    let n = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    match (fields, lines) {
        (0, 0) => format!("{provider}: learning this page's usage data"),
        (f, 0) => format!("{provider}: found usage data ({}), close when done", n(f, "field")),
        (0, l) => format!("{provider}: found usage data ({}), close when done", n(l, "line")),
        (f, l) => format!("{provider}: found usage data ({} and {}), close when done", n(f, "field"), n(l, "line")),
    }
}

/// The macOS data store of a provider's console window (macOS 14 on; before it, WebKit's one default store): a fixed id per
/// provider, FNV-1a of its name (std's hasher may change between Rust releases, and the sign-in would be lost).
#[cfg(target_os = "macos")]
fn store_id(name: &str) -> [u8; 16] {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    let mut id = *b"tazuna-c\0\0\0\0\0\0\0\0";
    id[8..].copy_from_slice(&h.to_be_bytes());
    id
}

/// Elsewhere, its data folder under the app's own: …/console/<provider>.
#[cfg(not(target_os = "macos"))]
fn console_store(app: &AppHandle, c: &Console) -> Result<std::path::PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("console").join(slug(c.name)))
}

/// This Mac's system version ("26.6"), asked once.
#[cfg(target_os = "macos")]
fn mac_version() -> Option<&'static str> {
    static V: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    V.get_or_init(|| Command::new("/usr/bin/sw_vers").arg("-productVersion").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())).as_deref()
}

/// macOS 14 or later: before it WebKit has no store of a window's own, and a console window would share the main window's.
#[cfg(target_os = "macos")]
fn own_stores() -> Result<(), String> {
    if mac_version().and_then(|v| v.split('.').next()?.parse::<u32>().ok()).unwrap_or(0) < 14 {
        return Err("Reading a provider's console needs macOS 14 or later.".into());
    }
    Ok(())
}

/// A provider's console window on `url`: its own store, the script only on its sites, https only, its pages on nav_ok's list.
#[inline(never)]
fn console_window(app: &AppHandle, c: &'static Console, mode: &str, url: &str, visible: bool) -> Result<tauri::WebviewWindow, String> {
    let label = if visible { label_of(c.name) } else { format!("{}-read", label_of(c.name)) };
    #[cfg(target_os = "macos")]
    own_stores()?;
    let cfg = serde_json::json!({"provider": c.name, "mode": mode, "sites": c.sites, "start": c.start});
    let script = format!("{CONSOLE_JS}(window, {cfg}, {}, {});", c.read.unwrap_or("null"), c.read_text.unwrap_or("null"));
    let url = tauri::Url::parse(url).map_err(|e| e.to_string())?;
    let title = if mode == "learn" { learn_title(c.name, 0, 0) } else { format!("{} usage — tazuna", c.name) };
    // a new visit counts its own findings
    app.state::<Consoles>().found.lock().unwrap().remove(&label);
    let b = tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::External(url))
        .title(title)
        .inner_size(1100.0, 780.0)
        .visible(visible)
        .initialization_script(script);
    let b = guard(b, app, c, visible);
    #[cfg(target_os = "macos")]
    let b = b.data_store_identifier(store_id(c.name));
    #[cfg(not(target_os = "macos"))]
    let b = b.data_directory(console_store(app, c)?);
    b.build().map_err(|e| e.to_string())
}

/// A console or sign-in window's rules (console_window, popup), with one record (Nav) for both: frames over https alone, its
/// pages on nav_ok's list (console_page), the windows its pages open (popup). Hidden, its page goes on, only slower: macOS puts
/// a page nobody sees to sleep some three seconds after it has loaded, and a reading waits 30 for the page's numbers.
#[inline(never)]
fn guard<'a>(b: tauri::WebviewWindowBuilder<'a, tauri::Wry, AppHandle>, app: &AppHandle, c: &'static Console, visible: bool) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let (nav, handle) = (std::sync::Arc::new(Mutex::new(Nav::default())), app.clone());
    let opens = nav.clone();
    b.background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Throttle)
        .on_navigation(|u| u.scheme() == "https" || u.as_str() == "about:blank")
        .on_page_load(move |w, p| console_page(w, c, visible, &nav, p.url(), matches!(p.event(), tauri::webview::PageLoadEvent::Finished)))
        .on_new_window(move |url, features| popup(&handle, c, visible, &opens, url, features))
}

/// A console or sign-in window's record (Nav::load, Nav::open): the last page it finished on nav_ok's list, the last page it
/// sent to the browser and when, its bounces back (to which page, how many, since when), and the host of the off-list page
/// it acted on at that page's start (its finish is the same page: nothing more).
#[derive(Default)]
struct Nav {
    last: Option<tauri::Url>,
    sent: Option<(String, Instant)>,
    bounce: Option<(tauri::Url, u32, Instant)>,
    acted: Option<String>,
}

/// Where a window goes after a page load.
#[derive(Debug, PartialEq)]
enum Go {
    Stay,
    Back(tauri::Url),
    Close,
}

impl Nav {
    /// A page load (its start, or its finish): a page on the list stays; one off it opens in the browser (Nav::open; never
    /// from a hidden reading) and the window goes back to its last page on the list, else the console's first page; a third
    /// bounce to the same page within 10 s closes the window instead (a page that keeps sending it off the list).
    fn load(&mut self, c: &Console, url: &tauri::Url, finished: bool, visible: bool, now: Instant) -> (Go, Option<String>) {
        if nav_ok(c, url.as_str()) {
            if finished && url.scheme() == "https" {
                (self.last, self.acted) = (Some(url.clone()), None);
            }
            return (Go::Stay, None);
        }
        let host = url.host_str().unwrap_or_default().to_string();
        if finished && self.acted.as_ref() == Some(&host) {
            return (Go::Stay, None);
        }
        if !finished {
            self.acted = Some(host);
        }
        let open = if visible { self.open(url, now) } else { None };
        let Some(back) = self.last.clone().or_else(|| tauri::Url::parse(c.start).ok()) else { return (Go::Close, open) };
        let (n, since) = match &self.bounce {
            Some((b, n, since)) if *b == back && now.duration_since(*since) < Duration::from_secs(10) => (n + 1, *since),
            _ => (1, now),
        };
        self.bounce = Some((back.clone(), n, since));
        (if n > 2 { Go::Close } else { Go::Back(back) }, open)
    }

    /// A page for the browser, or None: one every 3 s at most per window and the same page once per 30 s (a page's script
    /// opens windows and changes its address without a click; wry does not say which came from one), and a URL carrying a
    /// code or a token (an OAuth callback's) as its site's root alone.
    fn open(&mut self, url: &tauri::Url, now: Instant) -> Option<String> {
        let secret = |s: Option<&str>| s.unwrap_or_default().split('&').any(|kv| {
            let k = kv.split('=').next().unwrap_or_default().to_ascii_lowercase();
            k.contains("code") || k.contains("token")
        });
        let target = if secret(url.query()) || secret(url.fragment()) { format!("{}://{}/", url.scheme(), url.host_str().unwrap_or_default()) } else { url.to_string() };
        let ago = |t: &Instant| now.duration_since(*t);
        if self.sent.as_ref().is_some_and(|(s, t)| ago(t) < Duration::from_secs(3) || (*s == target && ago(t) < Duration::from_secs(30))) {
            return None;
        }
        self.sent = Some((target.clone(), now));
        Some(target)
    }
}

/// A console or sign-in window's page load, its main frame's (on_navigation sees the frames inside a page too, a captcha's or
/// a payment form's, without telling them apart, so it keeps them to https alone): Nav::load decides, this does it, off
/// WebKit's own page-load call.
#[inline(never)]
fn console_page(w: tauri::WebviewWindow, c: &Console, visible: bool, nav: &Mutex<Nav>, url: &tauri::Url, finished: bool) {
    // a hidden reading sent to a sign-in (its sign-in host, where console.js does not run, or a common one): signed out
    if hidden_sign_in(c, url, visible, finished) && write_reading(&share_dir(), c.name, "signed_out", serde_json::Value::Null).is_ok() {
        tell(w.app_handle(), c.name, "signed_out");
    }
    let (go, open) = nav.lock().unwrap().load(c, url, finished, visible, Instant::now());
    if go == Go::Stay {
        return;
    }
    eprintln!("tazuna desktop: {} left its pages for {}: {}", w.label(), url.host_str().unwrap_or_default(), if go == Go::Close { "closed" } else { "back" });
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(u) = open {
            let _ = open_link(u);
        }
        let _ = match go {
            Go::Back(u) => w.navigate(u),
            _ => w.destroy(),
        };
    });
}

/// A hidden reading's finished page on a sign-in (the provider's sign-in hosts or SIGN_IN's, not its own sites): signed out.
fn hidden_sign_in(c: &Console, url: &tauri::Url, visible: bool, finished: bool) -> bool {
    !visible && finished && url.scheme() == "https" && !on_site(c.sites, url.as_str()) && nav_ok(c, url.as_str())
}

/// A window a console or sign-in page opens: a sign-in on nav_ok's list gets a window of its own, under the same rules (so a
/// sign-in's own step may open one: Internet Identity's Google or Apple); any other https page opens in the browser
/// (Nav::open); a hidden reading opens nothing.
#[inline(never)]
fn popup(app: &AppHandle, c: &'static Console, visible: bool, nav: &Mutex<Nav>, url: tauri::Url, features: tauri::webview::NewWindowFeatures) -> tauri::webview::NewWindowResponse<tauri::Wry> {
    static N: AtomicU64 = AtomicU64::new(0);
    if !visible || url.scheme() != "https" || !nav_ok(c, url.as_str()) {
        let open = if visible && url.scheme() == "https" { nav.lock().unwrap().open(&url, Instant::now()) } else { None };
        if let Some(u) = open {
            tauri::async_runtime::spawn_blocking(move || open_link(u));
        }
        return tauri::webview::NewWindowResponse::Deny;
    }
    let label = format!("popup-{}-{}", slug(c.name), N.fetch_add(1, Ordering::SeqCst));
    let b = tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::External("about:blank".parse().expect("about:blank")))
        .window_features(features)
        .title(format!("{} sign-in — tazuna", c.name));
    match guard(b, app, c, true).build() {
        Ok(window) => tauri::webview::NewWindowResponse::Create { window },
        Err(_) => tauri::webview::NewWindowResponse::Deny,
    }
}

/// "Sign in…" (Settings › Providers): the provider's console in a window of its own, learning (shapes only; what it found
/// in the window's title) or reading. One already open comes to the front.
#[tauri::command]
async fn console_open(app: AppHandle, provider: String, learn: bool) -> Result<(), String> {
    let c = console_of(&provider).ok_or_else(|| format!("no console reader for {provider}"))?;
    if let Some(w) = app.get_webview_window(&label_of(c.name)) {
        return w.set_focus().map_err(|e| e.to_string());
    }
    console_window(&app, c, if learn { "learn" } else { "read" }, c.start, true).map(|_| ())
}

async fn pause(ms: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(std::time::Duration::from_millis(ms))).await;
}

/// "Forget sign-in": the window closed, its store deleted (its cookies, its sign-in), its reading with it and the lines of
/// text it learned (forget_texts). The learn file's shapes stay: field names and types only.
#[tauri::command]
async fn console_forget(app: AppHandle, consoles: State<'_, Consoles>, provider: String) -> Result<(), String> {
    let c = console_of(&provider).ok_or_else(|| format!("no console reader for {provider}"))?;
    for label in [label_of(c.name), format!("{}-read", label_of(c.name))] {
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.destroy();
        }
    }
    // a background reading ends first (it is told nothing: its window is gone; at most its 30 s)
    for _ in 0..130 {
        if !consoles.hidden.load(Ordering::SeqCst) {
            break;
        }
        pause(250).await;
    }
    // the webview lets go of its store a moment after its window: a few tries
    let mut last = Err(String::new());
    for _ in 0..4 {
        pause(400).await;
        #[cfg(target_os = "macos")]
        {
            own_stores()?;
            last = app.remove_data_store(store_id(c.name)).await.map_err(|e| e.to_string());
        }
        #[cfg(not(target_os = "macos"))]
        {
            last = match std::fs::remove_dir_all(console_store(&app, c)?) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            };
        }
        if last.is_ok() {
            break;
        }
    }
    match std::fs::remove_file(share_dir().join("console").join(format!("{}.json", slug(c.name)))) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
        _ => {}
    }
    {
        let _one = consoles.learning.lock().unwrap();
        forget_texts(&share_dir(), c.name)?;
    }
    last
}

/// The learn file without its lines of text (the page's own words, digits masked), its shapes kept; none: nothing to do.
fn forget_texts(root: &std::path::Path, provider: &str) -> Result<(), String> {
    let file = learn_file(root, provider);
    match read_json(&file) {
        Some(mut l) if l.get("texts").is_some() => {
            l.as_object_mut().map(|o| o.remove("texts"));
            write_atomic(&file, &l)
        }
        _ => Ok(()),
    }
}

/// Whether a provider's console window has its store (its sign-in): macOS 14's data store by its id, elsewhere its folder.
async fn has_store(app: &AppHandle, c: &Console) -> bool {
    #[cfg(target_os = "macos")]
    return own_stores().is_ok() && app.fetch_data_store_identifiers().await.is_ok_and(|ids| ids.contains(&store_id(c.name)));
    #[cfg(not(target_os = "macos"))]
    return console_store(app, c).is_ok_and(|d| d.exists());
}

/// A reading in a hidden window (D4: the window asks at most every 15 minutes while a provider is tracked by its console):
/// refresh_page's page, until a report or 30 s; no report in that time is "error" (a sign-in page says "signed_out": its own
/// script on the provider's sites, console_page on a sign-in host). Only where the provider has an extractor, a page to read
/// and its sign-in (the store), never beside an open console window or another reading. Says what it did: "read",
/// "signed_out", "error", or "skipped".
#[tauri::command]
async fn console_refresh(app: AppHandle, consoles: State<'_, Consoles>, provider: String) -> Result<String, String> {
    let c = console_of(&provider).ok_or_else(|| format!("no console reader for {provider}"))?;
    let learned = read_json(&learn_file(&share_dir(), c.name)).unwrap_or_default();
    let Some(page) = refresh_page(c, &learned, has_store(&app, c).await) else { return Ok("skipped".into()) };
    if app.get_webview_window(&label_of(c.name)).is_some() || consoles.hidden.swap(true, Ordering::SeqCst) {
        return Ok("skipped".into());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    *consoles.waiting.lock().unwrap() = Some((c.name.to_string(), tx));
    let got = match console_window(&app, c, "read", &page, false) {
        Ok(w) => {
            let got = tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(std::time::Duration::from_secs(30)).ok()).await.ok().flatten();
            let _ = w.destroy();
            Ok(got)
        }
        Err(e) => Err(e),
    };
    *consoles.waiting.lock().unwrap() = None;
    consoles.hidden.store(false, Ordering::SeqCst);
    let got = got?;
    if got.is_none() {
        write_reading(&share_dir(), c.name, "error", serde_json::Value::Null)?;
    }
    Ok(got.unwrap_or("error").into())
}

/// What the visits found, for Settings ("Found /usage", "Reads /subscription": learned_summary), and whether the window's
/// store (its sign-in) is there, for Forget: {page, fields, lines, at, store}, or null with neither.
#[tauri::command]
async fn console_learned(app: AppHandle, provider: String) -> Result<Option<serde_json::Value>, String> {
    let Some(c) = console_of(&provider) else { return Ok(None) };
    let store = has_store(&app, c).await;
    let learned = read_json(&learn_file(&share_dir(), c.name)).or_else(|| store.then(serde_json::Value::default));
    Ok(learned.map(|l| {
        let mut l = learned_summary(c, &l);
        l["store"] = serde_json::json!(store);
        l
    }))
}

/// Closing the main window ends every reply and terminal in it, and until 0.17 it did without a word (review 55). The page
/// says when something begins or ends to run (`busy`); while something does, a close (the window's button, ⌘W, ⌘Q, Quit in
/// the Dock, logging out) is asked about in the page first (`leaving`), which says what is to happen (`leave`).
/// `asked`: how often it was; `heard`: the last ask the page took.
#[derive(Default)]
struct Leaving {
    busy: AtomicBool,
    asked: AtomicU64,
    heard: AtomicU64,
}

/// How long the page has to take an ask. One that is gone or hangs cannot keep the window: it closes by itself then.
const HEARD: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether the window may go now; false: the page has been asked.
fn may_leave(app: &AppHandle) -> bool {
    let leaving = app.state::<Leaving>();
    let Some(w) = app.get_webview_window("main") else { return true };
    if !leaving.busy.load(Ordering::SeqCst) {
        return true;
    }
    let n = leaving.asked.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = app.emit_to("main", "leaving", n);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(HEARD);
        if app.state::<Leaving>().heard.load(Ordering::SeqCst) < n {
            let _ = w.destroy();
        }
    });
    false
}

/// Something runs in the window (a reply, a command in a terminal), or nothing does any more.
#[tauri::command]
fn busy(leaving: State<'_, Leaving>, on: bool) {
    leaving.busy.store(on, Ordering::SeqCst);
}

/// The page took the last ask: `close` says the window may go (the user said so, or all is done now); else it asks the user,
/// so the window comes to the front (⌘Q from a console window, or with this one minimized).
#[tauri::command]
fn leave(app: AppHandle, leaving: State<'_, Leaving>, close: bool) {
    leaving.heard.store(leaving.asked.load(Ordering::SeqCst), Ordering::SeqCst);
    let Some(w) = app.get_webview_window("main") else { return };
    if close {
        let _ = w.destroy();
    } else {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Quit in the Dock, logging out and shutting down end the app past its windows: AppKit asks the app's delegate first, where
/// it answers `applicationShouldTerminate:`, which Tauri's does not. Added to its class, the answer is `may_leave`'s.
#[cfg(target_os = "macos")]
fn ask_at_quit(app: &AppHandle) {
    use objc2::{class, ffi, msg_send, runtime::{AnyObject, Imp, Sel}, sel};
    static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
    extern "C-unwind" fn should(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
        // NSTerminateNow, NSTerminateCancel
        usize::from(APP.get().is_none_or(may_leave))
    }
    if APP.set(app.clone()).is_err() {
        return;
    }
    // SAFETY: on the main thread (Tauri's setup), with the method's own signature (`Q@:@`); the delegate is Tauri's, alive as
    // long as the app
    unsafe {
        let ns: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![ns, delegate];
        let Some(d) = delegate.as_ref() else { return };
        let imp: extern "C-unwind" fn(&'static AnyObject, Sel, *mut AnyObject) -> usize = should;
        ffi::class_addMethod(std::ptr::from_ref(d.class()).cast_mut(), sel!(applicationShouldTerminate:), std::mem::transmute::<_, Imp>(imp), c"Q@:@".as_ptr());
        // (AppKit notes what a delegate answers when it is set)
        let _: () = msg_send![ns, setDelegate: delegate];
    }
}

/// Tab goes to every button, as in tazuna for Windows and Linux: the Mac's web view stops at text fields only, unless told so
/// (its Safari keeps that as a setting), and most of the window was out of the keyboard's reach.
#[cfg(target_os = "macos")]
fn tab_to_buttons(app: &AppHandle) {
    use objc2::{msg_send, runtime::AnyObject};
    let Some(w) = app.get_webview_window("main") else { return };
    // SAFETY: on the main thread, with the window's own WKWebView; `tabFocusesLinks` is there from macOS 12.3, asked first
    let _ = w.with_webview(|w| unsafe {
        let view: *mut AnyObject = w.inner().cast();
        let config: *mut AnyObject = msg_send![view, configuration];
        let prefs: *mut AnyObject = msg_send![config, preferences];
        let has: bool = msg_send![prefs, respondsToSelector: objc2::sel!(setTabFocusesLinks:)];
        if has {
            let _: () = msg_send![prefs, setTabFocusesLinks: true];
        }
    });
}

/// A window gone: the main one takes the cores and the console windows with it (until the console reader, any window's end
/// stopped every core); a console window's end tells Settings, which shows what was learned.
#[inline(never)]
fn window_gone(w: &tauri::Window) {
    if w.label() == "main" {
        stop_all(&w.state::<Core>());
        w.state::<std::sync::Arc<pty::Ptys>>().kill_all();
        web::all_gone(w.app_handle());
        for (label, cw) in w.app_handle().webview_windows() {
            if label.starts_with("console-") || label.starts_with("popup-") {
                let _ = cw.destroy();
            }
        }
    } else if let Some(c) = CONSOLES.iter().find(|c| w.label().strip_suffix("-read").unwrap_or(w.label()) == label_of(c.name)) {
        let _ = w.app_handle().emit_to("main", "console-closed", c.name);
    }
}

/// The app's own page: tauri://localhost (on Windows http or https://tauri.localhost; elsewhere that is an ordinary host), or
/// a development build's dev server (devUrl). Not a panel's or a plugin's scheme.
fn local_page(url: &tauri::Url, dev: Option<&tauri::Url>) -> bool {
    let at = (url.scheme(), url.host_str().unwrap_or_default(), url.port());
    matches!(at, ("tauri", "localhost", None)) || (cfg!(windows) && matches!(at, ("http" | "https", "tauri.localhost", None)))
        || dev.is_some_and(|d| d.origin() == url.origin())
}

/// The one caller of every app command (main_only): the main window on the app's own page, calling from that page itself
/// (the request's Origin, where it carries one: Tauri's IPC requests do; not a panel's sandboxed frame, "null").
fn main_caller(label: &str, top: &tauri::Url, origin: Option<&str>, dev: Option<&tauri::Url>) -> bool {
    label == "main" && local_page(top, dev) && origin.is_none_or(|o| tauri::Url::parse(o).is_ok_and(|o| local_page(&o, dev)))
}

/// Every app command passes here first (the console plugin's `report` does not): only main_caller reaches one, whatever the
/// capabilities say. Tauri refuses a remote page's call by itself today (no app manifest: build.rs); this keeps a console
/// window, a sign-in popup, a frame or a main window showing some other site out if that changes.
#[inline(never)]
fn main_only(invoke: tauri::ipc::Invoke, commands: fn(tauri::ipc::Invoke) -> bool) -> bool {
    let w = invoke.message.webview_ref();
    let dev = if tauri::is_dev() { w.config().build.dev_url.as_ref() } else { None };
    let origin = invoke.message.headers().get("origin").map(|o| o.to_str().unwrap_or("null"));
    if w.url().is_ok_and(|u| main_caller(w.label(), &u, origin, dev)) {
        return commands(invoke);
    }
    eprintln!("tazuna desktop: {} refused to window {} ({})", invoke.message.command(), w.label(), origin.unwrap_or("no origin"));
    invoke.resolver.reject("not allowed from this window");
    true
}

/// The macOS menu bar: the system's own items (Hide, the Edit menu that copy and paste need) and tazuna's. tazuna's send a
/// `menu` event with their id; their shortcuts are the window's (docs/DESKTOP.md "Desktop habits").
#[cfg(target_os = "macos")]
fn menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem as P, Submenu};
    let item = |id: &str, text: &str, keys: &str| MenuItem::with_id(app, id, text, true, (!keys.is_empty()).then_some(keys));
    let sep = || P::separator(app);
    Menu::with_items(app, &[
        &Submenu::with_items(app, "tazuna", true, &[
            &P::about(app, None, None)?, &item("update", "Check for Updates…", "")?, &sep()?,
            &item("settings", "Settings…", "CmdOrCtrl+,")?, &sep()?, &P::services(app, None)?, &sep()?,
            // (Quit is tazuna's own: the system's ends the app before anything can be asked)
            &P::hide(app, None)?, &P::hide_others(app, None)?, &P::show_all(app, None)?, &sep()?, &item("quit", "Quit tazuna", "CmdOrCtrl+Q")?,
        ])?,
        &Submenu::with_items(app, "File", true, &[
            &item("new-chat", "New Chat", "CmdOrCtrl+N")?, &item("open-folder", "Open Folder…", "CmdOrCtrl+O")?, &sep()?,
            // ⌘W is the page's: the terminal's session, a page over the conversation, the conversation, then the window (App.tsx)
            &item("close", "Close", "CmdOrCtrl+W")?,
        ])?,
        &Submenu::with_items(app, "Edit", true, &[
            &P::undo(app, None)?, &P::redo(app, None)?, &sep()?,
            &P::cut(app, None)?, &P::copy(app, None)?, &P::paste(app, None)?, &P::select_all(app, None)?, &sep()?,
            // find in the conversation on screen (components/FindBar.tsx)
            &item("find", "Find…", "CmdOrCtrl+F")?,
        ])?,
        &Submenu::with_items(app, "View", true, &[
            &item("palette", "Command Palette", "CmdOrCtrl+K")?, &sep()?,
            &item("sidebar", "Sidebar", "CmdOrCtrl+B")?, &item("panel", "Work Panel", "CmdOrCtrl+Backslash")?,
            &item("terminal", "Terminal", "CmdOrCtrl+J")?, &item("browser", "Browser", "CmdOrCtrl+Shift+B")?, &item("review", "Review", "Ctrl+Shift+G")?, &item("usage", "Usage", "CmdOrCtrl+Shift+U")?, &sep()?,
            // (their keys are the page's: a keyboard's + is on another key in each country)
            &item("larger", "Larger Text", "")?, &item("smaller", "Smaller Text", "")?, &item("actual", "Actual Size", "")?, &sep()?,
            &item("theme", "Light or Dark", "CmdOrCtrl+Shift+L")?, &P::fullscreen(app, None)?,
        ])?,
        &Submenu::with_items(app, "Window", true, &[
            &P::minimize(app, None)?, &P::maximize(app, None)?, &sep()?,
            &item("next", "Next Conversation", "Ctrl+Tab")?, &item("previous", "Previous Conversation", "Ctrl+Shift+Tab")?,
        ])?,
        &Submenu::with_items(app, "Help", true, &[
            &item("shortcuts", "Keyboard Shortcuts", "CmdOrCtrl+/")?, &item("guide", "tazuna Guide", "")?, &item("changes", "What's New", "")?, &item("issue", "Report a Problem…", "")?,
        ])?,
    ])
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--automations-due") {
        std::process::exit(automations_due());
    }
    // the same for the phone host, which the system starts at login ("Reachable while tazuna is closed")
    if std::env::args().nth(1).as_deref() == Some("--phone-host") {
        std::process::exit(unseen(&["phone", "host", "--stay"]));
    }
    let commands: fn(tauri::ipc::Invoke) -> bool = tauri::generate_handler![start, unsaved, keep_unsaved, stop, send, op, trust, pick_folder, pick_files, image_data, web_image, read_file, sound_data, sound_secs, dictate, heard_data, open_file, open_local, open_cli, handed, paste_image, paste_clipboard_image, copied_files, copy_picture, save_picture, open_key_page, open_link, open_in, notify, ui_log, widgets_list, widgets_new, widgets_path, widgets_remove, widgets_restore, plugins_enable, plugins_code, plugins_export, plugins_import, plugins_import_file, hotkey, clock24, update_check, update_download, update_apply, cli_versions, cli_update, relaunch, busy, leave, interrupt, new_chat, set_profile, console_open, console_forget, console_refresh, console_learned, git_branch, pty::pty_open, pty::pty_write, pty::pty_resize, pty::pty_ack, pty::pty_interrupt, pty::pty_kill, web::browser];
    let app = tauri::Builder::default();
    // (a check's window is not in sight: it must not take the keyboard from who works there, whose keys ended up in its box)
    #[cfg(all(feature = "probe", target_os = "macos"))]
    let app = app.activate_ignoring_other_apps(false);
    app
        .register_uri_scheme_protocol("tzwidget", |ctx, req| {
            // the main window's alone (a panel's frame is inside it): a console page gets nothing
            if ctx.webview_label() != "main" {
                return tauri::http::Response::builder().status(403).body(Vec::new()).unwrap_or_default();
            }
            let path = req.uri().path().to_string();
            let p = path.trim_matches('/');
            // a plugin's code for its dry run is JavaScript; the dry-run page may load it from this scheme; panels may not
            let (status, body, kind, csp) = if p.starts_with("__dryrun-code/") {
                let (st, b) = dry_run_code(&path);
                (st, b, "text/javascript; charset=utf-8", "default-src 'none'".into())
            } else if p.starts_with("__dryrun/") {
                let (st, b) = widget_page(&path);
                (st, b, "text/html; charset=utf-8", dry_run_csp(p.trim_start_matches("__dryrun/")))
            } else {
                let (st, b) = widget_page(&path);
                (st, b, "text/html; charset=utf-8", "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:".into())
            };
            tauri::http::Response::builder().status(status).header("Content-Type", kind).header("Content-Security-Policy", csp)
                .body(body.into_bytes()).unwrap_or_default()
        })
        .register_uri_scheme_protocol("tzplugin", |ctx, req| {
            let (status, body) = if ctx.webview_label() == "main" { plugin_code(req.uri().path()) } else { (403, String::new()) };
            tauri::http::Response::builder().status(status)
                .header("Content-Type", "text/javascript; charset=utf-8")
                // the window imports it from its own origin
                .header("Access-Control-Allow-Origin", "*")
                .header("Cache-Control", "no-store")
                .body(body.into_bytes()).unwrap_or_default()
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri::plugin::Builder::<tauri::Wry, ()>::new("console").invoke_handler(tauri::generate_handler![report]).build())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            {
                let handle = app.handle().clone();
                app.set_menu(menu(&handle)?)?;
                ask_at_quit(&handle);
                tab_to_buttons(&handle);
                app.on_menu_event(|app, e| {
                    if e.id().0 == "quit" {
                        if may_leave(app) {
                            app.exit(0);
                        }
                        return;
                    }
                    // ⌘W is the focused window's: a console reader's or a sign-in popup closes itself, the main window's
                    // page decides
                    if e.id().0 == "close" {
                        match app.webview_windows().into_values().find(|w| w.is_focused().unwrap_or(false)) {
                            Some(w) if w.label() != "main" => { let _ = w.close(); }
                            // (with the keyboard in the browser's page it is that tab's)
                            Some(_) => { let _ = app.emit_to("main", "menu", if web::has_keyboard() { "close-page" } else { "close" }); }
                            None => {}
                        }
                        return;
                    }
                    let _ = app.emit("menu", e.id().0.clone());
                });
            }
            #[cfg(target_os = "linux")]
            with_microphone(app.handle());
            #[cfg(feature = "probe")]
            probe::start(app);
            let _ = app;
            Ok(())
        })
        .manage(Core::default())
        .manage(Downloaded::default())
        .manage(Consoles::default())
        .manage(Leaving::default())
        .manage(web::Web::default())
        .manage(std::sync::Arc::new(pty::Ptys::default()))
        // the page loading again (Settings' safe mode, WebKit bringing back a crashed page, a development reload) can reach
        // none of the old page's terminals and conversations: they end. A conversation's process went on without a window,
        // its reply too, until tazuna was closed (review 36)
        .on_page_load(|w, p| {
            if w.label() == "main" && p.event() == tauri::webview::PageLoadEvent::Started {
                w.state::<std::sync::Arc<pty::Ptys>>().kill_all();
                web::all_gone(w.app_handle());
                // taken now, before the new page starts its own; waited for off this thread, which draws the window
                let old = take_all(&w.state::<Core>());
                std::thread::spawn(move || quit_all(old));
            }
        })
        .on_permission_request(|w, what| permitted(w.label(), &what))
        .invoke_handler(move |invoke| main_only(invoke, commands))
        .on_window_event(|w, e| match e {
            tauri::WindowEvent::CloseRequested { api, .. } if w.label() == "main" => {
                if !may_leave(w.app_handle()) {
                    api.prevent_close();
                }
            }
            tauri::WindowEvent::Destroyed => window_gone(w),
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("tazuna desktop failed to start")
        // the terminal's shells end with the app, however it quits (⌘Q may not destroy the window first)
        .run(|app, e| {
            if let tauri::RunEvent::Exit = e {
                app.state::<std::sync::Arc<pty::Ptys>>().kill_all();
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_microphone_is_for_the_main_window_alone() {
        use tauri::webview::{PermissionKind as Kind, PermissionResponse as Said};
        let may = |window: &str, what: Kind| matches!(super::permitted(window, &what), Said::Allow);
        assert!(may("main", Kind::Microphone));
        assert!(!may("main", Kind::Camera) && !may("main", Kind::Geolocation), "nothing else, not even here");
        assert!(["console-openrouter", "browser-1", "main2", ""].iter().all(|w| !may(w, Kind::Microphone)), "no provider's page");
    }

    #[test]
    fn what_was_said_lies_where_this_user_alone_reads_it() {
        let folder = format!("tz-voice-{}", std::process::id());
        let (a, b) = (super::private_file(&folder, "said", "wav", b"RIFF1").unwrap(), super::private_file(&folder, "said", "wav", b"RIFF2").unwrap());
        assert!(a != b && a.ends_with(".wav") && std::fs::read(&a).unwrap() == b"RIFF1" && std::fs::read(&b).unwrap() == b"RIFF2", "{a} {b}");
        let dir = std::env::temp_dir().join(&folder);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&dir).unwrap().permissions()) & 0o777, 0o700);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The names the core gives them (src/hear.rs `a_recording_is_kept_by_what_was_told_of_it`).
    #[test]
    fn a_recording_is_found_by_what_was_told_of_it() {
        assert_eq!(super::heard_name("abc"), "e71fa2190541574b.wav");
        assert_eq!(super::heard_name("Heard by A through B, $0.007. é"), super::heard_name(" Heard by A through B, $0.007. é\n"));
    }

    #[test]
    fn a_card_plays_what_was_made_and_nothing_beside_it() {
        let share = std::env::temp_dir().join(format!("tz-made-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&share);
        std::fs::create_dir_all(share.join("made/chat")).unwrap();
        for f in ["made/chat/a line.mp3", "secret.mp3"] { std::fs::write(share.join(f), "x").unwrap(); }
        let at = |p: &str| super::made_file(&share.join(p).to_string_lossy(), &share);
        assert!(at("made/chat/a line.mp3").unwrap().unwrap().ends_with("a line.mp3"));
        assert_eq!(at("made/chat/gone.mp3").unwrap().unwrap_err(), "it is not here any more");
        assert_eq!(at("made/../secret.mp3").unwrap().unwrap_err(), "the file is outside tazuna's folder");
        assert!(at("secret.mp3").is_none() && super::made_file("made/chat/a line.mp3", &share).is_none() && super::made_file("", &share).is_none());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(share.join("secret.mp3"), share.join("made/chat/link.mp3")).unwrap();
            assert!(at("made/chat/link.mp3").unwrap().is_err());
        }
        std::fs::remove_dir_all(&share).unwrap();
    }

    #[test]
    fn a_sound_is_found_where_the_answer_says_it_is() {
        let base = std::env::temp_dir().join(format!("tz-heard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for d in ["project/out", "added", "else"] { std::fs::create_dir_all(base.join(d)).unwrap(); }
        for f in ["project/out/a.wav", "added/b.wav", "else/c.wav"] { std::fs::write(base.join(f), f).unwrap(); }
        let at = |p: &str| base.join(p).to_string_lossy().into_owned();
        let get = |p: &str, cwd: bool| super::sound_file(p, cwd.then(|| at("project")), Some(vec![at("added")])).map(|f| std::fs::read_to_string(f).unwrap());
        for (path, is) in [("out/a.wav".to_string(), "project/out/a.wav"), ("./out/a.wav".into(), "project/out/a.wav"), (at("project/out/a.wav"), "project/out/a.wav"), ("b.wav".into(), "added/b.wav"), (at("else/c.wav"), "else/c.wav"), ("../else/c.wav".into(), "else/c.wav")] {
            assert_eq!(get(&path, true).as_deref(), Ok(is), "{path}");
        }
        // a chat without a folder: only by its whole path
        assert_eq!(get(&at("else/c.wav"), false).as_deref(), Ok("else/c.wav"));
        assert_eq!(super::sound_file("out/a.wav", None, None).unwrap_err(), "a relative path needs its folder");
        for path in ["gone.wav", "//server/share/a.wav", "\\\\server\\a.wav"] { assert!(get(path, true).is_err(), "{path}"); }
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_sound_too_long_to_unpack_is_for_another_program() {
        use super::long_sound;
        // 44.1 kHz, two channels, 16 bits, and how many samples it says it has
        let flac = |rate: u64, all: u64| { let mut b = b"fLaC\0\0\0\x22".to_vec(); b.extend([0; 10]); b.extend((rate << 44 | 1 << 41 | 15 << 36 | all).to_be_bytes()); b.extend([0; 16]); b };
        for (b, is) in [(flac(44100, 44100 * 200), false), (flac(44100, 44100 * 901), true), (flac(44100, (1 << 36) - 1), true), (flac(44100, 0), true), (flac(0, 9), true), (b"fLaC\0".to_vec(), true)] { assert_eq!(long_sound("flac", &b), is, "{b:?}"); }
        let much = vec![0; (20 << 20) + 1];
        for (kind, is) in [("mp3", true), ("ogg", true), ("m4a", true), ("flac", true), ("wav", false), ("aiff", false)] { assert_eq!(long_sound(kind, &much), is, "{kind}"); }
        assert!(!long_sound("mp3", &much[1..]) && !long_sound("mp3", b""));
        // (its bytes say what it is, not its ending)
        assert!(long_sound("wav", &flac(44100, 0)));
    }

    /// A plugin enabled before the longer print stays on, under the new one; a changed one, one that is gone and one with
    /// today's print stay as they are.
    #[test]
    fn an_earlier_yes_moves_over() {
        let root = std::env::temp_dir().join(format!("tazuna-prints-{}", std::process::id()));
        for (id, code) in [("same", "a"), ("changed", "b"), ("today", "c")] {
            std::fs::create_dir_all(root.join(id)).unwrap();
            std::fs::write(root.join(id).join("plugin.js"), code).unwrap();
        }
        let before = serde_json::json!({"same": super::old_print(b"a"), "changed": super::old_print(b"was"), "today": super::code_print(b"c"),
            "gone": super::old_print(b"a"), "../same": super::old_print(b"a")});
        let mut a = before.as_object().unwrap().clone();
        assert!(super::moved_over(&root, &mut a));
        assert_eq!(super::code_print(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(a["same"], serde_json::json!(super::code_print(b"a")));
        for id in ["changed", "today", "gone", "../same"] {
            assert_eq!(a[id], before[id], "{id}");
        }
        assert!(!super::moved_over(&root, &mut a), "once");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A picture on the web: one by its bytes, whatever its name or type; a page, an error, a huge one and another scheme are
    /// refused in words; nothing but tazuna's name goes along.
    #[test]
    fn a_web_picture_is_one() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", server.local_addr().unwrap());
        let asked = std::thread::spawn(move || (0..7).map(|_| {
            let (mut s, _) = server.accept().unwrap();
            let mut b = [0u8; 4096];
            let n = s.read(&mut b).unwrap();
            let asked = String::from_utf8_lossy(&b[..n]).to_string();
            let (status, kind, body): (&str, &str, Vec<u8>) = match asked.split(' ').nth(1).unwrap() {
                "/a" => ("200 OK", "text/plain", b"\x89PNG\r\n\x1a\nrest".to_vec()),
                "/b" => ("200 OK", "image/svg+xml; charset=utf-8", b"<svg/>".to_vec()),
                "/page.png" => ("200 OK", "text/html", b"<html>sign in</html>".to_vec()),
                "/big" => ("200 OK", "image/png", vec![0x89; (8 << 20) + 1]),
                "/away" => ("302 Found\r\nLocation: /a", "text/plain", vec![]),
                _ => ("404 Not Found", "text/plain", vec![]),
            };
            let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
            let _ = s.write_all(&body);
            asked.to_lowercase()
        }).collect::<Vec<_>>());
        let get = |u: &str| tauri::async_runtime::block_on(super::web_image(u.to_string()));
        assert!(get(&format!("{at}/a")).unwrap().starts_with("data:image/png;base64,iVBORw0KGgpyZXN0"));
        assert_eq!(get(&format!("{at}/b")).unwrap(), "data:image/svg+xml;base64,PHN2Zy8+");
        assert_eq!(get(&format!("{at}/page.png")).unwrap_err(), "there is no picture at that address");
        assert_eq!(get(&format!("{at}/big")).unwrap_err(), "larger than 8 MB");
        assert_eq!(get(&format!("{at}/none")).unwrap_err(), "the site answered with an error (404)");
        assert!(get(&format!("{at}/away")).unwrap().starts_with("data:image/png"));
        for sent in asked.join().unwrap() {
            assert!(sent.contains("user-agent: tazuna/") && !sent.contains("cookie") && !sent.contains("referer"), "{sent}");
        }
        for u in ["file:///etc/hosts", "ftp://x/y.png", "javascript:1", ""] { assert_eq!(get(u).unwrap_err(), "not a web address"); }
        assert_eq!(get("http://127.0.0.1:1/x.png").unwrap_err(), "the site could not be reached");
    }

    /// A picture's path as an answer writes it: from the folder, whole, or from the home folder.
    #[test]
    fn a_picture_by_its_path() {
        let dir = std::env::temp_dir().join(format!("tz-picture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a b.png"), b"x").unwrap();
        let get = |p: &str, cwd: Option<&str>| tauri::async_runtime::block_on(super::image_data(p.to_string(), cwd.map(String::from)));
        let here = dir.to_str().unwrap();
        assert_eq!(get("a b.png", Some(here)).unwrap(), "data:image/png;base64,eA==");
        assert_eq!(get(&format!("{here}/a b.png"), None).unwrap(), "data:image/png;base64,eA==");
        assert!(get("a b.png", None).is_err() && get("a.txt", Some(here)).is_err());
        let none = get("~/no-such-folder-of-tazuna/x.png", Some(here)).unwrap_err();
        assert!(none.contains("os error"), "{none}"); // (looked for at home, not in a folder named ~)
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_window_can_request_completions() {
        assert!(super::is_window_op(&serde_json::json!({"op": "complete"})));
        assert!(!super::is_window_op(&serde_json::json!({"type": "complete", "op": "complete"})));
    }

    /// Every request the window's code sends (lib/tazuna.ts) passes: a missing one was refused without a word, and its
    /// feature looked stuck (the `@` menu until 0.1.112; a subagent's Watch, "Reading what it has done so far…" for good,
    /// and its Stop until 0.1.117).
    #[test]
    fn every_op_the_window_sends_passes() {
        let ts = include_str!("../../src/lib/tazuna.ts");
        // every way tazuna.ts writes one: in `msg: { op: "…"`, and in an object handed to `done` or `answered` (the test saw
        // the first alone, and `pin` was refused by the bridge from its first day; review 36)
        let ops: Vec<&str> = ts.match_indices("{ op: \"").map(|(i, m)| &ts[i + m.len()..]).map(|r| &r[..r.find('"').unwrap()]).collect();
        assert!(ops.len() > 20 && ["pin", "move", "settings"].iter().all(|o| ops.contains(o)), "{ops:?}");
        for op in ops {
            assert!(super::is_window_op(&serde_json::json!({"op": op})), "the window sends {op:?} and the bridge refuses it");
        }
    }

    /// "Open in CLI": the conversation by its id with its mode, a new one with the model picked for it; words that would mean
    /// something to a shell never go.
    #[test]
    fn the_terminal_gets_the_conversation_and_its_mode() {
        use serde_json::json;
        let args = |id: Option<&str>, v: serde_json::Value| super::cli_args(id, &v).map(|a| a.join(" "));
        assert_eq!(args(Some("own-12-ab"), json!({"mode": "plan", "model": "x", "effort": "high"})).unwrap(), "--resume own-12-ab --mode plan");
        assert_eq!(args(Some("5f-1"), json!({"mode": "full"})).unwrap(), "--resume 5f-1 --mode auto");
        assert_eq!(args(Some("5f-1"), json!({"mode": "review"})).unwrap(), "--resume 5f-1 --mode ask");
        assert_eq!(args(Some("5f-1"), json!(null)).unwrap(), "--resume 5f-1");
        assert_eq!(args(None, json!({"mode": "ask", "model": "claude-opus-5-5", "effort": "high", "url": null})).unwrap(), "--model claude-opus-5-5 --effort high --mode ask");
        assert_eq!(args(None, json!({"model": "a/b:free", "effort": "", "url": "https://x.example/v1", "key_env": "X_KEY"})).unwrap(), "--provider https://x.example/v1 --key-env X_KEY --model a/b:free");
        // a route the terminal cannot be given: its own start, never that model somewhere else
        assert_eq!(args(None, json!({"model": "m", "url": "http://127.0.0.1:9/v1", "key_env": "server:1"})).unwrap(), "");
        for bad in ["m; rm -rf x", "$(x)", "--run", "a b", "a&b", "%x%"] {
            assert_eq!(args(None, json!({"model": bad, "mode": bad})).unwrap(), "", "{bad}");
            assert!(args(Some(bad), json!(null)).is_err(), "{bad}");
        }
    }

    /// What iTerm and `sh` make of the line: run here with a stand-in for tazuna in a folder with quotes in its name.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_line_for_the_terminal_runs_in_its_folder() {
        let dir = std::env::temp_dir().join(format!("tazuna \"cli\" it's {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("say");
        std::fs::write(&bin, "#!/bin/sh\npwd -P\necho \"$@\"\n").unwrap();
        std::process::Command::new("chmod").arg("+x").arg(&bin).status().unwrap();
        let line = super::sh_line(&dir.to_string_lossy(), &bin.to_string_lossy(), &["--resume".into(), "c-1".into()]);
        let want = format!("{}\n--resume c-1\n", dir.canonicalize().unwrap().display());
        let ran = |c: &mut std::process::Command| String::from_utf8_lossy(&c.output().unwrap().stdout).into_owned();
        assert_eq!(ran(std::process::Command::new("/bin/sh").args(["-c", &line])), want);
        // the command as AppleScript hands it to iTerm, split into words by a shell as iTerm splits it
        let script = super::iterm_script(&line);
        let command = script.split("command \"").nth(1).unwrap().rsplit_once("\"\nend tell").unwrap().0.replace("\\\"", "\"").replace("\\\\", "\\");
        assert_eq!(ran(std::process::Command::new("/bin/sh").args(["-c", &command])), want);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_conversation_handed_over_is_taken_once_and_only_fresh() {
        let dir = std::env::temp_dir().join(format!("tazuna-handed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, now) = (dir.join("open.json"), 1_000_000_000);
        let put = |at: u64, d: &std::path::Path| std::fs::write(&file, serde_json::json!({"at": at, "id": "c-1", "dir": d}).to_string()).unwrap();
        put(now - 3_000, &dir);
        assert_eq!(super::take_handed(&file, now).unwrap()["id"], "c-1");
        assert!(super::take_handed(&file, now).is_none() && !file.exists(), "once");
        put(now - 600_000, &dir);
        assert!(super::take_handed(&file, now).is_none() && !file.exists(), "an old one goes unopened");
        put(now, &dir.join("gone"));
        assert!(super::take_handed(&file, now).is_none());
        std::fs::write(&file, "{").unwrap();
        assert!(super::take_handed(&file, now).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The window's saved picks (lib/startPick.ts) as the core gets them: a provider's model whole, Claude's without a URL, an
    /// effort alone; half a provider's pick never goes on as Claude's.
    #[test]
    fn a_saved_pick_goes_to_the_core_with_its_effort() {
        use serde_json::json;
        let claude = super::saved_pick(&json!({"model": "claude-opus-5-6", "url": null, "key_env": null, "effort": "xhigh"})).unwrap();
        assert_eq!((&claude["op"], &claude["restore"], &claude["model"], &claude["effort"]), (&json!("model"), &json!(true), &json!("claude-opus-5-6"), &json!("xhigh")));
        assert!(claude["url"].is_null());
        assert_eq!(super::saved_pick(&json!({"effort": "xhigh"})).unwrap()["effort"], "xhigh");
        // a pick saved before efforts were
        assert!(super::saved_pick(&json!({"model": "glm-5", "url": "https://api.z.ai/api/paas/v4", "key_env": "ZAI_API_KEY"})).unwrap()["effort"].is_null());
        for bad in [json!({}), json!(null), json!({"model": "glm-5", "url": "https://api.z.ai/api/paas/v4"}), json!({"model": "glm-5", "key_env": "ZAI_API_KEY"}), json!({"url": "https://api.z.ai/api/paas/v4", "key_env": "ZAI_API_KEY", "effort": "high"})] {
            assert!(super::saved_pick(&bad).is_none(), "{bad}");
        }
    }

    /// "Open in" takes an existing folder given whole and an app of its own list, nothing else.
    #[test]
    fn open_in_takes_only_a_folder_and_an_app_it_knows() {
        // whatever this machine has (a Linux box without xdg-open lists no "files"), only from the list
        let apps = super::open_in(None, None).unwrap();
        assert!(apps.iter().all(|a| ["files", "terminal", "vscode", "cursor", "zed", "windsurf"].contains(&a.as_str())), "{apps:?}");
        let here = std::env::temp_dir().to_string_lossy().into_owned();
        assert!(super::open_in(Some(here.clone()), Some("sh".into())).is_err());
        assert!(super::open_in(Some(here), Some("vscode; rm -rf ~".into())).is_err());
        assert!(super::open_in(Some("relative/dir".into()), Some("files".into())).is_err());
        assert!(super::open_in(Some("/no/such/folder".into()), Some("files".into())).is_err());
        // a macOS package is a folder `open` launches, not a project
        #[cfg(target_os = "macos")]
        {
            let pkg = std::env::temp_dir().join("tz-open-in-test.app");
            std::fs::create_dir_all(&pkg).unwrap();
            let r = super::open_in(Some(pkg.to_string_lossy().into_owned()), Some("files".into()));
            let _ = std::fs::remove_dir(&pkg);
            assert!(r.is_err(), "{r:?}");
        }
        // the PATH it gives has no relative entry
        if let Some(p) = super::absolute_path_var() {
            assert!(std::env::split_paths(&p).all(|d| d.is_absolute()), "{p:?}");
        }
        // never a bare name, which the project's folder could shadow
        for a in &apps {
            let (program, _) = super::open_in_command(a).unwrap();
            assert!(std::path::Path::new(&program).is_absolute(), "{a}: {program}");
        }
    }

    /// A link opens a page, PDF or picture that exists, by its absolute path or in the project, and nothing else: not a
    /// script, a folder, a missing file, a relative path without a project, or a link named .html that leads to a script.
    #[test]
    fn a_link_opens_only_a_page_pdf_or_picture() {
        let root = std::env::temp_dir().join(format!("tazuna-open-local-{}", std::process::id()));
        std::fs::create_dir_all(root.join("out.html")).unwrap();
        for f in ["preview.html", "Chart.PNG", "run.command", "notes.md"] {
            std::fs::write(root.join(f), "x").unwrap();
        }
        let at = |f: &str| root.join(f).to_string_lossy().into_owned();
        let here = Some(root.to_string_lossy().into_owned());
        let ok = |p: &str, cwd: Option<String>| super::viewable_file(p, cwd, None);
        assert!(ok(&at("preview.html"), None).is_ok());
        assert!(ok("Chart.PNG", here.clone()).is_ok());
        assert!(ok("preview.html", None).is_err(), "a relative path needs a project");
        assert!(ok("../preview.html", here.clone()).is_err(), "outside the project");
        for bad in ["run.command", "notes.md", "out.html", "missing.html"] {
            assert!(ok(&at(bad), None).is_err(), "{bad}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("run.command"), root.join("trap.html")).unwrap();
            assert!(ok(&at("trap.html"), None).is_err(), "named .html, leads to a script");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A path on another computer is refused before it is asked for, however it is written; one of a project that is there
    /// itself is not.
    #[test]
    fn no_path_in_an_answer_asks_another_computer() {
        let ok = |p: &str, roots: &[&str]| super::on_this_computer(p, &roots.iter().map(|r| r.to_string()).collect::<Vec<_>>()).is_ok();
        for bad in [r"\\host\share\a.png", "//host/share/a.png", r"\/host\a.png", r"/\host/a.png", r"\\?\UNC\host\share\a.png", r"\??\UNC\host\a.png", r"\\.\pipe\x", "//wsl$/Ubuntu/../../host/a.png"] {
            assert!(!ok(bad, &["C:\\proj"]), "{bad}");
            assert!(tauri::async_runtime::block_on(super::image_data(bad.into(), Some("/p".into()))).unwrap_err().contains("another computer"), "{bad}");
            assert!(super::viewable_file(bad, None, None).unwrap_err().contains("another computer") && super::resolve_project_file(bad, Some("/p".into()), None).unwrap_err().contains("another computer"), "{bad}");
        }
        for good in ["/tmp/a.png", r"C:\proj\a.png", "a/b.png", r"\\?\C:\proj\a.png", "~/a.png", r"\proj\a.png"] {
            assert!(ok(good, &[]), "{good}");
        }
        assert!(ok(r"\\WSL$\Ubuntu\home\me\proj\a.png", &[r"\\wsl$\Ubuntu\home\me\proj\"]) && !ok("//wsl$/Ubuntu/home/me/proj2/a.png", &[r"\\wsl$\Ubuntu\home\me\proj"]) && !ok("//wsl$/p/../../host/a.png", &["//wsl$/p"]));
    }

    /// The header's branch: from the nearest .git up the folders, a worktree's .git file followed, none when detached, none
    /// outside a repository or for a relative path.
    #[test]
    fn the_branch_is_read_from_the_nearest_git_folder() {
        let root = std::env::temp_dir().join(format!("tazuna-branch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("repo/.git")).unwrap();
        std::fs::create_dir_all(root.join("repo/src/deep")).unwrap();
        std::fs::create_dir_all(root.join("wt")).unwrap();
        std::fs::create_dir_all(root.join("gitdirs/wt")).unwrap();
        std::fs::create_dir_all(root.join("plain")).unwrap();
        let s = |p: &std::path::Path| p.to_string_lossy().into_owned();
        std::fs::write(root.join("repo/.git/HEAD"), "ref: refs/heads/fix/cart-total\n").unwrap();
        std::fs::write(root.join("wt/.git"), format!("gitdir: {}\n", s(&root.join("gitdirs/wt")))).unwrap();
        std::fs::write(root.join("gitdirs/wt/HEAD"), "ref: refs/heads/tazuna/one\n").unwrap();
        assert_eq!(super::branch_of(&s(&root.join("repo"))).as_deref(), Some("fix/cart-total"));
        assert_eq!(super::branch_of(&s(&root.join("repo/src/deep"))).as_deref(), Some("fix/cart-total"));
        assert_eq!(super::branch_of(&s(&root.join("wt"))).as_deref(), Some("tazuna/one"));
        std::fs::write(root.join("repo/.git/HEAD"), "3f1c2a9d0b7e6f5a4c3b2a1908f7e6d5c4b3a291\n").unwrap();
        assert_eq!(super::branch_of(&s(&root.join("repo"))), None, "detached");
        assert_eq!(super::branch_of("relative/repo"), None);
        // a worktree whose .git names its git folder relatively, and a link into a repository's subfolder
        std::fs::create_dir_all(root.join("repo/.git/worktrees/rel")).unwrap();
        std::fs::create_dir_all(root.join("rel")).unwrap();
        std::fs::write(root.join("rel/.git"), "gitdir: ../repo/.git/worktrees/rel\n").unwrap();
        std::fs::write(root.join("repo/.git/worktrees/rel/HEAD"), "ref: refs/heads/feature/rel\n").unwrap();
        assert_eq!(super::branch_of(&s(&root.join("rel"))).as_deref(), Some("feature/rel"));
        std::fs::write(root.join("repo/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("repo/src/deep"), root.join("link")).unwrap();
            assert_eq!(super::branch_of(&s(&root.join("link"))).as_deref(), Some("main"));
        }
        // a reftable repository (where this machine's git makes one): its HEAD's placeholder is never the branch
        let rt = root.join("reftable");
        let made = std::process::Command::new("git").args(["init", "-q", "--ref-format=reftable", "-b", "trunk"]).arg(&rt).status().is_ok_and(|s| s.success());
        if made {
            assert_eq!(std::fs::read_to_string(rt.join(".git/HEAD")).unwrap().trim(), "ref: refs/heads/.invalid");
            assert_eq!(super::branch_of(&s(&rt)).as_deref(), Some("trunk"));
        }
        // (a temp folder may sit inside a repository on some machines: only check where it does not)
        if super::branch_of(&s(&root)).is_none() {
            assert_eq!(super::branch_of(&s(&root.join("plain"))), None);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_window_can_retry_a_model_list_but_cannot_signal_completion() {
        assert!(super::is_window_op(&serde_json::json!({"op": "refresh_model_list", "provider": "Mortera"})));
        assert!(!super::is_window_op(&serde_json::json!({"type": "tazuna_list_finished", "op": "refresh_model_list"})));
        assert!(!super::is_window_op(&serde_json::json!({"op": "tazuna_list_finished"})));
    }

    #[test]
    #[cfg(unix)]
    fn a_core_that_does_not_quit_is_ended_after_three_seconds() {
        use std::process::{Command, Stdio};
        // reads nothing, quits on nothing: a core busy in a long model call
        let mut child = Command::new("sleep").arg("60").stdin(Stdio::piped()).spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let t = std::time::Instant::now();
        super::quit_core(child, stdin);
        assert!(t.elapsed() < std::time::Duration::from_secs(5), "{:?}", t.elapsed());
    }

    #[test]
    fn pasted_image_bytes_can_arrive_as_raw_or_json() {
        use tauri::ipc::InvokeBody::{Json, Raw};

        let png_signature = [137, 80, 78, 71, 13, 10, 26, 10];
        for body in [Raw(png_signature.to_vec()), Json(serde_json::json!(png_signature))] {
            assert_eq!(super::paste_bytes(&body).unwrap().as_ref(), &png_signature);
        }
        assert_eq!(super::paste_bytes(&Json(serde_json::json!([256]))).unwrap_err(), "no image in the paste");
        let empty = Json(serde_json::json!([]));
        assert_eq!(super::save_pasted_image(&super::paste_bytes(&empty).unwrap(), "png").unwrap_err(), "an image up to 20 MB");
    }

    #[test]
    fn a_removed_panel_comes_back_where_it_was() {
        let root = std::env::temp_dir().join(format!("tazuna-restore-{}", std::process::id()));
        std::fs::create_dir_all(root.join("clock")).unwrap();
        std::fs::write(root.join("clock/index.html"), "one").unwrap();
        let at = super::remove_in(&root, "clock", 7).unwrap();
        assert!(at == 7 && !root.join("clock").exists());
        super::restore_in(&root, "clock", at).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("clock/index.html")).unwrap(), "one");
        super::remove_in(&root, "clock", 7).unwrap();
        std::fs::create_dir_all(root.join("clock")).unwrap();
        assert_eq!(super::remove_in(&root, "clock", 7).unwrap(), 8, "two of a name in one second are both kept");
        std::fs::create_dir_all(root.join("clock")).unwrap();
        assert!(super::restore_in(&root, "clock", 7).unwrap_err().contains("again"), "never over another one");
        assert!(super::restore_in(&root, "../x", 7).is_err() && super::remove_in(&root, "../x", 7).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_shortcut_is_read_before_the_old_one_goes() {
        let ok = |k: &str| super::shortcut(k).map(|s| s.is_some());
        assert_eq!([ok("Alt+Space"), ok("Cmd+Shift+K"), ok("F5"), ok("  ")], [Ok(true), Ok(true), Ok(true), Ok(false)]);
        assert!(ok("foo").unwrap_err().contains("can't be one") && ok("Alt+").is_err());
        assert!(ok("k").unwrap_err().contains("every app") && ok("Shift+K").unwrap_err().contains("every app") && ok("Shift+F5") == Ok(true));
        // (as the window records them: a key by its place on the keyboard)
        assert_eq!([ok("Alt+ArrowUp"), ok("Shift+Cmd+K"), ok("Ctrl+1"), ok("Super+Backquote")], [Ok(true), Ok(true), Ok(true), Ok(true)]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_system_says_how_it_writes_the_time() {
        assert!(super::clock24().is_some());
    }

    #[test]
    fn a_shared_plugin_is_imported_with_its_own_files_only_under_a_free_id() {
        let root = std::env::temp_dir().join(format!("tazuna-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("cost-bar")).unwrap();
        let bundle = |files: serde_json::Value| serde_json::json!({"tazuna_plugin": 1, "id": "cost-bar", "files": files}).to_string();
        let ok = bundle(serde_json::json!({"manifest.json": "{\"title\": \"Cost\"}", "plugin.js": "export default function () {}"}));
        assert_eq!(super::import_into(&root, &ok).unwrap(), "cost-bar-2", "a taken id gets a number");
        assert!(root.join("cost-bar-2/plugin.js").is_file() && root.join("cost-bar-2/.imported").is_file());
        assert!(super::import_into(&root, &bundle(serde_json::json!({"manifest.json": "{}", "plugin.js": "x", "../evil.sh": "x"}))).unwrap_err().contains("../evil.sh"));
        assert!(super::import_into(&root, &bundle(serde_json::json!({"plugin.js": "x"}))).unwrap_err().contains("manifest"));
        let odd = serde_json::json!({"tazuna_plugin": 1, "id": "../../x", "files": {"manifest.json": "{}", "index.html": "<p>"}}).to_string();
        assert_eq!(super::import_into(&root, &odd).unwrap(), "shared", "an id that is not a folder name is not used");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A console page's report: from its own window, on its provider's sites, a shape or numbers and nothing else.
    #[test]
    fn a_console_report_is_checked() {
        use super::{check_report, Report};
        use serde_json::json;
        let (q, label, url) = ("Qwen Cloud Token Plan", "console-Qwen-Cloud-Token-Plan", "https://home.qwencloud.com/usage");
        let shape = json!({"data": {"remaining": "number", "totalQuota": "number", "plan": "string", "items": [{"name": "string"}], "*": "boolean"}, "ok": "boolean"});
        let learn = json!({"path": "/api/usage/:id?region&lang", "method": "GET", "status": 200, "shape": shape, "page": "https://home.qwencloud.com/usage"});
        let Ok(Report::Learn(e)) = check_report(label, url, q, "learn", &learn) else { panic!("{:?}", check_report(label, url, q, "learn", &learn)) };
        assert_eq!((&e["usage"], &e["page"], &e["shape"]), (&json!(true), &json!("https://home.qwencloud.com/usage"), &shape));
        // exactly what console.js reports for review/console.cjs's response full of values (SHOW=1 prints it)
        let from_js: serde_json::Value = serde_json::from_str(r#"{"path":"/api/usage?region","method":"GET","status":200,"shape":{"user":{"email":"string","id":"number","token":"string"},"quota":{"remaining":"number","total":"number","resetAt":"string","plan":"string"},"items":[{"name":"string","used":"number"}],"*":{"x":"number"},"flags":[],"nothing":"null"},"page":"https://home.qwencloud.com/usage/:id"}"#).unwrap();
        assert!(matches!(check_report(label, url, q, "learn", &from_js), Ok(Report::Learn(_))), "{:?}", check_report(label, url, q, "learn", &from_js));
        // the label: another provider's window, the main window, a provider without a console
        assert!(super::caller_ok(label, q) && !super::caller_ok("console-Caffeine", q) && !super::caller_ok("main", q) && !super::caller_ok("console-OpenRouter", "OpenRouter"));
        assert!(super::caller_ok("console-Qwen-Cloud-Token-Plan-read", q) && !super::caller_ok("popup-Qwen-Cloud-Token-Plan-0", q));
        for l in ["console-Caffeine", "main", "console-Qwen-Cloud-Token-Plan-2", "popup-Qwen-Cloud-Token-Plan-0"] {
            assert!(check_report(l, url, q, "learn", &learn).is_err(), "{l}");
        }
        // the site: another one, plain http, a look-alike host
        for u in ["https://evil.example/usage", "http://home.qwencloud.com/usage", "https://qwencloud.com.evil.example/", "https://evilqwencloud.com/", "tauri://localhost/"] {
            assert!(check_report(label, u, q, "learn", &learn).is_err(), "{u}");
        }
        assert!(super::on_site(&["chat.mistral.ai"], "https://chat.mistral.ai/code/usage") && super::on_site(&["caffeine.ai"], "https://caffeine.ai/"));
        assert!(!super::on_site(&["caffeine.ai"], "https://evil.caffeine.ai/") && !super::on_site(&["caffeine.ai"], "https://caffeine.ai:8443/"), "exact hosts only");
        // values the security review found kept: ids, keys, names in field names and paths; real field names stay
        let uuid_l = "e29b41d4-a716-4466-8554-446655440000";
        for k in [uuid_l, "acme-prod", "john.smith", "key_2aBcD9eFgH1jK", "cus_NffrFeUfNV2Hib", "AbCdEfGhIjKl", "user9f8e7d6c", "a@b"] {
            assert!(!super::key_ok(k), "{k}");
        }
        for k in ["used_tokens", "totalQuota", "remaining", "plan_limit", "resetAt", "v1", "creditsRemaining", "*"] {
            assert!(super::key_ok(k), "{k}");
        }
        for p in ["/v1/customers/cus_NffrFeUfNV2Hib/keys/x", "/keys/sk-AbCdEfGhIjKlMnOp", &format!("/u/{uuid_l}"), "/users/john.smith/usage"] {
            assert!(!super::path_ok(p), "{p}");
        }
        assert!(super::path_ok("/v1/customers/:id/keys/:id/:id/api.json") && super::path_ok("/api-keys/token-plan"));
        // a learned page keeps its region (Qwen Cloud's usage is per region), from the list alone; any other query is no page
        let page = |p: &str| check_report(label, url, q, "learn", &json!({"path": "/api/usage", "method": "GET", "status": 200, "shape": shape, "page": p}));
        let Ok(Report::Learn(e)) = page("https://home.qwencloud.com/analytics/token-plan?region=ap-southeast-1") else { panic!("the region was refused") };
        assert_eq!(e["page"], "https://home.qwencloud.com/analytics/token-plan?region=ap-southeast-1");
        for p in ["https://home.qwencloud.com/usage?region=someone", "https://home.qwencloud.com/usage?token=abc", "https://home.qwencloud.com/usage?region=ap-southeast-1&id=1",
            "https://home.qwencloud.com/usage#region=ap-southeast-1"] {
            assert!(page(p).is_err(), "{p}");
        }
        // a value anywhere in the shape, or a key that may be one
        for bad in [json!({"a": 12}), json!({"a": "sk-secret"}), json!({"a": true}), json!({"a": null}), json!({"a": ["string", "number"]}),
            json!({"someone@example.com": "string"}), json!({"1234567": "string"}), json!({"user_123456": "string"}), json!({"a b": "string"}), json!("string")] {
            let r = check_report(label, url, q, "learn", &json!({"path": "/api", "method": "GET", "status": 200, "shape": bad}));
            assert!(r.is_err(), "{bad}");
        }
        // a path with a query value or an id; an odd method or status; a field it does not know
        for (k, v) in [("path", json!("/api/usage?region=sg")), ("path", json!("/api/users/1234567/usage")), ("path", json!("api/usage")), ("path", json!("/a/b@c")),
            ("method", json!("get; rm")), ("status", json!(42)), ("cookie", json!("string"))] {
            let mut p = learn.clone();
            p[k] = v;
            assert!(check_report(label, url, q, "learn", &p).is_err(), "{k}");
        }
        // a page: only on its sites, without a query, and only where usage-like fields came
        for page in ["https://evil.example/usage", "https://home.qwencloud.com/usage?token=abc", "https://home.qwencloud.com/u/12345678"] {
            let mut p = learn.clone();
            p["page"] = json!(page);
            assert!(check_report(label, url, q, "learn", &p).is_err(), "{page}");
        }
        assert!(check_report(label, url, q, "learn", &json!({"path": "/api/me", "method": "GET", "status": 200, "shape": {"name": "string"}, "page": url})).is_err());
        // 64 KB at most
        let big: serde_json::Map<String, serde_json::Value> = (0..100).map(|i| (format!("k{i}_{}", "x".repeat(50)), json!([{"a": "string"}]))).collect();
        let deep = (0..15).fold(json!("string"), |s, _| json!({"a": s}));
        assert!(check_report(label, url, q, "learn", &json!({"path": "/", "method": "GET", "status": 200, "shape": deep})).is_err(), "too deep");
        let huge = json!({"path": "/", "method": "GET", "status": 200, "shape": (0..20).map(|i| (format!("g{i}"), json!(big))).collect::<serde_json::Map<_, _>>()});
        assert!(huge.to_string().len() > 64 * 1024 && check_report(label, url, q, "learn", &huge).unwrap_err().contains("64 KB"));
        // a reading: finite numbers or null in its five fields, one unit of four, at least one number
        let read = json!({"numbers": {"left": 1500.25, "total": 2000, "unit": "credits", "used_pct": 25, "resets": 1764500000}});
        // a reading from a provider with an extractor (Qwen's reads its page's text); none from one without (Caffeine)
        assert_eq!(check_report(label, url, q, "read", &read), Ok(Report::Read(read["numbers"].clone())));
        assert!(check_report("console-Caffeine", "https://caffeine.ai/inference/usage", "Caffeine", "read", &read).unwrap_err().contains("no reader"));
        let check_report = |_: &str, _: &str, _: &str, _: &str, p: &serde_json::Value| super::check_numbers(p);
        assert_eq!(check_report(label, url, q, "read", &read), Ok(Report::Read(read["numbers"].clone())));
        assert_eq!(check_report(label, url, q, "read", &json!({"numbers": {"used_pct": 30, "unit": "percent"}})),
            Ok(Report::Read(json!({"left": null, "total": null, "unit": "percent", "used_pct": 30, "resets": null}))));
        for bad in [json!({"numbers": {"left": "1500", "unit": "usd"}}), json!({"numbers": {"left": 1, "unit": "EUR"}}), json!({"numbers": {"left": 1}}),
            json!({"numbers": {"unit": "usd"}}), json!({"numbers": {"left": 1, "unit": "usd", "email": "a@b"}}), json!({"numbers": {"used_pct": 1400, "unit": "percent"}}), json!({"numbers": {"total": 0, "unit": "usd"}}), json!({"numbers": {"left": 1e15, "unit": "usd"}}),
            json!({"numbers": {"left": 1, "unit": "usd", "resets": 1764500000000u64}}), json!({"numbers": {"left": 1, "unit": "usd", "resets": 3600}}),
            json!({"numbers": {"left": 1, "unit": "usd"}, "html": "x"}), json!([1, 2])] {
            assert!(check_report(label, url, q, "read", &bad).is_err(), "{bad}");
        }
        let check_report = super::check_report;
        assert_eq!(check_report(label, url, q, "signed_out", &json!(null)), Ok(Report::SignedOut));
        // no Done: closing the window is done (the bar that sent it is gone)
        assert!(check_report(label, url, q, "done", &json!(null)).is_err());
        assert!(check_report(label, url, q, "signed_out", &json!({"x": 1})).is_err() && check_report(label, url, q, "write", &json!(null)).is_err());
    }

    /// The learn file keeps one entry per call, the usage page, and its size; Settings reads what it found from it; a reading
    /// is written whole where the core reads it.
    #[test]
    fn a_learn_file_keeps_shapes_and_says_what_it_found() {
        use serde_json::json;
        let usage = json!({"path": "/api/usage", "method": "GET", "status": 200, "usage": true, "shape": {"data": {"remain": "number", "total": "number", "usedPct": "number", "name": "string"}}, "page": "https://home.qwencloud.com/usage"});
        let me = json!({"path": "/api/me", "method": "GET", "status": 200, "usage": false, "shape": {"name": "string"}});
        let l = super::merge_learn(json!(null), usage.clone(), 10);
        let l = super::merge_learn(l, me.clone(), 11);
        let l = super::merge_learn(l, me, 11);
        // a page with fewer usage fields later (a chat page naming a plan) keeps /usage
        let l = super::merge_learn(l, json!({"path": "/api/chat", "method": "GET", "status": 200, "usage": true, "shape": {"planName": "string"}, "page": "https://home.qwencloud.com/chat/:id"}), 12);
        assert_eq!((l["responses"].as_array().unwrap().len(), &l["page"], &l["at"]), (3, &json!("https://home.qwencloud.com/usage"), &json!(12)));
        let caffeine = &super::CONSOLES[2];
        assert_eq!(super::learned_summary(caffeine, &l), json!({"page": "/usage", "fields": 4, "lines": 0, "at": 12}), "no reader: the learned page");
        // one address, two answers (Qwen's /data/api.json): both kept; the same answer again stays one
        let gw = |shape: serde_json::Value| json!({"path": "/data/api.json?product&action", "method": "POST", "status": 200, "usage": true, "shape": shape});
        let g = super::merge_learn(json!(null), gw(json!({"data": {"Remain": "number"}})), 1);
        let g = super::merge_learn(g, gw(json!({"data": {"Orders": ["string"]}})), 2);
        let g = super::merge_learn(g, gw(json!({"data": {"Orders": ["string"]}})), 3);
        assert_eq!(g["responses"].as_array().unwrap().len(), 2);
        // a visit that clicks on through many answers of that address: 32 at most, and the usage answer stays
        let g = (0..60).fold(g, |l, i| super::merge_learn(l, json!({"path": "/data/api.json?product&action", "method": "POST", "status": 200, "usage": false, "shape": {"data": {format!("F{i}"): "string"}}}), 10 + i));
        let r = g["responses"].as_array().unwrap();
        assert_eq!((r.len(), r.iter().filter(|e| e["shape"] == json!({"data": {"Remain": "number"}})).count()), (32, 1));
        // and over 200 entries the paths without usage go first
        let g = (0..250).fold(g, |l, i| super::merge_learn(l, json!({"path": format!("/q{i}"), "method": "GET", "usage": false, "shape": {}}), 100 + i));
        let r = g["responses"].as_array().unwrap();
        assert_eq!((r.len(), r.iter().filter(|e| e["usage"] == true).count()), (200, 2));
        // the window's title: what it does, then what this visit found
        assert_eq!(super::learn_title("Mistral Vibe", 0, 0), "Mistral Vibe: learning this page's usage data");
        assert_eq!(super::learn_title("Mistral Vibe", 3, 0), "Mistral Vibe: found usage data (3 fields), close when done");
        assert_eq!(super::learn_title("Caffeine", 1, 0), "Caffeine: found usage data (1 field), close when done");
        assert_eq!(super::learn_title("Mistral Vibe", 0, 4), "Mistral Vibe: found usage data (4 lines), close when done");
        assert_eq!(super::learn_title("Mistral Vibe", 2, 1), "Mistral Vibe: found usage data (2 fields and 1 line), close when done");
        assert_eq!(super::learned_summary(caffeine, &super::merge_learn(json!(null), json!({"path": "/x", "method": "GET", "usage": false, "shape": {}}), 5)), json!({"page": null, "fields": 0, "lines": 0, "at": 5}));
        let many = (0..250).fold(json!(null), |l, i| super::merge_learn(l, json!({"path": format!("/p{i}"), "method": "GET", "shape": {}}), i));
        assert_eq!((many["responses"].as_array().unwrap().len(), &many["responses"][0]["path"]), (200, &json!("/p50")));
        let root = std::env::temp_dir().join(format!("tazuna-console-{}", std::process::id()));
        super::write_reading(&root, "Qwen Cloud Token Plan", "signed_out", json!(null)).unwrap();
        let r = super::read_json(&root.join("console/Qwen-Cloud-Token-Plan.json")).unwrap();
        assert_eq!((&r["status"], &r["numbers"], &r["source"]), (&json!("signed_out"), &json!(null), &json!("console")));
        assert!(super::learn_file(&root, "Mistral Vibe").ends_with("console-learn/Mistral-Vibe.json"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A page's text (a page that renders its usage on the server, Mistral's Subscription): short lines without a digit, an @
    /// or a value, from the learning window on its start page alone; kept in the learn file per page beside the shapes, and
    /// gone with Forget.
    #[test]
    fn a_text_report_is_checked_and_kept() {
        use super::{check_report, Report};
        use serde_json::json;
        let (m, label, url) = ("Mistral Vibe", "console-Mistral-Vibe", "https://admin.mistral.ai/subscription");
        let page = "https://admin.mistral.ai/subscription";
        let text = |lines: serde_json::Value| json!({"page": page, "lines": lines});
        // what console.js textLines makes of review/console.cjs's made-up page
        let good = text(json!(["€##.## of €###.## used", "##% used", "Resets on Dec #", "Renews December #, ####", "Used ###### tokens", "€##.## of €###.## used"]));
        let Ok(Report::Text(e)) = check_report(label, url, m, "text", &good) else { panic!("{:?}", check_report(label, url, m, "text", &good)) };
        assert_eq!(e, json!({"page": page, "lines": ["€##.## of €###.## used", "##% used", "Resets on Dec #", "Renews December #, ####", "Used ###### tokens"]}), "deduped");
        // a digit of any script, an @, a value, a control character, too long, over 8 words, no "#" or no usage word (a
        // sentence, a name), not a string, none or over 40
        for bad in [json!(["€12.40 of €150 used"]), json!(["Resets on Dec ١"]), json!(["²# used"]), json!(["someone@example.com # credits"]), json!(["a＠b # credits"]),
            json!(["Key sk-AbCdEfGhIjKl # requests"]), json!(["Org AbCdEfGhIjKlMn # used"]), json!(["# used\nnext"]), json!([format!("# used {}", "x".repeat(160))]),
            json!(["Jane Doe wrote # messages about the plan for the team"]), json!(["Jane Doe, # Main Street"]), json!(["Plan used"]), json!(["Thread #"]),
            json!([""]), json!([12]), json!([]), json!(vec!["# used"; 41]), json!("# used")] {
            assert!(check_report(label, url, m, "text", &text(bad.clone())).is_err(), "{bad}");
        }
        assert!(check_report(label, url, m, "text", &text(json!([format!("{} # used", "é".repeat(153))]))).is_ok(), "160 characters, not bytes");
        assert!(check_report(label, url, m, "text", &text(json!(["Included usage: one two three four # used"]))).is_ok(), "8 words");
        // its start page alone: the page it names and the window's own (never a chat page, another of its pages, a query
        // it does not keep, a fragment), and the learning window alone (a background reading learns nothing)
        for p in ["https://evil.example/subscription", "https://admin.mistral.ai/subscription?email=a", "https://admin.mistral.ai/subscription#x", "https://admin.mistral.ai/usage",
            "https://chat.mistral.ai/subscription", "https://chat.mistral.ai/chat/:id", "/subscription"] {
            assert!(check_report(label, url, m, "text", &json!({"page": p, "lines": ["# used"]})).is_err(), "{p}");
        }
        for u in ["https://admin.mistral.ai/usage", "https://chat.mistral.ai/chat/abc", "https://console.mistral.ai/subscription"] {
            assert!(check_report(label, u, m, "text", &good).is_err(), "{u}");
        }
        assert!(check_report(label, "https://admin.mistral.ai/subscription?tab=x", m, "text", &good).is_ok(), "the window's query is not the page's");
        assert!(check_report("console-Mistral-Vibe-read", url, m, "text", &good).unwrap_err().contains("learning window"));
        assert!(check_report(label, url, m, "text", &json!({"page": page, "lines": ["# used"], "html": "x"})).is_err());
        assert!(check_report("console-Caffeine", url, m, "text", &good).is_err() && check_report(label, "https://evil.example/", m, "text", &good).is_err());
        // Qwen's start keeps its region
        let qs = super::CONSOLES[0].start;
        assert!(check_report("console-Qwen-Cloud-Token-Plan", qs, "Qwen Cloud Token Plan", "text", &json!({"page": qs, "lines": ["Remaining ##.#%"]})).is_ok());
        // a reading by text (Mistral Vibe's Subscription page); less than nothing left only in dollars
        let read = json!({"numbers": {"left": null, "total": null, "unit": "percent", "used_pct": 8.3, "resets": 1764543600}});
        assert_eq!(check_report(label, url, m, "read", &read), Ok(Report::Read(read["numbers"].clone())));
        for (unit, ok) in [("usd", true), ("credits", false), ("tokens", false), ("percent", false)] {
            assert_eq!(super::check_numbers(&json!({"numbers": {"left": -0.17, "unit": unit}})).is_ok(), ok, "{unit}");
        }
        // the learn file: lines per page beside the shapes, the newest per page, 20 pages at most; the shapes' merge keeps them
        let usage = json!({"path": "/api/usage", "method": "GET", "status": 200, "usage": true, "shape": {"plan": "string"}, "page": "https://chat.mistral.ai/chat"});
        let l = super::merge_learn(json!(null), usage.clone(), 1);
        let l = super::merge_texts(l, text(json!(["# used"])), 2);
        let l = super::merge_texts(l, json!({"page": "https://admin.mistral.ai/usage", "lines": ["€# of €# used"]}), 3);
        let l = super::merge_texts(l, text(json!(["€##.## of €### used", "Resets on Dec #"])), 4);
        let l = super::merge_learn(l, json!({"path": "/api/me", "method": "GET", "status": 200, "usage": false, "shape": {"name": "string"}}), 5);
        assert_eq!((l["texts"].as_array().unwrap().len(), &l["texts"][1], l["responses"].as_array().unwrap().len(), &l["at"]),
            (2, &json!({"page": page, "lines": ["€##.## of €### used", "Resets on Dec #"]}), 2, &json!(5)));
        // the page a background reading opens: a text reader's start always (not a learned page its extractor can't read:
        // a chat page's plan field, another page's lines), no learn visit needed; a JSON reader's learned page (never one
        // with an id); no reader, no reading
        let mistral = &super::CONSOLES[1];
        let (by_text, by_json, by_both) = (super::Console { read: None, ..*mistral }, super::Console { read: Some("(u, j) => null"), read_text: None, ..*mistral },
            super::Console { read: Some("(u, j) => null"), ..*mistral });
        let at = |c: &super::Console, l: &serde_json::Value| super::read_page(c, l);
        let start = Some(mistral.start.to_string());
        let other = super::merge_texts(json!(null), json!({"page": "https://admin.mistral.ai/usage", "lines": ["# used", "# left"]}), 1);
        for learned in [json!(null), json!({}), usage.clone(), l.clone(), other] {
            assert_eq!((at(&by_text, &learned), at(&by_both, &learned)), (start.clone(), start.clone()), "{learned}");
        }
        assert_eq!((at(&by_json, &l), at(&by_json, &json!(null)), at(&by_json, &json!({"page": "https://admin.mistral.ai/u/:id"}))), (Some("https://chat.mistral.ai/chat".into()), None, None));
        let bare = super::Console { read: None, read_text: None, ..*mistral };
        assert_eq!((at(&bare, &l), at(&bare, &json!(null))), (None, None));
        for c in &super::CONSOLES {
            assert!(super::read_page(&super::Console { read_text: Some("x"), ..*c }, &json!(null)).is_some_and(|p| p == c.start && super::page_ok(c, &p)), "{}", c.name);
        }
        // a hidden reading only with the store (the sign-in): none never signed in, none after Forget
        assert_eq!((super::refresh_page(mistral, &l, true), super::refresh_page(mistral, &l, false), super::refresh_page(mistral, &json!(null), false)), (start.clone(), None, None));
        // Settings: the page a reading opens, else (no reader) the learned one; the lines counted
        assert_eq!(super::learned_summary(mistral, &l), json!({"page": "/subscription", "fields": 1, "lines": 3, "at": 5}));
        assert_eq!(super::learned_summary(&by_json, &l)["page"], "/chat");
        assert_eq!(super::learned_summary(&bare, &super::merge_texts(json!(null), text(json!(["# used"])), 7)), json!({"page": "/subscription", "fields": 0, "lines": 1, "at": 7}));
        assert_eq!(super::learned_summary(mistral, &json!(null)), json!({"page": "/subscription", "fields": 0, "lines": 0, "at": null}), "signed in, nothing learned");
        let many = (0..25).fold(json!(null), |l, i| super::merge_texts(l, json!({"page": format!("https://admin.mistral.ai/p{i}"), "lines": ["# used"]}), i));
        assert_eq!((many["texts"].as_array().unwrap().len(), &many["texts"][0]["page"]), (20, &json!("https://admin.mistral.ai/p5")));
        // Forget: the lines go, the shapes stay; no learn file, nothing written
        let root = std::env::temp_dir().join(format!("tazuna-forget-{}", std::process::id()));
        super::write_atomic(&super::learn_file(&root, m), &l).unwrap();
        super::forget_texts(&root, m).unwrap();
        let after = super::read_json(&super::learn_file(&root, m)).unwrap();
        assert_eq!((after.get("texts"), after["responses"].as_array().unwrap().len(), &after["page"]), (None, 2, &l["page"]));
        super::forget_texts(&root, "Caffeine").unwrap();
        assert!(!super::learn_file(&root, "Caffeine").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A hidden reading sent to a sign-in, where console.js does not run (its provider's sign-in hosts, or a common one): signed
    /// out once its page finishes, not "error" at 30 s; a visible window signing in, a page still loading, its own sites: not.
    #[test]
    fn a_hidden_reading_on_a_sign_in_page_is_signed_out() {
        let u = |s: &str| tauri::Url::parse(s).unwrap();
        let (mistral, qwen) = (&super::CONSOLES[1], &super::CONSOLES[0]);
        for (c, url) in [(mistral, "https://v2.auth.mistral.ai/login?flow=abc"), (mistral, "https://auth.mistral.ai/"), (qwen, "https://account.qwencloud.com/login"),
            (qwen, "https://passport.alibabacloud.com/x"), (mistral, "https://accounts.google.com/o/oauth2")] {
            assert!(super::hidden_sign_in(c, &u(url), false, true), "{url}");
            assert!(!super::hidden_sign_in(c, &u(url), true, true) && !super::hidden_sign_in(c, &u(url), false, false), "{url}");
        }
        for (c, url) in [(mistral, "https://admin.mistral.ai/subscription"), (mistral, "https://chat.mistral.ai/login"), (mistral, "https://account.qwencloud.com/login"),
            (mistral, "https://evil.example/"), (mistral, "about:blank"), (mistral, "http://auth.mistral.ai/")] {
            assert!(!super::hidden_sign_in(c, &u(url), false, true), "{url}");
        }
    }

    /// The console windows reach one command, from their providers' sites alone, and the main window's capability is its own.
    #[test]
    fn the_console_capability_reaches_only_the_consoles() {
        use serde_json::json;
        let cap: serde_json::Value = serde_json::from_str(include_str!("../capabilities/console.json")).unwrap();
        let want: Vec<String> = super::CONSOLES.iter().flat_map(|c| c.sites.iter().map(|s| format!("https://{s}"))).collect();
        assert_eq!((&cap["windows"], &cap["local"], &cap["permissions"], &cap["remote"]["urls"]), (&json!(["console-*"]), &json!(false), &json!(["console:allow-report"]), &json!(want)));
        let main: serde_json::Value = serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        assert_eq!(main["windows"], json!(["main"]));
        for c in &super::CONSOLES {
            assert!(super::on_site(c.sites, c.start), "{}", c.name);
            assert!(super::label_of(c.name).chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-'), "a window label: {}", c.name);
        }
        // the script ends in the function main.rs calls
        assert!(super::CONSOLE_JS.trim_end().ends_with("})") && super::CONSOLE_JS.contains("plugin:console|report"));
    }

    /// An editor opens a file at its line with the tool inside its app on a Mac, there or not on the PATH; the path is one an
    /// editor reads. Nothing is started here.
    #[test]
    fn an_editor_opens_a_file_at_its_line() {
        let dir = std::env::temp_dir().join(format!("tz-editors-{}", std::process::id()));
        let file = std::path::Path::new("/work/src/a b.ts");
        for (id, tool, at) in [("vscode", "Visual Studio Code.app/Contents/Resources/app/bin/code", vec!["-g", "/work/src/a b.ts:12"]),
            ("cursor", "Cursor.app/Contents/Resources/app/bin/cursor", vec!["-g", "/work/src/a b.ts:12"]),
            ("windsurf", "Windsurf.app/Contents/Resources/app/bin/windsurf", vec!["-g", "/work/src/a b.ts:12"]),
            ("zed", "Zed.app/Contents/MacOS/cli", vec!["/work/src/a b.ts:12"])] {
            let tool = dir.join(tool);
            std::fs::create_dir_all(tool.parent().unwrap()).unwrap();
            std::fs::write(&tool, "").unwrap();
            let apps = [dir.join("none"), dir.clone()];
            let (program, args) = super::file_command(id, file, Some(12), &apps).unwrap();
            // (as paths: on Windows the one has its / as \\)
            assert_eq!((std::path::Path::new(&program), args), (tool.as_path(), at.iter().map(|a| a.to_string()).collect()), "{id}");
            assert_eq!(super::file_command(id, file, None, &apps).unwrap().1, ["/work/src/a b.ts"], "{id}: no line");
            assert_eq!(super::file_command(id, file, Some(0), &apps).unwrap().1, ["/work/src/a b.ts"], "{id}: line 0 is none");
        }
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(super::file_command("emacs", file, None, &[]).is_none());
        for (real, read) in [(r"\\?\C:\work\a.ts", r"C:\work\a.ts"), (r"\\?\UNC\host\share\a.ts", r"\\?\UNC\host\share\a.ts"), ("/work/a.ts", "/work/a.ts")] {
            assert_eq!(super::plain_path(std::path::Path::new(real)), read);
        }
    }

    /// The app's commands answer only the main window on the app's own page, called from that page: not a console or sign-in
    /// window, the main window showing another site, or a frame inside it (a panel's sandboxed frame sends Origin "null").
    #[test]
    fn app_commands_answer_only_the_main_window_on_its_own_page() {
        let u = |s: &str| tauri::Url::parse(s).unwrap();
        let dev = u("http://localhost:1420");
        let main = |top: &str, origin: Option<&str>| super::main_caller("main", &u(top), origin, Some(&dev));
        for (top, origin) in [("tauri://localhost", Some("tauri://localhost")), ("tauri://localhost/index.html", None), ("http://localhost:1420/", Some("http://localhost:1420"))] {
            assert!(main(top, origin), "{top} {origin:?}");
        }
        // Windows serves the app from tauri.localhost; elsewhere that is any host's name
        for (top, origin) in [("http://tauri.localhost/", "http://tauri.localhost"), ("https://tauri.localhost/settings", "https://tauri.localhost")] {
            assert_eq!(main(top, Some(origin)), cfg!(windows), "{top}");
        }
        for (label, top) in [("console-Caffeine", "tauri://localhost"), ("console-Caffeine-read", "https://caffeine.ai/"), ("popup-Caffeine-0", "tauri://localhost/")] {
            assert!(!super::main_caller(label, &u(top), None, Some(&dev)), "{label}");
        }
        for top in ["https://caffeine.ai/", "https://tauri.localhost.evil.example/", "tauri://localhost.evil.example/", "https://evil.example/tauri://localhost",
            "https://tauri.localhost:8443/", "http://localhost:1421/", "https://localhost:1420/", "tzwidget://localhost/demo", "tzplugin://localhost/demo", "about:blank"] {
            assert!(!main(top, None), "{top}");
        }
        // a frame inside the main window: its own origin, whatever the window's page
        for origin in ["null", "tzwidget://localhost", "http://tzwidget.localhost", "https://evil.example", "http://localhost:1421", "not a url"] {
            assert!(!main("tauri://localhost", Some(origin)), "{origin}");
        }
        assert!(!super::main_caller("main", &u("http://localhost:1420/"), None, None), "no dev server in a release build");
    }

    /// A console window's page loads (Nav, console_page's decisions): an off-list page opens in the browser once and the window
    /// goes back; a page that keeps sending it off the list stops after two bounces; its start and finish act once; a hidden
    /// reading opens nothing; a burst of windows opens one tab; a code or a token never reaches the browser.
    #[test]
    fn a_console_window_goes_back_from_off_list_pages_without_looping() {
        use super::{Go, Nav};
        let u = |s: &str| tauri::Url::parse(s).unwrap();
        let s = |n: u64| std::time::Duration::from_secs(n);
        let m = super::console_of("Mistral Vibe").unwrap();
        let (p, x, t0) = (u("https://chat.mistral.ai/code/usage"), u("https://mistral.ai/terms"), std::time::Instant::now());
        // no page finished yet: back to the console's first page
        assert_eq!(Nav::default().load(m, &x, false, true, t0), (Go::Back(u(m.start)), Some(x.to_string())));
        // a script on P sending the window to X every second: one tab, two bounces, then closed
        let mut n = Nav::default();
        let mut opened = vec![];
        let mut went = vec![];
        for i in 0..3 {
            assert_eq!(n.load(m, &p, true, true, t0 + s(i)), (Go::Stay, None));
            let (go, open) = n.load(m, &x, false, true, t0 + s(i));
            // the same page's finish (a race with going back) does nothing more
            assert_eq!(n.load(m, &x, true, true, t0 + s(i)), (Go::Stay, None));
            opened.extend(open);
            went.push(go);
        }
        assert_eq!((opened, went), (vec![x.to_string()], vec![Go::Back(p.clone()), Go::Back(p.clone()), Go::Close]));
        // a server redirect from P to X (its start is P's, its finish X's): the same
        let mut n = Nav::default();
        n.load(m, &p, true, true, t0);
        let went: Vec<Go> = (0..3).map(|i| { n.load(m, &p, false, true, t0 + s(i)); n.load(m, &x, true, true, t0 + s(i)).0 }).collect();
        assert_eq!(went, [Go::Back(p.clone()), Go::Back(p.clone()), Go::Close]);
        // bounces 10 s or more apart are the user's clicks: never closed
        let mut n = Nav::default();
        n.load(m, &p, true, true, t0);
        assert!((0..5).all(|i| n.load(m, &x, false, true, t0 + s(11 * i)).0 == Go::Back(p.clone())));
        // a hidden reading opens nothing
        let mut n = Nav::default();
        assert_eq!(n.load(m, &x, false, false, t0).1, None);
        // the browser: one page every 3 s, the same page once per 30 s (popup's window.open burst and console_page share it)
        let mut n = Nav::default();
        let burst: Vec<_> = (0..10).filter_map(|i| n.open(&u(&format!("https://ads.example/{i}")), t0)).collect();
        assert_eq!(burst, ["https://ads.example/0"]);
        assert_eq!(n.open(&u("https://ads.example/1"), t0 + s(4)), Some("https://ads.example/1".into()));
        assert_eq!(n.open(&u("https://ads.example/1"), t0 + s(20)), None);
        assert_eq!(n.open(&u("https://ads.example/1"), t0 + s(40)), Some("https://ads.example/1".into()));
        // an OAuth callback's code or token: the site's root alone
        for (i, secret) in ["https://cb.example/callback?state=1&code=abc", "https://cb.example/cb#access_token=abc", "https://cb.example/#/cb?id_token=x", "https://cb.example/x?Token=1"].iter().enumerate() {
            assert_eq!(Nav::default().open(&u(secret), t0 + s(100 * i as u64)), Some("https://cb.example/".into()), "{secret}");
        }
    }

    /// A console window and its popups stay on their provider's sites, its sign-in hosts and the common sign-ins, over
    /// https, exactly; anything else goes to the browser.
    #[test]
    fn a_console_window_stays_on_its_sign_in_pages() {
        let c = |name: &str| super::console_of(name).unwrap();
        let (q, m, k) = (c("Qwen Cloud Token Plan"), c("Mistral Vibe"), c("Caffeine"));
        for (c, url) in [(q, "https://home.qwencloud.com/usage"), (q, "https://account.alibabacloud.com/sso/login.htm?x=1"), (m, "https://v2.auth.mistral.ai/login?flow=1"),
            (m, "https://accounts.google.com/o/oauth2/v2/auth"), (m, "https://appleid.apple.com/auth/authorize"), (m, "https://login.microsoftonline.com/common/oauth2/v2.0/authorize"),
            (q, "https://github.com/login/oauth/authorize?client_id=x"), (q, "https://github.com/login"), (q, "https://github.com/session"), (q, "https://github.com/sessions/two-factor/app"),
            (k, "https://id.ai/authorize#authorize"), (k, "about:blank"), (m, "https://gds.google.com/web/recoveryoptions"), (q, "https://myaccount.google.com/"),
            (m, "https://account.live.com/proofs/Add")] {
            assert!(super::nav_ok(c, url), "{} {url}", c.name);
        }
        for (c, url) in [(m, "https://accounts.google.com.evil.example/"), (m, "https://evil-accounts.google.com/"), (m, "https://evil.accounts.google.com/"),
            (m, "https://accounts.google.com:8443/"), (m, "https://accounts.google.com@evil.example/"), (m, "http://accounts.google.com/"), (m, "http://chat.mistral.ai/"),
            (m, "data:text/html,<p>hi"), (m, "javascript:alert(1)"), (m, "blob:https://chat.mistral.ai/1"), (m, "file:///etc/passwd"), (m, "about:srcdoc"), (m, "not a url"),
            (m, "https://mistral.ai/terms"), (q, "https://github.com/"), (q, "https://github.com/evil/repo"), (q, "https://github.com/loginx"), (q, "https://gist.github.com/login"),
            (m, "https://home.qwencloud.com/"), (k, "https://auth.mistral.ai/"), (k, "https://identity.ic0.app/")] {
            assert!(!super::nav_ok(c, url), "{} {url}", c.name);
        }
        for c in &super::CONSOLES {
            assert!(super::nav_ok(c, c.start), "{}", c.name);
        }
    }

    /// The dry run's page for a plugin, written to TAZUNA_DRYRUN_OUT for a browser to run (the window's own check).
    #[test]
    fn dry_run_page_wraps_the_plugin() {
        let home = std::env::temp_dir().join(format!("tazuna-dry-{}", std::process::id()));
        let dir = home.join(".config/tazuna/desktop/plugins/demo");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.js"), std::env::var("TAZUNA_DRYRUN_CODE").unwrap_or_else(|_|
            "export default function (ctx) { ctx.slots.register('composer.dock', { id: 'bar', render: () => null }); ctx.slots.hide('rail.today'); }".into())).unwrap();
        // SAFETY: one test sets HOME before reading it; nothing else runs in this test binary
        unsafe { std::env::set_var("HOME", &home) };
        let (status, html) = super::dry_run_page("demo");
        assert_eq!(status, 200);
        assert!(html.contains(r#"<script src="../__dryrun-code/demo">"#) && !html.contains("ctx.slots.register('composer.dock'"), "the code is not pasted in: {html}");
        assert!(super::dry_run_code("/__dryrun-code/demo").1.starts_with("window.__plugin ="));
        assert_eq!(super::dry_run_page("../etc").0, 404);
        assert!(super::dry_run_csp("demo").ends_with("script-src 'unsafe-inline' tzwidget://localhost/__dryrun-code/demo") || cfg!(windows));
        assert!(super::dry_run_csp("a b; script-src *").ends_with("/__dryrun-code/-"), "an id that is not one stays out of the header");
        if let Ok(out) = std::env::var("TAZUNA_DRYRUN_OUT") {
            std::fs::write(out, &html).unwrap();
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn review_25_resolve_project_file_allows_extra_dirs_and_blocks_escapes() {
        let root = std::env::temp_dir().join(format!("tazuna-peek-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let proj = root.join("proj");
        let extra = root.join("extra");
        let outside = root.join("outside");
        for d in [&proj, &extra, &outside] { std::fs::create_dir_all(d).unwrap(); }
        std::fs::write(proj.join("a.rs"), "fn main() {}\n").unwrap();
        std::fs::write(extra.join("b.ts"), "export const x = 1;\n").unwrap();
        std::fs::write(outside.join("secret.txt"), "nope\n").unwrap();
        let cwd = Some(proj.to_string_lossy().into_owned());
        let ex = Some(vec![extra.to_string_lossy().into_owned()]);
        assert!(super::resolve_project_file("a.rs", cwd.clone(), ex.clone()).is_ok());
        assert!(super::resolve_project_file(&extra.join("b.ts").to_string_lossy(), cwd.clone(), ex.clone()).is_ok());
        assert!(super::resolve_project_file("b.ts", cwd.clone(), ex.clone()).is_ok());
        assert!(super::resolve_project_file(&outside.join("secret.txt").to_string_lossy(), cwd.clone(), ex.clone()).is_err());
        assert!(super::resolve_project_file("../outside/secret.txt", cwd, ex).is_err());
        assert!(super::is_window_op(&serde_json::json!({"op": "fork_branch"})));
        assert!(super::is_window_op(&serde_json::json!({"op": "context_info"})));
        let _ = std::fs::remove_dir_all(&root);
    }
}
