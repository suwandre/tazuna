//! A conversation in a worktree of its own (the desktop's "new worktree conversation"): a branch off the project's
//! current one, checked out under tazuna's data folder, the project's untracked local files (`.env*`, and paths listed
//! in `.worktreeinclude`) copied in, a port range of its own (TAZUNA_PORT), and the project's `.tazuna/setup.sh` run there
//! when the project is trusted. Two agents can then work on one repository at once. Removing one keeps its branch.
//! Also the pull request of a folder's branch, through `gh` (the desktop's PR panel).

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where tazuna's worktrees live: <data>/worktrees/<repository>/<name>.
pub fn root(base: &Path) -> PathBuf {
    base.join("worktrees")
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let o = Command::new("git").args(args).current_dir(dir).output().context("running git")?;
    if !o.status.success() {
        bail!("git {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim_end().to_string())
}

/// A worktree's ports: TAZUNA_PORT and the nine after it, from its name (4100-8090).
/// ponytail: a hash, so two worktrees can share a range (1 in 400); a registry if that bites.
pub fn port(name: &str) -> u16 {
    let h = name.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    4100 + (h % 400) as u16 * 10
}

/// The project's untracked files a worktree needs: ignored `.env*` files anywhere (outside ignored folders), the
/// files named in `.worktreeinclude` (one path a line, relative to the project; `#` comments), and `worktree.include`
/// in `.tazuna.json`.
fn local_files(project: &Path) -> Vec<String> {
    let mut out: Vec<String> = git(project, &["ls-files", "--others", "--ignored", "--exclude-standard", "--directory"]).unwrap_or_default()
        .lines().filter(|p| !p.ends_with('/') && p.rsplit('/').next().is_some_and(|n| n.starts_with(".env"))).map(String::from).collect();
    let file_lines = std::fs::read_to_string(project.join(".worktreeinclude")).unwrap_or_default();
    let json_includes = crate::repo_config::read_raw(project).map(|c| c.worktree.include).unwrap_or_default();
    for raw in file_lines.lines().chain(json_includes.iter().map(String::as_str)) {
        let l = raw.trim().trim_start_matches("./");
        // inside the project only: no absolute paths, no climbing out
        if l.is_empty() || l.starts_with('#') || Path::new(l).is_absolute() || l.split(['/', '\\']).any(|c| c == "..") {
            continue;
        }
        if project.join(l).is_file() && !out.iter().any(|o| o == l) {
            out.push(l.to_string());
        }
    }
    out
}

/// Copies `rel` from the project into the worktree, both ends inside their trees: the source a plain file (not a link)
/// whose real path is in the project, the target's folder real and in the worktree, the target new (security review: a
/// repository's tracked link to a folder outside, say ~/.ssh, made source and target one file, and the copy truncated it).
fn copy_inside(top: &Path, wt: &Path, rel: &str) -> Result<()> {
    let (top_real, wt_real) = (top.canonicalize()?, wt.canonicalize()?);
    let src = top.join(rel);
    if !std::fs::symlink_metadata(&src)?.file_type().is_file() || !src.canonicalize()?.starts_with(&top_real) {
        bail!("{rel}: not a plain file inside the project");
    }
    let to = wt.join(rel);
    let dir = to.parent().context("no folder")?;
    std::fs::create_dir_all(dir)?;
    if !dir.canonicalize()?.starts_with(&wt_real) {
        bail!("{rel}: its folder leads out of the worktree");
    }
    let data = std::fs::read(&src)?;
    // create_new: an existing file or link at the target is never written through
    std::io::Write::write_all(&mut std::fs::OpenOptions::new().write(true).create_new(true).open(&to)?, &data)?;
    Ok(())
}

pub struct Made {
    pub path: PathBuf,
    pub branch: String,
    pub port: u16,
    pub copied: Vec<String>,
}

/// A new worktree of the repository at `project`: branch `tazuna/<name>` off `from` (a whole ref; none: the current HEAD),
/// checked out at <root>/<repository>/<name>, the local files copied in.
pub fn create(project: &Path, root: &Path, name: &str, from: Option<&str>) -> Result<Made> {
    let top = PathBuf::from(git(project, &["rev-parse", "--show-toplevel"]).context("not a git repository")?);
    let repo = top.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "repo".into());
    let path = root.join(&repo).join(name);
    if path.exists() {
        bail!("{} exists already", path.display());
    }
    std::fs::create_dir_all(path.parent().context("no parent")?)?;
    let branch = format!("tazuna/{name}");
    // (it follows no other branch: a push of it went to the one it came from)
    git(&top, &["worktree", "add", "--no-track", "-b", &branch, &path.to_string_lossy(), from.unwrap_or("HEAD")])?;
    let mut copied = vec![];
    for f in local_files(&top) {
        if copy_inside(&top, &path, &f).is_ok() {
            copied.push(f);
        }
    }
    Ok(Made { path, branch, port: port(name), copied })
}

/// The project's setup script, whole: the one in its folder, or where a worktree starts from another branch (`from`, a whole
/// ref) that one's own.
pub fn setup_script(project: &Path, from: Option<&str>) -> Option<Vec<u8>> {
    const AT: &str = ".tazuna/setup.sh";
    let Some(r) = from else { return std::fs::read(project.join(AT)).ok() };
    let o = Command::new("git").args(["show", &format!("{r}:./{AT}")]).current_dir(project).output().ok()?;
    o.status.success().then_some(o.stdout)
}

/// The largest setup script shown and run (the user reads all of it before it runs).
pub const SETUP_MAX: usize = 20_000;

/// A setup script as the user will read it: valid UTF-8 without characters that would not show as what runs (controls
/// other than tab, newline and carriage return; bidirectional overrides; zero-width ones). Anything else is refused, not
/// shown (security review: what the window draws must be what `sh` reads).
pub fn readable(bytes: &[u8]) -> Result<&str, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "it is not plain UTF-8 text".to_string())?;
    let hidden = |c: char| (c.is_control() && !matches!(c, '\n' | '\t' | '\r')) || crate::session::invisible(c);
    match text.chars().find(|c| hidden(*c)) {
        Some(c) => Err(format!("it holds a character that would not show (U+{:04X})", c as u32)),
        None => Ok(text),
    }
}

/// The setup script `script` (the exact bytes the user saw) run by `sh` in the new worktree (install dependencies and
/// the like), with TAZUNA_PORT set: its outcome and the end of its output.
pub fn setup(script: &[u8], wt: &Made) -> (bool, String) {
    use std::io::Write;
    let child = Command::new("sh").arg("-s").current_dir(&wt.path).env("TAZUNA_PORT", wt.port.to_string())
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn();
    let o = child.and_then(|mut c| {
        if let Some(mut i) = c.stdin.take() {
            i.write_all(script)?;
        }
        c.wait_with_output()
    });
    match o {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
            let tail: Vec<&str> = text.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect();
            (o.status.success(), tail.join("\n"))
        }
        Err(e) => (false, e.to_string()),
    }
}

/// tazuna's worktrees of the repository at `project`: path, branch, and whether it has uncommitted changes.
pub fn list(project: &Path, root: &Path) -> Vec<Value> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let text = git(project, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    text.split("\n\n").filter_map(|block| {
        let path = PathBuf::from(block.lines().find_map(|l| l.strip_prefix("worktree "))?);
        let real = path.canonicalize().unwrap_or_else(|_| path.clone());
        if !real.starts_with(&root) {
            return None;
        }
        let branch = block.lines().find_map(|l| l.strip_prefix("branch refs/heads/")).unwrap_or("(detached)");
        let dirty = git(&path, &["status", "--porcelain"]).is_ok_and(|s| !s.is_empty());
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Some(json!({"path": path, "branch": branch, "dirty": dirty, "port": port(&name)}))
    }).collect()
}

/// Removes one of tazuna's worktrees (its branch stays). Uncommitted changes refuse unless `force`.
pub fn remove(project: &Path, root: &Path, path: &Path, force: bool) -> Result<()> {
    let (root, real) = (root.canonicalize()?, path.canonicalize()?);
    if !real.starts_with(&root) || real == root {
        bail!("not one of tazuna's worktrees");
    }
    let p = real.to_string_lossy();
    let args: Vec<&str> = if force { vec!["worktree", "remove", "--force", &p] } else { vec!["worktree", "remove", &p] };
    git(project, &args)?;
    // the repository's folder under the root goes with its last worktree
    if let Some(parent) = real.parent().filter(|p| *p != root) {
        let _ = std::fs::remove_dir(parent);
    }
    Ok(())
}

/// The pull request of the branch checked out in `dir`, as `gh` sees it: number, title, state, checks, reviews and
/// comments (inline ones too), or {"none": true}; {"error": ...} when gh is missing or not logged in.
pub fn pr(dir: &Path) -> Value {
    let fields = "number,title,state,url,isDraft,headRefName,baseRefName,reviewDecision,statusCheckRollup,reviews,comments";
    let o = match Command::new("gh").args(["pr", "view", "--json", fields]).current_dir(dir).output() {
        Ok(o) => o,
        Err(_) => return json!({"error": "gh is not installed (https://cli.github.com)"}),
    };
    let err = String::from_utf8_lossy(&o.stderr);
    if !o.status.success() {
        let branch = git(dir, &["branch", "--show-current"]).unwrap_or_default();
        return if err.contains("no pull requests found") { json!({"none": true, "branch": branch}) } else { json!({"error": err.trim(), "branch": branch}) };
    }
    let Ok(mut v) = serde_json::from_slice::<Value>(&o.stdout) else { return json!({"error": "gh answered something else"}) };
    let n = v["number"].as_u64().unwrap_or(0);
    let inline = Command::new("gh").args(["api", &format!("repos/{{owner}}/{{repo}}/pulls/{n}/comments"), "--paginate"]).current_dir(dir).output()
        .ok().filter(|o| o.status.success()).and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok()).unwrap_or(json!([]));
    v["inline"] = json!(inline.as_array().into_iter().flatten().take(100).map(|c| json!({
        "author": c["user"]["login"], "association": c["author_association"], "path": c["path"], "line": c["line"].as_u64().or(c["original_line"].as_u64()),
        "body": c["body"], "url": c["html_url"],
    })).collect::<Vec<_>>());
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_setup_script_is_shown_only_as_what_runs() {
        assert_eq!(super::readable(b"npm ci\n\techo done\r\n"), Ok("npm ci\n\techo done\r\n"));
        for bad in ["echo a\u{202E}b".as_bytes(), "echo\u{200B}x".as_bytes(), b"echo \x1b[8mhidden", b"\xff\xfe", "x\u{FEFF}".as_bytes(), "rm\u{3164}x".as_bytes(), "a\u{AD}b".as_bytes(), "a\u{E0041}".as_bytes()] {
            assert!(super::readable(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_worktree_gets_a_branch_the_local_files_and_goes_away_again() {
        let base = std::env::temp_dir().join(format!("tazuna-wt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (repo, root) = (base.join("app"), base.join("data").join("worktrees"));
        std::fs::create_dir_all(repo.join("cfg")).unwrap();
        let run = |args: &[&str]| assert!(std::process::Command::new("git").args(args).current_dir(&repo).output().unwrap().status.success(), "{args:?}");
        run(&["init", "-q"]);
        run(&["config", "user.email", "t@t"]);
        run(&["config", "user.name", "t"]);
        std::fs::write(repo.join(".gitignore"), ".env*\nlocal.json\njson_inc.txt\nnode_modules/\n").unwrap();
        std::fs::write(repo.join("a.txt"), "a\n").unwrap();
        run(&["add", "."]);
        run(&["commit", "-qm", "init"]);
        std::fs::write(repo.join(".env"), "KEY=1\n").unwrap();
        std::fs::write(repo.join("cfg/.env.local"), "X=2\n").unwrap();
        std::fs::write(repo.join("local.json"), "{}\n").unwrap();
        std::fs::write(repo.join("json_inc.txt"), "ok\n").unwrap();
        std::fs::create_dir_all(repo.join("node_modules/x")).unwrap();
        std::fs::write(repo.join("node_modules/x/.env"), "no\n").unwrap();
        std::fs::write(repo.join(".worktreeinclude"), "# extra\nlocal.json\n../outside\n/etc/passwd\n").unwrap();
        std::fs::write(repo.join(".tazuna.json"), r#"{"worktree": {"include": ["json_inc.txt", "../escape", "/etc/hosts"]}}"#).unwrap();
        let wt = super::create(&repo, &root, "one", None).unwrap();
        assert_eq!(wt.branch, "tazuna/one");
        let mut copied = wt.copied.clone();
        copied.sort();
        assert_eq!(copied, vec![".env", "cfg/.env.local", "json_inc.txt", "local.json"], "local files, not ones inside ignored folders or outside");
        assert_eq!(std::fs::read_to_string(wt.path.join(".env")).unwrap(), "KEY=1\n");
        assert!(wt.path.join("a.txt").exists() && (4100..8100).contains(&wt.port));
        assert!(super::create(&repo, &root, "one", None).is_err(), "the same name twice");
        // a tracked link to a folder outside: a file named through it is neither read nor written
        #[cfg(unix)]
        {
            let outside = base.join("outside");
            std::fs::create_dir_all(&outside).unwrap();
            std::fs::write(outside.join("config"), "keep me\n").unwrap();
            std::os::unix::fs::symlink(&outside, repo.join("linked")).unwrap();
            run(&["add", "linked"]);
            run(&["commit", "-qm", "link"]);
            std::fs::write(repo.join(".worktreeinclude"), "linked/config\n").unwrap();
            let two = super::create(&repo, &root, "two", None).unwrap();
            assert!(!two.copied.iter().any(|c| c.starts_with("linked")), "{:?}", two.copied);
            assert_eq!(std::fs::read_to_string(outside.join("config")).unwrap(), "keep me\n", "the file outside is untouched");
            super::remove(&repo, &root, &two.path, true).unwrap();
        }
        let list = super::list(&repo, &root);
        assert_eq!((list.len(), list[0]["branch"].as_str(), list[0]["dirty"].as_bool()), (1, Some("tazuna/one"), Some(false)));
        std::fs::write(wt.path.join("a.txt"), "changed\n").unwrap();
        assert!(super::remove(&repo, &root, &wt.path, false).is_err(), "uncommitted changes refuse");
        assert!(super::remove(&repo, &root, &repo, true).is_err(), "only tazuna's worktrees");
        super::remove(&repo, &root, &wt.path, true).unwrap();
        assert!(!wt.path.exists() && super::list(&repo, &root).is_empty());
        assert!(!wt.path.parent().unwrap().exists(), "the repository's folder goes with its last worktree");
        // from another branch than the one the folder is on: its files and its setup script, and nothing here changes
        run(&["checkout", "-q", "-b", "older"]);
        std::fs::write(repo.join("a.txt"), "older\n").unwrap();
        std::fs::create_dir_all(repo.join(".tazuna")).unwrap();
        std::fs::write(repo.join(".tazuna/setup.sh"), "echo older\n").unwrap();
        run(&["add", "-f", "a.txt", ".tazuna/setup.sh"]);
        run(&["commit", "-qm", "older"]);
        run(&["checkout", "-q", "-"]);
        let from = Some("refs/heads/older");
        assert_eq!((super::setup_script(&repo, None), super::setup_script(&repo, from), super::setup_script(&repo.join("cfg"), from)), (None, Some(b"echo older\n".to_vec()), None));
        let three = super::create(&repo, &root, "three", from).unwrap();
        // (git on Windows writes its own line ends)
        let text = |p: &std::path::Path| std::fs::read_to_string(p.join("a.txt")).unwrap().trim_end().to_string();
        assert_eq!((text(&three.path), text(&repo)), ("older".into(), "a".into()));
        assert!(super::create(&repo, &root, "four", Some("refs/heads/nowhere")).is_err());
        super::remove(&repo, &root, &three.path, true).unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }
}
