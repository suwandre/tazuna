//! What an automation that may only read runs (`Level::Read`): the commands known to change nothing, the ones that do both
//! by what they are told, and tests and builds. Everything else is left out, so a tool that is missing here costs a run a
//! step, not the user a change. The temporary folders are free.
//!
//! A program's own code is looked at only for the plain ways to write a file (`python - <<EOF`); a script of the project
//! runs, unless its name says that it changes something ("deploy.sh"). It is no sandbox.

use super::{Cx, Level, Seg, base, code};
use std::path::PathBuf;

/// Whatever they are told. The shell's own words too.
const READERS: &[&str] = &[
    ":", "true", "false", "test", "[", "[[", "fi", "done", "esac", "}", "]]", "case", "for", "select", "in", "break", "continue", "return", "exit", "export", "local", "declare", "typeset", "readonly", "set",
    "unset", "shift", "shopt", "wait", "jobs", "read", "mapfile", "readarray", "printf", "echo", "let", "getopts", "ulimit", "umask", "alias", "unalias", "pwd", "dirs", "cd", "pushd", "popd", "type", "which",
    "whereis", "hash", "help", "bg", "fg", "disown", "sleep", "function", "setopt", "unsetopt",
    "ls", "eza", "cat", "bat", "head", "tail", "less", "more", "wc", "nl", "od", "hexdump", "strings", "file", "stat", "du", "df", "realpath", "readlink", "basename", "dirname", "tac", "rev", "seq", "shuf",
    "grep", "egrep", "fgrep", "zgrep", "rg", "ag", "ack", "cut", "tr", "paste", "join", "comm", "diff", "cmp", "colordiff", "delta", "fold", "fmt", "expand", "unexpand", "column", "jq", "gron", "xq", "zcat",
    "gzcat", "bzcat", "xzcat", "date", "cal", "man", "info", "tldr", "mktemp", "bc", "dc", "expr", "yes", "md5", "md5sum", "shasum", "sha1sum", "sha256sum", "sha512sum", "cksum", "b2sum",
    "whoami", "id", "groups", "users", "who", "w", "last", "hostname", "uname", "sw_vers", "arch", "uptime", "ps", "pgrep", "top", "lsof", "netstat", "ss", "dig", "nslookup", "host", "whois", "ping",
    "traceroute", "nc", "printenv", "locale", "getconf", "nproc", "free", "vmstat", "iostat", "system_profiler", "journalctl", "dmesg", "mdfind", "mdls", "apt-cache", "dpkg-query", "otool", "nm", "objdump",
    "readelf", "ldd", "lipo", "dwarfdump", "ffprobe", "identify", "mediainfo", "pdfinfo", "cloc", "tokei", "scc", "difft", "code2prompt",
];

/// Tests, checks and builds: they run, and write what a build writes. Not with a flag that has them mend what they find
/// (`MENDS`).
const CHECKS: &[&str] = &[
    "pytest", "py.test", "tox", "nox", "unittest", "coverage", "jest", "vitest", "mocha", "ava", "tap", "playwright", "cypress", "karma", "c8", "nyc", "phpunit", "pest", "rspec", "ctest", "bats", "nextest",
    "tsc", "vue-tsc", "svelte-check", "mypy", "pyright", "basedpyright", "pylint", "flake8", "ruff", "eslint", "oxlint", "stylelint", "biome", "prettier", "golangci-lint", "staticcheck", "govulncheck", "shellcheck",
    "hadolint", "actionlint", "yamllint", "markdownlint", "markdownlint-cli2", "ktlint", "detekt", "swiftlint", "semgrep", "gitleaks", "trufflehog", "trivy", "grype", "syft", "bandit", "safety", "pip-audit", "phpstan",
    "psalm", "phpcs", "rubocop", "brakeman", "standardrb", "knip", "depcheck", "madge", "vulture", "radon", "gofmt", "goimports", "shfmt", "clang-format", "clang-tidy", "cppcheck", "sqlfluff", "ajv", "publint", "size-limit",
    "cc", "gcc", "g++", "clang", "clang++", "rustc", "javac", "cmake", "ninja", "meson", "xcodebuild", "webpack", "vite", "rollup", "esbuild", "parcel", "tsup", "swc", "next", "nuxt", "astro", "json.tool", "timeit", "compileall",
];
const MENDS: &[&str] = &["--fix", "--write", "-w", "--apply", "--autofix", "--autocorrect", "--autocorrect-all", "--auto-correct", "-i", "--in-place", "--update-snapshots", "--update-snapshot", "--updateSnapshot", "--unsafe-fixes", "--fix-only"];

/// What a goal, a script or a package's script changes, by a word of its name.
const GOALS: &[&str] = &["deploy", "publish", "release", "push", "ship", "install", "uninstall", "fix", "format", "fmt", "write", "migrate", "migration", "seed", "reset", "destroy", "upload", "sync", "commit", "tag", "bump",
    "update", "upgrade", "provision", "rollback", "restart", "delete", "remove", "drop", "apply", "setup", "bootstrap", "import", "send", "post", "notify", "purge", "prune", "backup", "restore", "rename", "patch", "cleanup"];

/// A command line tool's words that read, and the ones that change something: the first of them says what it does ("kubectl
/// get deploy x"). `THINGS` read by themselves, but a word behind them can change them ("env set").
const READS: &[&str] = &["list", "ls", "show", "get", "status", "describe", "info", "log", "view", "search", "version", "help", "inspect", "whoami", "preview", "diff", "outdated", "doctor", "query", "plan", "tail", "head",
    "cat", "check", "lint", "validate", "verify", "print", "explain", "stat", "ps", "lookup", "count", "why", "audit", "find", "top", "can", "freeze", "filter", "scan", "ping", "read", "watch", "wait", "is", "contains", "tree"];
const THINGS: &[&str] = &["logs", "stats", "history", "events", "images", "paths", "port", "current", "cluster", "api", "index", "deps", "tables", "schema", "docs", "env", "graph", "output", "providers", "checks", "sessions"];
const CHANGES: &[&str] = &["create", "delete", "del", "rm", "remove", "update", "set", "unset", "add", "put", "push", "apply", "deploy", "publish", "start", "stop", "restart", "kill", "exec", "run", "edit", "write", "install", "uninstall",
    "enable", "disable", "reset", "sync", "upload", "merge", "close", "reopen", "send", "import", "restore", "destroy", "drop", "scale", "patch", "up", "down", "prune", "login", "logout", "rollback", "fix", "init", "new", "clone",
    "load", "unload", "bootstrap", "bootout", "reload", "link", "unlink", "move", "copy", "cp", "mv", "rename", "tag", "commit", "revert", "cancel", "approve", "comment", "review", "invoke", "attach", "drain", "cordon", "label",
    "annotate", "expose", "replace", "undo", "resume", "pause", "upgrade", "download", "checkout", "sign", "taint", "untaint", "terminate", "reboot", "purge", "clear", "clean", "save", "fork", "pull", "build", "eval"];

/// Whether a tool's words say that it reads.
fn reads(words_: &[&str]) -> bool {
    let mut thing = false;
    for w in words_.iter().take(5) {
        let Some(first) = words(w).into_iter().next() else { continue };
        if READS.contains(&first.as_str()) {
            return true;
        } else if CHANGES.contains(&first.as_str()) {
            return false;
        }
        thing |= THINGS.contains(&first.as_str());
    }
    thing
}

/// What git does without changing anything (`git_reads`: some only without a name behind them).
const GIT: &[&str] = &["status", "log", "diff", "show", "blame", "annotate", "fetch", "grep", "describe", "shortlog", "ls-files", "ls-tree", "ls-remote", "rev-parse", "rev-list", "cat-file", "merge-base", "merge-tree",
    "for-each-ref", "name-rev", "show-ref", "diff-tree", "diff-index", "diff-files", "count-objects", "check-ignore", "check-attr", "check-ref-format", "whatchanged", "range-diff", "cherry", "var", "help", "version",
    "show-branch", "verify-commit", "verify-tag", "archive", "format-patch", "fsck", "difftool", "patch-id", "hash-object", "stripspace"];

/// A line of flags and words, told apart: "-n prod" where `short` or `long` says that the flag takes the next word.
struct Opts<'a> {
    flags: Vec<(String, Option<&'a str>)>,
    words: Vec<&'a str>,
}

fn opts<'a>(args: &'a [String], short: &str, long: &[&str]) -> Opts<'a> {
    let mut o = Opts { flags: vec![], words: vec![] };
    let mut i = 0;
    while let Some(a) = args.get(i) {
        i += 1;
        let mut next = || { i += 1; args.get(i - 1).map(String::as_str) };
        if a == "--" {
            o.words.extend(args[i.min(args.len())..].iter().map(String::as_str));
            break;
        } else if a.starts_with("--") {
            match a.split_once('=') {
                Some((k, v)) => o.flags.push((k.into(), Some(v))),
                None => { let v = if long.contains(&a.as_str()) { next() } else { None }; o.flags.push((a.clone(), v)) }
            }
        } else if a.len() > 1 && a.starts_with('-') {
            for (at, c) in a.char_indices().skip(1) {
                let rest = &a[at + c.len_utf8()..];
                if short.contains(c) {
                    o.flags.push((format!("-{c}"), if rest.is_empty() { next() } else { Some(rest) }));
                    break;
                }
                o.flags.push((format!("-{c}"), None));
            }
        } else {
            o.words.push(a);
        }
    }
    o
}

impl<'a> Opts<'a> {
    fn has(&self, names: &[&str]) -> bool {
        self.flags.iter().any(|(k, _)| names.contains(&k.as_str()))
    }

    fn values(&self, names: &[&str]) -> Vec<&'a str> {
        self.flags.iter().filter(|(k, _)| names.contains(&k.as_str())).filter_map(|(_, v)| *v).collect()
    }

    fn word(&self, i: usize) -> &'a str {
        self.words.get(i).copied().unwrap_or_default()
    }
}

/// A name's words: "lint:fix", "getJiraIssue", "describe-instances".
pub(crate) fn words(name: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() || (c.is_uppercase() && lower) {
            out.push(String::new());
        }
        lower = c.is_lowercase();
        if c.is_alphanumeric() {
            out.last_mut().unwrap().extend(c.to_lowercase());
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

fn any(words: &[String], of: &[&str]) -> bool {
    words.iter().any(|w| of.contains(&w.as_str()))
}

/// Whether a script's or a goal's name says that it changes something ("lint:fix", "deploy.sh"; not "format:check").
fn goal(name: &str) -> bool {
    let w = words(name);
    any(&w, GOALS) && !any(&w, &["check", "dry", "status", "list", "diff", "plan", "verify"])
}

/// Whether SQL (or what a database's own shell is told) only reads: each statement by its first word.
pub(crate) fn sql(text: &str) -> bool {
    let mut some = false;
    for one in text.split([';', '\n']).map(str::trim).filter(|l| l.starts_with(['.', '\\'])).chain(text.lines().filter(|l| !l.trim().starts_with(['.', '\\', '-'])).collect::<Vec<_>>().join(" ").split(';').map(str::trim)) {
        let words: Vec<String> = one.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.' && c != '\\').filter(|w| !w.is_empty()).map(str::to_ascii_lowercase).collect();
        let Some(first) = words.first() else { continue };
        some = true;
        let has = |those: &[&str]| words.iter().any(|w| those.contains(&w.as_str()));
        let ok = match first.as_str() {
            "select" | "values" | "table" => !has(&["into"]),
            "with" | "explain" => !has(&["insert", "update", "delete", "merge", "into"]),
            "show" | "describe" | "desc" | "pragma" | "use" | "set" | "begin" | "commit" | "rollback" | "end" => true,
            w if w.starts_with('.') => !matches!(w, ".import" | ".read" | ".restore" | ".save" | ".backup" | ".output" | ".once" | ".shell" | ".system" | ".load" | ".clone"),
            w => w.strip_prefix('\\').is_some_and(|c| c.starts_with('d') || matches!(c, "l" | "x" | "timing" | "pset" | "conninfo" | "a" | "t")),
        };
        if !ok {
            return false;
        }
    }
    some
}

impl Cx<'_> {
    /// In a temporary folder, but not a project that is itself in one.
    pub(super) fn temporary(&self, path: &str) -> bool {
        let tmp = std::env::temp_dir();
        let temps = [tmp.canonicalize().unwrap_or_default(), tmp, "/tmp".into(), "/private/tmp".into(), "/var/folders".into(), "/private/var/folders".into()];
        self.value(path).filter(|p| !p.starts_with(self.project)).is_some_and(|p| temps.iter().any(|t| !t.as_os_str().is_empty() && p.starts_with(t)))
    }

    /// Where it works on the folder the shell is in.
    fn here(&self) -> bool {
        self.temporary(".")
    }

    /// A script, by its place and its name.
    pub(super) fn script(&self, path: &str) -> Option<String> {
        if self.temporary(path) {
            return None;
        }
        let name = base(path);
        if goal(name.rsplit_once('.').map_or(name, |n| n.0)) {
            return Some(format!("{name}: by its name it changes something"));
        }
        (!self.inside(self.resolve(path).as_deref(), false)).then(|| format!("{path}: a program outside the project"))
    }

    /// The program a command is told to start by a flag of its own ("rg --pre CMD"), read as a line.
    fn told(&self, args: &[String], names: &[&str]) -> Option<String> {
        args.iter().enumerate().find_map(|(i, a)| {
            let (flag, line) = a.split_once('=').map_or((a.as_str(), args.get(i + 1).map(String::as_str)), |(k, v)| (k, Some(v)));
            if names.contains(&flag) { self.sub().line(line.unwrap_or_default()) } else { None }
        })
    }

    /// What a variable has other programs start ("GIT_PAGER=...", "LD_PRELOAD=...").
    pub(super) fn named(&self, name: &str, value: &str) -> Option<String> {
        let alone = |not: bool| (not && self.level == Level::Read).then(|| format!("{name}: has other programs load something"));
        match name {
            _ if value.is_empty() => None,
            "PAGER" | "MANPAGER" | "GIT_PAGER" | "GIT_EXTERNAL_DIFF" | "GIT_EDITOR" | "GIT_SEQUENCE_EDITOR" | "GIT_ASKPASS" | "SSH_ASKPASS" | "GIT_PROXY_COMMAND" | "EDITOR" | "VISUAL" | "LESSOPEN" | "LESSCLOSE" | "PROMPT_COMMAND" => self.sub().line(value),
            "GIT_SSH" | "GIT_SSH_COMMAND" => self.connects(value),
            "NODE_OPTIONS" => alone(["-r ", "--require", "--import", "loader"].iter().any(|f| value.contains(f))),
            "LD_PRELOAD" | "DYLD_INSERT_LIBRARIES" | "BASH_ENV" | "PYTHONSTARTUP" | "PERL5OPT" | "RUBYOPT" | "GIT_CONFIG_PARAMETERS" => alone(true),
            _ if name.starts_with("GIT_CONFIG_KEY_") => alone(self.setting(value, "!a program").is_some()),
            _ => None,
        }
    }

    /// "ssh -i key": git's own way to the server, unless it is told to start something else on the way.
    fn connects(&self, line: &str) -> Option<String> {
        if line.split_whitespace().next().is_some_and(|w| base(w) == "ssh") && !line.to_ascii_lowercase().contains("command") { None } else { self.sub().line(line) }
    }

    /// What a setting of git's has it start ("-c core.pager=...").
    fn setting(&self, key: &str, value: &str) -> Option<String> {
        let key = key.to_ascii_lowercase();
        let last = key.rsplit('.').next().unwrap_or_default();
        let line = value.trim_start_matches('!');
        match key.as_str() {
            _ if matches!(value, "" | "true" | "false") => None,
            _ if key.starts_with("alias.") => self.sub().line(&if line == value { format!("git {value}") } else { line.to_string() }),
            "core.sshcommand" => self.connects(value),
            // (a name is one of git's own helpers)
            _ if last == "helper" && !value.starts_with(['!', '/', '~', '.']) => None,
            "core.pager" | "core.editor" | "sequence.editor" | "core.askpass" | "core.fsmonitor" | "core.gitproxy" | "diff.external" | "interactive.difffilter" => self.sub().line(line),
            _ if key.starts_with("pager.") || matches!(last, "helper" | "textconv" | "cmd" | "command" | "clean" | "smudge" | "process" | "driver" | "program" | "uploadpack" | "receivepack") => self.sub().line(line),
            "core.hookspath" | "include.path" if self.level == Level::Read && value != "/dev/null" => Some(format!("git: {key} has it load something")),
            _ => None,
        }
    }

    /// git's own options before its command: what they have it start.
    pub(super) fn git_told(&self, args: &[String]) -> Option<String> {
        let own = &args[..self.git_at(args).0.min(args.len())];
        own.iter().enumerate().find_map(|(i, a)| match a.as_str() {
            "-c" => own.get(i + 1)?.split_once('=').and_then(|(k, v)| self.setting(k, v)),
            _ if a.starts_with("--exec-path=") && self.level == Level::Read => Some("git: with programs from elsewhere".into()),
            _ => None,
        })
    }

    /// The rest of a line as a command of its own (`npx X`, `uv run X`, `ssh host X`).
    fn rest(&self, words: &[String]) -> Option<String> {
        self.sub().check(words, &Seg::default(), None)
    }

    /// Why one command is not known to only read. `word`: its name as written; `s`: what feeds it.
    pub(super) fn changing(&self, name: &str, word: &str, args: &[String], s: &Seg, xargs: bool) -> Option<String> {
        let changes = |what: bool| what.then(|| format!("{name}: changes something"));
        let writes = |files: &[&str]| files.iter().find(|f| !self.may_write(f)).map(|f| format!("{name}: writes {f}"));
        let flag = |names: &[&str]| args.iter().any(|a| names.contains(&a.split_once('=').map_or(a.as_str(), |a| a.0)));
        // the word behind a flag that is not read as letters (find -fprint, openssl -out)
        let after = |names: &[&str]| -> Vec<&str> { args.windows(2).filter(|w| names.contains(&w[0].as_str())).map(|w| w[1].as_str()).collect() };
        let dry = || args.iter().any(|a| a == "--dry-run" || a.strip_prefix("--dry-run=").is_some_and(|v| v != "none" && v != "false"));
        // "prettier@3", "@biomejs/biome"
        let name = name.split_once('@').map_or(name, |n| if n.0.is_empty() { name } else { n.0 });
        let plain = opts(args, "", &[]);
        if READERS.contains(&name) {
            // but for a program or a file they are told to use
            return self.told(args, &["--pager", "--pre", "--hostname-bin", "--compress-program"]).or_else(|| match name {
                "less" => writes(&opts(args, "oOpPjkbhtTxyz", &["--log-file", "--LOG-FILE"]).values(&["-o", "-O", "--log-file", "--LOG-FILE"])),
                "man" => self.told(args, &["-P"]),
                "date" => changes(flag(&["-s", "--set"])),
                "hostname" => changes(!plain.words.is_empty()),
                "export" | "declare" | "typeset" | "local" | "readonly" => args.iter().filter_map(|a| super::assignment(a)).find_map(|(k, v)| self.named(k, v)),
                "alias" => args.iter().filter_map(|a| a.split_once('=')).find_map(|(_, v)| self.sub().line(v)),
                _ => None,
            });
        }
        // in a temporary folder a package's tools are free, but for what leaves it
        let free = matches!(name, "npm" | "pnpm" | "yarn" | "bun" | "go" | "cargo" | "make" | "black" | "isort" | "ruff" | "rustfmt" | "patch") || CHECKS.contains(&name);
        if free && self.here() && !plain.words.iter().any(|w| any(&words(w), &["publish", "push", "deploy", "login", "logout", "owner", "token", "release", "install"]) && !(*w == "install" && matches!(name, "npm" | "pnpm" | "yarn" | "bun") && !flag(&["-g", "--global"]))) {
            return None;
        }
        match name {
            // ---- files ----
            "rm" | "rmdir" | "unlink" | "mv" | "touch" | "truncate" | "tee" | "mkdir" | "chmod" | "chown" | "chgrp" => {
                let o = opts(args, if name == "mkdir" { "m" } else if name == "touch" || name == "truncate" { "drst" } else { "" }, &[]);
                // (the mode or the owner is no file: "+x", "755", "me:staff"; "-x" was read as a flag)
                let mode = name.starts_with("ch") && !args.iter().any(|a| a.len() > 1 && a.starts_with('-') && a[1..].chars().all(|c| "rwxXst".contains(c)));
                let files = o.words.get(usize::from(mode)..).unwrap_or_default();
                if files.is_empty() && name != "tee" { changes(true) } else { writes(files) }
            }
            // where it copies to
            "cp" | "ln" | "install" | "rsync" | "scp" => {
                let o = opts(args, "t", &["--target-directory"]);
                if name == "rsync" && (dry() || o.has(&["-n"])) {
                    return None;
                }
                let to = o.values(&["-t", "--target-directory"]).into_iter().next().or(o.words.last().copied().filter(|_| !xargs));
                to.map_or_else(|| changes(true), |t| writes(&[t]))
            }
            "sed" | "gsed" => {
                let o = opts(args, "ef", &["--expression", "--file"]);
                let mut script = o.values(&["-e", "--expression"]).join("\n");
                let apart = !script.is_empty() || o.has(&["-f", "--file"]);
                let mut files = o.words.iter().copied().filter(|w| !w.is_empty());
                if !apart {
                    script = files.next().unwrap_or_default().to_string();
                }
                let Some(to) = code::sed(&script) else { return Some("sed: its script starts a command, or cannot be read".into()) };
                let more = writes(&to.iter().map(String::as_str).collect::<Vec<_>>()).or_else(|| o.values(&["-f", "--file"]).iter().find_map(|f| self.script(f)));
                if more.is_some() || !(flag(&["--in-place"]) || args.iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.split('e').next().unwrap_or(a).contains(['i', 'I']))) {
                    return more;
                }
                let files: Vec<&str> = files.collect();
                if files.is_empty() { changes(true) } else { writes(&files) }
            }
            "awk" | "gawk" | "mawk" | "nawk" => {
                let o = opts(args, "fvFieE", &["--file", "--assign", "--field-separator", "--include", "--source"]);
                let files = o.values(&["-f", "-E", "--file"]);
                let mut said = o.values(&["-e", "--source"]);
                if files.is_empty() && said.is_empty() {
                    said.extend(o.words.first());
                }
                if o.values(&["-i", "--include"]).iter().any(|f| f.contains("inplace")) {
                    return changes(true);
                }
                files.iter().find_map(|f| self.script(f)).or_else(|| said.iter().find_map(|t| match code::awk(t) {
                    Some((to, runs)) => writes(&to.iter().map(String::as_str).collect::<Vec<_>>()).or_else(|| runs.iter().find_map(|r| self.sub().line(r))),
                    None => Some(format!("{name}: its program writes or starts something")),
                }))
            }
            "sort" | "tree" | "pandoc" | "dot" | "base64" => self.told(args, &["--compress-program"]).or_else(|| writes(&opts(args, "oktSTIPL", &["--output"]).values(&["-o", "--output"]))),
            "uniq" | "xxd" => writes(opts(args, "fswcglos", &[]).words.get(1..).unwrap_or_default()),
            "yq" if plain.has(&["-i", "--inplace", "-s", "--split-exp"]) => changes(true),
            "yq" => None,
            "openssl" => writes(&after(&["-out", "-keyout"])),
            "pdftotext" => writes(&[plain.words.get(1).copied().unwrap_or("text beside it")]),
            "patch" => if dry() || self.here() { None } else { changes(true) },
            "find" => {
                let starts: Vec<&str> = args.iter().map(String::as_str).take_while(|a| !a.starts_with(['-', '(', '!'])).collect();
                if args.iter().any(|a| a == "-delete") && (starts.is_empty() || !starts.iter().all(|p| self.temporary(p))) {
                    return changes(true);
                }
                writes(&after(&["-fprint", "-fprintf", "-fls"])).or_else(|| super::execs(args).into_iter().find_map(|r| {
                    // what it hands on is where it looks
                    let r: Vec<String> = r.iter().map(|w| if w.contains("{}") { w.replace("{}", starts.first().unwrap_or(&".")) } else { w.clone() }).collect();
                    self.rest(&r)
                }))
            }
            "fd" | "fdfind" => args.iter().position(|a| matches!(a.as_str(), "-x" | "-X" | "--exec" | "--exec-batch")).and_then(|i| self.rest(&args[i + 1..])),
            "tar" | "bsdtar" | "gtar" => {
                if let Some(why) = self.told(args, &["-I", "--use-compress-program", "--to-command", "--checkpoint-action", "--rsh-command", "--info-script"]) {
                    return Some(why);
                }
                let mode = args.first().map_or("", |a| a.trim_start_matches('-'));
                let has = |c: char, long: &str| (mode.contains(c) && !args[0].starts_with("--")) || flag(&[long]);
                let to = [after(&["-C", "--directory"]), after(&["-f", "--file"])];
                if has('t', "--list") || flag(&["-O", "--to-stdout"]) {
                    None
                } else if has('x', "--extract") {
                    if to[0].is_empty() { changes(!self.here()) } else { writes(&to[0]) }
                } else {
                    // (without a file: to its output)
                    let file = to[1].first().copied().or(args.get(1).map(String::as_str).filter(|_| mode.ends_with('f')));
                    file.and_then(|f| writes(&[f]))
                }
            }
            "unzip" => {
                let to = after(&["-d"]);
                if plain.has(&["-l", "-p", "-t", "-v", "-Z"]) { None } else if to.is_empty() { changes(!self.here()) } else { writes(&to) }
            }
            "gzip" | "gunzip" | "bzip2" | "bunzip2" | "xz" | "unxz" | "zstd" | "brotli" => if plain.has(&["-c", "-l", "-t", "--stdout", "--list", "--test"]) || plain.words.is_empty() { None } else { writes(&plain.words) },
            "zip" => writes(&[plain.word(0)]),
            // ---- the web and other machines ----
            "curl" => {
                let o = opts(args, "AbcCdDeEFhHKmoPQrtTuUwxXyYz", &["--output", "--output-dir", "--request", "--cookie-jar", "--dump-header"]);
                let methods = o.values(&["-X", "--request"]);
                let sends = o.has(&["-d", "-F", "-T", "--data", "--data-raw", "--data-binary", "--data-urlencode", "--data-ascii", "--form", "--form-string", "--upload-file", "--json"]) && !o.has(&["-G", "--get"]);
                if methods.iter().any(|m| !matches!(m.to_ascii_uppercase().as_str(), "GET" | "HEAD" | "OPTIONS")) || (sends && !matches!(methods.first(), Some(&"GET"))) {
                    return Some("curl: sends something".into());
                }
                let dir = o.values(&["--output-dir"]);
                if o.has(&["-O", "--remote-name", "--remote-name-all", "-J", "--remote-header-name"]) && dir.is_empty() && !self.here() {
                    return changes(true);
                }
                writes(&dir).or_else(|| if dir.is_empty() { writes(&o.values(&["-o", "--output", "-c", "--cookie-jar", "-D", "--dump-header"])) } else { None })
            }
            "wget" => {
                let o = opts(args, "OPoaUtTwQeDlARXIi", &["--output-document", "--directory-prefix", "--output-file"]);
                if o.has(&["--post-data", "--post-file", "--method", "--body-data", "--body-file"]) {
                    return Some("wget: sends something".into());
                }
                let to = o.values(&["-O", "--output-document", "-P", "--directory-prefix"]);
                if o.has(&["--spider"]) { None } else if to.is_empty() { changes(!self.here()) } else { writes(&to) }
            }
            "http" | "https" | "xh" => changes(plain.words.iter().enumerate().any(|(i, w)| (i == 0 && !matches!(*w, "GET" | "HEAD" | "OPTIONS") && w.chars().all(|c| c.is_ascii_uppercase())) || (i > 0 && w.contains('=') && !w.contains("==") && !w.contains("://")))),
            "ssh" => {
                let o = opts(args, "bcDEeFIiJLlmOopQRSWw", &[]);
                if let Some(why) = o.values(&["-o"]).iter().filter_map(|v| v.split_once(['=', ' '])).filter(|(k, _)| k.to_ascii_lowercase().ends_with("command")).find_map(|(_, v)| self.sub().line(v)) {
                    return Some(why);
                }
                // over there no path is the project's
                let mut there = Cx { project: &PathBuf::from("/nowhere"), dir: None, ..self.sub() };
                match (o.words.get(1..).filter(|r| !r.is_empty()), &s.text) {
                    (Some(line), text) => there.fed(&line.join(" "), text.as_deref()),
                    (None, Some(text)) => there.line(text),
                    _ => Some("ssh: runs what it is given".into()),
                }
            }
            // a command in a container
            "docker" | "podman" | "kubectl" | "docker-compose" if matches!((plain.word(0), plain.word(1)), ("exec", _) | ("compose", "exec")) || opts(args, "n", &["--namespace", "--context"]).word(0) == "exec" => {
                let from = args.iter().position(|a| a == "exec").map_or(0, |i| i + 1);
                let o = opts(&args[from..], "euwcn", &["--env", "--env-file", "--user", "--workdir", "--container", "--namespace", "--context", "--index"]);
                let line: Vec<String> = o.words.iter().skip(1).map(|w| w.to_string()).collect();
                // (its options are not the command's: from the container's name on)
                let at = args.iter().rposition(|a| Some(a.as_str()) == o.words.first().copied()).map_or(args.len(), |i| i + 1);
                let rest: Vec<String> = args[at..].iter().skip_while(|a| *a == "--" || (*a == "-c" && name == "kubectl")).cloned().collect();
                if line.is_empty() {
                    return changes(true);
                }
                Cx { project: &PathBuf::from("/nowhere"), dir: None, ..self.sub() }.check(&rest, s, None)
            }
            "codesign" => changes(!plain.has(&["-d", "-v", "--verify", "--display"])),
            "sysctl" => changes(plain.has(&["-w"]) || plain.words.iter().any(|w| w.contains('='))),
            "pmset" => changes(!flag(&["-g"])),
            "sips" => { let to = after(&["-o", "--out"]); if flag(&["-g", "--getProperty"]) && to.is_empty() { None } else if to.is_empty() { changes(true) } else { writes(&to) } }
            // ---- repositories ----
            "git" => self.git(args),
            "gh" | "glab" => {
                let o = opts(args, "RXfFqtLs", &["--repo", "--hostname", "--method", "--jq", "--template", "--field", "--raw-field", "--dir", "--input", "--limit", "--state"]);
                let (one, two) = (o.word(0), o.word(1));
                if one == "api" {
                    let fields = o.has(&["-f", "-F", "--field", "--raw-field", "--input"]);
                    return changes(if two == "graphql" { o.has(&["--input"]) || args.iter().any(|a| a.contains("mutation")) } else {
                        o.values(&["-X", "--method"]).first().map_or(fields, |m| !m.eq_ignore_ascii_case("get") && !m.eq_ignore_ascii_case("head"))
                    });
                }
                let to = opts(args, "DRpn", &["--dir"]).values(&["-D", "--dir"]);
                match two {
                    "download" => if to.is_empty() { changes(!self.here()) } else { writes(&to) },
                    "clone" => changes(!self.here() && !o.words.get(3).is_some_and(|d| self.temporary(d))),
                    _ => changes(!(matches!(one, "" | "search" | "status" | "version" | "help") || matches!(two, "list" | "ls" | "view" | "status" | "diff" | "checks" | "watch" | "show" | "get" | "trace" | "verify" | "git-credential") || flag(&["--help"]))),
                }
            }
            // ---- packages and builds ----
            "npm" | "pnpm" | "yarn" | "bun" => {
                let o = opts(args, "wCF", &["--prefix", "--workspace", "--filter", "--dir", "--cwd"]);
                let (verb, sub) = (o.word(0), o.word(1));
                // what follows the verb, as it is written
                let behind = || args.iter().position(|a| a == verb).map_or(&args[..0], |i| &args[i + 1..]);
                match verb {
                    _ if dry() => None,
                    "run" | "run-script" => changes(goal(sub)),
                    "exec" | "x" | "dlx" => self.rest(tool(behind())),
                    "test" | "t" | "tst" | "start" | "build" | "ls" | "list" | "ll" | "la" | "outdated" | "view" | "info" | "why" | "explain" | "ping" | "whoami" | "root" | "prefix" | "bin" | "help" | "doctor" | "fund" | "search"
                        | "versions" | "licenses" | "node" | "ci" => None,
                    "audit" => changes(sub == "fix" || flag(&["--fix"])),
                    "config" => changes(!matches!(sub, "get" | "list" | "ls" | "")),
                    "pm" | "workspaces" | "workspace" => if any(&o.words[1..].iter().map(|w| w.to_string()).collect::<Vec<_>>(), &["ls", "list", "bin", "hash", "info"]) { None } else { changes(true) },
                    "install" | "i" if o.words.len() == 1 && flag(&["--frozen-lockfile", "--immutable"]) => None,
                    "" => changes(!flag(&["--version", "-v", "--help", "-h"])),
                    // (npm has no scripts as verbs)
                    v if name == "npm" || matches!(v, "add" | "remove" | "rm" | "un" | "uninstall" | "install" | "i" | "link" | "unlink" | "up" | "version" | "set" | "create" | "init" | "dedupe" | "store" | "cache" | "global" | "login"
                        | "logout" | "owner" | "access" | "team" | "token" | "rebuild" | "plugin" | "unplug" | "pack" | "self-update") => changes(true),
                    v if v.contains(['/', '.']) => self.script(v),
                    v => changes(goal(v)),
                }
            }
            "npx" | "bunx" | "uvx" | "pipx" => self.rest(tool(args)),
            "cargo" => {
                let o = opts(args, "pFjZC", &["--package", "--features", "--manifest-path", "--target", "--jobs", "--bin", "--test", "--example", "--config", "--color"]);
                let verb = o.words.iter().copied().find(|w| !w.starts_with('+')).unwrap_or_default();
                match verb {
                    _ if dry() => None,
                    "" | "test" | "t" | "build" | "b" | "check" | "c" | "run" | "r" | "bench" | "doc" | "d" | "tree" | "metadata" | "nextest" | "search" | "info" | "audit" | "outdated" | "deny" | "miri" | "llvm-cov" | "tarpaulin"
                        | "locate-project" | "pkgid" | "version" | "help" | "machete" | "udeps" | "expand" | "fetch" | "hack" | "bloat" | "clean" | "semver-checks" | "geiger" | "asm" => None,
                    "clippy" => changes(flag(&["--fix"])),
                    "fmt" => changes(!flag(&["--check"])),
                    _ => changes(true),
                }
            }
            "go" => match plain.word(0) {
                "" | "test" | "build" | "vet" | "list" | "version" | "doc" | "run" | "tool" | "help" | "clean" => None,
                "env" => changes(plain.has(&["-w", "-u"])),
                "mod" => changes(!matches!(plain.word(1), "graph" | "verify" | "why" | "download")),
                _ => changes(true),
            },
            "make" | "gmake" | "just" | "task" | "rake" | "mage" | "invoke" | "inv" | "turbo" | "nx" | "lerna" | "bazel" | "bazelisk" | "buck2" | "gradle" | "gradlew" | "mvn" | "mvnw" | "sbt" | "ant" | "mix" | "dotnet" | "swift" | "rails" | "artisan" | "manage" => {
                let o = opts(args, "Cfj", &[]);
                let builds = matches!(name, "mvn" | "mvnw");
                changes(!o.has(&["-n", "--dry-run"]) && !flag(&["--check", "--check-formatted"]) && o.words.iter().any(|w| goal(w) && !(builds && *w == "install") || matches!(*w, "add" | "new" | "generate" | "g" | "gen" | "nuget" | "ef")))
            }
            // the formatters that write unless they are told to look
            "black" | "isort" | "rustfmt" | "taplo" | "dprint" => changes(!flag(&["--check", "--diff", "--check-only", "-c", "check"])),
            "ruff" | "biome" if plain.word(0) == "format" && name == "ruff" => changes(!flag(&["--check", "--diff"])),
            n if CHECKS.contains(&n) => {
                let mends = plain.flags.iter().any(|(k, _)| MENDS.contains(&k.as_str()) && !(matches!(k.as_str(), "-i" | "-w") && !matches!(n, "prettier" | "gofmt" | "goimports" | "shfmt" | "clang-format")))
                    || (matches!(n, "jest" | "vitest" | "playwright") && plain.has(&["-u", "--update"])) || (n == "rubocop" && plain.has(&["-a", "-A"]));
                changes(mends || goal(plain.word(0)))
            }
            "uv" | "poetry" | "pdm" | "pipenv" | "hatch" | "rye" | "conda" | "mamba" | "bundle" | "dotenv" | "direnv" | "doppler" | "mise" | "asdf" | "nix" | "op" | "watch" if matches!(plain.word(0), "run" | "exec") || name == "watch" => {
                let at = if name == "watch" { 0 } else { args.iter().position(|a| a == plain.word(0)).unwrap_or(0) + 1 };
                self.rest(tool(&args[at..]))
            }
            "pip" | "pip3" | "uv" | "poetry" | "bundle" | "brew" | "conda" if plain.words.is_empty() => None,
            "deno" => match plain.word(0) {
                "test" | "check" | "lint" | "info" | "bench" | "doc" | "coverage" | "" => changes(flag(&["--fix"])),
                "fmt" => changes(!flag(&["--check"])),
                "run" => self.script(plain.word(1)),
                "eval" => changes(args.iter().any(|a| code::writes(name, a))),
                _ => changes(true),
            },
            // ---- programs ----
            n if n.starts_with("python") || n.starts_with("pypy") || matches!(n, "node" | "nodejs" | "ruby" | "perl" | "php" | "lua" | "Rscript" | "julia" | "tsx" | "ts-node" | "java" | "kotlin") => {
                let python = n.starts_with("py");
                if n == "java" {
                    return None;
                }
                // perl -pi -e; "-MList::Util" is no -i
                // (its own: behind `-e 'exec @ARGV'` come another command's)
                let mut own = args.iter();
                let own = std::iter::from_fn(|| own.next().filter(|a| a.starts_with('-') && a.len() > 1).inspect(|a| if a.ends_with(['e', 'E']) { own.next(); }).cloned()).collect::<Vec<_>>();
                if matches!(n, "perl" | "ruby") && own.iter().filter_map(|a| a.strip_prefix('-')).any(|a| !a.starts_with(['-', 'M', 'm', 'I', 'e', 'E', 'r']) && a.contains('i')) {
                    let files: Vec<&str> = opts(args, "eE", &[]).words;
                    return if files.is_empty() { changes(true) } else { writes(&files) };
                }
                if python && let Some(i) = args.iter().position(|a| a == "-m") && args[..i].iter().all(|a| a.starts_with('-')) {
                    let module = args.get(i + 1)?;
                    // http.server, a module of the project's
                    let known = CHECKS.contains(&module.as_str()) || matches!(module.as_str(), "pip" | "black" | "isort" | "uv" | "poetry");
                    return if known { self.rest(&args[i + 1..]) } else { changes(goal(module) || module == "venv" && !self.temporary(args.get(i + 2)?)) };
                }
                let inline = opts(args, if python { "cWX" } else if n == "php" { "r" } else { "epErl" }, &["--eval", "--print", "--require", "--import", "--loader"]);
                let text = inline.values(if python { &["-c"] } else if n == "php" { &["-r"] } else { &["-e", "-p", "-E", "--eval", "--print"] });
                // perl -e 'alarm 60; exec @ARGV' command: a time limit
                if n == "perl" && text.iter().any(|t| t.contains("exec")) && !text.iter().any(|t| code::writes(n, &t.replace("exec", ""))) {
                    return self.rest(&args[args.iter().position(|a| a.contains("exec")).map_or(0, |i| i + 1)..]);
                }
                if !text.is_empty() {
                    return text.iter().any(|t| code::writes(n, t)).then(|| format!("{n}: its code writes or starts something"));
                }
                // ("python3 - FILE <<EOF": its text comes in, the words are the text's)
                match (inline.words.first().copied().filter(|w| *w != "-").or(s.from.as_deref()), &s.text) {
                    (Some(f), _) => self.script(f),
                    (None, Some(t)) => code::writes(n, t).then(|| format!("{n}: its code writes or starts something")),
                    (None, None) => (inline.flags.is_empty() || !flag(&["--version", "-V", "-v", "--test", "--help", "-h"])).then(|| format!("{n}: runs what it is given")),
                }
            }
            "source" | "." => self.script(plain.word(0)),
            "trap" => if plain.word(0).is_empty() { None } else { self.sub().line(plain.word(0)) },
            // ---- the system ----
            // only what the line itself started
            "kill" => changes(plain.words.is_empty() || !plain.words.iter().all(|w| w.starts_with(['%']) || *w == "$!" || self.own.contains(*w))),
            "crontab" => changes(!plain.has(&["-l"])),
            "defaults" => changes(!matches!(plain.word(0), "read" | "domains" | "find" | "help" | "read-type")),
            "plutil" => changes(!plain.has(&["-p", "--lint"]) && !flag(&["-lint"])),
            "dpkg" => changes(!plain.has(&["-l", "-L", "-s", "-S"])),
            // ---- databases ----
            "sqlite3" | "duckdb" | "psql" | "mysql" | "mariadb" | "clickhouse-client" | "bq" => {
                let o = opts(args, "cefdhpUu", &["--command", "--execute", "--file", "--query", "--host", "--port", "--dbname", "--username", "--user"]);
                // (their flags are words behind one dash)
                if matches!(name, "sqlite3" | "duckdb") {
                    let said: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with('-')).skip(1).chain(s.text.as_deref()).collect();
                    return changes(!flag(&["-readonly"]) && !sql(&said.join(" ; ")));
                }
                if o.has(&["-l", "--list", "--version"]) || (name == "bq" && matches!(o.word(0), "ls" | "show" | "head")) {
                    return None;
                }
                let mut said = o.values(&["-c", "--command", "-e", "--execute", "--query"]);
                if name == "bq" {
                    said.extend(o.words.iter().skip(1));
                }
                said.extend(s.text.as_deref());
                changes(o.has(&["-f", "--file"]) && name == "psql" || !sql(&said.join(" ; ")))
            }
            // ---- everything else, by its words ----
            _ if self.own.contains(name) => None,
            _ if word.contains('/') && !word.starts_with("/usr/") && !word.starts_with("/bin/") && !word.starts_with("/opt/") && (self.temporary(word) || !(word.contains("node_modules/.bin/") || word.contains("venv/bin/"))) => self.script(word),
            _ if (args.len() == 1 && matches!(args[0].as_str(), "--version" | "-V" | "-v" | "-h" | "version" | "help")) || flag(&["--help"]) => None,
            _ => {
                let o = opts(args, "nRl", &["--namespace", "--context", "--kubeconfig", "--profile", "--region", "--project", "--output", "--host", "--file", "--config"]);
                let builds = matches!(name, "docker" | "podman") && o.words.iter().take(2).any(|w| *w == "build") && !flag(&["--push"]);
                // (its words are names: "logs deploy/x")
                let logs = matches!(name, "docker" | "podman" | "kubectl") && o.word(0) == "logs";
                (!builds && !logs && !dry() && !reads(&o.words)).then(|| format!("{name}: not known to only read"))
            }
        }
    }

    fn git(&self, args: &[String]) -> Option<String> {
        let (i, at) = self.git_at(args);
        let verb = args.get(i)?.as_str();
        let rest = &args[i + 1..];
        let o = opts(rest, "", &[]);
        let first = o.words.first().copied();
        let has = |names: &[&str]| rest.iter().any(|a| names.contains(&a.split_once('=').map_or(a.as_str(), |a| a.0)));
        let to: Vec<&str> = rest.iter().filter_map(|a| a.strip_prefix("--output=").or(a.strip_prefix("--output-directory="))).chain(rest.windows(2).filter(|w| w[0].starts_with("--output") && !w[0].contains('=') || w[0] == "-o" && matches!(verb, "archive" | "format-patch")).map(|w| w[1].as_str())).collect();
        if let Some(f) = to.iter().find(|f| !self.may_write(f)) {
            return Some(format!("git {verb}: writes {f}"));
        }
        // a program of its own ("difftool -x", "fetch --upload-pack")
        if let Some(why) = self.told(rest, &["--extcmd", "--upload-pack", "--exec", "--open-files-in-pager"]).or_else(|| if verb == "difftool" { self.told(rest, &["-x"]) } else { None }) {
            return Some(why);
        }
        if verb == "grep" && rest.iter().any(|a| a.starts_with("-O")) {
            return Some("git grep: opens what it finds".into());
        }
        let lists = has(&["-l", "--list", "--contains", "--no-contains", "--merged", "--no-merged", "--points-at", "--show-current", "--get", "--get-all", "--get-regexp", "-a", "-r", "-v", "-vv"]);
        let changes = has(&["-d", "-D", "--delete", "-m", "-M", "--move", "-c", "-C", "--copy", "-f", "--force", "--unset", "--unset-all", "--add", "--replace-all", "-e", "--edit", "-u", "--set-upstream-to"]);
        let reads = match verb {
            // "origin main:main" moves a branch of the user's
            "fetch" => !o.words.iter().skip(1).filter_map(|r| r.split_once(':')).any(|(_, to)| !to.starts_with("refs/remotes/")),
            "format-patch" => has(&["--stdout"]) || !to.is_empty(),
            "hash-object" => !has(&["-w"]),
            v if GIT.contains(&v) => true,
            "branch" | "tag" => !changes && (first.is_none() || lists),
            "config" => !changes && (matches!(first, None | Some("list" | "get")) || lists || o.words.len() == 1),
            "remote" => matches!(first, None | Some("show" | "get-url" | "update")),
            "submodule" => matches!(first, None | Some("status" | "summary")),
            "stash" | "worktree" | "notes" | "bisect" | "bundle" | "lfs" | "sparse-checkout" => matches!(first, Some("list" | "show" | "status" | "log" | "verify" | "ls-files" | "env")),
            "reflog" => !matches!(first, Some("expire" | "delete")),
            "symbolic-ref" => o.words.len() < 2,
            "apply" => has(&["--check", "--stat", "--numstat", "--summary"]) && !has(&["--apply"]),
            "push" | "add" | "clean" | "rm" | "mv" if has(&["-n"]) => true,
            _ => false,
        };
        if reads || has(&["--dry-run", "--help"]) {
            return None;
        }
        // a repository of its own in a temporary folder
        let mine = at.is_some_and(|p| self.temporary(&p.to_string_lossy())) || (matches!(verb, "clone" | "init") && o.words.last().is_some_and(|d| self.temporary(d)));
        (verb == "push" || !mine).then(|| format!("git {verb}: changes the repository"))
    }

    /// Past git's own options (-C dir, -c key=value, --git-dir=...): the place of its command, and the folder it works in.
    pub(super) fn git_at(&self, args: &[String]) -> (usize, Option<PathBuf>) {
        let (mut i, mut at) = (0, self.dir.clone());
        while args.get(i).is_some_and(|a| a.starts_with('-')) {
            let two = matches!(args[i].as_str(), "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace");
            if args[i] == "-C" && let Some(d) = args.get(i + 1) {
                at = self.value(d);
            }
            i += if two { 2 } else { 1 };
        }
        (i, at)
    }

    /// Whether a git command changes a repository other than the project's, for a run that keeps to its folder.
    pub(super) fn git_elsewhere(&self, args: &[String]) -> bool {
        let (_, at) = self.git_at(args);
        at.is_some_and(|p| !self.inside(Some(&p), false)) && self.git(args).is_some()
    }
}

/// Past a runner's own flags to the tool: "npx --yes -p typescript tsc", "uv run --with x pytest".
fn tool(args: &[String]) -> &[String] {
    let mut i = 0;
    while args.get(i).is_some_and(|a| a.starts_with('-')) {
        i += if matches!(args[i].as_str(), "-p" | "--package" | "--with" | "--python" | "--extra" | "--group" | "--project" | "--directory" | "-n" | "--interval" | "-e" | "--env" | "--from" | "-c" | "--name") { 2 } else { 1 };
    }
    args.get(i..).unwrap_or_default()
}
