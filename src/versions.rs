//! What changed underneath a live session, said once when claude starts: Claude Code updated since the last session (it
//! updates itself; tazuna runs whichever `claude` is installed), a Claude Code older than tazuna needs, a model the picker
//! does not list yet, and a tazuna binary rebuilt since this window opened (the open one keeps running the old build: a
//! user saw a fixed counter still wrong for a day, 2026-11-03). Also tazuna's own releases (`tazuna upgrade`) and the
//! CLIs it runs (`CLIS`: a newer Claude Code is said, and `tazuna clis update` installs it).

use std::{path::Path, time::SystemTime};

/// Per-call worker effort (boss mode) needs this Claude Code (2026-11-02).
const MIN_CLAUDE: &str = "2.1.292";

pub(crate) fn older(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parts(a) < parts(b)
}

/// The notices for a claude `init`: `claude` its version, `model` the model it runs, `state` the file that keeps the last
/// version seen, `opened` when this window started.
/// GitHub's releases of tazuna, which CI builds per version tag (.github/workflows/release.yml, 2026-11-08): `tazuna
/// upgrade` replaces the running binary with the newest, and a live session says once a day when one is out.
const REPO: &str = "suwandre/tazuna";
const CHECKSUMS_ASSET: &str = "SHA256SUMS.txt";

fn sha256_hex(bytes: &[u8]) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, bytes);
    let mut out = String::with_capacity(d.as_ref().len() * 2);
    for b in d.as_ref() {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Looks up the expected 64-char hex SHA-256 for `asset` in a `sha256sum`-format manifest.
fn checksum_for<'a>(manifest: &'a str, asset: &str) -> Option<&'a str> {
    for line in manifest.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*').trim_start_matches("./");
        if name == asset && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash);
        }
    }
    None
}

/// Verifies `bytes` against `SHA256SUMS.txt` when present (or fails when `required` is set and the manifest is missing).
fn verify_checksum(bytes: &[u8], asset: &str, manifest: Option<&str>, required: bool) -> anyhow::Result<()> {
    let Some(text) = manifest else {
        if required {
            anyhow::bail!("release has no {CHECKSUMS_ASSET} (TAZUNA_REQUIRE_CHECKSUM is set)");
        }
        return Ok(());
    };
    let expected = checksum_for(text, asset)
        .ok_or_else(|| anyhow::anyhow!("{CHECKSUMS_ASSET} has no valid entry for {asset}"))?;
    let actual = sha256_hex(bytes);
    anyhow::ensure!(
        actual.eq_ignore_ascii_case(expected),
        "checksum mismatch for {asset}: expected {expected}, got {actual}"
    );
    Ok(())
}

fn require_checksum_env() -> bool {
    std::env::var_os("TAZUNA_REQUIRE_CHECKSUM").is_some_and(|v| !v.is_empty() && v != "0")
}

/// The public half of the key every release is signed with (.github/workflows/sign.yml), the same as the desktop's updater
/// has (tauri.conf.json, `pubkey`), and the first version whose terminal archives carry a signature. A connection to GitHub
/// says where a file came from; the signature says who built it, and for which system and version.
const RELEASE_KEY: &str = "RWQSnU4L6GU3gxQ/U70TCJjFLMBEyqEAR8n46CTKnXuGPxwV/FXfhxST";
const SIGNED_FROM: &str = "0.23.0";

/// Whether an archive is the one CI signed for `version`: `sig` as Tauri's signer writes it (minisign's text in base64).
fn signed(key: &str, bytes: &[u8], sig: &str, asset: &str, version: &str) -> Result<(), &'static str> {
    let text = crate::browse::unbase64(sig.trim()).and_then(|b| String::from_utf8(b).ok()).ok_or("its signature cannot be read")?;
    let sig = minisign_verify::Signature::decode(&text).map_err(|_| "its signature cannot be read")?;
    minisign_verify::PublicKey::from_base64(key).and_then(|k| k.verify(bytes, &sig, false)).map_err(|_| "its signature does not match: the file is not what tazuna's release built")?;
    let says = |what: String| sig.trusted_comment().split('\t').any(|n| n == what);
    if says(format!("file:{asset}")) && says(format!("version:{version}")) { Ok(()) } else { Err("its signature is for another version or system") }
}

/// Refuses an archive that is not signed, but for the versions from before there were signatures (`tazuna rollback`).
fn trusted(bytes: &[u8], sig: Option<&str>, asset: &str, version: &str) -> anyhow::Result<()> {
    let why = match sig {
        None if older(version, SIGNED_FROM) => return Ok(()),
        None => "it has no signature",
        Some(s) => match signed(RELEASE_KEY, bytes, s, asset, version) {
            Ok(()) => return Ok(()),
            Err(why) => why,
        },
    };
    anyhow::bail!("tazuna {version} was not installed: {why}. The tazuna you have is as it was; please report this at https://github.com/{REPO}/issues")
}

/// This platform's release archive, as CI names it; None where CI builds none (build from source there).
fn asset_name() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("tazuna-aarch64-apple-darwin.tar.gz"),
        ("macos", "x86_64") => Some("tazuna-x86_64-apple-darwin.tar.gz"),
        ("linux", "x86_64") => Some("tazuna-x86_64-unknown-linux-gnu.tar.gz"),
        ("linux", "aarch64") => Some("tazuna-aarch64-unknown-linux-gnu.tar.gz"),
        ("windows", "x86_64") => Some("tazuna-x86_64-pc-windows-msvc.zip"),
        _ => None,
    }
}

/// A token for GitHub, where there is one: GH_TOKEN or GITHUB_TOKEN, else the gh CLI's login. The repo is public (since
/// 2026-11-08), so releases come without one; a token only lifts GitHub's limit of 60 unauthenticated calls an hour.
fn github_token() -> Option<String> {
    let set = |k: &str| std::env::var(k).ok().filter(|t| !t.trim().is_empty());
    set("GH_TOKEN").or_else(|| set("GITHUB_TOKEN")).or_else(|| {
        let o = std::process::Command::new("gh").args(["auth", "token"]).output().ok().filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|t| !t.is_empty())
    })
}

#[derive(Debug)]
struct GithubStatus(u16, String);

impl std::fmt::Display for GithubStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GitHub answered HTTP {} for {}", self.0, self.1)
    }
}

impl std::error::Error for GithubStatus {}

fn github_get(url: &str, accept: &str, token: Option<&str>) -> anyhow::Result<ureq::http::Response<ureq::Body>> {
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(60))).http_status_as_error(false).build().into();
    let mut q = http.get(url).header("Accept", accept).header("User-Agent", "tazuna").header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(t) = token {
        q = q.header("Authorization", format!("Bearer {t}"));
    }
    let r = q.call()?;
    match r.status().as_u16() {
        200 => Ok(r),
        404 => Err(anyhow::Error::from(GithubStatus(404, url.to_string())).context(format!("no tazuna release yet ({url})"))),
        s => Err(GithubStatus(s, url.to_string()).into()),
    }
}

fn latest_download_version<'a>(location: &'a str, asset: &str) -> Option<&'a str> {
    let prefix = format!("https://github.com/{REPO}/releases/download/v");
    let (version, name) = location.strip_prefix(&prefix)?.split_once('/')?;
    (name == asset && version.split('.').count() == 3 && version.split('.').all(|n| n.bytes().all(|b| b.is_ascii_digit())
        && n.parse::<u64>().is_ok())).then_some(version)
}


/// A signature's text; None where the release has none.
fn signature(url: &str, token: Option<&str>) -> anyhow::Result<Option<String>> {
    match github_get(url, "application/octet-stream", token) {
        Ok(mut r) => Ok(Some(r.body_mut().with_config().limit(8 << 10).read_to_string()?)),
        Err(e) if matches!(e.downcast_ref::<GithubStatus>(), Some(GithubStatus(404, _))) => Ok(None),
        Err(e) => Err(e.context("could not read the release's signature")),
    }
}

fn latest_download(asset: &str) -> anyhow::Result<(String, String)> {
    use anyhow::Context;
    let url = format!("https://github.com/{REPO}/releases/latest/download/{asset}");
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(60)))
        .max_redirects(0).max_redirects_will_error(false).build().into();
    let r = http.get(&url).call()?;
    anyhow::ensure!(r.status().is_redirection(), "no redirect for {url}");
    let location = r.headers().get("location").and_then(|h| h.to_str().ok()).context("no latest tazuna download URL")?;
    let version = latest_download_version(location, asset).context("unexpected latest tazuna download URL")?;
    Ok((version.to_string(), location.to_string()))
}

/// The CLI's releases, newest version first: (version, GitHub's description). The desktop's own releases (desktop-v...)
/// and the rolling desktop-latest are left out, as are drafts and prereleases.
fn releases(token: Option<&str>) -> anyhow::Result<Vec<(String, serde_json::Value)>> {
    let mut r = github_get(&format!("https://api.github.com/repos/{REPO}/releases?per_page=40"), "application/vnd.github+json", token)?;
    let all: Vec<serde_json::Value> = serde_json::from_str(&r.body_mut().read_to_string()?)?;
    let mut out: Vec<(String, serde_json::Value)> = all.into_iter().filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let v = r["tag_name"].as_str()?.strip_prefix('v').filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))?.to_string();
            Some((v, r))
        })
        .collect();
    out.sort_by(|a, b| if older(&a.0, &b.0) { std::cmp::Ordering::Greater } else if older(&b.0, &a.0) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal });
    anyhow::ensure!(!out.is_empty(), "no tazuna release yet");
    Ok(out)
}

/// This platform's archive in a release (download URL and size), once CI has built it.
fn built(rel: &serde_json::Value, asset: &str) -> Option<(String, u64)> {
    let a = rel["assets"].as_array()?.iter().find(|a| a["name"] == asset && a["state"] != "starter")?;
    Some((a["url"].as_str()?.to_string(), a["size"].as_u64().unwrap_or(0)))
}

/// The newest release CI has finished for this platform (a release still building is not news yet).
fn latest(token: Option<&str>) -> anyhow::Result<String> {
    let asset = asset_name();
    let list = releases(token)?;
    Ok(list.iter().find(|(_, r)| asset.is_none_or(|a| built(r, a).is_some())).unwrap_or(&list[0]).0.clone())
}

/// The terminal's look for `tazuna upgrade`: a spinner while it waits, a bar while it downloads, colour; plain lines
/// where the output is not a terminal (a script, a log) and on Windows.
struct Ui {
    tty: bool,
}

impl Ui {
    fn new() -> Self {
        use std::io::IsTerminal;
        Ui { tty: std::io::stdout().is_terminal() && !cfg!(windows) }
    }

    fn paint(&self, code: &str, text: &str) -> String {
        if self.tty { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_string() }
    }

    fn line(&self, text: &str) {
        use std::io::Write;
        let mut o = std::io::stdout().lock();
        let _ = if self.tty { write!(o, "\r\x1b[2K{text}\n") } else { writeln!(o, "{text}") };
        let _ = o.flush();
    }

    /// A spinner with `text` (which `set` changes) until `stop`.
    fn spin(&self, text: &str) -> Spinner {
        let text = std::sync::Arc::new(std::sync::Mutex::new(text.to_string()));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handle = self.tty.then(|| {
            let (text, stop) = (text.clone(), stop.clone());
            std::thread::spawn(move || {
                use std::io::Write;
                let frames = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
                let mut i = 0;
                while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                    let t = text.lock().map(|t| t.clone()).unwrap_or_default();
                    let mut o = std::io::stdout().lock();
                    let _ = write!(o, "\r\x1b[2K\x1b[36m{}\x1b[0m {t}", frames[i % frames.len()]);
                    let _ = o.flush();
                    drop(o);
                    i += 1;
                    std::thread::sleep(std::time::Duration::from_millis(80));
                }
            })
        });
        if !self.tty {
            println!("{}", text.lock().map(|t| t.clone()).unwrap_or_default());
        }
        Spinner { text, stop, handle }
    }
}

struct Spinner {
    text: std::sync::Arc<std::sync::Mutex<String>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Spinner {
    fn set(&self, t: String) {
        if let Ok(mut x) = self.text.lock() {
            *x = t;
        }
    }

    /// Stops and clears its line (the caller prints what came of it).
    fn stop(mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
            use std::io::Write;
            let mut o = std::io::stdout().lock();
            let _ = write!(o, "\r\x1b[2K");
            let _ = o.flush();
        }
    }
}

/// "3.1 MB"
fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

/// One version in the CHANGELOG: "## 0.1.165 (2026-11-17): no system services from the sandbox" and its notes.
pub struct Entry {
    pub version: String,
    pub title: String,
    pub notes: String,
}

/// The CHANGELOG's versions, newest first, from its text.
fn entries(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for l in text.lines() {
        if let Some((v, title)) = l.strip_prefix("## ").and_then(|r| r.split_once(' ')).and_then(|(v, rest)| Some((v, rest.split_once("): ")?.1)))
            && v.starts_with(|c: char| c.is_ascii_digit())
        {
            out.push(Entry { version: v.to_string(), title: title.trim().to_string(), notes: String::new() });
        } else if l.starts_with("## ") || l.starts_with("# ") {
            out.push(Entry { version: String::new(), title: String::new(), notes: String::new() }); // another section: its text is not a version's
        } else if let Some(e) = out.last_mut() {
            e.notes.push_str(l);
            e.notes.push('\n');
        }
    }
    out.retain(|e| !e.version.is_empty());
    for e in &mut out {
        e.notes = e.notes.trim().to_string();
    }
    out
}

/// The CHANGELOG as it was at `version`'s tag (GitHub); empty when it cannot be read.
pub fn changelog(version: &str) -> Vec<Entry> {
    let url = format!("https://raw.githubusercontent.com/{REPO}/v{version}/CHANGELOG.md");
    entries(&github_get(&url, "text/plain", None).ok().and_then(|mut r| r.body_mut().with_config().limit(4 << 20).read_to_string().ok()).unwrap_or_default())
}

/// What the last upgrade did, for `tazuna rollback` with no version (where it came from): upgrades.json in tazuna's data
/// folder.
fn upgrades_file() -> Option<std::path::PathBuf> {
    crate::labels::dir().ok().map(|d| d.join("upgrades.json"))
}

/// Said once, in the first session on a newer tazuna than the last one that ran (however it came: an upgrade by old
/// code, a manual install): from which version, and the newest few titles from the CHANGELOG. last-version in tazuna's
/// data folder keeps the version that ran last; the first run ever says nothing.
/// TAZUNA_NO_UPDATE_CHECK: no call to GitHub when a session starts (the daily release check, the changelog for the
/// update note). One gate for both, so they cannot drift apart.
fn quiet() -> bool {
    std::env::var_os("TAZUNA_NO_UPDATE_CHECK").is_some()
}

/// What an upgrade brought: the version it came from, this one, and each version's title in between (newest first).
pub struct News {
    pub from: String,
    pub to: String,
    pub items: Vec<(String, String)>,
}

pub fn update_news(data: &Path) -> Option<News> {
    let file = data.join("last-version");
    let current = env!("CARGO_PKG_VERSION");
    let last = std::fs::read_to_string(&file).ok().map(|t| t.trim().to_string());
    let _ = std::fs::create_dir_all(data);
    let _ = std::fs::write(&file, current);
    let last = last.filter(|l| older(l, current))?;
    // with the checks off, only the versions: the changelog would come from GitHub
    let entries = if quiet() { vec![] } else { changelog(current) };
    let items: Vec<(String, String)> = entries.into_iter().filter(|e| older(&last, &e.version) && !older(current, &e.version))
        .map(|e| (e.version, e.title)).collect();
    Some(News { from: last, to: current.to_string(), items })
}

/// One line: "updated from 0.1.189: the week reads "wk" in the terminal too   /changelog", the newest version's title (the
/// welcome above already says which version runs); several versions say how many and where the rest is. Until 0.1.191
/// it said the new version twice and listed four titles, folded into one row by the screen.
pub fn news_text(from: &str, _to: &str, items: &[(String, String)]) -> String {
    match items {
        [] => format!("updated from {from}   /changelog"),
        [(_, t)] => format!("updated from {from}: {t}   /changelog"),
        [(_, t), ..] => format!("updated from {from} ({} versions): {t}   /changelog has the rest", items.len()),
    }
}

/// The first line of a release's first note, where the CHANGELOG has no title for it.
fn headline(rel: &serde_json::Value) -> String {
    let body = rel["body"].as_str().unwrap_or_default();
    let first = body.lines().map(str::trim).find(|l| l.starts_with("- ")).unwrap_or_default().trim_start_matches("- ");
    let one: String = first.chars().take(100).collect();
    if first.chars().count() > 100 { format!("{one}…") } else { one }
}

/// What `tazuna upgrade` installs, from the releases newest first with whether CI has built each for this machine:
/// Ok(version, a word for after it), Err(why nothing is to do); the outer Err: no such version.
#[allow(clippy::type_complexity)]
fn pick(current: &str, want: Option<&str>, wait: bool, list: &[(String, bool)]) -> Result<Result<(String, Option<String>), String>, String> {
    let newest = list.first().map(|r| r.0.as_str()).ok_or("no release yet")?;
    if let Some(v) = want {
        if !list.iter().any(|r| r.0 == v) {
            return Err(format!("there is no tazuna {v} (the newest is {newest})"));
        }
        return Ok(if v == current { Err(format!("tazuna {current} is already installed")) } else { Ok((v.to_string(), None)) });
    }
    if !older(current, newest) {
        return Ok(Err(format!("tazuna {current} is the newest release")));
    }
    // the newest CI has built for this machine, if it is newer than this one; --wait takes the newest whatever its state
    let ready = list.iter().find(|r| r.1 && older(current, &r.0)).map(|r| r.0.as_str());
    Ok(Ok(match ready {
        _ if wait => (newest.to_string(), None),
        Some(v) if v == newest => (v.to_string(), None),
        Some(v) => (v.to_string(), Some(format!("tazuna {newest} is still being built: run `tazuna upgrade` again in a few minutes, or `tazuna upgrade --wait` to wait for it"))),
        None => (newest.to_string(), None),
    }))
}

/// What `tazuna rollback` installs: VERSION (older than this one), else the version the last upgrade came from, else the
/// newest older release CI has built here. Err: why not.
fn pick_back(current: &str, want: Option<&str>, previous: Option<&str>, list: &[(String, bool)]) -> Result<String, String> {
    if let Some(v) = want {
        if !list.iter().any(|r| r.0 == v) {
            return Err(format!("there is no tazuna {v}"));
        }
        if !older(v, current) {
            return Err(if v == current { format!("tazuna {current} is already installed") } else { format!("{v} is newer than this tazuna ({current}): `tazuna upgrade {v}` installs it") });
        }
        return Ok(v.to_string());
    }
    if let Some(p) = previous.filter(|p| older(p, current) && list.iter().any(|r| r.0 == *p)) {
        return Ok(p.to_string());
    }
    list.iter().find(|r| r.1 && older(&r.0, current)).map(|r| r.0.clone()).ok_or_else(|| format!("there is no release older than {current} to go back to"))
}

/// If `exe` lives inside a package manager's managed tree, return its name and upgrade command so `tazuna upgrade` does
/// not overwrite a file owned by Homebrew or WinGet unless `--force` is passed.
fn managed_install(exe: &Path) -> Option<(&'static str, &'static str)> {
    let norm = exe.to_string_lossy().replace('\\', "/");
    let lower = norm.to_ascii_lowercase();
    if lower.contains("/cellar/tazuna/") || lower.contains("/homebrew/opt/tazuna/") || lower.contains("/linuxbrew/") {
        return Some(("Homebrew", "brew upgrade tazuna"));
    }
    if lower.contains("/microsoft/winget/packages/suwandre.tazuna") || lower.contains("/microsoft/winget/links/") {
        return Some(("WinGet", "winget upgrade suwandre.tazuna"));
    }
    None
}

/// `tazuna upgrade [VERSION] [--wait] [--force]` (or `update`) and `tazuna rollback [VERSION]` (`back`): the newest
/// release CI has finished for this platform, or VERSION, in place of this binary. While CI still builds the newest, the one before it comes, with a word that a
/// newer one is on its way; `--wait` waits for that build instead. A source build (under a cargo target/ directory) or
/// a Homebrew/WinGet install is left alone unless --force.
pub fn upgrade_cli(args: &[String], back: bool) -> anyhow::Result<()> {
    use anyhow::Context;
    let ui = Ui::new();
    let current = env!("CARGO_PKG_VERSION");
    let want = args.iter().find(|a| !a.starts_with('-')).map(|v| v.trim_start_matches('v').to_string());
    let wait = args.iter().any(|a| a == "--wait");
    let force = args.iter().any(|a| a == "--force");
    let asset = asset_name().with_context(|| format!("no tazuna build for {}-{}: build it from source", std::env::consts::OS, std::env::consts::ARCH))?;
    let exe = std::env::current_exe()?.canonicalize()?;
    let shown = exe.to_string_lossy().replace('\\', "/");
    if (shown.contains("/target/release/") || shown.contains("/target/debug/")) && !force {
        anyhow::bail!("this tazuna is a source build ({}): update it with `git pull && cargo build --release`, or `tazuna upgrade --force` to put a release there", exe.display());
    }
    if let Some((mgr, cmd)) = managed_install(&exe).filter(|_| !force) {
        anyhow::bail!("this tazuna was installed with {mgr} ({}): update it with `{cmd}`, or `tazuna upgrade --force` to replace it in place", exe.display());
    }
    let token = github_token();
    let spin = ui.spin(if back { "Looking for the version to go back to…" } else { "Checking for a new tazuna…" });
    let list = releases(token.as_deref());
    spin.stop();
    if !back && want.is_none() && !wait && matches!(list.as_ref().err().and_then(|e| e.downcast_ref::<GithubStatus>()),
        Some(GithubStatus(403 | 429, _))) {
        let (version, url) = latest_download(asset).context("could not find the latest tazuna download after GitHub rejected the release list")?;
        if !older(current, &version) {
            ui.line(&format!("{} tazuna {current} is up to date", ui.paint("32", "✓")));
            return Ok(());
        }
        ui.line(&ui.paint("1", &format!("Upgrading tazuna {current} → {version}")));
        let sums_url = format!("https://github.com/{REPO}/releases/download/v{version}/{CHECKSUMS_ASSET}");
        let sums = github_get(&sums_url, "text/plain", None)
            .ok()
            .and_then(|mut r| r.body_mut().read_to_string().ok());
        let r = github_get(&url, "application/octet-stream", None)?;
        let size = r.headers().get("content-length").and_then(|h| h.to_str().ok()).and_then(|n| n.parse().ok()).unwrap_or(0);
        install_archive(&ui, &exe, asset, &version, r, size, signature(&format!("{url}.sig"), None)?.as_deref(), sums.as_deref())?;
        ui.line(&format!("{} Upgraded to tazuna {version} {}", ui.paint("32", "✓"), ui.paint("2", &format!("({})", exe.display()))));
        record_upgrade(current, &version);
        return Ok(());
    }
    let list = list?;
    let ready: Vec<(String, bool)> = list.iter().map(|(v, r)| (v.clone(), built(r, asset).is_some())).collect();
    let previous = upgrades_file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|r| r["from"].as_str().map(String::from));
    let (version, mut note) = if back {
        (pick_back(current, want.as_deref(), previous.as_deref(), &ready).map_err(|e| anyhow::anyhow!(e))?, None)
    } else {
        // an older VERSION is a rollback: said so, and done by its own command
        if let Some(v) = want.as_deref().filter(|v| older(v, current)) {
            anyhow::bail!("{v} is older than this tazuna ({current}): `tazuna rollback {v}` goes back to it");
        }
        match pick(current, want.as_deref(), wait, &ready).map_err(|e| anyhow::anyhow!(e))? {
            Ok(go) => go,
            Err(done) => {
                ui.line(&format!("{} {done}", ui.paint("32", "✓")));
                return Ok(());
            }
        }
    };
    ui.line(&ui.paint("1", &format!("{} tazuna {current} → {version}", if back { "Rolling back" } else { "Upgrading" })));
    let rel = |v: &str| list.iter().find(|r| r.0 == v).map(|r| r.1.clone());
    let mut release = rel(&version).context("that release went away")?;
    // not built yet for this machine: wait for CI (--wait), or say so
    if built(&release, asset).is_none() {
        anyhow::ensure!(wait, "tazuna {version} is still being built for this machine (CI takes about 5 minutes): `tazuna upgrade{} --wait` installs it once it is ready",
            want.as_ref().map(|v| format!(" {v}")).unwrap_or_default());
        let spin = ui.spin(&format!("Waiting for CI to build tazuna {version} for this machine…"));
        let t0 = std::time::Instant::now();
        let got = loop {
            if t0.elapsed() > std::time::Duration::from_secs(40 * 60) {
                break None;
            }
            std::thread::sleep(std::time::Duration::from_secs(15));
            let s = t0.elapsed().as_secs();
            spin.set(format!("Waiting for CI to build tazuna {version} for this machine… {}m {:02}s", s / 60, s % 60));
            let fresh = github_get(&format!("https://api.github.com/repos/{REPO}/releases/tags/v{version}"), "application/vnd.github+json", token.as_deref())
                .ok().and_then(|mut r| r.body_mut().read_to_string().ok()).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
            if let Some(f) = fresh.filter(|f| built(f, asset).is_some()) {
                break Some(f);
            }
        };
        spin.stop();
        release = got.with_context(|| format!("tazuna {version} was not built within 40 minutes: see https://github.com/{REPO}/actions"))?;
        note = None;
    }
    let (url, size) = built(&release, asset).context("no archive")?;
    let sums = built(&release, CHECKSUMS_ASSET)
        .and_then(|(u, _)| github_get(&u, "application/octet-stream", token.as_deref()).ok())
        .and_then(|mut r| r.body_mut().read_to_string().ok());
    let r = github_get(&url, "application/octet-stream", token.as_deref())?;
    let sig = built(&release, &format!("{asset}.sig")).map_or(Ok(None), |(url, _)| signature(&url, token.as_deref()))?;
    install_archive(&ui, &exe, asset, &version, r, size, sig.as_deref(), sums.as_deref())?;
    ui.line(&format!("{} {} {}", ui.paint("32", "✓"), if back { format!("Rolled back to tazuna {version}") } else { format!("Upgraded to tazuna {version}") },
        ui.paint("2", &format!("({})", exe.display()))));
    if back {
        let newest = &list[0].0;
        ui.line(&format!("{} `tazuna upgrade` brings {newest} back", ui.paint("2", "→")));
        return Ok(());
    }
    // what came: each release between the two, newest first; six here, all kept for the next session's word and rollback
    let span: Vec<&(String, serde_json::Value)> = list.iter().filter(|(v, _)| older(current, v) && !older(&version, v)).collect();
    let notes = if span.is_empty() { vec![] } else { changelog(&version) };
    let title = |v: &str, r: &serde_json::Value| notes.iter().find(|e| e.version == v).map(|e| e.title.clone()).unwrap_or_else(|| headline(r));
    let items: Vec<(String, String)> = span.iter().map(|(v, r)| (v.clone(), title(v, r))).collect();
    for (v, h) in items.iter().take(6) {
        if !h.is_empty() {
            ui.line(&format!("  {} {h}", ui.paint("2", &format!("{v:<8}"))));
        }
    }
    if items.len() > 6 {
        ui.line(&ui.paint("2", &format!("  … {} more", items.len() - 6)));
    }
    if !items.is_empty() {
        ui.line(&ui.paint("2", "  in tazuna: /changelog has every version's notes"));
    }
    record_upgrade(current, &version);
    if let Some(n) = note.take() {
        ui.line(&format!("{} {n}", ui.paint("33", "→")));
    }
    Ok(())
}

fn install_archive(ui: &Ui, exe: &Path, asset: &str, version: &str, mut r: ureq::http::Response<ureq::Body>, size: u64, sig: Option<&str>, checksums: Option<&str>) -> anyhow::Result<()> {
    use anyhow::Context;
    let mut reader = r.body_mut().with_config().limit(200 << 20).reader();
    let mut bytes = Vec::with_capacity(size as usize);
    let mut buf = [0u8; 64 * 1024];
    let mut drawn = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let label = "  Downloading".to_string();
    if !ui.tty {
        println!("  downloading {asset} ({})", mb(size));
    }
    loop {
        let n = std::io::Read::read(&mut reader, &mut buf)?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        if ui.tty && drawn.elapsed() >= std::time::Duration::from_millis(50) {
            drawn = std::time::Instant::now();
            let frac = if size > 0 { (bytes.len() as f64 / size as f64).min(1.0) } else { 0.0 };
            let filled = (frac * 28.0).round() as usize;
            use std::io::Write;
            let mut o = std::io::stdout().lock();
            let _ = write!(o, "\r\x1b[2K{label}  {}{} {:>3}%  {} / {}", ui.paint("36", &"█".repeat(filled)), ui.paint("2", &"░".repeat(28 - filled)),
                (frac * 100.0).round(), mb(bytes.len() as u64), mb(size));
            let _ = o.flush();
        }
    }
    if ui.tty {
        ui.line(&format!("{label}  {} 100%  {}", ui.paint("36", &"█".repeat(28)), mb(bytes.len() as u64)));
    }
    // before a byte of it is unpacked or run
    trusted(&bytes, sig, asset, version)?;
    verify_checksum(&bytes, asset, checksums, require_checksum_env())?;
    let spin = ui.spin(&format!("Installing tazuna {version}…"));
    // unpacked beside the binary: the rename that swaps it in stays on one filesystem
    let dir = exe.parent().context("the binary's folder")?.join(format!(".tazuna-upgrade-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let result = (|| -> anyhow::Result<()> {
        let archive = dir.join(asset);
        std::fs::write(&archive, &bytes)?;
        // tar unpacks both: macOS and Linux have it, Windows 10 and later ship bsdtar, which reads zip
        let flags = if asset.ends_with(".zip") { "-xf" } else { "-xzf" };
        let ok = std::process::Command::new("tar").args([flags, &archive.to_string_lossy(), "-C", &dir.to_string_lossy()]).status()?.success();
        anyhow::ensure!(ok, "tar could not unpack {asset}");
        let new = dir.join(if cfg!(windows) { "tazuna.exe" } else { "tazuna" });
        let out = std::process::Command::new(&new).arg("--version").output().context("running the downloaded tazuna")?;
        anyhow::ensure!(String::from_utf8_lossy(&out.stdout).contains(version), "the downloaded tazuna does not say {version}: left as it was");
        #[cfg(unix)]
        std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        // a running binary cannot be overwritten on Windows but can be renamed: it moves aside and goes on the next start
        if cfg!(windows) {
            std::fs::rename(&exe, exe.with_extension("old.exe"))?;
        }
        std::fs::rename(&new, exe)?;
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    spin.stop();
    result
}

fn record_upgrade(current: &str, version: &str) {
    if let Some(f) = upgrades_file() {
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(f, serde_json::json!({"from": current, "to": version}).to_string());
    }
}

/// Once a day at most: "tazuna X is out" when the newest release is newer than this binary. The check is cached in
/// update-check.json; nothing when offline or with TAZUNA_NO_UPDATE_CHECK.
pub fn update_notice(data: &Path, now: u64) -> Option<String> {
    if quiet() {
        return None;
    }
    let file = data.join("update-check.json");
    let cached: serde_json::Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let newest = match cached["at"].as_u64() {
        Some(at) if now.saturating_sub(at) < 24 * 3600 => cached["latest"].as_str().map(String::from),
        _ => {
            // no token: one call a day is far inside GitHub's 60 an hour, and a launch then starts no `gh` (2026-12-19)
            let found = latest(None).ok();
            let _ = std::fs::write(&file, serde_json::json!({"at": now, "latest": found}).to_string());
            found
        }
    }?;
    let current = env!("CARGO_PKG_VERSION");
    older(current, &newest).then(|| format!("tazuna {newest} is out (this is {current}): `tazuna upgrade` installs it"))
}

/// A CLI tazuna runs: its name, its command, the npm package whose dist-tags name its releases (MonoCode asks
/// registry.npmjs.org the same way), the arguments that update it in place, and the release channel it follows.
pub struct Cli {
    pub name: &'static str,
    pub bin: &'static str,
    npm: &'static str,
    pub update: &'static [&'static str],
    channel: fn() -> String,
}

/// The CLIs whose updates tazuna says and runs (the user, 2026-12-21: Opus and Sonnet 5.6 came with a Claude Code update).
/// Claude Code alone now; another CLI tazuna comes to run goes in here.
pub const CLIS: [Cli; 1] = [Cli { name: "Claude Code", bin: "claude", npm: "@anthropic-ai/claude-code", update: &["update"], channel: claude_channel }];

/// Claude Code's release channel: its `autoUpdatesChannel` setting ("latest", or "stable": a release about a week older),
/// which `claude update` follows too.
fn claude_channel() -> String {
    let settings = crate::platform::home().and_then(|h| std::fs::read_to_string(h.join(".claude/settings.json")).ok());
    let v: serde_json::Value = settings.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    v["autoUpdatesChannel"].as_str().filter(|c| !c.is_empty()).unwrap_or("latest").to_string()
}

/// A CLI as installed and as released: `newest` None when the registry could not be asked.
#[derive(Debug, PartialEq)]
pub struct CliVersion {
    pub name: String,
    pub bin: String,
    pub installed: String,
    pub newest: Option<String>,
}

impl CliVersion {
    /// A newer release is out.
    pub fn behind(&self) -> bool {
        self.newest.as_deref().is_some_and(|n| older(&self.installed, n))
    }

    /// The command that updates it ("claude update").
    pub fn command(&self) -> String {
        let cli = CLIS.iter().find(|c| c.bin == self.bin);
        std::iter::once(self.bin.as_str()).chain(cli.map(|c| c.update.iter().copied()).into_iter().flatten()).collect::<Vec<_>>().join(" ")
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({"name": self.name, "bin": self.bin, "installed": self.installed, "newest": self.newest, "behind": self.behind(), "command": self.command()})
    }
}

/// The version in what `--version` prints: "2.1.354 (Claude Code)" is 2.1.354.
fn version_in(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == ',').map(|w| w.trim_start_matches('v'))
        .find(|w| w.split('.').count() >= 2 && w.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))).map(String::from)
}

/// The newest release on `channel`, from the npm registry's dist-tags for `package` (56 bytes for Claude Code).
fn npm_newest(package: &str, channel: &str) -> anyhow::Result<String> {
    let http: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(15))).build().into();
    let tags: serde_json::Value = serde_json::from_str(&http.get(&format!("https://registry.npmjs.org/-/package/{package}/dist-tags")).call()?.body_mut().read_to_string()?)?;
    let v = tags[channel].as_str().or(tags["latest"].as_str()).ok_or_else(|| anyhow::anyhow!("no {channel} release of {package}"))?;
    version_in(v).ok_or_else(|| anyhow::anyhow!("{package}: no version in {v}"))
}

/// The CLIs in CLIS that are on this machine, each as installed and as released. The registry is asked once a day at most
/// (`fresh`: now, as when the user asks), kept in cli-check.json; the installed version is read again (`--version`) only
/// when the program changed (`platform::install_mark`): an update made outside tazuna is seen at once. Nothing with
/// TAZUNA_NO_UPDATE_CHECK. `mark`, `version` and `newest` stand in for the program's file, `--version` and the registry
/// (tests).
fn cli_versions_with(data: &Path, now: u64, fresh: bool, mark: impl Fn(&Cli) -> Option<String>, version: impl Fn(&Cli) -> Option<String>,
    newest: impl Fn(&Cli, &str) -> Option<String>) -> Vec<CliVersion> {
    if quiet() {
        return vec![];
    }
    let file = data.join("cli-check.json");
    let mut kept: serde_json::Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let mut out = vec![];
    for cli in &CLIS {
        let Some(mark) = mark(cli) else { continue };
        let k = kept[cli.bin].take();
        let Some(have) = (if k["mark"] == mark.as_str() { k["installed"].as_str().map(String::from) } else { None }).or_else(|| version(cli)) else { continue };
        let channel = (cli.channel)();
        let asked = k["at"].as_u64().filter(|at| !fresh && k["channel"] == channel.as_str() && now.saturating_sub(*at) < 24 * 3600);
        let (newest, at) = match asked {
            Some(at) => (k["newest"].as_str().map(String::from), at),
            None => match newest(cli, &channel) {
                Some(n) => (Some(n), now),
                // offline: the last answer stands, asked again next time
                None => (k["newest"].as_str().map(String::from), 0),
            },
        };
        kept[cli.bin] = serde_json::json!({"mark": mark, "installed": have, "channel": channel, "newest": newest, "at": at});
        out.push(CliVersion { name: cli.name.into(), bin: cli.bin.into(), installed: have, newest });
    }
    let _ = std::fs::write(&file, kept.to_string());
    out
}

pub fn cli_versions(data: &Path, now: u64, fresh: bool) -> Vec<CliVersion> {
    cli_versions_with(data, now, fresh, |cli| crate::platform::install_mark(cli.bin),
        |cli| crate::accounts::cli_text(cli.bin, &["--version"], 10).and_then(|t| version_in(&t)), |cli, channel| npm_newest(cli.npm, channel).ok())
}

/// "Claude Code 2.1.355 is out (this is 2.1.354)…": a session's notice for each CLI with a newer release.
pub fn cli_notices(data: &Path, now: u64) -> Vec<String> {
    cli_versions(data, now, false).into_iter().filter(CliVersion::behind).map(|c| format!("{} {} is out (this is {}): `{}` installs it; \
        a conversation already open runs the one it started with until tazuna restarts", c.name, c.newest.as_deref().unwrap_or_default(), c.installed, c.command())).collect()
}

/// `tazuna clis [--fresh]`: the CLIs as JSON, for the desktop app (its "Claude Code X is out"); `tazuna clis update NAME`:
/// runs the CLI's own update, then says the version before and after, reads claude's models again, and exits 1 when the
/// update failed.
pub fn clis_cli(args: &[String]) -> anyhow::Result<()> {
    let data = crate::labels::dir()?;
    let _ = std::fs::create_dir_all(&data);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    match args.first().map(String::as_str) {
        Some("update") => {
            let bin = args.get(1).map(String::as_str).unwrap_or("claude");
            let cli = CLIS.iter().find(|c| c.bin == bin || c.name.eq_ignore_ascii_case(bin)).ok_or_else(|| anyhow::anyhow!("tazuna updates {}, not {bin}",
                CLIS.iter().map(|c| c.bin).collect::<Vec<_>>().join(", ")))?;
            let before = cli_versions(&data, now, false).into_iter().find(|c| c.bin == cli.bin).map(|c| c.installed);
            let (ok, output) = run_update(cli);
            // its version read again whatever its file says: an update that left the file's size and time is still one
            let file = data.join("cli-check.json");
            if let Some(mut kept) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).filter(|k| k[cli.bin].is_object()) {
                kept[cli.bin]["mark"] = serde_json::Value::Null;
                let _ = std::fs::write(&file, kept.to_string());
            }
            let after = cli_versions(&data, now, false).into_iter().find(|c| c.bin == cli.bin);
            let models_changed = cli.bin == "claude" && crate::models::refresh_claude_models(u64::MAX);
            println!("{}", serde_json::json!({"name": cli.name, "bin": cli.bin, "ok": ok, "before": before, "after": after.as_ref().map(|c| &c.installed),
                "newest": after.as_ref().and_then(|c| c.newest.as_ref()), "output": output, "models_changed": models_changed}));
            if !ok {
                std::process::exit(1);
            }
        }
        Some("--fresh") | None => {
            let list: Vec<serde_json::Value> = cli_versions(&data, now, args.iter().any(|a| a == "--fresh")).iter().map(CliVersion::json).collect();
            println!("{}", serde_json::Value::from(list));
        }
        Some(other) => anyhow::bail!("tazuna clis [--fresh] | tazuna clis update NAME (not {other})"),
    }
    Ok(())
}

/// The CLI's own update, with no input (its question, if it asks one, ends it), for 15 minutes at most: Claude Code's
/// native build downloads ~300 MB. Whether it ended well, and what it said (its last lines).
fn run_update(cli: &Cli) -> (bool, String) {
    let mut cmd = std::process::Command::new(cli.bin);
    cmd.args(cli.update).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    if let Some(h) = crate::platform::home() {
        cmd.current_dir(h);
    }
    let (child, tree) = match crate::platform::spawn_tree(&mut cmd) {
        Ok(c) => c,
        Err(e) => return (false, format!("could not start {}: {e}", cli.bin)),
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let _ = tx.send(child.wait_with_output()); });
    match rx.recv_timeout(std::time::Duration::from_secs(15 * 60)) {
        Ok(Ok(o)) => {
            let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            let tail: Vec<&str> = text.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
            (o.status.success(), tail[tail.len().saturating_sub(12)..].join("\n"))
        }
        Ok(Err(e)) => (false, e.to_string()),
        Err(_) => {
            tree.kill();
            (false, format!("`{} {}` took over 15 minutes and was stopped", cli.bin, cli.update.join(" ")))
        }
    }
}

/// Windows: the binary an upgrade moved aside, removed on the next start.
pub fn clean_old() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old.exe"));
    }
}

pub fn notices(claude: Option<&str>, model: Option<&str>, state: &Path, opened: SystemTime) -> Vec<String> {
    let mut out = vec![];
    if let Some(v) = claude {
        let last = std::fs::read_to_string(state).unwrap_or_default();
        let last = last.trim();
        // only a newer version is news, and the file keeps the newest seen: a window open for days still runs the claude
        // it started with, and its next turn read as "updated: 2.1.325 → 2.1.323" after newer sessions (2026-11-16)
        if last.is_empty() || older(last, v) {
            if !last.is_empty() {
                out.push(format!("Claude Code updated: {last} → {v}"));
            }
            let _ = std::fs::write(state, v);
        }
        if older(v, MIN_CLAUDE) {
            out.push(format!("Claude Code {v} is older than tazuna needs ({MIN_CLAUDE}): run `claude update`"));
        }
    }
    if let Some(m) = model.filter(|m| crate::models::new_claude(m)) {
        out.push(format!("{m} is not in the model list tazuna last read from claude: it runs, and /model lists it once claude does"));
    }
    let rebuilt = std::env::current_exe().and_then(std::fs::metadata).and_then(|m| m.modified()).is_ok_and(|t| t > opened);
    if rebuilt {
        out.push("tazuna was rebuilt since this window opened: restart it to use the new build".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_platform_has_a_release_archive() {
        let name = super::asset_name();
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            assert_eq!(name, Some("tazuna-aarch64-apple-darwin.tar.gz"));
        }
        assert!(super::older("0.1.75", "0.1.76") && !super::older("0.1.76", "0.1.76") && super::older("0.1.9", "0.1.10"));
    }

    /// An archive is what CI signed for this system and this version, or it is not installed.
    #[test]
    fn an_archive_is_installed_only_with_its_own_signature() {
        // made with a key of its own: `tauri signer sign --app-version 9.8.7` on "a small archive"
        let (key, sig) = ("RWQdg4V3oCWFDdHY4zIIb45himKhZNUUKg1foH3BlUFLFJzZwn/nF8bf", "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRZGc0VjNvQ1dGRGYyMUdpdmdHQkJESWdRM2FmWnJ1cWFyVHA5RHZtR2FhSUh6V21EcVd1bnA2MS9hWUR0RFVQWkRZci94VGh6RlYxOXBwTzljbDUwTmloMm96eDgvd2c4PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NDc1NjkwCWZpbGU6dGF6dW5hLXg4Nl82NC11bmtub3duLWxpbnV4LWdudS50YXIuZ3oJdmVyc2lvbjo5LjguNwpOaFVTNE9LYVBva2V1VHdUb3NSYVJDMkdaVnZHVGxCM2pMZTY5U2JyR3RuRmxaS0RNUlJPQUpqVjdtVGszTHp6RFBGZVViY3J5QzA3N3VCTmxpNFFEdz09Cg==");
        let (asset, bytes) = ("tazuna-x86_64-unknown-linux-gnu.tar.gz", b"a small archive".as_slice());
        assert_eq!(signed(key, bytes, sig, asset, "9.8.7"), Ok(()));
        assert_eq!(signed(key, bytes, &format!("{sig}\n"), asset, "9.8.7"), Ok(()));
        for (key, bytes, sig, asset, version, what) in [
            (key, b"a small Archive".as_slice(), sig, asset, "9.8.7", "another file"), (key, b"".as_slice(), sig, asset, "9.8.7", "an empty one"), (RELEASE_KEY, bytes, sig, asset, "9.8.7", "another key"),
            (key, bytes, sig, asset, "9.9.0", "an old build as a new version"), (key, bytes, sig, "tazuna-aarch64-apple-darwin.tar.gz", "9.8.7", "another system's"),
            (key, bytes, "", asset, "9.8.7", "nothing"), (key, bytes, "<html>", asset, "9.8.7", "a page"), (key, bytes, &sig[..200], asset, "9.8.7", "half a signature"),
        ] {
            assert!(signed(key, bytes, sig, asset, version).is_err(), "{what}");
        }
        // the version's own note cannot be written anew: it is signed with the file's signature
        let text = String::from_utf8(crate::browse::unbase64(sig).unwrap()).unwrap().replace("9.8.7", "9.9.0");
        assert!(signed(key, bytes, &crate::platform::base64(text.as_bytes()), asset, "9.9.0").is_err());
        // without one: only the versions from before there were any
        assert!(trusted(bytes, None, asset, "0.20.2").is_ok());
        for v in [SIGNED_FROM, "0.99.0", "1.0.0"] {
            assert!(trusted(bytes, None, asset, v).unwrap_err().to_string().contains("no signature"), "{v}");
        }
        assert!(trusted(bytes, Some(sig), asset, "0.20.2").is_err(), "one that is there has to be right");
        // the desktop's updater and `tazuna upgrade` trust the same key
        let conf: serde_json::Value = serde_json::from_str(include_str!("../desktop/src-tauri/tauri.conf.json")).unwrap();
        let text = String::from_utf8(crate::browse::unbase64(conf["plugins"]["updater"]["pubkey"].as_str().unwrap()).unwrap()).unwrap();
        assert_eq!(text.lines().last(), Some(RELEASE_KEY));
        assert_eq!(conf["plugins"]["updater"]["requireSignedVersion"], true);
    }

    #[test]
    fn latest_download_redirect_must_name_a_cli_release_and_the_requested_asset() {
        let asset = "tazuna-aarch64-apple-darwin.tar.gz";
        let prefix = format!("https://github.com/{REPO}/releases/download");
        assert_eq!(latest_download_version(&format!("{prefix}/v0.1.211/{asset}"), asset), Some("0.1.211"));
        for tag in ["desktop-v0.1.211", "v0.1.211-rc.1", "v0..211"] {
            assert_eq!(latest_download_version(&format!("{prefix}/{tag}/{asset}"), asset), None, "{tag}");
        }
        assert_eq!(latest_download_version(&format!("{prefix}/v0.1.211/wrong.tar.gz"), asset), None);
        assert_eq!(latest_download_version(&format!("https://example.com/{REPO}/releases/download/v0.1.211/{asset}"), asset), None);
    }

    #[test]
    fn upgrade_takes_the_newest_built_release_or_the_one_asked_for() {
        let l = |xs: &[(&str, bool)]| xs.iter().map(|(v, b)| (v.to_string(), *b)).collect::<Vec<_>>();
        let building = l(&[("0.1.165", false), ("0.1.164", true), ("0.1.163", true)]);
        let (v, note) = pick("0.1.163", None, false, &building).unwrap().unwrap();
        assert!(v == "0.1.164" && note.unwrap().contains("0.1.165 is still being built"), "the newest built one, and a word on the next");
        assert_eq!(pick("0.1.163", None, true, &building).unwrap().unwrap().0, "0.1.165", "--wait waits for the newest");
        assert_eq!(pick("0.1.164", None, false, &building).unwrap().unwrap().0, "0.1.165", "nothing built is newer: the newest (it says it is building)");
        assert_eq!(pick("0.1.165", None, false, &building).unwrap().unwrap_err(), "tazuna 0.1.165 is the newest release");
        assert_eq!(pick("0.1.165", Some("0.1.163"), false, &building).unwrap().unwrap().0, "0.1.163", "an older one when asked");
        assert!(pick("0.1.165", Some("0.1.99"), false, &building).unwrap_err().contains("no tazuna 0.1.99"));
        assert!(pick("0.1.163", Some("0.1.163"), false, &building).unwrap().unwrap_err().contains("already installed"));
        assert_eq!(pick("0.1.160", None, false, &l(&[("0.1.165", true), ("0.1.164", true)])).unwrap().unwrap(), ("0.1.165".to_string(), None));
    }

    #[test]
    fn rollback_goes_to_the_version_asked_for_or_the_one_before() {
        let l = |xs: &[(&str, bool)]| xs.iter().map(|(v, b)| (v.to_string(), *b)).collect::<Vec<_>>();
        let list = l(&[("0.1.167", true), ("0.1.166", true), ("0.1.165", true), ("0.1.151", true)]);
        assert_eq!(pick_back("0.1.167", None, Some("0.1.151"), &list).unwrap(), "0.1.151", "where the last upgrade came from");
        assert_eq!(pick_back("0.1.167", None, None, &list).unwrap(), "0.1.166", "else the release before");
        assert_eq!(pick_back("0.1.167", Some("0.1.165"), Some("0.1.151"), &list).unwrap(), "0.1.165");
        assert!(pick_back("0.1.166", Some("0.1.167"), None, &list).unwrap_err().contains("`tazuna upgrade 0.1.167`"));
        assert!(pick_back("0.1.151", None, None, &list).unwrap_err().contains("no release older"));
    }

    #[test]
    fn the_changelog_reads_as_versions_with_titles_and_notes() {
        let e = entries("# Changelog\n\nintro\n\n## 0.1.167 (2026-11-17): names fold\n\n- one\n- two\n\n## 0.1.166 (2026-11-17): upgrade\n\n- three\n");
        assert_eq!(e.iter().map(|e| (e.version.as_str(), e.title.as_str(), e.notes.as_str())).collect::<Vec<_>>(),
            [("0.1.167", "names fold", "- one\n- two"), ("0.1.166", "upgrade", "- three")]);
    }

    #[test]
    fn the_first_session_on_a_newer_tazuna_says_what_it_brought() {
        let items: Vec<(String, String)> = (0..6).map(|i| (format!("0.1.{}", 170 - i), format!("change {i}"))).collect();
        let text = news_text("0.1.151", "0.1.170", &items);
        assert_eq!(text, "updated from 0.1.151 (6 versions): change 0   /changelog has the rest");
        assert_eq!(news_text("0.1.169", "0.1.170", &items[..1]), "updated from 0.1.169: change 0   /changelog");
        assert!(!text.contains("0.1.170"), "the welcome says the version once");
        // the first run ever and a run on the same version say nothing; the file then holds this version
        let dir = std::env::temp_dir().join(format!("tazuna-news-{}", std::process::id()));
        assert!(update_news(&dir).is_none() && update_news(&dir).is_none());
        assert_eq!(std::fs::read_to_string(dir.join("last-version")).unwrap(), env!("CARGO_PKG_VERSION"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_cli_says_its_version_in_words() {
        assert_eq!(["2.1.354 (Claude Code)", "codex-cli 0.80.0", "v1.2.3\n", "nothing here", "1.x"].map(version_in),
            [Some("2.1.354".into()), Some("0.80.0".into()), Some("1.2.3".into()), None, None]);
    }

    #[test]
    fn a_newer_claude_code_is_seen_with_one_registry_call_a_day() {
        use std::cell::{Cell, RefCell};
        let dir = std::env::temp_dir().join(format!("tazuna-cli-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::fs::remove_file(dir.join("cli-check.json"));
        let (mark, installed, newest) = (RefCell::new("a".to_string()), RefCell::new("2.1.354".to_string()), RefCell::new(Some("2.1.355".to_string())));
        let (read, asked) = (Cell::new(0), Cell::new(0));
        let check = |now: u64, fresh: bool| cli_versions_with(&dir, now, fresh, |_| Some(mark.borrow().clone()),
            |_| { read.set(read.get() + 1); Some(installed.borrow().clone()) }, |_, _| { asked.set(asked.get() + 1); newest.borrow().clone() });
        let day = 24 * 3600;
        let c = check(1000, false);
        assert_eq!((c[0].installed.as_str(), c[0].newest.as_deref(), c[0].behind(), c[0].command().as_str()), ("2.1.354", Some("2.1.355"), true, "claude update"));
        assert_eq!(c[0].json()["behind"], true);
        assert!(check(1000 + day - 1, false)[0].behind() && (read.get(), asked.get()) == (1, 1), "within a day: nothing run, nothing asked");
        // updated outside tazuna: the program changed, so its version is read again at once; the registry waits its day
        (*mark.borrow_mut(), *installed.borrow_mut()) = ("b".into(), "2.1.355".into());
        assert!(!check(2000, false)[0].behind() && (read.get(), asked.get()) == (2, 1));
        // the user asks: the registry now
        *newest.borrow_mut() = Some("2.1.356".into());
        assert!(check(2000, true)[0].behind() && asked.get() == 2);
        // offline: the last answer stands, and the registry is asked again on the next check
        *newest.borrow_mut() = None;
        assert_eq!(check(2000 + 2 * day, false)[0].newest.as_deref(), Some("2.1.356"));
        assert_eq!(check(2000 + 2 * day, false)[0].newest.as_deref(), Some("2.1.356"));
        assert_eq!(asked.get(), 4, "asked at each check until it answers");
        // not installed: not listed
        *mark.borrow_mut() = String::new();
        assert!(cli_versions_with(&dir, 0, false, |_| None, |_| None, |_, _| None).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn says_what_changed_once() {
        let state = std::env::temp_dir().join(format!("tazuna-claude-version-{}", std::process::id()));
        let _ = std::fs::remove_file(&state);
        let later = SystemTime::now() + std::time::Duration::from_secs(3600);
        assert!(notices(Some("2.1.314"), Some("claude-opus-5-6"), &state, later).is_empty(), "first session: nothing to compare");
        assert_eq!(notices(Some("2.1.318"), Some("claude-opus-5-6"), &state, later), ["Claude Code updated: 2.1.314 → 2.1.318"]);
        assert!(notices(Some("2.1.318"), None, &state, later).is_empty(), "said once");
        assert!(notices(Some("2.1.316"), None, &state, later).is_empty(), "an older claude (a window open since before the update) is no update");
        assert_eq!(std::fs::read_to_string(&state).unwrap(), "2.1.318", "the newest seen stays");
        let n = notices(Some("2.1.200"), Some("claude-opus-6-0"), &state, later);
        assert!(n[0].contains("older than tazuna needs") && n[1].starts_with("claude-opus-6-0 is not in"), "{n:?}");
        assert!(notices(None, None, &state, SystemTime::UNIX_EPOCH).iter().any(|n| n.starts_with("tazuna was rebuilt")));
        assert!(older("2.1.99", "2.1.292") && !older("2.1.318", "2.1.292") && !older("2.2.0", "2.1.292"));
        let _ = std::fs::remove_file(&state);
    }

    #[test]
    fn verifies_release_sha256_checksums() {
        let empty_sha = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let abc_sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_hex(b""), empty_sha);
        assert_eq!(sha256_hex(b"abc"), abc_sha);

        let manifest = format!(
            "# comment\n{empty_sha}  tazuna-x86_64-unknown-linux-gnu.tar.gz\n{abc_sha} *./tazuna-aarch64-apple-darwin.tar.gz\nnot-hex  bad.tar.gz\n"
        );
        assert_eq!(checksum_for(&manifest, "tazuna-x86_64-unknown-linux-gnu.tar.gz"), Some(empty_sha));
        assert_eq!(checksum_for(&manifest, "tazuna-aarch64-apple-darwin.tar.gz"), Some(abc_sha));
        assert_eq!(checksum_for(&manifest, "bad.tar.gz"), None);

        assert!(verify_checksum(b"abc", "tazuna-aarch64-apple-darwin.tar.gz", Some(&manifest), true).is_ok());
        assert!(verify_checksum(b"xyz", "tazuna-aarch64-apple-darwin.tar.gz", Some(&manifest), false).is_err());
        assert!(verify_checksum(b"abc", "missing.tar.gz", Some(&manifest), false).is_err());
        assert!(verify_checksum(b"abc", "tazuna-aarch64-apple-darwin.tar.gz", None, false).is_ok());
        assert!(verify_checksum(b"abc", "tazuna-aarch64-apple-darwin.tar.gz", None, true).is_err());
    }

    #[test]
    fn detects_homebrew_and_winget_managed_installs() {
        assert_eq!(
            managed_install(Path::new("/opt/homebrew/Cellar/tazuna/0.39.0/bin/tazuna")),
            Some(("Homebrew", "brew upgrade tazuna"))
        );
        assert_eq!(
            managed_install(Path::new("/usr/local/Cellar/tazuna/0.39.0/bin/tazuna")),
            Some(("Homebrew", "brew upgrade tazuna"))
        );
        assert_eq!(
            managed_install(Path::new("/home/linuxbrew/.linuxbrew/Cellar/tazuna/0.39.0/bin/tazuna")),
            Some(("Homebrew", "brew upgrade tazuna"))
        );
        assert_eq!(
            managed_install(Path::new(r"C:\Users\alice\AppData\Local\Microsoft\WinGet\Packages\suwandre.tazuna_Microsoft.Winget.Source_8wekyb3d8bbwe\tazuna.exe")),
            Some(("WinGet", "winget upgrade suwandre.tazuna"))
        );
        assert_eq!(
            managed_install(Path::new(r"C:\Users\alice\AppData\Local\Microsoft\WinGet\Links\tazuna.exe")),
            Some(("WinGet", "winget upgrade suwandre.tazuna"))
        );
        assert_eq!(managed_install(Path::new("/usr/local/bin/tazuna")), None);
        assert_eq!(managed_install(Path::new("/Users/alice/.local/bin/tazuna")), None);
    }
}
