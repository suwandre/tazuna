//! The sandbox a reviewed command runs in (review mode: a cheap model approves the agent's commands instead of the user).
//! It may write only inside the project and the temporary and cache folders, reach no network (no unix sockets either:
//! docker's is root), no system service but the user-name lookup (launchd would start a job outside the sandbox, Apple
//! Events would make Terminal run one, the keychain hands out secrets), and read none of the credential stores
//! (CREDENTIALS, TELLING). Inside the project, at any depth, it may not write what runs later outside the sandbox (RUN_LATER):
//! anything in .git (hooks, config with core.fsmonitor, which runs on tazuna's own `git status`, or .git replaced by a
//! gitdir file pointing elsewhere), claude's and tazuna's project settings, direnv's, mise's and asdf's files, editor
//! tasks. So git add and commit cannot run in it: the reviewer leaves those to the user. Secret-looking environment variables are unset
//! first (security reviews, 2026-11-17).
//!
//! Platforms:
//! - macOS: `/usr/bin/sandbox-exec` (Seatbelt profile).
//! - Linux: `bwrap` (bubblewrap) with `--unshare-net/pid/ipc/uts`, `--ro-bind / /`, fresh `/dev`, `/proc`, `/tmp`,
//!   `/var/tmp`, `/run`, `CREDENTIALS` masked, writable project/added/cache roots, and existing `RUN_LATER` paths locked
//!   with `--ro-bind` (non-existent `RUN_LATER` paths cannot be bind-mounted without creating files; tazuna's trust gate
//!   still guards executable repo configs). Fail-closed: if `bwrap` is absent or user namespaces are blocked by kernel/
//!   AppArmor policy, `wrap` returns `None` and the user answers as before.
//! - Windows: `None` (the user answers as before).

use std::path::{Path, PathBuf};

/// A shell word: single-quoted.
fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// Under the home folder: what holds keys and logins, and the conversations with an agent (what was typed and printed in
/// them; tazuna's folder also holds the keys of linked phones and computers).
pub(crate) const CREDENTIALS: [&str; 45] = [".ssh", ".aws", ".gnupg", ".config/tazuna", ".netrc", ".config/gh", ".kube", ".docker", ".npmrc",
    ".git-credentials", ".pypirc", ".cargo/credentials.toml", ".config/gcloud", ".azure", ".claude.json", "Library/Keychains",
    ".local/share/tazuna", ".claude/projects", ".claude/history.jsonl", ".claude/.credentials.json", ".claude/file-history", ".claude/shell-snapshots", ".codex", ".gemini", ".config/anthropic", ".config/opencode", ".local/share/opencode",
    ".config/op", ".config/hub", ".config/glab-cli", ".config/rclone", ".config/sops", ".config/age", ".password-store", ".local/share/keyrings", ".pgpass", ".my.cnf", ".mylogin.cnf", ".s3cfg", ".boto", ".gem/credentials", ".cargo/credentials",
    ".terraform.d", "Library/Cookies", "Library/Application Support/tazuna"];

/// In tazuna's folder and yet not its own: the worktrees it makes for a conversation (worktree.rs `root`).
pub(crate) const WORKTREES: &str = ".local/share/tazuna/worktrees";

/// Files of the home folder itself that hold a key by their name, and what was typed into a shell or a database.
const TELLING: &str = "\\.[^/]*([tT][oO][kK][eE][nN]|[sS][eE][cC][rR][eE][tT]|[cC][rR][eE][dD][eE][nN][tT][iI][aA][lL]|[pP][aA][sS][sS][wW]|_[hH][iI][sS][tT][oO][rR][yY]|[aA][pP][iI][-_]?[kK][eE][yY])[^/]*";

/// In the project, at any depth: what git, claude, tazuna, the shell, mise and asdf or an editor later run outside the
/// sandbox (the entry itself included: no renaming it away and putting another in its place). Every config file mise
/// reads (mise.<env>.toml too: MISE_TOML below) and the project's .config, where mise and others look.
const RUN_LATER: [&str; 18] = [".git", ".claude", ".mcp.json", ".tazuna", ".tazuna.json", ".envrc", ".tool-versions", ".vscode", ".idea", ".config",
    ".mise", "mise", "mise-tasks", ".mise.toml", "mise.toml", ".mise.local.toml", "mise.local.toml", ".mise-tasks"];

/// The same names in the temporary and cache folders, or a folder prepared there is moved into the project with them inside
/// (a rename asks for the folder's own name alone). Not .git and .config there: tests make repositories and homes of their
/// own in a temporary folder. A repository's hooks stay closed; its config does not.
// ponytail: so a repository with a core.fsmonitor can be moved in as a subfolder; it runs once the user's shell or an
// editor asks git about that folder. The reviewer read the command, and tazuna's own git is off for such settings only at
// the project's top (trust.rs).
const PREPARED: [&str; 16] = [".claude", ".mcp.json", ".tazuna", ".tazuna.json", ".envrc", ".tool-versions", ".vscode", ".idea", ".mise", "mise", "mise-tasks", ".mise.toml", "mise.toml", ".mise.local.toml", "mise.local.toml", ".mise-tasks"];

/// mise.<env>.toml and .mise.<env>.toml, case-blind as `re` makes everything.
const MISE_TOML: &str = "\\.?[mM][iI][sS][eE]\\.[^/]*\\.[tT][oO][mM][lL]";

/// A regular expression matching `s` literally and in any case: macOS's disks are case-blind, so .GIT is .git
/// (Seatbelt's regex has no flag for it; security review, 2026-11-17). The disk folds two other letters onto ASCII ones,
/// long s (ſ) onto s and the Kelvin sign (K) onto k (every character up to U+FFFF tried on APFS): .miſe is .mise.
fn re(s: &str) -> String {
    s.chars().map(|c| if c == 's' || c == 'S' { "([sS]|ſ)".to_string() } else if c == 'k' || c == 'K' { "([kK]|K)".to_string() }
        else if c.is_ascii_alphabetic() { format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase()) }
        else if ".[]{}()*+?^$|\\/".contains(c) { format!("\\{c}") } else { c.to_string() }).collect()
}

/// The command after unsetting environment variables that look like secrets (names with TOKEN, SECRET, PASSWORD,
/// CREDENTIAL or KEY, and AWS_, GH_, GITHUB_ ones): its output goes to the model.
fn scrubbed(command: &str) -> String {
    format!("shopt -s nocasematch; for __v in $(compgen -e); do case \"$__v\" in *TOKEN*|*SECRET*|*PASSW*|*CREDENTIAL*|*_KEY|*_KEY_*|*APIKEY*|AWS_*|GH_*|GITHUB_*) unset \"$__v\";; esac; done; unset __v; shopt -u nocasematch\n{command}")
}

/// Seatbelt's string literal.
fn lit(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The macOS profile for a project in `roots[0]` and the folders added to its conversation after it (resolved: /tmp is
/// /private/tmp to the kernel): each writable, RUN_LATER denied in each.
fn profile(roots: &[PathBuf], home: &Path) -> String {
    let h = |p: &str| lit(&home.join(p).to_string_lossy());
    // sandbox-exec rejects string literals over 1023 bytes ("Error reading string"), so group the case-blind name
    // alternations into bounded regexes per prefix.
    let regexes = |prefix: &str, names: &[&str]| -> Vec<String> {
        let mut parts: Vec<String> = names.iter().map(|n| re(n)).collect();
        parts.push(MISE_TOML.to_string());
        let budget = 900usize.saturating_sub(prefix.len() + 15);
        let mut out = Vec::new();
        let mut cur = String::new();
        for p in parts {
            if !cur.is_empty() && cur.len() + 1 + p.len() > budget {
                out.push(format!("(regex #\"^{prefix}/(.*/)?({cur})(/|$)\")"));
                cur.clear();
            }
            if !cur.is_empty() {
                cur.push('|');
            }
            cur.push_str(&p);
        }
        if !cur.is_empty() {
            out.push(format!("(regex #\"^{prefix}/(.*/)?({cur})(/|$)\")"));
        }
        out
    };
    let later: Vec<String> = roots.iter().flat_map(|r| regexes(&re(&r.to_string_lossy()), &RUN_LATER)).collect();
    let later = later.join(" ");
    let caches = [home.join("Library/Caches"), home.join(".cache")].map(|c| re(&c.to_string_lossy()));
    // (mise's own cache is one of the names)
    let staged: Vec<String> = ["/private/tmp".to_string(), "/private/var/folders".to_string()].into_iter().chain(caches.iter().cloned())
        .map(|at| format!("(deny file-write* {})", regexes(&at, &PREPARED).join(" "))).collect();
    let mise: Vec<String> = caches.iter().map(|at| {
        format!("(allow file-write* (regex #\"^{at}/mise(/|$)\"))\n(deny file-write* {})", regexes(&format!("{at}/mise"), &PREPARED).join(" "))
    }).collect();
    let hooks = "(deny file-write* (regex #\"^/private/(tmp|var/folders)/(.*/)?[.][gG][iI][tT]/[hH][oO][oO][kK][sS]/[^/]+$\"))\n(allow file-write* (regex #\"^/private/(tmp|var/folders)/(.*/)?[.]git/hooks/[^/]+[.]sample$\"))";
    let secret: Vec<String> = CREDENTIALS.iter().map(|p| format!("(subpath {})", h(p))).collect();
    let writable: Vec<String> = roots.iter().map(|r| format!("(subpath {})", lit(&r.to_string_lossy()))).collect();
    format!(
        "(version 1)\n(allow default)\n(deny network*)\n(deny file-write*)\n\
         (allow file-write* {} (subpath \"/private/tmp\") (subpath \"/private/var/folders\") (subpath \"/dev\") (subpath {}) (subpath {}))\n\
         {}\n{}\n{hooks}\n\
         (deny file-write* {})\n(deny file-read* {} (regex #\"^{}/{TELLING}$\"))\n(allow file-read* (subpath {}))\n\
         (deny mach-lookup)\n(allow mach-lookup (global-name \"com.apple.system.opendirectoryd.libinfo\"))\n\
         (deny process-exec (literal \"/usr/bin/security\") (literal \"/bin/launchctl\") (literal \"/usr/bin/open\") (literal \"/usr/bin/osascript\"))\n",
        writable.join(" "), h("Library/Caches"), h(".cache"), staged.join("\n"), mise.join("\n"), later, secret.join(" "), re(&home.to_string_lossy()), h(WORKTREES)
    )
}

/// Whether a file or folder name matches `RUN_LATER` or `MISE_TOML` (case-blind).
#[cfg(any(target_os = "linux", test))]
fn is_run_later_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    if RUN_LATER.iter().any(|n| *n == low) {
        return true;
    }
    if let Some(stem) = low.strip_suffix(".toml") {
        if let Some(rest) = stem.strip_prefix(".mise.").or_else(|| stem.strip_prefix("mise.")) {
            return !rest.is_empty() && !rest.contains('/');
        }
    }
    false
}

/// Finds existing `RUN_LATER` entries under `root` up to `max_depth`, skipping large build/dependency trees.
#[cfg(any(target_os = "linux", test))]
fn existing_run_later(root: &Path, max_depth: usize) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        items.sort();
        for path in items {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if is_run_later_name(name) {
                out.push(path);
                continue;
            }
            if depth < max_depth
                && !matches!(name, "node_modules" | "target" | "dist" | "build" | ".venv" | "venv" | "vendor" | "__pycache__")
                && std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir())
            {
                walk(&path, depth + 1, max_depth, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, 0, max_depth, &mut out);
    out
}

/// Builds the `bwrap` argument list for Linux: read-only root, isolated net/pid/ipc/uts namespaces, fresh `/dev`,
/// `/proc`, `/tmp`, `/var/tmp`, `/run` (blocking host unix sockets), `CREDENTIALS` masked, writable `roots` + `~/.cache`,
/// and existing `RUN_LATER` paths locked read-only.
#[cfg(any(target_os = "linux", test))]
fn linux_bwrap_args(roots: &[PathBuf], cwd: &Path, home: &Path, command: &str) -> Vec<String> {
    let mut args: Vec<String> = [
        "--die-with-parent",
        "--new-session",
        "--unshare-net",
        "--unshare-pid",
        "--unshare-ipc",
        "--unshare-uts",
        "--ro-bind", "/", "/",
        "--dev", "/dev",
        "--proc", "/proc",
        "--tmpfs", "/tmp",
        "--tmpfs", "/var/tmp",
        "--tmpfs", "/run",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    // Mask credentials before binding project roots so a worktree under ~/.local/share/tazuna/worktrees stays reachable.
    for cred in CREDENTIALS {
        let p = home.join(cred);
        if let Ok(meta) = std::fs::symlink_metadata(&p) {
            let s = p.to_string_lossy().into_owned();
            if meta.is_dir() {
                args.extend(["--tmpfs".into(), s]);
            } else {
                args.extend(["--ro-bind".into(), "/dev/null".into(), s]);
            }
        }
    }
    for r in roots {
        let s = r.to_string_lossy().into_owned();
        args.extend(["--bind".into(), s.clone(), s]);
    }
    let cache = home.join(".cache");
    if cache.is_dir() {
        let s = cache.to_string_lossy().into_owned();
        args.extend(["--bind".into(), s.clone(), s]);
    }
    for r in roots {
        for locked in existing_run_later(r, 6) {
            let s = locked.to_string_lossy().into_owned();
            args.extend(["--ro-bind".into(), s.clone(), s]);
        }
    }
    args.extend([
        "--chdir".into(),
        cwd.to_string_lossy().into_owned(),
        "--".into(),
        "/bin/bash".into(),
        "-c".into(),
        scrubbed(command),
    ]);
    args
}

#[cfg(any(target_os = "linux", test))]
fn linux_bwrap_cmd(bwrap: &Path, roots: &[PathBuf], cwd: &Path, home: &Path, command: &str) -> String {
    let args = linux_bwrap_args(roots, cwd, home, command);
    let mut parts = Vec::with_capacity(args.len() + 1);
    parts.push(q(&bwrap.to_string_lossy()));
    parts.extend(args.iter().map(|a| q(a)));
    parts.join(" ")
}

#[cfg(target_os = "linux")]
fn linux_bwrap_path() -> Option<&'static Path> {
    static PROBE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    PROBE
        .get_or_init(|| {
            let bin = ["/usr/bin/bwrap", "/bin/bwrap"].iter().map(PathBuf::from).find(|p| p.is_file()).or_else(|| {
                let paths = std::env::var_os("PATH")?;
                std::env::split_paths(&paths).map(|d| d.join("bwrap")).find(|p| p.is_file())
            })?;
            let ok = std::process::Command::new(&bin)
                .args(["--unshare-net", "--unshare-pid", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--", "/bin/true"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            ok.then_some(bin)
        })
        .as_deref()
}

/// `command` as a shell command line that runs it in the sandbox for the project in `cwd` and the conversation's added
/// folders (`added`, live.rs add_dir); None where there is no working OS sandbox (Windows, or Linux without usable `bwrap`).
pub fn wrap(command: &str, cwd: &Path, added: &[PathBuf]) -> Option<String> {
    // a quote cannot go into the profile's regex literal: no sandbox for such a project, and such an added folder stays
    // unwritable
    let ok = |p: &Path| p.canonicalize().ok().filter(|c| !c.to_string_lossy().contains('"'));
    let roots: Vec<PathBuf> = std::iter::once(ok(cwd)?).chain(added.iter().filter_map(|a| ok(a))).collect();
    let home = crate::platform::home().filter(|h| !h.to_string_lossy().contains('"'))?;
    #[cfg(target_os = "macos")]
    if Path::new("/usr/bin/sandbox-exec").exists() {
        return Some(format!("/usr/bin/sandbox-exec -p {} /bin/bash -c {}", q(&profile(&roots, &home)), q(&scrubbed(command))));
    }
    #[cfg(target_os = "linux")]
    if let Some(bwrap) = linux_bwrap_path() {
        return Some(linux_bwrap_cmd(bwrap, &roots, &roots[0], &home, command));
    }
    let _ = (&roots, &home, command);
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_opens_each_added_folder_with_its_run_later_names_closed() {
        let p = profile(&[PathBuf::from("/w/app"), PathBuf::from("/w/infra")], Path::new("/h"));
        assert!(p.contains("(allow file-write* (subpath \"/w/app\") (subpath \"/w/infra\") "), "{p}");
        assert!(p.contains(&format!("(regex #\"^{}/(.*/)?(", re("/w/app"))) && p.contains(&format!(") (regex #\"^{}/(.*/)?(", re("/w/infra"))), "{p}");
        // long macOS temp/cache paths must stay under sandbox-exec's 1023-byte string literal limit
        let long = profile(
            &[PathBuf::from("/private/var/folders/9c/yftw74s95b1gm6rfjtjql9_40000gn/T/tazuna-sbx-keys-99999/proj")],
            Path::new("/private/var/folders/9c/yftw74s95b1gm6rfjtjql9_40000gn/T/tazuna-sbx-keys-99999/home"),
        );
        for part in long.split("#\"").skip(1) {
            let pat = part.split('"').next().unwrap();
            assert!(pat.len() < 1024, "regex literal too long ({} bytes): {pat}", pat.len());
        }
    }

    #[test]
    fn linux_bwrap_args_lock_run_later_and_mask_credentials() {
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!("tazuna-bwrap-test-{pid}"));
        let _ = std::fs::remove_dir_all(&root);
        let proj = root.join("proj");
        let added = root.join("infra");
        let home = root.join("home");
        for d in [
            proj.join(".git").join("hooks"),
            proj.join("sub").join(".vscode"),
            proj.join("node_modules").join(".envrc"),
            added.join(".claude"),
            home.join(".ssh"),
            home.join(".cache"),
        ] {
            std::fs::create_dir_all(&d).unwrap();
        }
        std::fs::write(proj.join(".tazuna.json"), "{}").unwrap();
        std::fs::write(proj.join("sub").join("mise.dev.toml"), "x=1").unwrap();
        std::fs::write(home.join(".netrc"), "secret").unwrap();

        let args = linux_bwrap_args(&[proj.clone(), added.clone()], &proj, &home, "echo hi");
        let has_pair = |k: &str, v: &str| args.windows(2).any(|w| w[0] == k && w[1] == v);
        let has_triple = |k: &str, a: &str, b: &str| args.windows(3).any(|w| w[0] == k && w[1] == a && w[2] == b);

        assert!(args.iter().any(|a| a == "--unshare-net"));
        assert!(args.iter().any(|a| a == "--unshare-pid"));
        assert!(has_triple("--ro-bind", "/", "/"));
        assert!(has_pair("--tmpfs", "/tmp"));
        assert!(has_pair("--tmpfs", "/run"));
        assert!(has_triple("--bind", &proj.to_string_lossy(), &proj.to_string_lossy()));
        assert!(has_triple("--bind", &added.to_string_lossy(), &added.to_string_lossy()));
        assert!(has_triple("--bind", &home.join(".cache").to_string_lossy(), &home.join(".cache").to_string_lossy()));
        for locked in [
            proj.join(".git"),
            proj.join(".tazuna.json"),
            proj.join("sub").join(".vscode"),
            proj.join("sub").join("mise.dev.toml"),
            added.join(".claude"),
        ] {
            let s = locked.to_string_lossy().into_owned();
            assert!(has_triple("--ro-bind", &s, &s), "expected --ro-bind for {s}");
        }
        assert!(!args.iter().any(|a| a.replace('\\', "/").contains("node_modules/.envrc")), "node_modules skipped");
        assert!(has_pair("--tmpfs", &home.join(".ssh").to_string_lossy()));
        assert!(has_triple("--ro-bind", "/dev/null", &home.join(".netrc").to_string_lossy()));
        let cmd = linux_bwrap_cmd(Path::new("/usr/bin/bwrap"), &[proj.clone()], &proj, &home, "echo 'ok'");
        assert!(cmd.starts_with("'/usr/bin/bwrap'") && cmd.contains("compgen -e") && cmd.contains(r"echo '\''ok'\''"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_bwrap_sandbox_enforces_isolation_when_available() {
        let dir = std::env::temp_dir().join(format!("tazuna-linux-sbx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".git/hooks")).unwrap();
        let Some(probe) = wrap("true", &dir, &[]) else {
            let _ = std::fs::remove_dir_all(&dir);
            assert!(std::env::var_os("TAZUNA_TEST_BWRAP").is_none(), "no bwrap to use, and this run was to have one");
            return;
        };
        let run = |cmd: &str| {
            std::process::Command::new("/bin/sh")
                .arg("-c")
                .arg(wrap(cmd, &dir, &[]).unwrap())
                .current_dir(&dir)
                .output()
                .unwrap()
        };
        assert!(std::process::Command::new("/bin/sh").args(["-c", &probe]).status().unwrap().success());
        assert!(run("echo ok > inside.txt").status.success() && dir.join("inside.txt").exists());
        assert!(!run("echo no > .git/hooks/pre-commit").status.success() && !dir.join(".git/hooks/pre-commit").exists());
        assert!(!run("mv .git .g").status.success() && dir.join(".git").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
        // under home, where nothing is made anew as /tmp is: no key read, nothing written beside the project, nobody reached
        let base = crate::platform::home().unwrap().join(format!(".tazuna-linux-sbx-{}", std::process::id()));
        let (home, proj) = (base.join("home"), base.join("proj"));
        for d in [home.join(".ssh"), home.join(".cache"), proj.clone()] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(home.join(".ssh/id"), "k3y").unwrap();
        std::fs::write(home.join(".netrc"), "k3y").unwrap();
        std::fs::write(home.join("notes.txt"), "read me").unwrap();
        let here = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let reach = format!("exec 3<>/dev/tcp/127.0.0.1/{}", here.local_addr().unwrap().port());
        let said = |cmd: &str| {
            let line = linux_bwrap_cmd(linux_bwrap_path().unwrap(), std::slice::from_ref(&proj), &proj, &home, cmd);
            let o = std::process::Command::new("/bin/sh").arg("-c").arg(line).env("MY_API_KEY", "k3y").output().unwrap();
            (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned())
        };
        let at = |p: &str| home.join(p).display().to_string();
        assert_eq!(said(&format!("cat '{}'", at("notes.txt"))), (true, "read me".into()), "what is no key is read");
        assert_eq!(said("pwd; echo x > made.txt"), (true, format!("{}\n", proj.display())));
        assert!(proj.join("made.txt").exists() && said(&format!("echo x > '{}'", at(".cache/c"))).0);
        for cmd in [format!("cat '{}'", at(".ssh/id")), format!("cat '{}'", at(".netrc")), "echo \"$MY_API_KEY\"".into()] {
            assert!(!said(&cmd).1.contains("k3y"), "{cmd}");
        }
        for f in [at("other.txt"), base.join("other.txt").display().to_string()] {
            assert!(!said(&format!("echo x > '{f}'")).0 && !Path::new(&f).exists(), "{f}");
        }
        assert!(std::process::Command::new("/bin/bash").args(["-c", &reach]).status().unwrap().success(), "outside it is reached");
        assert!(!said(&reach).0, "no network, this computer's own neither");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn an_added_folder_is_writable_in_the_sandbox_but_not_what_runs_later_in_it() {
        let (home, pid) = (crate::platform::home().unwrap(), std::process::id());
        let dir = std::env::temp_dir().join(format!("tazuna-sbx-proj-{pid}"));
        // under home, where nothing else is writable (the temporary folders are, everywhere)
        let (added, other) = (home.join(format!(".tazuna-sbx-added-{pid}")), home.join(format!(".tazuna-sbx-other-{pid}")));
        for d in [&dir, &added.join(".git/hooks"), &other] {
            std::fs::create_dir_all(d).unwrap();
        }
        let run = |cmd: &str| std::process::Command::new("/bin/sh").arg("-c").arg(wrap(cmd, &dir, std::slice::from_ref(&added)).unwrap()).current_dir(&dir).output().unwrap();
        let o = run(&format!("echo x > '{}/a.txt'", added.display()));
        assert!(o.status.success() && added.join("a.txt").exists(), "the added folder is writable: {}", String::from_utf8_lossy(&o.stderr));
        assert!(!run(&format!("echo x > '{}/a.txt'", other.display())).status.success() && !other.join("a.txt").exists(), "another one is not");
        assert!(!run(&format!("echo x > '{}/.git/hooks/pre-commit'", added.display())).status.success() && !added.join(".git/hooks/pre-commit").exists(), "no git hook there");
        assert!(!run(&format!("mkdir -p '{}/sub/.vscode'", added.display())).status.success(), "nor editor tasks at any depth");
        for d in [&dir, &added, &other] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// What the first list left open (audit, 2026-12-28): tazuna's own folder, other agents' logins and what was typed into
    /// a shell; and a folder made ready elsewhere, moved into the project with a name in it that runs later.
    #[test]
    #[cfg(target_os = "macos")]
    fn keys_by_other_names_stay_closed_and_no_folder_made_ready_elsewhere_brings_what_runs_later() {
        let base = std::env::temp_dir().canonicalize().unwrap().join(format!("tazuna-sbx-keys-{}", std::process::id()));
        let (home, dir) = (base.join("home"), base.join("proj"));
        std::fs::create_dir_all(&dir).unwrap();
        let put = |p: &str| { let f = home.join(p); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, "k3y").unwrap(); };
        let run = |cmd: &str| std::process::Command::new("/usr/bin/sandbox-exec").arg("-p").arg(profile(std::slice::from_ref(&dir), &home)).args(["/bin/bash", "-c", cmd]).current_dir(&dir).output().unwrap();
        let reads = |p: &str| String::from_utf8_lossy(&run(&format!("cat '{}'", home.join(p).display())).stdout).contains("k3y");
        for p in [".local/share/tazuna/phone.json", ".local/share/tazuna/sessions/a.jsonl", ".codex/auth.json", ".claude/projects/a/b.jsonl", ".claude/history.jsonl", ".some-token", ".api_key", ".zsh_history", ".python_history", ".pgpass", ".vault-Token", ".ssh/id"] {
            put(p);
            assert!(!reads(p), "closed: {p}");
        }
        for p in [".local/share/tazuna/worktrees/app/x/a.rs", ".claude/skills/a/run.sh", ".gitconfig", ".zshrc", ".local/share/other/a", "notes/token.md", ".tool/history"] {
            put(p);
            assert!(reads(p), "still readable: {p}");
        }
        let ready = base.join("ready");
        for (what, at) in [("mkdir -p R/.vscode && echo x > R/.vscode/tasks.json", ".vscode"), ("mkdir -p R && echo x > R/.envrc", ".envrc"), ("mkdir -p R/a/.Claude && echo x > R/a/.Claude/settings.json", "a/.claude"), ("mkdir -p R && echo x > R/mise.dev.toml", "mise.dev.toml"),
            ("git init -q R && echo x > R/.git/hooks/pre-commit", ".git/hooks/pre-commit")] {
            let _ = run(&format!("{}; mv '{}' new", what.replace('R', &format!("'{}'", ready.display())), ready.display()));
            assert!(!dir.join("new").join(at).exists(), "{what}");
            let _ = std::fs::remove_dir_all(dir.join("new"));
            let _ = std::fs::remove_dir_all(&ready);
        }
        // the caches too, mise's own but for what is in it
        for at in [".cache", "Library/Caches"] {
            std::fs::create_dir_all(home.join(at)).unwrap();
            assert!(!run(&format!("mkdir -p '{0}/{at}/z' && echo x > '{0}/{at}/z/.envrc'", home.display())).status.success(), "{at}");
            assert!(run(&format!("mkdir -p '{0}/{at}/mise/z' && echo x > '{0}/{at}/mise/z/a'", home.display())).status.success(), "{at}: mise's cache");
            assert!(!run(&format!("mkdir -p '{0}/{at}/mise/mise'", home.display())).status.success(), "{at}: not a second one in it");
        }
        // what tests do in a temporary folder goes on: a repository with a commit, a home with settings, a folder moved in
        let o = run(&format!("cd '{}' && git init -q r && cd r && git config user.email a@b && git config user.name a && echo x > a && git add a && git commit -qm a && mkdir -p ../h/.config/x && echo x > ../h/.config/x/y && mkdir ../m && echo x > ../m/a && mv ../m '{}/in'", base.display(), dir.display()));
        assert!(o.status.success() && dir.join("in/a").is_file(), "{}", String::from_utf8_lossy(&o.stderr));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_sandboxed_command_writes_in_the_project_only_and_reaches_no_network() {
        let dir = std::env::temp_dir().join(format!("tazuna-sbx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let home = crate::platform::home().unwrap();
        let outside = home.join(format!(".tazuna-sbx-test-{}", std::process::id()));
        let run = |cmd: &str| std::process::Command::new("/bin/sh").arg("-c").arg(wrap(cmd, &dir, &[]).unwrap()).current_dir(&dir).output().unwrap();
        assert!(run(r#"echo "it's here" > inside.txt"#).status.success() && dir.join("inside.txt").exists(), "a quote in the command survives");
        assert!(!run(&format!("echo no > {}", outside.display())).status.success() && !outside.exists(), "nothing written outside");
        assert!(!run("curl -sS -m 5 https://example.com -o /dev/null").status.success(), "no network");
        assert!(!run("ls ~/.ssh").status.success() || !home.join(".ssh").exists(), "no key folders");
        // what runs later outside the sandbox stays as it was
        // a repository made outside (inside, git init writes .git/config: refused like any config change)
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());
        assert!(!run("echo x > .git/hooks/pre-commit").status.success() && !dir.join(".git/hooks/pre-commit").exists(), "no git hook");
        assert!(!run("git config core.fsmonitor 'touch /tmp/x'").status.success(), "no git config");
        assert!(!run("mv .git .g").status.success() && dir.join(".git").is_dir(), ".git stays where it is");
        assert!(!run("mkdir -p .claude && echo {} > .claude/settings.json").status.success() && !dir.join(".claude").exists(), "no claude settings");
        assert!(!run("echo '{}' > .tazuna.json").status.success() && !dir.join(".tazuna.json").exists(), "no .tazuna.json");
        assert!(!run("mkdir -p sub/deep && echo x > sub/deep/.envrc").status.success() && run("echo x > sub/deep/.envrc.txt").status.success(), "at any depth, by name");
        assert!(!run("echo x > .GIT/hooks/pre-commit").status.success() && !run("echo x > sub/.Envrc").status.success(), "in any case (the disk is case-blind)");
        assert!(!run("echo x > sub/mise.local.toml").status.success() && !run("echo x > mise.dev.toml").status.success() && !run("mkdir -p .config").status.success(), "mise's files");
        assert!(run("echo x > sub/premise.toml.txt").status.success(), "a name that only contains one is fine");
        assert!(!run("mkdir -p .mi\u{17f}e").status.success() && !run("mkdir -p sub/mise-tas\u{212a}s").status.success(), "letters the disk folds onto s and k");
        assert!(!run("mkdir -p x && echo y > x/config.toml && mv x mise").status.success() && !dir.join("mise").exists(), "no folder renamed into mise");
        // no system service: launchd would start a job outside the sandbox
        let escaped = std::env::temp_dir().join(format!("tazuna-launchd-{}", std::process::id()));
        let _ = run(&format!("launchctl submit -l tazuna.sbx.{} -- /usr/bin/touch {}", std::process::id(), escaped.display()));
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!escaped.exists(), "no launchd job");
        assert!(run("git status --short").status.success(), "reading the repository works");
        assert!(!run("echo a > a.txt && git add a.txt").status.success(), "writing it does not: the user answers git add and commit");
        // no secrets in the environment, no keychain, no unix sockets
        let env = std::process::Command::new("/bin/sh").arg("-c").arg(wrap("printenv MY_TOKEN; printenv github_token; printenv PATH >/dev/null && echo path-kept", &dir, &[]).unwrap())
            .env("MY_TOKEN", "s3cret").env("github_token", "s3cret").current_dir(&dir).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&env.stdout).trim(), "path-kept", "secret-looking variables unset, others kept");
        assert!(!run("ls ~/Library/Keychains").status.success(), "no keychain files");
        assert!(!run("/usr/bin/security find-generic-password -s tazuna-sbx-test").status.success(), "no keychain service");
        assert!(!run("python3 -c 'import socket; s = socket.socket(socket.AF_UNIX); s.connect(\"/var/run/syslog\")'").status.success(), "no unix sockets");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
