//! The sandbox a reviewed command runs in (review mode: a cheap model approves the agent's commands instead of the user).
//! It may write only inside the project and the temporary and cache folders, reach no network (no unix sockets either:
//! docker's is root), no system service but the user-name lookup (launchd would start a job outside the sandbox, Apple
//! Events would make Terminal run one, the keychain hands out secrets), and read none of the credential stores
//! (CREDENTIALS, TELLING). Inside the project, at any depth, it may not write what runs later outside the sandbox (RUN_LATER):
//! anything in .git (hooks, config with core.fsmonitor, which runs on tazuna's own `git status`, or .git replaced by a
//! gitdir file pointing elsewhere), claude's and tazuna's project settings, direnv's, mise's and asdf's files, editor
//! tasks. So git add and commit cannot run in it: the reviewer leaves those to the user. Secret-looking environment variables are unset
//! first (security reviews, 2026-11-17). macOS only (sandbox-exec, a Seatbelt profile); elsewhere the user answers as
//! before (a Linux sandbox was dropped untested, with known gaps: bubblewrap cannot cover a path that does not exist).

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
const RUN_LATER: [&str; 17] = [".git", ".claude", ".mcp.json", ".tazuna", ".envrc", ".tool-versions", ".vscode", ".idea", ".config",
    ".mise", "mise", "mise-tasks", ".mise.toml", "mise.toml", ".mise.local.toml", "mise.local.toml", ".mise-tasks"];

/// The same names in the temporary and cache folders, or a folder prepared there is moved into the project with them inside
/// (a rename asks for the folder's own name alone). Not .git and .config there: tests make repositories and homes of their
/// own in a temporary folder. A repository's hooks stay closed; its config does not.
// ponytail: so a repository with a core.fsmonitor can be moved in as a subfolder; it runs once the user's shell or an
// editor asks git about that folder. The reviewer read the command, and tazuna's own git is off for such settings only at
// the project's top (trust.rs).
const PREPARED: [&str; 15] = [".claude", ".mcp.json", ".tazuna", ".envrc", ".tool-versions", ".vscode", ".idea", ".mise", "mise", "mise-tasks", ".mise.toml", "mise.toml", ".mise.local.toml", "mise.local.toml", ".mise-tasks"];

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
    let all = |names: &[&str]| names.iter().map(|n| re(n)).chain([MISE_TOML.to_string()]).collect::<Vec<_>>().join("|");
    let names = all(&RUN_LATER);
    // a regex of its own for each: one for two roots outgrew what sandbox-exec reads ("Error reading string")
    let later: Vec<String> = roots.iter().map(|r| format!("(regex #\"^{}/(.*/)?({})(/|$)\")", re(&r.to_string_lossy()), names)).collect();
    let later = later.join(" ");
    let prepared = all(&PREPARED);
    let caches = [home.join("Library/Caches"), home.join(".cache")].map(|c| re(&c.to_string_lossy()));
    // (mise's own cache is one of the names)
    let staged: Vec<String> = ["/private/tmp".to_string(), "/private/var/folders".to_string()].into_iter().chain(caches.iter().cloned())
        .map(|at| format!("(deny file-write* (regex #\"^{at}/(.*/)?({prepared})(/|$)\"))")).collect();
    let mise: Vec<String> = caches.iter().map(|at| format!("(allow file-write* (regex #\"^{at}/mise(/|$)\"))\n(deny file-write* (regex #\"^{at}/mise/(.*/)?({prepared})(/|$)\"))")).collect();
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

/// `command` as a shell command line that runs it in the sandbox for the project in `cwd` and the conversation's added
/// folders (`added`, live.rs add_dir); None where there is no sandbox (anywhere but macOS).
pub fn wrap(command: &str, cwd: &Path, added: &[PathBuf]) -> Option<String> {
    // a quote cannot go into the profile's regex literal: no sandbox for such a project, and such an added folder stays
    // unwritable
    let ok = |p: &Path| p.canonicalize().ok().filter(|c| !c.to_string_lossy().contains('"'));
    let roots: Vec<PathBuf> = std::iter::once(ok(cwd)?).chain(added.iter().filter_map(|a| ok(a))).collect();
    let home = crate::platform::home().filter(|h| !h.to_string_lossy().contains('"'))?;
    if cfg!(target_os = "macos") && Path::new("/usr/bin/sandbox-exec").exists() {
        return Some(format!("/usr/bin/sandbox-exec -p {} /bin/bash -c {}", q(&profile(&roots, &home)), q(&scrubbed(command))));
    }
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
