//! Repos whose hooks, skills, commands and MCP servers may run on this machine. Like Claude Code's "trust this folder?",
//! asked once per repo and remembered in ~/.local/share/tazuna/trusted.json.
//!
//! And, a smaller yes, the folders whose own checks (their type check, their tests) tazuna may run by itself after a change:
//! checks.json beside it. Every folder tazuna has worked in counts as one, an empty folder too, and the user allows the others
//! (`/verify on`, the window's "Allow checks"). Until 0.22.0 they ran in any folder, a stranger's just cloned included, before
//! the first message was answered. In such a new folder git's own settings are looked at too: some start a program with every
//! `git status` (`git_programs`).

use anyhow::Result;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

fn key(cwd: &Path) -> String {
    cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf()).to_string_lossy().into_owned()
}

fn list(base: &Path) -> Vec<String> {
    std::fs::read_to_string(base.join("trusted.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn is_trusted(base: &Path, cwd: &Path) -> bool {
    list(base).contains(&key(cwd))
}

pub fn trust(base: &Path, cwd: &Path) -> Result<()> {
    let mut l = list(base);
    let k = key(cwd);
    if !l.contains(&k) {
        l.push(k);
        std::fs::create_dir_all(base)?;
        std::fs::write(base.join("trusted.json"), serde_json::to_string_pretty(&l)?)?;
    }
    Ok(())
}

fn whole(p: &Path) -> PathBuf {
    // (git is given files by these paths: with Windows' own form of them every repository's settings read as broken, and git was
    // off in each new folder)
    p.canonicalize().map_or_else(|_| p.to_path_buf(), crate::platform::plain_path)
}

/// The work tree's top above `here` and its git folder, by looking for `.git` alone: no git command runs before its settings
/// are known.
fn git_of(here: &Path) -> Option<(PathBuf, PathBuf)> {
    here.ancestors().find_map(|d| {
        let dot = d.join(".git");
        let git = if dot.metadata().ok()?.is_file() { d.join(std::fs::read_to_string(&dot).ok()?.strip_prefix("gitdir:")?.trim()) } else { dot };
        Some((d.to_path_buf(), whole(&git)))
    })
}

/// The git folder a worktree shares with its repository, itself where it is none.
fn shared(git: &Path) -> PathBuf {
    std::fs::read_to_string(git.join("commondir")).map_or_else(|_| git.to_path_buf(), |c| whole(&git.join(c.trim())))
}

/// What a yes to the checks is for: the repository, for all its folders and worktrees; the folder alone outside one, and where
/// the home folder is the repository.
fn place(cwd: &Path) -> PathBuf {
    let here = whole(cwd);
    let home = crate::platform::home().map(|h| whole(&h));
    let Some((top, git)) = git_of(&here).filter(|(t, _)| Some(t) != home.as_ref()) else { return here };
    let all = shared(&git);
    // (a worktree says whose it is, and that repository has to know of it: a folder from elsewhere can say anything)
    if all != git && std::fs::read_to_string(git.join("gitdir")).is_ok_and(|b| whole(&git.join(b.trim())) == whole(&top.join(".git"))) {
        return if all.file_name().is_some_and(|n| n == ".git") { all.parent().map_or(top, Path::to_path_buf) } else { all };
    }
    top
}

/// The folders whose checks may run. Written at the first start that has none: those of the run log (`runs.jsonl`).
fn known(base: &Path) -> Vec<String> {
    let file = base.join("checks.json");
    if let Some(l) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        return l;
    }
    let mut at = std::collections::BTreeSet::new();
    if let Ok(log) = std::fs::File::open(base.join("runs.jsonl")) {
        const CWD: &[u8] = b"\"cwd\":";
        for line in BufReader::new(log).split(b'\n').map_while(Result::ok) {
            // (the key alone: in a message's text its quotes are escaped)
            if let Some(i) = line.windows(CWD.len()).position(|w| w == CWD)
                && let Some(Ok(d)) = serde_json::Deserializer::from_slice(&line[i + CWD.len()..]).into_iter::<String>().next() {
                at.insert(d);
            }
        }
    }
    let l: Vec<String> = at.iter().map(Path::new).filter(|d| d.is_dir()).map(|d| key(&place(d))).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let _ = write_known(base, &l);
    l
}

fn write_known(base: &Path, l: &[String]) -> Result<()> {
    std::fs::create_dir_all(base)?;
    let tmp = base.join(format!("checks.json.{}", std::process::id()));
    std::fs::write(&tmp, serde_json::to_string_pretty(l)?)?;
    Ok(std::fs::rename(&tmp, base.join("checks.json"))?)
}

/// Whether tazuna may run this folder's own checks by itself.
pub fn checks(base: &Path, cwd: &Path) -> bool {
    let at = place(cwd);
    is_trusted(base, cwd) || is_trusted(base, &at) || known(base).contains(&key(&at))
}

pub fn allow_checks(base: &Path, cwd: &Path) -> Result<()> {
    let (mut l, k) = (known(base), key(&place(cwd)));
    if !l.contains(&k) {
        l.push(k);
        write_known(base, &l)?;
    }
    Ok(())
}

/// Nothing here yet that could run: a project about to be made. (Git's own folder does not count, its settings do.)
fn empty(cwd: &Path) -> bool {
    const NOTHING: [&str; 4] = [".git", ".gitignore", ".ds_store", "desktop.ini"];
    std::fs::read_dir(cwd).is_ok_and(|mut r| r.all(|e| e.is_ok_and(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        NOTHING.contains(&n.as_str()) || n.starts_with("readme") || n.starts_with("license")
    })))
}

/// What a session may do by itself in the folder it starts in.
#[derive(Debug, PartialEq)]
pub enum Start {
    /// Run its checks.
    Known,
    /// Not run its checks, until the user says so.
    New,
    /// Nor any git command: these settings of the repository's own start programs.
    Runs(String),
}

/// Found before the first git command. `sure`: the user has said it (`--trust`).
pub fn enter(base: &Path, cwd: &Path, sure: bool) -> Start {
    if sure || checks(base, cwd) {
        return Start::Known;
    }
    let programs = git_programs(cwd);
    if !programs.is_empty() {
        let more = if programs.len() > 3 { format!(" and {} more", programs.len() - 3) } else { String::new() };
        return Start::Runs(format!("git settings that start a program ({}{more})", programs[..programs.len().min(3)].join(", ")));
    }
    if empty(cwd) && allow_checks(base, cwd).is_ok() {
        return Start::Known;
    }
    Start::New
}

const NO_GIT: &str = "/dev/null/this-folder-is-not-trusted-yet";

/// Whether git is held here (`Start::Runs`, and no yes to it).
pub fn held() -> bool {
    std::env::var_os("GIT_DIR").is_some_and(|d| d == NO_GIT)
}

/// What every git command of this process gets for such a start, tazuna's and the agent's. To be called before the first thread.
pub fn hold(start: &Start, cwd: &Path) {
    let set = |k: String, v: &str| {
        // SAFETY: before this process starts any thread
        unsafe { std::env::set_var(k, v) }
    };
    match start {
        Start::Known => {}
        // no git command finds this repository until the user trusts it. (Its settings overridden instead, a filter that
        // encrypts would let a commit through in the clear.) A folder that can be neither found nor made
        Start::Runs(_) => set("GIT_DIR".into(), NO_GIT),
        // a clone can hold a whole git folder as plain files; a git command inside that would take its settings
        Start::New if !cwd.join("HEAD").is_file() => {
            // (after the settings the user's own variables hold)
            let n: usize = std::env::var("GIT_CONFIG_COUNT").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
            set(format!("GIT_CONFIG_KEY_{n}"), "safe.bareRepository");
            set(format!("GIT_CONFIG_VALUE_{n}"), "explicit");
            set("GIT_CONFIG_COUNT".into(), &(n + 1).to_string());
        }
        Start::New => {}
    }
}

/// The settings in the repository's own git folder that start a program when it is only read (a status, a diff, a log). A clone
/// brings none; a folder that came with its `.git` may.
fn git_programs(cwd: &Path) -> Vec<String> {
    let here = whole(cwd);
    let Some(git) = git_of(&here).map(|g| g.1).or_else(|| here.join("HEAD").is_file().then(|| here.clone())) else { return vec![] };
    let all = shared(&git);
    let mut found = std::collections::BTreeSet::new();
    let mut folders = vec![all.clone()];
    if git != all { folders.push(git) }
    // a submodule's settings count with a status of the whole
    let mut to_see = vec![all.join("modules")];
    while let Some(d) = to_see.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
            if folders.len() > 500 { break }
            if e.path().join("HEAD").is_file() { folders.push(e.path()) }
            if !matches!(e.file_name().to_str(), Some("objects" | "refs" | "logs" | "hooks")) { to_see.push(e.path()) }
        }
    }
    for f in folders {
        let mut hooks = f.join("hooks");
        let set: Vec<(String, String)> = ["config", "config.worktree"].iter().filter(|c| f.join(c).is_file()).flat_map(|c| settings(&f.join(c))).collect();
        let promised = set.iter().any(|(k, _)| k.ends_with(".promisor") || k == "extensions.partialclone");
        for (k, v) in &set {
            if starts_program(k, v, promised) { found.insert(k.clone()); }
            if k == "core.hookspath" { hooks = here.join(v) }
        }
        for h in ["post-index-change", "reference-transaction"] {
            if hooks.join(h).exists() { found.insert(format!("the {h} hook")); }
        }
    }
    found.into_iter().collect()
}

/// A git config file's settings, those it includes too; names in small letters but for a part between dots.
fn settings(file: &Path) -> Vec<(String, String)> {
    let Ok(out) = std::process::Command::new("git").args(["config", "--includes", "--null", "--list", "--file"]).arg(file).current_dir(file.parent().unwrap_or(file))
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output() else { return vec![] };
    if !out.status.success() {
        return vec![("a config git cannot read".into(), String::new())];
    }
    String::from_utf8_lossy(&out.stdout).split('\0').filter(|s| !s.is_empty()).map(|s| s.split_once('\n').map_or((s.to_string(), String::new()), |(k, v)| (k.into(), v.into()))).collect()
}

fn starts_program(k: &str, v: &str, promised: bool) -> bool {
    let (first, last) = (k.split('.').next().unwrap_or_default(), k.rsplit('.').next().unwrap_or_default());
    match (first, last) {
        ("core", "fsmonitor") => !matches!(v.to_ascii_lowercase().as_str(), "" | "true" | "false" | "yes" | "no" | "on" | "off" | "0" | "1"),
        // (git-lfs sets its own in each clone: a program of the user's, by its name)
        ("filter", "clean" | "smudge" | "process") => !v.is_empty() && !(v.starts_with("git-lfs ") && v.chars().all(|c| c.is_ascii_alphanumeric() || " -%".contains(c))),
        ("diff", "external" | "command" | "textconv") | ("gpg", "program") => !v.is_empty(),
        // what is missing from a partial clone is fetched as it is read
        ("core", "sshcommand" | "gitproxy") | ("remote", "uploadpack" | "vcs") | ("protocol", "allow") => promised,
        // (its condition may be true elsewhere than here)
        ("includeif", _) | ("a config git cannot read", _) => true,
        _ => false,
    }
}

/// Asks on the terminal (before the UI starts). Only an explicit yes trusts.
pub fn ask(cwd: &Path, what: &str) -> bool {
    use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode, is_raw_mode_enabled};
    use std::io::Write;
    // a live session has the terminal in raw mode from its start (main.rs): the answer is a line, read as the terminal
    // reads lines
    let raw = is_raw_mode_enabled().unwrap_or(false);
    let _ = disable_raw_mode();
    print!("{} has {what}, which can run commands on this machine.\nTrust this repo? [y/N] ", key(cwd));
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    let yes = std::io::stdin().read_line(&mut answer).is_ok() && matches!(answer.trim().to_lowercase().as_str(), "y" | "yes");
    if raw {
        let _ = enable_raw_mode();
    }
    yes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_trusted_repos() {
        let base = std::env::temp_dir().join(format!("tazuna-trust-{}", std::process::id()));
        let repo = base.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        assert!(!is_trusted(&base, &repo));
        trust(&base, &repo).unwrap();
        trust(&base, &repo).unwrap();
        assert!(is_trusted(&base, &repo));
        assert_eq!(list(&base).len(), 1, "no duplicates");
        std::fs::remove_dir_all(&base).ok();
    }

    fn git(dir: &Path, args: &[&str]) {
        assert!(std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(dir).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap().success(), "{args:?}");
    }

    fn fresh(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("tazuna-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        whole(&base)
    }

    #[test]
    fn a_folder_worked_in_before_may_run_its_checks_a_new_one_not() {
        let dir = fresh("checks");
        let (base, old, new) = (dir.join("data"), dir.join(if cfg!(windows) { "old 'one'" } else { "old \"one\"" }), dir.join("new"));
        for d in [&base, &old.join("sub"), &new.join("sub")] { std::fs::create_dir_all(d).unwrap(); }
        for d in [&old, &new] { git(d, &["init", "-q"]); std::fs::write(d.join("Cargo.toml"), "").unwrap(); git(d, &["add", "."]); git(d, &["commit", "-qm", "x"]); }
        // the run log: worked in below its top; a message that quotes a run of another folder's; a cut line
        let run = |cwd: &Path, text: &str| serde_json::json!({"prompt": text, "meta": {"cwd": cwd}}).to_string();
        std::fs::write(base.join("runs.jsonl"), [run(&old.join("sub"), &format!("what is {}", serde_json::json!({"cwd": new}))), run(&dir.join("gone"), ""), "{\"meta\":{\"cwd\":\"/x".into()].join("\n")).unwrap();
        assert!(checks(&base, &old) && checks(&base, &old.join("sub")) && !checks(&base, &new) && !checks(&base, &new.join("sub")));
        assert_eq!(known(&base), [key(&old)]);
        // the log is read once: from then on the user's word counts
        std::fs::write(base.join("runs.jsonl"), run(&new, "")).unwrap();
        assert_eq!(enter(&base, &new, false), Start::New);
        assert_eq!(enter(&base, &new, true), Start::Known);
        assert!(!checks(&base, &new));
        // its worktrees with it, wherever they are; not one that only says that it is its
        git(&new, &["worktree", "add", "-q", dir.join("tree").to_str().unwrap()]);
        allow_checks(&base, &new.join("sub")).unwrap();
        allow_checks(&base, &new).unwrap();
        assert!(checks(&base, &new) && checks(&base, &dir.join("tree")) && known(&base).len() == 2);
        std::fs::create_dir_all(dir.join("liar")).unwrap();
        std::fs::copy(dir.join("tree/.git"), dir.join("liar/.git")).unwrap();
        assert!(!checks(&base, &dir.join("liar")));
        // trusted is more than that; an empty folder is a project about to be made
        std::fs::create_dir_all(dir.join("third")).unwrap();
        std::fs::write(dir.join("third/package.json"), "{}").unwrap();
        assert!(!checks(&base, &dir.join("third")));
        trust(&base, &dir.join("third")).unwrap();
        assert!(checks(&base, &dir.join("third")));
        std::fs::create_dir_all(dir.join("made")).unwrap();
        std::fs::write(dir.join("made/README.md"), "").unwrap();
        assert_eq!(enter(&base, &dir.join("made"), false), Start::Known);
        std::fs::write(dir.join("made/package.json"), "{}").unwrap();
        assert!(checks(&base, &dir.join("made")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn git_settings_that_start_programs_are_found() {
        let dir = fresh("gitset");
        git(&dir, &["init", "-q"]);
        let conf = dir.join(".git/config");
        let own = std::fs::read_to_string(&conf).unwrap();
        let finds = |more: &str| { std::fs::write(&conf, format!("{own}{more}")).unwrap(); git_programs(&dir) };
        for fine in ["", "[core]\n\tfsmonitor = true\n", "[core]\n\tfsmonitor\n", "[filter \"lfs\"]\n\tclean = git-lfs clean -- %f\n\tprocess = git-lfs filter-process\n\trequired = true\n",
            "[core]\n\tsshCommand = ssh -i key\n\thooksPath = .husky\n[remote \"o\"]\n\turl = x\n[diff]\n\tcolorMoved = zebra\n"] { assert!(finds(fine).is_empty(), "{fine}"); }
        for (bad, what) in [("[core]\n\tFSMonitor = \"touch x\"\n", "core.fsmonitor"), ("[filter \"a.b\"]\n\tclean = x\n", "filter.a.b.clean"), ("[filter \"lfs\"]\n\tsmudge = \"git-lfs smudge; x\"\n", "filter.lfs.smudge"),
            ("[diff]\n\texternal = x\n", "diff.external"), ("[diff \"p\"]\n\ttextconv = x\n", "diff.p.textconv"), ("[gpg]\n\tprogram = x\n", "gpg.program"), ("[includeIf \"gitdir:/\"]\n\tpath = x\n", "includeif.gitdir:/.path"),
            ("[remote \"o\"]\n\tpromisor = true\n\tuploadpack = x\n", "remote.o.uploadpack"), ("[broken\n", "a config git cannot read")] { assert_eq!(finds(bad), [what], "{bad}"); }
        // by an include, in a submodule's folder, as a hook that a status runs
        std::fs::write(dir.join("more.cfg"), "[core]\n\tfsmonitor = x\n").unwrap();
        assert_eq!(finds("[include]\n\tpath = ../more.cfg\n"), ["core.fsmonitor"]);
        assert!(finds("").is_empty());
        std::fs::create_dir_all(dir.join(".git/modules/a/b")).unwrap();
        std::fs::write(dir.join(".git/modules/a/b/HEAD"), "").unwrap();
        std::fs::write(dir.join(".git/modules/a/b/config"), "[filter \"z\"]\n\tprocess = x\n").unwrap();
        assert_eq!(git_programs(&dir), ["filter.z.process"]);
        std::fs::remove_dir_all(dir.join(".git/modules")).unwrap();
        std::fs::create_dir_all(dir.join(".husky")).unwrap();
        std::fs::write(dir.join(".husky/post-index-change"), "").unwrap();
        assert_eq!(finds("[core]\n\thooksPath = .husky\n"), ["the post-index-change hook"]);
        // known before: no question; new: held, and not taken for an empty one
        finds("[core]\n\tfsmonitor = x\n");
        std::fs::remove_dir_all(dir.join(".husky")).unwrap();
        std::fs::remove_file(dir.join("more.cfg")).unwrap();
        let base = fresh("gitset-data");
        assert_eq!(enter(&base, &dir, false), Start::Runs("git settings that start a program (core.fsmonitor)".into()));
        allow_checks(&base, &dir).unwrap();
        assert_eq!(enter(&base, &dir, false), Start::Known);
        for d in [&dir, &base] { std::fs::remove_dir_all(d).unwrap(); }
    }
}
